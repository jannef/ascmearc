//! The solid field (`solid.wgsl`): how much of the solid lies about each point of the map, how
//! thick the air is there, and how strong the heat haze, made on the GPU from the map's solid
//! cells, their air, and their heat ([`Solid`]), which the client sends when they change. Two draws
//! of one triangle before the scene's pass, the air and the haze spread over the cells and then the
//! field, and only on a frame the cells or the cell's shape changed: a still scene, or one whose
//! cells only scroll their light, costs nothing. The console's ambient occlusion, fog, and haze
//! read it (`lighting.wgsl`'s `field_at`), and the cells themselves, so a
//! solid cell shades none of itself and holds no air, and what casts shadows there
//! (`sky_shadow.wgsl`).

use super::bytes;
use super::cell_facts::{self, Plane, SolidFacts};
use super::gpu::Gpu;
use super::pipelines::{AIR_FORMAT, Pipelines, SOLID_FORMAT};
use super::store::{Texels, Uniform};
use ascmearc_engine::{SOLID_MARGIN, Solid};
use wgpu::BindGroup;

/// The field's texels a cell, each way (`SOLID_TEXELS` in `solid.wgsl`).
pub(super) const SOLID_TEXELS: u32 = 8;

/// The map's solid cells with their air and what stands on them (their cell facts), the air
/// spread over them, and the field made from them.
#[derive(Debug)]
pub(super) struct SolidField {
    pub cells: Plane,
    /// The air on each cell and the haze over it, a texel a cell (`solid.wgsl`'s `spread`).
    air: Texels,
    /// The pass's target, which the console reads through its sampler.
    pub field: Texels,
    params: Uniform,
    /// The cells were given anew, or the cell's shape changed, since the field was made.
    stale: bool,
}

impl SolidField {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            cells: Plane::new::<SolidFacts>(device, "solid facts"),
            air: Texels::target(device, "air cells", AIR_FORMAT),
            field: Texels::target(device, "solid field", SOLID_FORMAT),
            params: Uniform::new(device, "solid field", &bytes::solid([1.0; 2], [0; 2])),
            stale: false,
        }
    }

    /// Takes the map's solid cells and air. True when a texture or the plane was made anew.
    #[must_use]
    pub(super) fn take(&mut self, gpu: &Gpu, solid: &Solid) -> bool {
        let field = solid.size.map(|side| side * SOLID_TEXELS);
        self.stale = true;
        self.cells.set(gpu, solid.size, &cell_facts::solid(solid))
            | self.field.resize(&gpu.device, field)
            | self.air.resize(&gpu.device, solid.size)
    }

    /// The bind groups of [`SolidField::run`]'s passes: the air's, and the field's.
    pub(super) fn groups(&self, device: &wgpu::Device, pipelines: &Pipelines) -> [BindGroup; 2] {
        let entries = [
            (0, self.params.binding()),
            (14, self.cells.binding()),
            (1, super::view(&self.air)),
        ];
        [
            super::group_at(device, &pipelines.air_layout, &entries[..2]),
            super::group_at(device, &pipelines.solid_layout, &entries),
        ]
    }

    /// The field is for cells of `cell_size` pixels, the grid's cell (0, 0) at level position
    /// `level_origin`.
    pub(super) fn place(&mut self, gpu: &Gpu, cell_size: [f32; 2], level_origin: [i32; 2]) {
        let origin = level_origin.map(|o| o - SOLID_MARGIN as i32);
        self.stale |= self.params.write(gpu, &bytes::solid(cell_size, origin));
    }

    /// Makes the field, if the cells, their size, or their place changed.
    pub(super) fn run(
        &mut self,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &BindGroup,
        [air, field]: &[BindGroup; 2],
    ) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        for (label, target, pipeline, group) in [
            ("air cells", &self.air, &pipelines.air, air),
            ("solid field", &self.field, &pipelines.solid, field),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(super::attachment(&target.view))],
                ..Default::default()
            });
            pass.set_bind_group(0, frame, &[]);
            super::cover(&mut pass, pipeline, group);
        }
    }
}
