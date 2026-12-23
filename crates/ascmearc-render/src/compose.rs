//! The compose pass (`compose_light.wgsl`): the map's light made on the GPU from the
//! game's light, which the client sends about once a turn ([`Light`]), and the frame's few
//! numbers ([`LightParams`]). Two draws of one triangle before the scene's pass, the lights'
//! modulation and then the light itself, and only on a frame where something in them changed:
//! the light or the parameters were given anew, or the light moves with the visual time alone
//! ([`LightParams::moves_until`]: a flicker, the clouds, light easing in) and the time is
//! another. A still scene costs nothing.

use super::bytes;
use super::cell_facts::{self, LightFacts, Plane};
use super::gpu::Gpu;
use super::pipelines::{LIGHT_FORMAT, MODS_FORMAT, Pipelines};
use super::store::{Rows, Texels, Uniform};
use super::{BLACK, around, attachment, begin, cover};
use ascmearc_engine::{Light, LightMode, LightParams, MAX_LIGHTS};
use wgpu::{BindGroup, BindingResource};

/// What the shaders that light by the map bind (`lighting.wgsl`, `light_table.wgsl`, and
/// `cell_facts.wgsl`'s bindings 8 to 11, 18, and 20): the composed light, the cells' light flags,
/// the lights' modulation, the table, and the rest of the cells' light facts, and their reach.
#[derive(Clone, Copy)]
pub(super) struct Lit<'a> {
    pub light: &'a Texels,
    pub flags: &'a Plane,
    pub mods: &'a Texels,
    pub table: &'a Rows,
    pub cells: &'a Plane,
    pub reach: &'a Plane,
}

impl<'a> Lit<'a> {
    /// Each at its binding.
    pub(super) fn bindings(&self) -> [(u32, BindingResource<'a>); 6] {
        let view = |texels: &'a Texels| BindingResource::TextureView(&texels.view);
        [
            (8, view(self.light)),
            (9, self.flags.binding()),
            (10, view(self.mods)),
            (11, self.table.buffer.as_entire_binding()),
            (18, self.cells.binding()),
            (20, self.reach.binding()),
        ]
    }
}

/// The map's light: what the client sent of it, and the two targets made from it.
#[derive(Debug)]
pub(super) struct Compose {
    /// The compose pass's target, which the scene reads: one texel a cell.
    pub light: Texels,
    /// What of it a full shadow of a glyph would take (`compose_sky`, `sky_shadow.wgsl`), and
    /// the share of the lights that shows.
    pub taken: Texels,
    /// The cells' light facts: their flags, the rest, and their reach.
    pub flags: Plane,
    pub cells: Plane,
    pub reach: Plane,
    /// What casts shadows from the sky, which this pass alone reads.
    casters: Plane,
    /// How tall the tallest of them is, in quarter cells.
    tallest: u32,
    /// The lights' modulation: one texel a light.
    pub mods: Texels,
    pub table: Rows,
    /// The table's bytes as last written: the same again are not written.
    table_bytes: Vec<u8>,
    params: Uniform,
    /// Which of the sky and the ease the light given last has.
    layers: [bool; 2],
    /// The mode the map's console is drawn in.
    pub mode: LightMode,
    /// The light moves with the visual time alone until then ([`LightParams::moves_until`]).
    moves_until: f32,
    /// Something was given anew since the light was last made.
    stale: bool,
    /// The visual time the light was last made at.
    made: f32,
    /// How many times the light was made (the tests count them).
    #[cfg(test)]
    pub runs: u32,
}

impl Compose {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let mut mods = Texels::target(device, "light modulation", MODS_FORMAT);
        mods.resize(device, [MAX_LIGHTS as u32, 1]);
        let none = LightParams::default();
        Self {
            light: Texels::target(device, "light", LIGHT_FORMAT),
            taken: Texels::target(device, "light taken", LIGHT_FORMAT),
            flags: Plane::new::<u32>(device, "light flags"),
            cells: Plane::new::<LightFacts>(device, "light facts"),
            reach: Plane::new::<[u32; 4]>(device, "light reach"),
            casters: Plane::new::<i32>(device, "light casters"),
            tallest: 0,
            mods,
            table: Rows::new(device, "light table", bytes::light_table(&none).len()),
            table_bytes: Vec::new(),
            params: Uniform::new(
                device,
                "light compose",
                &bytes::compose(&none, [false; 2], 0),
            ),
            layers: [false; 2],
            mode: LightMode::default(),
            moves_until: 0.0,
            stale: true,
            made: 0.0,
            #[cfg(test)]
            runs: 0,
        }
    }

    /// What the scene's shaders bind.
    pub(super) fn lit(&self) -> Lit<'_> {
        Lit {
            light: &self.light,
            flags: &self.flags,
            mods: &self.mods,
            table: &self.table,
            cells: &self.cells,
            reach: &self.reach,
        }
    }

    /// Takes the game's light. True when a texture or the plane the scene's shaders bind was made
    /// anew.
    #[must_use]
    pub(super) fn take(&mut self, gpu: &Gpu, light: &Light) -> bool {
        let size = light.size;
        let n = (size[0] * size[1]) as usize;
        self.flags.before = [light.margin; 2];
        let mut made = (self.flags).set(gpu, size, &cell_facts::exactly(&light.flags, 4 * n));
        if let Some(cells) = &light.cells {
            made |= self.cells.set(gpu, size, &cell_facts::light(cells, n));
            let reach = cell_facts::exactly(cells.reach.as_deref().unwrap_or_default(), 16 * n);
            made |= self.reach.set(gpu, size, &reach);
            self.layers = [&cells.sky, &cells.ease].map(Option::is_some);
            let casters = &cells.casters;
            let some = !casters.quarters.is_empty();
            let tall = casters.quarters.iter().map(|q| q.unsigned_abs());
            self.tallest = tall.max().unwrap_or(0);
            made |= if some {
                self.casters.set(gpu, casters.size, &casters.quarters)
            } else {
                self.casters.set(gpu, [1, 1], &[0i32])
            };
            made |= self.light.resize(&gpu.device, size);
            made |= self.taken.resize(&gpu.device, size);
        }
        self.stale = true;
        made
    }

    /// Takes the frame's parameters. True when the table's buffer was made anew.
    #[must_use]
    pub(super) fn params(&mut self, gpu: &Gpu, params: &LightParams) -> bool {
        self.mode = params.mode;
        self.moves_until = params.moves_until();
        self.stale |= (self.params).write(gpu, &bytes::compose(params, self.layers, self.tallest));
        let table = bytes::light_table(params);
        if self.table_bytes == table {
            return false;
        }
        let made = self.table.set(gpu, &table);
        self.table_bytes = table;
        self.stale = true;
        made
    }

    /// The bind groups of [`Compose::run`]'s passes: the modulation's, and the light's.
    pub(super) fn groups(&self, device: &wgpu::Device, pipelines: &Pipelines) -> [BindGroup; 2] {
        let table = || self.table.buffer.as_entire_binding();
        let modulate = [(0, self.params.binding()), (11, table())];
        let compose = [
            (0, self.params.binding()),
            (1, self.casters.binding()),
            (9, self.flags.binding()),
            (10, super::view(&self.mods)),
            (11, table()),
            (18, self.cells.binding()),
            (20, self.reach.binding()),
        ];
        [
            super::group_at(device, &pipelines.modulate_layout, &modulate),
            super::group_at(device, &pipelines.compose_layout, &compose),
        ]
    }

    /// Makes the light for visual time `time`, if it would differ from the one last made. True
    /// when made.
    pub(super) fn run(
        &mut self,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &BindGroup,
        [modulate, compose]: &[BindGroup; 2],
        time: f32,
    ) -> bool {
        // Asked of the time it was last made at: a light that moved then is made once more when it
        // has stopped, so an ease ends at its light, not a frame short of it.
        let moved = self.made != time && self.made < self.moves_until;
        if !(self.stale || moved) {
            return false;
        }
        (self.stale, self.made) = (false, time);
        #[cfg(test)]
        {
            self.runs += 1;
        }
        let passes = [
            (
                "light modulation",
                &self.mods,
                &pipelines.modulate,
                modulate,
            ),
            ("light compose", &self.light, &pipelines.compose, compose),
            ("light taken", &self.taken, &pipelines.compose_sky, compose),
        ];
        for (label, target, pipeline, group) in passes {
            let mut pass = begin(encoder, label, attachment(&target.view, BLACK), frame);
            if target.size == self.light.size {
                let before = self.flags.before;
                let grid = [0, 1].map(|i| target.size[i].saturating_sub(2 * before[i]));
                around(&mut pass, before, grid, (target.size, 1));
            }
            cover(&mut pass, pipeline, group);
        }
        true
    }
}
