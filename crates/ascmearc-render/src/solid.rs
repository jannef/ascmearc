//! The solid field (`solid.wgsl`): how much of the solid lies about each point of the map, how
//! thick the air is there, and how strong the heat haze, made on the GPU from the map's solid
//! cells, their air, and their heat ([`Solid`]), which the client sends when they change. Two draws
//! of one triangle before the scene's pass, the air and the haze spread over the cells and then the
//! field, and only on a frame the cells or the cell's shape changed: a still scene, or one whose
//! cells only scroll their light, costs nothing. The console's ambient occlusion, fog, and haze
//! read it (`console.wgsl`'s `occlusion_at`, `air_at`, `haze_at`), and the cells themselves, so a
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
    group: Option<BindGroup>,
    air_group: Option<BindGroup>,
}

impl SolidField {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            cells: Plane::new::<SolidFacts>(device, "solid facts"),
            air: Texels::target(device, "air cells", AIR_FORMAT),
            field: Texels::target(device, "solid field", SOLID_FORMAT),
            params: Uniform::new(device, "solid field", &bytes::solid([1.0; 2], [0; 2])),
            stale: false,
            group: None,
            air_group: None,
        }
    }

    /// Takes the map's solid cells and air. True when a texture the console binds was made
    /// anew.
    #[must_use]
    pub(super) fn take(&mut self, gpu: &Gpu, solid: &Solid) -> bool {
        let made = self.cells.set(gpu, solid.size, &cell_facts::solid(solid));
        let field = solid.size.map(|side| side * SOLID_TEXELS);
        let made = made | self.field.resize(&gpu.device, field);
        if made | self.air.resize(&gpu.device, solid.size) {
            (self.group, self.air_group) = (None, None);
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
        let cells = [(0, self.params.binding()), (14, self.cells.binding())];
        let air_group = (self.air_group)
            .get_or_insert_with(|| super::group_at(&gpu.device, &pipelines.air_layout, &cells));
        let group = self.group.get_or_insert_with(|| {
            let [params, cells] = cells;
            let air = (1, super::view(&self.air));
            super::group_at(&gpu.device, &pipelines.solid_layout, &[params, cells, air])
        });
        for (label, target, pipeline, group) in [
            ("air cells", &self.air, &pipelines.air, &*air_group),
            ("solid field", &self.field, &pipelines.solid, &*group),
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
