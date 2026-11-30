//! The frame's values as the bytes the GPU takes: the uniforms laid out as WGSL lays out their
//! structs (each test in `shaders.rs` holds a size against the shader's own), and the quad
//! layers' vertices field after field, as their vertex buffer layouts name them
//! (`pipelines.rs`). Written by hand: the seam's types are plain `std`, and the workspace
//! forbids `unsafe`, so nothing is cast.

use crate::frontend::{
    ConsoleParams, FreeGlyphParams, GlowParams, GlowVertex, GlyphVertex, GridAnims, Tint,
};

/// Bytes laid out by WGSL's rules: a scalar is aligned to 4 bytes, a vector of two to 8, of
/// four to 16, and a struct to its widest member.
#[derive(Default)]
struct Block(Vec<u8>);

impl Block {
    fn pad(&mut self, align: usize) {
        self.0.resize(self.0.len().next_multiple_of(align), 0);
    }

    fn f32(mut self, v: f32) -> Self {
        self.0.extend(v.to_ne_bytes());
        self
    }

    fn u32(mut self, v: u32) -> Self {
        self.0.extend(v.to_ne_bytes());
        self
    }

    fn vec2(mut self, v: [f32; 2]) -> Self {
        self.pad(8);
        self.f32(v[0]).f32(v[1])
    }

    fn uvec2(mut self, v: [u32; 2]) -> Self {
        self.pad(8);
        self.u32(v[0]).u32(v[1])
    }

    fn ivec2(self, v: [i32; 2]) -> Self {
        self.uvec2(v.map(i32::cast_unsigned))
    }

    fn vec4(mut self, v: [f32; 4]) -> Self {
        self.pad(16);
        v.into_iter().fold(self, Self::f32)
    }

    fn uvec4(mut self, v: [u32; 4]) -> Self {
        self.pad(16);
        v.into_iter().fold(self, Self::u32)
    }

    /// The struct's bytes, padded to its alignment.
    fn end(mut self, align: usize) -> Vec<u8> {
        self.pad(align);
        self.0
    }
}

/// `FrameParams` in `frame.wgsl`.
pub(super) fn frame(screen: [f32; 2], time: f32) -> Vec<u8> {
    Block::default().vec2(screen).f32(time).end(8)
}

/// `ConsoleParams` in `console.wgsl`.
pub(super) fn console(p: &ConsoleParams) -> Vec<u8> {
    Block::default()
        .vec2(p.origin)
        .vec2(p.cell_size)
        .vec2(p.clip_min)
        .vec2(p.clip_max)
        .uvec2(p.grid_size)
        .u32(p.atlas_columns)
        .u32(p.supersample)
        .f32(p.time)
        .f32(p.glow_gain)
        .f32(p.haze_px)
        .ivec2(p.level_origin)
        .f32(p.dim)
        .f32(p.blur_px)
        .end(8)
}

/// `GridAnimTable` in `console.wgsl`.
pub(super) fn anims(table: &GridAnims) -> Vec<u8> {
    let mut bytes = Vec::new();
    for a in table {
        let entry = Block::default()
            .u32(a.kind)
            .f32(a.speed)
            .f32(a.amount)
            .u32(a.frame_count)
            .vec4(a.color)
            .uvec4(a.frames)
            .f32(a.glint)
            .end(16);
        bytes.extend(entry);
    }
    bytes
}

/// `FreeGlyphParams` in `free_glyph.wgsl`.
pub(super) fn glyphs(p: &FreeGlyphParams) -> Vec<u8> {
    Block::default()
        .vec2(p.clip_min)
        .vec2(p.clip_max)
        .vec2(p.cell_size)
        .u32(p.atlas_columns)
        .u32(p.supersample)
        .vec2(p.ink)
        .vec2(p.sky_origin)
        .vec2(p.sky_cell)
        .end(8)
}

/// `GlowParams` in `glow.wgsl`; `top` is the renderer's own (1: the pass over the free glyphs).
pub(super) fn glow(p: &GlowParams, top: u32) -> Vec<u8> {
    Block::default()
        .vec2(p.clip_min)
        .vec2(p.clip_max)
        .vec2(p.grid_origin)
        .vec2(p.cell_size)
        .u32(p.glyph_slot)
        .u32(p.glyph_pad)
        .u32(p.columns)
        .f32(p.glyph_square)
        .f32(p.bloom)
        .u32(top)
        .end(8)
}

/// `TintParams` in `tint.wgsl`.
pub(super) fn tint(t: &Tint) -> Vec<u8> {
    Block::default()
        .vec2(t.clip.min)
        .vec2(t.clip.max)
        .vec4(t.color)
        .end(16)
}

/// `BloomParams` in `bloom.wgsl`.
pub(super) fn bloom(texel: [f32; 2], step: [f32; 2], sigma: f32, reach: u32, gain: f32) -> Vec<u8> {
    Block::default()
        .vec2(texel)
        .vec2(step)
        .f32(sigma)
        .u32(reach)
        .f32(gain)
        .end(8)
}

/// Bytes of one [`GlyphVertex`] in the free glyphs' vertex buffer.
pub(super) const GLYPH_VERTEX: usize = 96;

/// Bytes of one [`GlowVertex`] in the glow's vertex buffer.
pub(super) const GLOW_VERTEX: usize = 60;

fn floats(bytes: &mut Vec<u8>, values: &[f32]) {
    values.iter().for_each(|v| bytes.extend(v.to_ne_bytes()));
}

/// The free glyphs' vertices: position, local, colour, glyph, and the three bands.
pub(super) fn glyph_vertices(vertices: &[GlyphVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * GLYPH_VERTEX);
    for v in vertices {
        floats(&mut bytes, &v.position);
        floats(&mut bytes, &v.local);
        floats(&mut bytes, &v.color);
        v.glyph.iter().for_each(|g| bytes.extend(g.to_ne_bytes()));
        v.bands.iter().for_each(|band| floats(&mut bytes, band));
    }
    bytes
}

/// The glow's vertices: position, local, cell, colour, and glyph.
pub(super) fn glow_vertices(vertices: &[GlowVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * GLOW_VERTEX);
    for v in vertices {
        floats(&mut bytes, &v.position);
        floats(&mut bytes, &v.local);
        floats(&mut bytes, &v.cell);
        floats(&mut bytes, &v.color);
        floats(&mut bytes, &v.glyph);
    }
    bytes
}

/// The indices of `quads` quads: each the triangles `0 1 2` and `0 2 3` of its four corners
/// (`frontend/quads.rs`).
pub(super) fn quad_indices(quads: u32) -> Vec<u8> {
    (0..quads)
        .flat_map(|quad| [0, 1, 2, 0, 2, 3].map(|corner| quad * 4 + corner))
        .flat_map(u32::to_ne_bytes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertices_are_as_long_as_their_layouts_say() {
        assert_eq!(
            glyph_vertices(&[GlyphVertex::default(); 3]).len(),
            3 * GLYPH_VERTEX
        );
        assert_eq!(
            glow_vertices(&[GlowVertex::default(); 3]).len(),
            3 * GLOW_VERTEX
        );
    }

    #[test]
    fn a_quad_is_two_triangles() {
        let indices: Vec<u32> = quad_indices(2)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_ne_bytes(*b))
            .collect();
        assert_eq!(indices, [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    }

    /// A vector of two starts on a multiple of 8 bytes: `level_origin` follows three scalars.
    #[test]
    fn the_console_params_pad_before_the_level_origin() {
        let p = ConsoleParams {
            level_origin: [-2, 7],
            ..ConsoleParams::default()
        };
        let bytes = console(&p);
        assert_eq!(bytes.len(), 80);
        assert_eq!(bytes[64..68], (-2i32).to_ne_bytes());
        assert_eq!(bytes[68..72], 7i32.to_ne_bytes());
    }
}
