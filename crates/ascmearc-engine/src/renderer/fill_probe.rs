//! The fill probe: how fast this GPU blends particles, the measure the client picks its first
//! particle amount by ([`Frame::measure_fill`](crate::frontend::Frame::measure_fill);
//! `docs/dev/settings.md`, "The particle amount").
//!
//! **What it draws is the real particle draw**: `particles.wgsl`'s pipeline in the scene's
//! format (HDR with bloom) at four samples a pixel, over the smooth atlas, offscreen at
//! [`SIZE`]. One **layer** covers the whole target once with cell-sized quads ([`CELLS`] of
//! [`CELL`] pixels, every particle alive and still), and a batch is one render pass of `k`
//! layers, submitted on its own.
//!
//! **How a batch is timed.** By the clock, as the CPU sees the GPU finish it: batches are
//! queued back to back, so the GPU goes from one straight to the next, and a batch took from
//! the moment the one before it was done (or it was sent, if later) to the moment it was done.
//! On the desktop a thread of the probe's waits for each batch in turn; in a browser the page
//! is told when a batch is done. Not the GPU's own timer: on an Apple M5 Pro, wgpu 30's
//! end-of-pass timestamps read 0.
//!
//! **The recipe** (#2268): `k` doubles from 2 until a batch takes [`BATCH_NS`] (at most
//! [`MOST_LAYERS`]); two layers taking over [`HANG_NS`] end it there. Then [`WARM_NS`] of
//! batches warm the GPU up (a GPU that idles between short jobs never clocks up), and [`RUNS`]
//! batches are timed, as many again if their spread (the interquartile range) is over
//! [`SPREAD`] of their median. The median, over `k` layers of the target's pixels, is the
//! answer: nanoseconds a pixel. Batches are queued a frame's worth ahead and the host steps the
//! probe once a tick, so no frame waits on it; after [`GIVE_UP`] it answers `None`. The numbers
//! are starting points to calibrate, not standards.

use super::bytes;
use super::gpu::Gpu;
use super::particles::ParticleLayer;
use super::pipelines::{HDR_FORMAT, SAMPLES};
use super::store::{Texels, Uniform};
use crate::frontend::{EmitterRow, KindRow, ParticleParams, Particles, particles};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;
use wgpu::{BindGroup, TextureFormat};

/// The target, in pixels.
pub(super) const SIZE: [u32; 2] = [1280, 720];
/// A particle's quad, in pixels, and the cells of a layer.
const CELL: [f32; 2] = [16.0, 24.0];
const CELLS: [u32; 2] = [80, 30];
/// The first batch's layers, and the most a batch has.
const START_LAYERS: u32 = 2;
const MOST_LAYERS: u32 = 128;
/// A batch long enough to time well, in nanoseconds.
const BATCH_NS: f64 = 8e6;
/// The first batch taking longer: the GPU is far too slow, and that is the measure.
const HANG_NS: f64 = 250e6;
/// The GPU time of the batches that warm it up.
const WARM_NS: f64 = 400e6;
/// The batches timed, and the spread past which as many more are.
const RUNS: usize = 12;
const SPREAD: f64 = 0.25;
/// The GPU time queued ahead, so it never waits for the next frame's batches.
const QUEUED_NS: f64 = 24e6;
const MOST_QUEUED: usize = 32;
/// The probe's whole time.
const GIVE_UP: Duration = Duration::from_secs(3);

/// When a batch was done: `None` until it is, then the moment, or `None` for a failure.
type Done = Arc<Mutex<Option<Option<Instant>>>>;

/// A batch on the GPU: its layers, when it was sent, and when it was done.
#[derive(Debug)]
struct Batch {
    layers: u32,
    sent: Instant,
    done: Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Grow,
    Warm,
    Measure,
}

/// The probe's rows: one kind, a still white particle at half opacity that lives for ever, and
/// a burst of one on every cell of the target.
pub(super) fn rows() -> (KindRow, Vec<EmitterRow>) {
    let kind = KindRow {
        emission: [0.0, 1.0, 1e6, 1e6],
        shape: [0.0, 0.0, 1.0, 1.0],
        alpha_t: [0.0, 0.25, 0.75, 1.0],
        alpha_a: [0.5; 4],
        colors: [[1.0, 1.0, 1.0, 0.0]; 4],
        flags: [1 | 1 << particles::KIND_COLORS_SHIFT, 0, 0, 0],
        ..Default::default()
    };
    let [columns, lines] = CELLS;
    let emitters = (0..lines)
        .flat_map(|y| (0..columns).map(move |x| [x as f32, y as f32]))
        .zip(0u32..)
        .map(|(origin, i)| EmitterRow {
            origin,
            span: [0.0, f32::INFINITY],
            down: [0.0, 1.0],
            tint: [1.0, 1.0, 1.0, 0.0],
            key: [particles::mix(i), 0x9e37_79b9],
            flags: particles::emitter_flags(0, 0, 1.0),
            field: [origin[0], origin[1], 0.0, 0.0],
            ..Default::default()
        })
        .collect();
    (kind, emitters)
}

/// The probe's parameters: the target is the view, its first cell level (0, 0).
pub(super) fn params(atlas_columns: u32, supersample: u32) -> ParticleParams {
    ParticleParams {
        clip_max: SIZE.map(|side| side as f32),
        cell_size: CELL,
        atlas_columns: atlas_columns.max(1),
        supersample: supersample.max(1),
        ..Default::default()
    }
}

/// The visual time the probe draws at: every particle born at 0 is alive.
pub(super) const TIME: f32 = 1.0;

/// What the probe reads of the renderer: its pipelines' layouts, the smooth atlas and the
/// sampler, the map's light, and the last frame's particle parameters and post-processing.
pub(super) struct Inputs<'a> {
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub particles_layout: &'a wgpu::BindGroupLayout,
    pub smooth: &'a Texels,
    pub sampler: &'a wgpu::Sampler,
    pub light: [&'a Texels; 2],
    pub params: ParticleParams,
    pub hdr: bool,
    pub output: TextureFormat,
}

/// The probe while it runs.
#[derive(Debug)]
pub(super) struct FillProbe {
    layer: ParticleLayer,
    _frame_params: Uniform,
    frame_group: BindGroup,
    /// The multisampled target and what it resolves into.
    samples: wgpu::TextureView,
    target: wgpu::TextureView,
    hdr: bool,
    /// The desktop's waiting thread: each batch's submission, and where to say it was done.
    #[cfg(not(target_arch = "wasm32"))]
    waiter: std::sync::mpsc::Sender<(wgpu::SubmissionIndex, Done)>,
    flight: VecDeque<Batch>,
    /// When the last batch read was done.
    last_done: Option<Instant>,
    layers: u32,
    phase: Phase,
    /// The last batch's time, the warm-up's so far, and the timed batches', in nanoseconds.
    last: f64,
    warmed: f64,
    times: Vec<f64>,
    elapsed: Duration,
}

impl FillProbe {
    pub(super) fn new(gpu: &Gpu, inputs: Inputs<'_>) -> Self {
        let device = &gpu.device;
        let mut layer = ParticleLayer::new(gpu);
        let (kind, emitters) = rows();
        let params = params(inputs.params.atlas_columns, inputs.params.supersample);
        layer.take(
            gpu,
            &mut Particles {
                params,
                kinds: Some(vec![kind]),
                emitters: Some(emitters),
                mask: None,
            },
        );
        let (smooth, sampler) = (inputs.smooth, inputs.sampler);
        layer.bind(
            device,
            inputs.particles_layout,
            smooth,
            sampler,
            inputs.light,
        );
        let screen = SIZE.map(|side| side as f32);
        let frame_params = Uniform::new(device, "fill probe", &bytes::frame(screen, TIME));
        let frame_group = super::group(device, inputs.frame_layout, &[frame_params.binding()]);
        let format = if inputs.hdr {
            HDR_FORMAT
        } else {
            inputs.output
        };
        let texture = |label, sample_count| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: SIZE[0],
                    height: SIZE[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            layer,
            _frame_params: frame_params,
            frame_group,
            samples: texture("fill probe samples", SAMPLES),
            target: texture("fill probe", 1),
            hdr: inputs.hdr,
            #[cfg(not(target_arch = "wasm32"))]
            waiter: waiter(device.clone()),
            flight: VecDeque::new(),
            last_done: None,
            layers: START_LAYERS,
            phase: Phase::Grow,
            last: 0.0,
            warmed: 0.0,
            times: Vec::new(),
            elapsed: Duration::ZERO,
        }
    }

    /// Whether it draws in the HDR format (it uses that pipeline).
    pub(super) fn hdr(&self) -> bool {
        self.hdr
    }

    /// One step, `dt` after the last: what was done is read, and more is queued. The answer
    /// once there is one: nanoseconds a pixel, or `None` (the GPU failed, or no answer in
    /// [`GIVE_UP`]).
    pub(super) fn step(
        &mut self,
        gpu: &Gpu,
        pipeline: &wgpu::RenderPipeline,
        dt: Duration,
    ) -> Option<Option<f32>> {
        self.elapsed += dt;
        if self.elapsed > GIVE_UP {
            tracing::info!("the GPU's fill was not measured in {GIVE_UP:?}");
            return Some(None);
        }
        while let Some(batch) = self.flight.front() {
            let done = *batch.done.lock().unwrap_or_else(|e| e.into_inner());
            let Some(done) = done else {
                break;
            };
            let Some(done) = done else {
                tracing::info!("the GPU failed while its fill was measured");
                return Some(None);
            };
            let batch = self.flight.pop_front()?;
            // From the moment the GPU could start it: the last one done, or its sending.
            let start = self
                .last_done
                .map_or(batch.sent, |last| last.max(batch.sent));
            self.last_done = Some(done);
            let ns = done.saturating_duration_since(start).as_secs_f64() * 1e9;
            if let Some(answer) = self.took(batch.layers, ns) {
                return Some(Some(answer));
            }
        }
        // While it grows, one batch at a time: the next's size waits on its time.
        let full = |p: &Self| match p.phase {
            Phase::Grow => !p.flight.is_empty(),
            _ => p.flight.len() as f64 * p.last >= QUEUED_NS || p.flight.len() >= MOST_QUEUED,
        };
        while !full(self) {
            self.submit(gpu, pipeline);
        }
        None
    }

    /// Takes a batch's time: the answer, when this was the last one needed.
    fn took(&mut self, layers: u32, ns: f64) -> Option<f32> {
        self.last = ns.max(1.0);
        match self.phase {
            Phase::Grow if layers == START_LAYERS && ns > HANG_NS => {
                return Some(per_pixel(ns, layers));
            }
            Phase::Grow if ns < BATCH_NS && layers < MOST_LAYERS => self.layers = layers * 2,
            Phase::Grow => self.phase = Phase::Warm,
            Phase::Warm => {
                self.warmed += ns;
                if self.warmed >= WARM_NS {
                    self.phase = Phase::Measure;
                }
            }
            Phase::Measure => {
                self.times.push(ns);
                let n = self.times.len();
                if (n == RUNS && spread(&self.times) <= SPREAD) || n >= 2 * RUNS {
                    return Some(per_pixel(median(&self.times), layers));
                }
            }
        }
        None
    }

    /// Sends one batch of the probe's `layers`.
    fn submit(&mut self, gpu: &Gpu, pipeline: &wgpu::RenderPipeline) {
        let device = &gpu.device;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fill probe"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    resolve_target: Some(&self.target),
                    ..super::attachment(&self.samples)
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            for _ in 0..self.layers {
                self.layer.draw(&mut pass, pipeline, false);
            }
        }
        let done: Done = Arc::default();
        let sent = Instant::now();
        let index = gpu.queue.submit([encoder.finish()]);
        #[cfg(not(target_arch = "wasm32"))]
        if self.waiter.send((index, done.clone())).is_err() {
            *done.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = index;
            let flag = done.clone();
            gpu.queue.on_submitted_work_done(move || {
                *flag.lock().unwrap_or_else(|e| e.into_inner()) = Some(Some(Instant::now()));
            });
        }
        self.flight.push_back(Batch {
            layers: self.layers,
            sent,
            done,
        });
    }
}

/// The desktop's waiting thread: it waits for each batch sent to it in turn, and notes when the
/// GPU was done with it (or that it failed). It ends with the probe, which holds its sender.
#[cfg(not(target_arch = "wasm32"))]
fn waiter(device: wgpu::Device) -> std::sync::mpsc::Sender<(wgpu::SubmissionIndex, Done)> {
    let (send, batches) = std::sync::mpsc::channel::<(wgpu::SubmissionIndex, Done)>();
    let spawned = std::thread::Builder::new()
        .name("fill probe".into())
        .spawn(move || {
            for (index, done) in batches {
                let waited = device.poll(wgpu::PollType::Wait {
                    submission_index: Some(index),
                    timeout: Some(GIVE_UP),
                });
                let when = waited.is_ok().then(Instant::now);
                *done.lock().unwrap_or_else(|e| e.into_inner()) = Some(when);
            }
        });
    if let Err(e) = spawned {
        // The batches' sends fail, and each is a failure.
        tracing::info!("no thread to time the GPU's fill: {e}");
    }
    send
}

/// Nanoseconds a pixel, from a batch of `layers` layers that took `ns`.
fn per_pixel(ns: f64, layers: u32) -> f32 {
    let pixels = f64::from(SIZE[0]) * f64::from(SIZE[1]) * f64::from(layers);
    (ns / pixels) as f32
}

fn sorted(times: &[f64]) -> Vec<f64> {
    let mut times = times.to_vec();
    times.sort_by(f64::total_cmp);
    times
}

fn median(times: &[f64]) -> f64 {
    let times = sorted(times);
    let n = times.len();
    if n % 2 == 1 {
        times[n / 2]
    } else {
        (times[n / 2 - 1] + times[n / 2]) / 2.0
    }
}

/// The interquartile range against the median.
fn spread(times: &[f64]) -> f64 {
    let sorted = sorted(times);
    let n = sorted.len();
    (sorted[n * 3 / 4] - sorted[n / 4]) / median(times)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_covers_the_target_once_with_still_cell_sized_particles() {
        let (kind, emitters) = rows();
        let params = params(16, 4);
        let kinds = [kind];
        let alive = particles::alive(&params, &kinds, &emitters, TIME);
        let [columns, lines] = CELLS;
        assert_eq!(alive.len(), (columns * lines) as usize);
        let covered = [columns as f32 * CELL[0], lines as f32 * CELL[1]];
        assert_eq!(covered, SIZE.map(|s| s as f32));
        let mut seen = vec![false; alive.len()];
        for (row, p) in &alive {
            assert_eq!(p.place, emitters[*row].origin, "on its own cell");
            assert_eq!((p.scale, p.color[3]), (1.0, 0.5));
            let [x, y] = p.place.map(|c| c as usize);
            let cell = &mut seen[y * columns as usize + x];
            assert!(!*cell, "one particle a cell");
            *cell = true;
        }
        // And still: the same a minute later.
        let later = particles::alive(&params, &kinds, &emitters, TIME + 60.0);
        let places = |all: &[(usize, particles::Particle)]| -> Vec<[f32; 2]> {
            all.iter().map(|(_, p)| p.place).collect()
        };
        assert_eq!(places(&later), places(&alive));
    }

    // On the device the crate's GPU tests share: lavapipe in CI, which may be slow enough that
    // the probe gives up there and answers `None`.
    #[test]
    fn the_probe_answers_in_its_time_with_a_positive_measure_or_none() {
        use crate::frontend::Frame;
        use crate::renderer::{OFFSCREEN_FORMAT, Renderer};
        use std::io::Write;
        let Some(gpu) = crate::renderer::test_gpu::shared() else {
            return;
        };
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        let nothing = renderer.fill_measured(Duration::ZERO);
        assert_eq!(nothing, None, "nothing was asked");
        let mut frame = Frame {
            measure_fill: true,
            ..Frame::default()
        };
        renderer.take(&mut frame);
        let tick = Duration::from_millis(4);
        let most = GIVE_UP.as_millis() / tick.as_millis() + 2;
        let mut ticks = 0;
        let answer = loop {
            std::thread::sleep(tick);
            if let Some(answer) = renderer.fill_measured(tick) {
                break answer;
            }
            ticks += 1;
            assert!(ticks <= most, "the probe gives up in its time");
        };
        if let Some(ns) = answer {
            assert!(ns.is_finite() && ns > 0.0, "{ns}");
        }
        let info = &gpu.info;
        let _ = writeln!(std::io::stderr(), "fill probe on {info:?}: {answer:?}");
        assert_eq!(renderer.fill_measured(tick), None, "answered once");
    }

    #[test]
    fn the_measure_is_the_median_and_a_wide_spread_takes_more_runs() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        let even = [10.0; 12];
        assert_eq!(spread(&even), 0.0);
        let wide: Vec<f64> = (1..=12).map(f64::from).collect();
        assert!(spread(&wide) > SPREAD);
        // A layer of the whole target in 1 ms: about a nanosecond a pixel.
        let ns = per_pixel(2e6, 2);
        assert!((ns - 1e6 / 921_600.0).abs() < 1e-6);
    }
}
