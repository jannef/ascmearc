//! The solid field (`solid.wgsl`): how much of the solid lies about each point of the map and how
//! thick the air is there, made on the GPU from the map's solid cells and their air ([`Solid`]),
//! which the client sends when they change. One draw of one triangle before the scene's pass, and
//! only on a frame the cells or the cell's shape changed: a still scene, or one whose cells only
//! scroll their light, costs nothing. The console's ambient occlusion and fog read it
//! (`console.wgsl`'s `occlusion_at`, `air_at`), and the cells themselves, so a solid cell shades
//! none of itself and holds no air, and what casts shadows there (`sky_shadow.wgsl`).

use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{Pipelines, SOLID_FORMAT};
use super::store::{Texels, Uniform};
use ascmearc_engine::{SOLID_MARGIN, Solid};
use wgpu::{BindGroup, TextureFormat};

/// The field's texels a cell, each way (`SOLID_TEXELS` in `solid.wgsl`).
pub(super) const SOLID_TEXELS: u32 = 8;

/// The map's solid cells with their air and what stands on them (`Rgba16Uint`: solid; the air
/// and, high, the casts; the creature's glyph; the creature's place and, high, the height's
/// noise), and the field made from them.
#[derive(Debug)]
pub(super) struct SolidField {
    pub cells: Texels,
    /// The pass's target, which the console reads through its sampler.
    pub field: Texels,
    params: Uniform,
    /// The cells were given anew, or the cell's shape changed, since the field was made.
    stale: bool,
    group: Option<BindGroup>,
}

impl SolidField {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            cells: Texels::new(device, "solid cells", TextureFormat::Rgba16Uint),
            field: Texels::target(device, "solid field", SOLID_FORMAT),
            params: Uniform::new(device, "solid field", &bytes::solid([1.0; 2], [0; 2])),
            stale: false,
            group: None,
        }
    }

    /// Takes the map's solid cells and air. True when a texture the console binds was made
    /// anew.
    #[must_use]
    pub(super) fn take(&mut self, gpu: &Gpu, solid: &Solid) -> bool {
        let byte = |v: &[u8], i| u16::from(v.get(i).copied().unwrap_or(0));
        let cells: Vec<u8> = (solid.cells.iter().enumerate())
            .flat_map(|(i, &s)| {
                let glyph = solid.creature_glyphs.get(i).copied().unwrap_or(0);
                let air = byte(&solid.air, i) | byte(&solid.casts, i) << 8;
                let place = byte(&solid.creatures, i) | byte(&solid.height_noise, i) << 8;
                [u16::from(s), air, glyph, place]
            })
            .flat_map(u16::to_ne_bytes)
            .collect();
        let made = self.cells.set(gpu, solid.size, &cells);
        let field = solid.size.map(|side| side * SOLID_TEXELS);
        let made = made | self.field.resize(&gpu.device, field);
        if made {
            self.group = None;
        }
        self.stale = true;
        made
    }

    /// Makes the field for cells of `cell_size` pixels, the grid's cell (0, 0) at level position
    /// `level_origin`, if the cells, that size, or that place changed.
    pub(super) fn run(
        &mut self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &BindGroup,
        cell_size: [f32; 2],
        level_origin: [i32; 2],
    ) {
        let origin = level_origin.map(|o| o - SOLID_MARGIN as i32);
        let reshaped = self.params.write(gpu, &bytes::solid(cell_size, origin));
        if !(std::mem::take(&mut self.stale) || reshaped) {
            return;
        }
        let group = self.group.get_or_insert_with(|| {
            super::group(
                &gpu.device,
                &pipelines.solid_layout,
                &[self.params.binding(), super::view(&self.cells)],
            )
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("solid field"),
            color_attachments: &[Some(super::attachment(&self.field.view))],
            ..Default::default()
        });
        pass.set_bind_group(0, frame, &[]);
        super::cover(&mut pass, &pipelines.solid, group);
    }
}
