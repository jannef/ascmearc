//! The sky's shadows of the glyphs (`sky_shadow.wgsl`): each glyph's ink a footprint on
//! the ground, stood up as tall as the thing is, its shadow that footprint swept away from the
//! sun or the moon. Two passes before the scene's: the atlas's profiles along the sun's way,
//! baked again only when that way turns past [`STEP_DEGREES`] or the atlas changes; then a flat
//! quad a caster into the shadow buffer, at the target's size, which the console and the free
//! glyphs read a texel a pixel (`sky_shadows` in `console.wgsl` and `free_glyph.wgsl`), drawn
//! again only when something it is made from changed.

use super::bytes;
use super::cell_facts::Plane;
use super::compose::Compose;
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
    /// The atlas's slots, a profile each.
    slots: u32,
    /// The step of the sun's way the profiles were baked for; none since the atlas changed.
    baked: Option<i32>,
    /// The sun's way, a step of it, and a cell-tall caster's shadow, in cells (0 for none).
    step: i32,
    length: f32,
    /// The share of the sun's direct light the clouds let through (`SkyShadow::direct`).
    direct: f32,
    /// The map console's parameters the shadows are drawn by.
    map: ConsoleParams,
    /// The cells of the map's solid plane.
    pub casters: u32,
    /// The atlas, the map's cells, its solid cells, or the buffer's size changed since the
    /// buffer was drawn.
    pub stale: bool,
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
            slots: 0,
            baked: None,
            step: 0,
            length: 0.0,
            direct: 1.0,
            map: ConsoleParams::default(),
            casters: 1,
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

    /// Sizes the buffer as the target and, under a sky that casts, the profiles for the atlas's
    /// slots. True when either was made anew.
    #[must_use]
    pub(super) fn resize(&mut self, device: &wgpu::Device, size: [u32; 2], atlas: &Texels) -> bool {
        let mut made = self.buffer.resize(device, size);
        self.stale |= made;
        if self.length > 0.0 {
            let ([w, h], slot) = (atlas.size, self.slot());
            self.slots = (w as f32 / slot[0]) as u32 * (h as f32 / slot[1]) as u32;
            if self.profiles.resize(device, [STRIPS, self.slots]) {
                (self.baked, made) = (None, true);
            }
        }
        made
    }

    /// An atlas slot's size, in its texels.
    fn slot(&self) -> [f32; 2] {
        let ss = self.map.supersample.max(1) as f32;
        self.map.cell_size.map(|side| (side * ss).max(1.0))
    }

    /// The bind groups of [`SkyShadows::run`]'s passes: the profiles', of the atlas; and the
    /// shadows', of the atlas's distance field, the map's solid cells and its console's, what a
    /// full shadow takes of the map's light, that light, and the cells' light flags.
    pub(super) fn groups(
        &self,
        device: &wgpu::Device,
        pipelines: &Pipelines,
        [smooth, sdf]: [&Texels; 2],
        sampler: &wgpu::Sampler,
        [solid, cells]: [&Plane; 2],
        light: &Compose,
    ) -> [BindGroup; 2] {
        let view = super::view;
        let sampler = || wgpu::BindingResource::Sampler(sampler);
        let shadows = [
            (0, self.params.binding()),
            (1, view(&self.profiles)),
            (2, view(&light.taken)),
            (3, view(&light.light)),
            (4, view(sdf)),
            (5, sampler()),
            (9, light.flags.binding()),
            (14, solid.binding()),
            (15, cells.binding()),
        ];
        [
            super::group(
                device,
                &pipelines.sky_profile_layout,
                &[self.profile_params.binding(), view(smooth), sampler()],
            ),
            super::group_at(device, &pipelines.sky_shadow_layout, &shadows),
        ]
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
        [profiles, shadows]: &[BindGroup; 2],
        relit: bool,
    ) {
        let way = self.way();
        let map = &self.map;
        if self.length > 0.0 && self.baked != Some(self.step) && self.slots > 0 {
            self.baked = Some(self.step);
            let params = bytes::sky_profile(way, self.slot(), map.atlas_columns, self.slots);
            self.profile_params.write(gpu, &params);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sky shadow profiles"),
                color_attachments: &[Some(super::attachment(&self.profiles.view))],
                ..Default::default()
            });
            pass.set_bind_group(0, frame, &[]);
            super::cover(&mut pass, &pipelines.sky_profile, profiles);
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
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, shadows, &[]);
        if length > 0.0 {
            pass.set_pipeline(&pipelines.sky_shadow);
            pass.draw(0..4, 0..self.casters);
        }
        if map.drop > 0.0 {
            // The grid's glyph and its creature on each cell.
            pass.set_pipeline(&pipelines.drop_shadow);
            pass.draw(0..4, 0..2 * self.casters);
        }
    }
}
