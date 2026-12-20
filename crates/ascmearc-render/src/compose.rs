//! The compose pass (#2544, `compose_light.wgsl`): the map's light made on the GPU from the
//! game's light, which the client sends about once a turn ([`Light`]), and the frame's few
//! numbers ([`LightParams`]). Two draws of one triangle before the scene's pass, the lights'
//! modulation and then the light itself, and only on a frame where something in them changed:
//! the light or the parameters were given anew, or the light moves with the visual time alone
//! ([`LightParams::moves`]: a flicker, the clouds, light easing in) and the time is another. A
//! still scene costs nothing.

use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{LIGHT_FORMAT, MODS_FORMAT, Pipelines};
use super::store::{Rows, Texels, Uniform};
use ascmearc_engine::{Light, LightMode, LightParams, MAX_LIGHTS};
use wgpu::{BindGroup, BindingResource, TextureFormat};

/// What the shaders that light by the map bind (`light_table.wgsl` and `lighting.wgsl`'s
/// bindings 9 to 13): the composed light, the flags, the lights' modulation, the table, and
/// the cells' reach.
#[derive(Clone, Copy)]
pub(super) struct Lit<'a> {
    pub light: &'a Texels,
    pub flags: &'a Texels,
    pub mods: &'a Texels,
    pub table: &'a Rows,
    pub reach: &'a Texels,
}

impl<'a> Lit<'a> {
    /// Each at its binding.
    pub(super) fn bindings(&self) -> [(u32, BindingResource<'a>); 5] {
        let view = |texels: &'a Texels| BindingResource::TextureView(&texels.view);
        [
            (9, view(self.light)),
            (10, view(self.flags)),
            (11, view(self.mods)),
            (12, self.table.buffer.as_entire_binding()),
            (13, view(self.reach)),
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
    pub flags: Texels,
    pub reach: Texels,
    /// The lights' modulation: one texel a light.
    pub mods: Texels,
    pub table: Rows,
    /// The table's bytes as last written: the same again are not written.
    table_bytes: Vec<u8>,
    params: Uniform,
    /// The parameters given last, packed at time 0.
    still: Vec<u8>,
    base: Texels,
    /// The sky's light on the cells (`compose_light.wgsl`); the painted highlights read it too.
    pub sky: Texels,
    ease: Texels,
    /// Which of the sky and the ease the light given last has.
    layers: [bool; 2],
    /// The mode the map's console is drawn in.
    pub mode: LightMode,
    /// The parameters given last move with the time.
    moves: bool,
    /// Something was given anew since the light was last made.
    stale: bool,
    /// The visual time the light was last made at, and whether it moved then.
    made: Option<(f32, bool)>,
    groups: Option<[BindGroup; 2]>,
    /// How many times the light was made (the tests count them).
    #[cfg(test)]
    pub runs: u32,
}

impl Compose {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let float = TextureFormat::Rgba32Float;
        let mut mods = Texels::target(device, "light modulation", MODS_FORMAT);
        mods.resize(device, [MAX_LIGHTS as u32, 1]);
        let none = LightParams::default();
        Self {
            light: Texels::target(device, "light", LIGHT_FORMAT),
            taken: Texels::target(device, "light taken", LIGHT_FORMAT),
            flags: Texels::new(device, "light flags", TextureFormat::Rgba8Uint),
            reach: Texels::new(device, "light reach", TextureFormat::Rgba32Uint),
            mods,
            table: Rows::new(device, "light table", bytes::light_table(&none).len()),
            table_bytes: Vec::new(),
            params: Uniform::new(device, "light compose", &bytes::compose(&none, [false; 2])),
            still: bytes::compose(&none, [false; 2]).to_vec(),
            base: Texels::new(device, "light base", float),
            sky: Texels::new(device, "light sky", float),
            ease: Texels::new(device, "light ease", TextureFormat::Rgba8Unorm),
            layers: [false; 2],
            mode: LightMode::default(),
            moves: false,
            stale: true,
            made: None,
            groups: None,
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
            reach: &self.reach,
        }
    }

    /// Takes the game's light. True when a texture the scene's shaders bind was made anew.
    #[must_use]
    pub(super) fn take(&mut self, gpu: &Gpu, light: &Light) -> bool {
        let size = light.size;
        let mut made = self.flags.set(gpu, size, &light.flags);
        if let Some(cells) = &light.cells {
            let layer = |texels: &mut Texels, bytes: &Option<Vec<u8>>| match bytes {
                Some(bytes) => texels.set(gpu, size, bytes),
                None => texels.resize(&gpu.device, [1, 1]),
            };
            let own = [
                self.base.set(gpu, size, &cells.base),
                layer(&mut self.ease, &cells.ease),
            ];
            self.layers = [&cells.sky, &cells.ease].map(Option::is_some);
            made |= layer(&mut self.sky, &cells.sky);
            made |= layer(&mut self.reach, &cells.reach);
            made |= self.light.resize(&gpu.device, size);
            made |= self.taken.resize(&gpu.device, size);
            if made || own.contains(&true) {
                self.groups = None;
            }
        }
        if made {
            self.groups = None;
        }
        self.stale = true;
        made
    }

    /// Takes the frame's parameters. True when the table's buffer was made anew (the scene's
    /// groups name it).
    #[must_use]
    pub(super) fn params(&mut self, gpu: &Gpu, params: &LightParams, time: f32) -> bool {
        self.mode = params.mode;
        self.moves = params.moves(time);
        let still = bytes::compose(params, self.layers);
        if *still != *self.still {
            self.still = still.to_vec();
            self.stale = true;
        }
        let table = bytes::light_table(params);
        if self.table_bytes == table {
            return false;
        }
        let made = self.table.set(gpu, &table);
        self.table_bytes = table;
        self.stale = true;
        if made {
            self.groups = None;
        }
        made
    }

    /// Makes the light for visual time `time`, if it would differ from the one last made.
    pub(super) fn run(
        &mut self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        encoder: &mut wgpu::CommandEncoder,
        frame: &BindGroup,
        time: f32,
    ) {
        // A light that moved when it was last made is made once more when it has stopped: an
        // ease ends at its light, not a frame short of it.
        let moved = self.made.is_some_and(|(at, moved)| moved && at != time);
        let moving = self.moves && self.made.is_none_or(|(at, _)| at != time);
        if !(self.stale || moved || moving) {
            return;
        }
        (self.stale, self.made) = (false, Some((time, self.moves)));
        #[cfg(test)]
        {
            self.runs += 1;
        }
        let mut params = self.still.clone();
        params[bytes::COMPOSE_TIME..bytes::COMPOSE_TIME + 4].copy_from_slice(&time.to_ne_bytes());
        self.params.write(gpu, &params);
        let device = &gpu.device;
        let view = super::view;
        let groups = self.groups.get_or_insert_with(|| {
            let group = |layout, entries: &[(u32, BindingResource<'_>)]| {
                super::group_at(device, layout, entries)
            };
            [
                group(
                    &pipelines.modulate_layout,
                    &[
                        (0, self.params.binding()),
                        (12, self.table.buffer.as_entire_binding()),
                    ],
                ),
                group(
                    &pipelines.compose_layout,
                    &[
                        (0, self.params.binding()),
                        (1, view(&self.base)),
                        (2, view(&self.sky)),
                        (3, view(&self.ease)),
                        (10, view(&self.flags)),
                        (11, view(&self.mods)),
                        (12, self.table.buffer.as_entire_binding()),
                        (13, view(&self.reach)),
                    ],
                ),
            ]
        });
        let passes = [
            (
                "light modulation",
                &self.mods,
                &pipelines.modulate,
                &groups[0],
            ),
            ("light compose", &self.light, &pipelines.compose, &groups[1]),
            (
                "light taken",
                &self.taken,
                &pipelines.compose_sky,
                &groups[1],
            ),
        ];
        for (label, target, pipeline, group) in passes {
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
