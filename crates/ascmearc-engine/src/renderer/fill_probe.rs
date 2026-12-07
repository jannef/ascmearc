//! The fill probe: how fast this GPU blends particles, the measure the client picks its first
//! graphics quality by ([`Frame::measure_fill`](crate::frontend::Frame::measure_fill);
//! `docs/dev/settings.md`, "The graphics quality").
//!
//! **What it draws is the real particle draw**: `particles.wgsl`'s pipeline in the scene's
//! format (HDR with bloom) at the scene's samples a pixel (the frame's multisampling; started
//! again when that changes), over the smooth atlas, offscreen at
//! [`SIZE`]. One **layer** covers the whole target once with cell-sized quads ([`CELLS`] of
//! [`CELL`] pixels, every particle alive and still), and a batch is one render pass of `k`
//! layers, submitted on its own.
//!
//! **How a batch is timed.** By the clock, as the CPU sees the GPU finish it: batches are
//! queued back to back, so the GPU goes from one straight to the next, and a batch took from
//! the moment the one before it was done (or it was sent, if later) to the moment it was done.
//! The queue says when each is done (`Queue::on_submitted_work_done`): on the desktop a thread
//! of the probe's checks the device every [`POLL_EVERY`] for it, never waiting inside the
//! device (a waiting poll holds a lock the game's present needs, and so would hold its frames
//! back); in a browser the page is told. The first batch a step sends may follow a frame the
//! host queued since the last step, whose work its time would count: it only warms. Not the
//! GPU's own timer: on an Apple M5 Pro, wgpu 30's end-of-pass timestamps read 0.
//!
//! **The recipe** (#2268): `k` doubles from 2 until a batch takes [`BATCH_NS`] (at most
//! [`MOST_LAYERS`]); [`HANG_BATCHES`] batches of two layers taking over [`HANG_NS`] end it
//! there (one may be slow only because it is the first: shaders compiled, the target first
//! touched). Then [`WARM_NS`] of batches warm the GPU up (a GPU that idles between short jobs
//! never clocks up), and [`RUNS`] batches are timed, as many again if their spread (the
//! interquartile range) is over [`SPREAD`] of their median. The median, over `k` layers of the
//! target's pixels, is the answer: nanoseconds a pixel. Batches are queued a frame's worth ahead
//! and the host steps the probe once a tick, so no frame waits on it; after [`GIVE_UP`] it
//! answers `None`. The numbers are starting points to calibrate, not standards.

use super::bytes;
use super::gpu::Gpu;
use super::particles::ParticleLayer;
use super::pipelines::HDR_FORMAT;
use super::store::{Texels, Uniform};
use crate::frontend::{EmitterRow, KindRow, ParticleParams, Particles, particles};
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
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
/// That many batches of the first layers taking longer: the GPU is far too slow, and that is the
/// measure.
const HANG_NS: f64 = 250e6;
const HANG_BATCHES: u32 = 2;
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
/// How often the desktop's thread checks the device for done batches: a few percent of a
/// batch.
#[cfg(not(target_arch = "wasm32"))]
const POLL_EVERY: Duration = Duration::from_micros(250);
/// How it checks: never waiting in the device, whose wait holds a lock the game's present (and
/// a texture's destroy) needs for as long as the GPU works.
#[cfg(not(target_arch = "wasm32"))]
const CHECK: wgpu::PollType = wgpu::PollType::Poll;

/// When a batch was done: unset until it is.
type Done = Arc<OnceLock<Instant>>;

/// A batch on the GPU: its layers, when it was sent, when it was done, and whether it was the
/// first its step sent (after a frame's work, maybe: not timed).
#[derive(Debug)]
struct Batch {
    layers: u32,
    sent: Instant,
    done: Done,
    after_frame: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Grow,
    Warm,
    Measure,
}

/// The recipe's state, apart from the GPU: what the batches' times have said so far.
#[derive(Debug)]
struct Recipe {
    /// The next batch's layers.
    layers: u32,
    phase: Phase,
    /// The last batch's time, the warm-up's so far, and the timed batches', in nanoseconds.
    last: f64,
    warmed: f64,
    times: Vec<f64>,
    /// The batches of the first layers that took over [`HANG_NS`].
    slow: u32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            layers: START_LAYERS,
            phase: Phase::Grow,
            last: 0.0,
            warmed: 0.0,
            times: Vec::new(),
            slow: 0,
        }
    }
}

impl Recipe {
    /// Takes a batch's time, `timed` if it may be measured: the answer, when this was the last
    /// one needed.
    fn took(&mut self, layers: u32, ns: f64, timed: bool) -> Option<f32> {
        self.last = ns.max(1.0);
        match self.phase {
            Phase::Grow if layers == START_LAYERS && ns > HANG_NS => {
                self.slow += 1;
                if self.slow >= HANG_BATCHES {
                    return Some(per_pixel(ns, layers));
                }
            }
            Phase::Grow if ns < BATCH_NS && layers < MOST_LAYERS => self.layers = layers * 2,
            Phase::Grow => self.phase = Phase::Warm,
            Phase::Warm => {
                self.warmed += ns;
                if self.warmed >= WARM_NS {
                    self.phase = Phase::Measure;
                }
            }
            Phase::Measure if !timed => {}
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
    /// Dynamic light's point sources and their reach (`lighting.wgsl`; the probe draws in basic
    /// light, which binds them but never reads them).
    pub sources: (&'a Uniform, &'a Texels),
    pub params: ParticleParams,
    pub hdr: bool,
    pub output: TextureFormat,
    /// The scene's samples a pixel, which the particles' pipeline is built for.
    pub samples: u32,
}

/// The probe while it runs.
#[derive(Debug)]
pub(super) struct FillProbe {
    layer: ParticleLayer,
    _frame_params: Uniform,
    frame_group: BindGroup,
    /// The multisampled target, unless there is one sample a pixel, and what it resolves into.
    samples: Option<wgpu::TextureView>,
    target: wgpu::TextureView,
    hdr: bool,
    /// The desktop's polling thread, which ends when this is dropped (`None`: it could not
    /// start).
    #[cfg(not(target_arch = "wasm32"))]
    poller: Option<std::sync::mpsc::Sender<()>>,
    flight: VecDeque<Batch>,
    /// When the last batch read was done.
    last_done: Option<Instant>,
    recipe: Recipe,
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
            inputs.sources,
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
            samples: (inputs.samples > 1).then(|| texture("fill probe samples", inputs.samples)),
            target: texture("fill probe", 1),
            hdr: inputs.hdr,
            #[cfg(not(target_arch = "wasm32"))]
            poller: poller(device.clone()),
            flight: VecDeque::new(),
            last_done: None,
            recipe: Recipe::default(),
            elapsed: Duration::ZERO,
        }
    }

    /// Whether it draws in the HDR format (it uses that pipeline).
    pub(super) fn hdr(&self) -> bool {
        self.hdr
    }

    /// One step, `dt` after the last: what was done is read, and more is queued. The answer
    /// once there is one: nanoseconds a pixel, or `None` (no thread to time it with, or no
    /// answer in [`GIVE_UP`]).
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
        #[cfg(not(target_arch = "wasm32"))]
        if self.poller.is_none() {
            return Some(None);
        }
        while let Some(&done) = self.flight.front().and_then(|batch| batch.done.get()) {
            let batch = self.flight.pop_front()?;
            // From the moment the GPU could start it: the last one done, or its sending.
            let start = self
                .last_done
                .map_or(batch.sent, |last| last.max(batch.sent));
            self.last_done = Some(done);
            let ns = done.saturating_duration_since(start).as_secs_f64() * 1e9;
            if let Some(answer) = (self.recipe).took(batch.layers, ns, !batch.after_frame) {
                return Some(Some(answer));
            }
        }
        // While it grows, one batch at a time: the next's size waits on its time. Past that, a
        // step that sends sends two at least: its first only warms.
        let full = |p: &Self| match p.recipe.phase {
            Phase::Grow => !p.flight.is_empty(),
            _ => {
                let queued = p.flight.len() as f64 * p.recipe.last;
                queued >= QUEUED_NS || p.flight.len() >= MOST_QUEUED
            }
        };
        let mut sent = 0;
        while !full(self) || (sent == 1 && self.recipe.phase != Phase::Grow) {
            self.submit(gpu, pipeline, sent == 0);
            sent += 1;
        }
        None
    }

    /// Sends one batch of the recipe's layers, `after_frame` if the step's first.
    fn submit(&mut self, gpu: &Gpu, pipeline: &wgpu::RenderPipeline, after_frame: bool) {
        let layers = self.recipe.layers;
        let device = &gpu.device;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fill probe"),
                color_attachments: &[Some(match &self.samples {
                    Some(samples) => wgpu::RenderPassColorAttachment {
                        resolve_target: Some(&self.target),
                        ..super::attachment(samples)
                    },
                    None => super::attachment(&self.target),
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            for _ in 0..layers {
                self.layer.draw(&mut pass, pipeline, false);
            }
        }
        let done: Done = Arc::default();
        let sent = Instant::now();
        gpu.queue.submit([encoder.finish()]);
        let stamp = done.clone();
        // Called by whoever polls the device next once the GPU is done: the probe's thread on
        // the desktop, the page in a browser.
        gpu.queue.on_submitted_work_done(move || {
            let _ = stamp.set(Instant::now());
        });
        self.flight.push_back(Batch {
            layers,
            sent,
            done,
            after_frame,
        });
    }
}

/// The desktop's polling thread: it checks the device every [`POLL_EVERY`] without waiting in
/// it, which runs the done batches' callbacks, until the probe drops the sender it returns (or
/// twice [`GIVE_UP`] has passed). `None` if it could not start.
#[cfg(not(target_arch = "wasm32"))]
fn poller(device: wgpu::Device) -> Option<std::sync::mpsc::Sender<()>> {
    use std::sync::mpsc::RecvTimeoutError;
    let (alive, ended) = std::sync::mpsc::channel::<()>();
    let until = Instant::now() + 2 * GIVE_UP;
    let spawned = std::thread::Builder::new()
        .name("fill probe".into())
        .spawn(move || {
            while Instant::now() < until {
                let _ = device.poll(CHECK);
                if ended.recv_timeout(POLL_EVERY) != Err(RecvTimeoutError::Timeout) {
                    break;
                }
            }
        });
    match spawned {
        Ok(_) => Some(alive),
        Err(e) => {
            tracing::info!("no thread to time the GPU's fill: {e}");
            None
        }
    }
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

    // On the device the crate's GPU tests share: on a slow one (lavapipe) the probe may give up
    // and answer `None`.
    #[test]
    #[ignore = "renders a frame: run locally with --ignored"]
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
        // A frame's present takes the device's lock that a waiting poll holds while the GPU
        // works; so does a texture's destroy, timed here between the steps. A waiting poll
        // (lavapipe: 29-50 ms a destroy) holds back nearly every step; a busy machine holds back
        // some at random (#2388), so the median is checked, not the slowest. The first step's
        // is left out (lavapipe starts cold). `the_probe_never_waits_in_the_device` checks the
        // poll itself, which this timing cannot see on every GPU.
        let mut destroys = Vec::new();
        let answer = loop {
            std::thread::sleep(tick);
            if let Some(answer) = renderer.fill_measured(tick) {
                break answer;
            }
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("fill probe test"),
                size: wgpu::Extent3d {
                    width: 4,
                    height: 4,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: OFFSCREEN_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let destroying = Instant::now();
            texture.destroy();
            if ticks > 0 {
                destroys.push(destroying.elapsed());
            }
            ticks += 1;
            assert!(ticks <= most, "the probe gives up in its time");
        };
        if let Some(ns) = answer {
            assert!(ns.is_finite() && ns > 0.0, "{ns}");
        }
        let info = &gpu.info;
        let _ = writeln!(std::io::stderr(), "fill probe on {info:?}: {answer:?}");
        destroys.sort();
        if let Some(&median) = destroys.get(destroys.len() / 2) {
            assert!(
                median <= Duration::from_millis(10),
                "the steps waited on the probe's thread: a destroy's median {median:?} of {ticks}"
            );
        }
        assert_eq!(renderer.fill_measured(tick), None, "answered once");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_probe_never_waits_in_the_device() {
        assert!(
            !CHECK.is_wait(),
            "a waiting poll holds the game's frames back"
        );
    }

    #[test]
    fn one_slow_first_batch_is_not_the_measure_but_two_are() {
        let slow = 2.0 * HANG_NS;
        let mut recipe = Recipe::default();
        assert_eq!(
            recipe.took(START_LAYERS, slow, false),
            None,
            "a cold first batch"
        );
        assert_eq!((recipe.layers, recipe.phase), (START_LAYERS, Phase::Grow));
        let answer = recipe.took(START_LAYERS, slow, false);
        assert_eq!(answer, Some(per_pixel(slow, START_LAYERS)));
        // One slow and then a quick one: it grows on.
        let mut recipe = Recipe::default();
        recipe.took(START_LAYERS, slow, false);
        assert_eq!(recipe.took(START_LAYERS, 1e6, false), None);
        assert_eq!(
            (recipe.layers, recipe.phase),
            (2 * START_LAYERS, Phase::Grow)
        );
    }

    #[test]
    fn a_batch_after_a_frame_warms_but_is_never_timed() {
        let mut recipe = Recipe::default();
        recipe.took(START_LAYERS, BATCH_NS, false);
        assert_eq!(recipe.phase, Phase::Warm);
        while recipe.phase == Phase::Warm {
            assert_eq!(recipe.took(START_LAYERS, BATCH_NS, false), None);
        }
        assert_eq!(recipe.warmed, WARM_NS, "untimed batches warm it up");
        // Each step's first, with a frame's work in its time, counts for nothing.
        let mut answer = None;
        for _ in 0..RUNS {
            assert_eq!(recipe.took(START_LAYERS, 3.0 * BATCH_NS, false), None);
            answer = recipe.took(START_LAYERS, BATCH_NS, true);
        }
        assert_eq!(answer, Some(per_pixel(BATCH_NS, START_LAYERS)));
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
