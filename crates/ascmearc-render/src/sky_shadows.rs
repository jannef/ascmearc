//! The sky's shadows of the glyphs (`sky_shadow.wgsl`): each glyph's ink a footprint on
//! the ground, stood up as tall as the thing is, its shadow that footprint swept away from the
//! sun or the moon. Two passes before the scene's: the atlas's profiles along the sun's way,
//! baked again only when that way turns past [`STEP_DEGREES`] or the atlas changes; then a flat
//! quad a caster into the shadow buffer, at the target's size, which the console and the free
//! glyphs read a texel a pixel (`sky_shadows` in `console.wgsl` and `free_glyph.wgsl`), drawn
//! again only when something it is made from changed.

use super::bytes;
use super::cell_facts::Plane;
use super::gpu::Gpu;
use super::pipelines::{Pipelines, SKY_PROFILE_FORMAT, SKY_SHADOW_FORMAT};
use super::store::{Texels, Uniform};
use ascmearc_engine::{ConsoleParams, SkyShadow};
use wgpu::BindGroup;

/// The strips across the sun's way a slot is cut into (`STRIPS` in `sky_shadow.wgsl`).
const STRIPS: u32 = 32;

/// How far the sun's way on the ground turns before the profiles are baked again, in degrees.
pub(super) const STEP_DEGREES: f32 = 2.5;

/// The shadow buffer and the profiles it is made from.
#[derive(Debug)]
pub(super) struct SkyShadows {
    /// A texel a pixel of the target: the share of the light kept under the sky's shadows, each
    /// channel's (red, green, blue), and under the drop shadows (alpha).
    pub buffer: Texels,
    profiles: Texels,
    profile_params: Uniform,
    params: Uniform,
    /// The step of the sun's way the profiles were baked for; none since the atlas changed.
    baked: Option<i32>,
    /// The sun's way, a step of it, and a cell-tall caster's shadow, in cells (0 for none).
    step: i32,
    length: f32,
    /// The share of the sun's direct light the clouds let through (`SkyShadow::direct`).
    direct: f32,
    /// The map console's parameters the shadows are drawn by.
    map: ConsoleParams,
    /// The atlas, the map's cells, its solid cells, or the buffer's size changed since the
    /// buffer was drawn.
    pub stale: bool,
}

/// What the passes read of the renderer's: the atlas, its distance field, and their sampler;
/// the map's solid cells and its console's cells; what a full shadow takes of the map's light,
/// that light, and the cells' light flags (`compose.rs`).
pub(super) struct Sources<'a> {
    pub smooth: &'a Texels,
    pub sdf: &'a Texels,
    pub sampler: &'a wgpu::Sampler,
    pub solid: &'a Plane,
    pub cells: &'a Plane,
    pub taken: &'a Texels,
    pub light: &'a Texels,
    pub flags: &'a Plane,
}

impl SkyShadows {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: Texels::target(device, "sky shadows", SKY_SHADOW_FORMAT),
            profiles: Texels::target(device, "sky shadow profiles", SKY_PROFILE_FORMAT),
            profile_params: Uniform::new(
                device,
                "sky shadow profiles",
                &bytes::sky_profile([0.0; 2], [1.0; 2], 1, 0),
            ),
            params: Uniform::new(
                device,
                "sky shadows",
                &bytes::sky_shadow(&ConsoleParams::default(), [0.0; 2], 0.0, 1.0),
            ),
            baked: None,
            step: 0,
            length: 0.0,
            direct: 1.0,
            map: ConsoleParams::default(),
            stale: true,
        }
    }

    /// The atlas changed: the profiles are baked again.
    pub(super) fn atlas_changed(&mut self) {
        (self.baked, self.stale) = (None, true);
    }

    /// The sky's shadow of a cell-tall caster (`sky`), and the map's parameters; `on` false
    /// (`LightParams::shadows` off) casts none.
    pub(super) fn take(&mut self, sky: &SkyShadow, on: bool, map: &ConsoleParams) {
        let (step, length) = (sky.step, sky.length);
        let angle = step[1].atan2(step[0]).to_degrees();
        self.step = (angle / STEP_DEGREES).round() as i32;
        let reach = (step[0] * step[0] + step[1] * step[1]).sqrt() * length;
        self.length = if on && reach > 1e-3 { reach } else { 0.0 };
        self.direct = sky.direct;
        self.map = *map;
    }

    /// Sizes the buffer as the target. True when made anew (the groups that bind it are stale).
    #[must_use]
    pub(super) fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        let made = self.buffer.resize(device, size);
        self.stale |= made;
        made
    }

    /// The way the profiles are baked for: the sun's, to a step.
    fn way(&self) -> [f32; 2] {
        let angle = (self.step as f32 * STEP_DEGREES).to_radians();
        [angle.cos(), angle.sin()]
    }

    /// Bakes the profiles if the sun's way or the atlas changed, then draws the casters'
    /// quads into the buffer (cleared to full light), if anything they read changed: `relit`
    /// says the light did, which only the sky's shadows read.
    pub(super) fn run(
        &mut self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &BindGroup,
        sources: &Sources<'_>,
        relit: bool,
    ) {
        let way = self.way();
        let map = &self.map;
        let ss = map.supersample.max(1) as f32;
        let slot = map.cell_size.map(|side| (side * ss).max(1.0));
        let [w, h] = sources.smooth.size;
        let slots = (w as f32 / slot[0]) as u32 * (h as f32 / slot[1]) as u32;
        if self.length > 0.0 && self.baked != Some(self.step) && slots > 0 {
            self.baked = Some(self.step);
            let params = bytes::sky_profile(way, slot, map.atlas_columns, slots);
            self.profile_params.write(gpu, &params);
            let _ = self.profiles.resize(&gpu.device, [STRIPS, slots]);
            let group = super::group(
                &gpu.device,
                &pipelines.sky_profile_layout,
                &[
                    self.profile_params.binding(),
                    super::view(sources.smooth),
                    wgpu::BindingResource::Sampler(sources.sampler),
                ],
            );
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sky shadow profiles"),
                color_attachments: &[Some(super::attachment(&self.profiles.view))],
                ..Default::default()
            });
            pass.set_bind_group(0, frame, &[]);
            super::cover(&mut pass, &pipelines.sky_profile, &group);
        }
        let length = if self.baked == Some(self.step) {
            self.length
        } else {
            0.0
        };
        let params = bytes::sky_shadow(map, way, length, self.direct);
        let moved = self.params.write(gpu, &params);
        if !(std::mem::take(&mut self.stale) || moved || relit && length > 0.0) {
            return;
        }
        let group = super::group_at(
            &gpu.device,
            &pipelines.sky_shadow_layout,
            &[
                (0, self.params.binding()),
                (1, super::view(&self.profiles)),
                (2, super::view(sources.taken)),
                (3, super::view(sources.light)),
                (4, super::view(sources.sdf)),
                (5, wgpu::BindingResource::Sampler(sources.sampler)),
                (9, sources.flags.binding()),
                (14, sources.solid.binding()),
                (15, sources.cells.binding()),
            ],
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky shadows"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
                ..super::attachment(&self.buffer.view)
            })],
            ..Default::default()
        });
        let cells = sources.solid.size[0] * sources.solid.size[1];
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &group, &[]);
        if length > 0.0 {
            pass.set_pipeline(&pipelines.sky_shadow);
            pass.draw(0..4, 0..cells);
        }
        if map.drop > 0.0 {
            // The grid's glyph and its creature on each cell.
            pass.set_pipeline(&pipelines.drop_shadow);
            pass.draw(0..4, 0..2 * cells);
        }
    }
}
