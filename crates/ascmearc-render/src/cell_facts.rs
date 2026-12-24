//! What the GPU knows about a cell (docs/dev/rendering.md, "Cell facts"): the raw perceived facts
//! the client sends, packed here and read through `cell_facts.wgsl`'s accessors. One plane for
//! each grid the client sends over, as it sends them apart: the console's cells ([`Cells`]), the
//! map's light over the grid and a margin round it (its flags, sent more often, and its reach are
//! planes of their own, uploaded as the client's bytes are), its solid cells over the grid and
//! as far round it as its shadows come from ([`Solid`]), and the particles' mask
//! over its own (its bytes as they are too). Each struct is its WGSL twin's (`cell_facts_tests.rs`
//! holds the offsets against the shader's), and each plane is a storage buffer of its size and its
//! cells.

use super::gpu::Gpu;
use ascmearc_engine::{Cells, LightCells, Solid};
use bytemuck::{Pod, Zeroable};
use std::borrow::Cow;
use std::iter::repeat;
use std::num::NonZero;

/// A console's cell ([`Cells`]): the seam's four bytes of each of its grids as a word (the
/// ground's twelve as three), the first byte lowest, so `cell_facts.wgsl`'s shifts are the bytes'
/// places.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub(super) struct DrawFacts {
    glyph: u32,
    fg: u32,
    bg: u32,
    anim: u32,
    ground: u32,
    tread: u32,
    stain: u32,
}

/// A cell of the map's light ([`LightCells`]) but its reach and what casts: the base light's red,
/// green, and blue, the sky's light with its alpha, and the ease's bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(super) struct LightFacts {
    base: [f32; 3],
    sky: [f32; 4],
    ease: u32,
}

/// A solid cell ([`Solid`]): solid, its height noise, its own air, and the air's word; and the
/// creature's glyph, the casts, and the creature's place; and its heat.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub(super) struct SolidFacts {
    cell: u32,
    stands: u32,
    heat: u32,
}

/// The places of [`SolidFacts`]' fields (`cell_facts.wgsl`'s constants of the same names).
const HEIGHT_NOISE_SHIFT: u32 = 1;
/// The height noise's bits: it is 0 to 100.
const HEIGHT_NOISE_BITS: u8 = 0x7f;
const OWN_AIR_SHIFT: u32 = 8;
const AIR_WORD_SHIFT: u32 = 16;
const CASTS_SHIFT: u32 = 16;
const PLACE_SHIFT: u32 = 24;
const CAST_GLYPH_SHIFT: u32 = 16;

/// The first `n` items of `v`, zeros past its end (an empty grid, such as no ground, has none):
/// whole slices walked together, which the compiler packs without a bound check a cell, and
/// borrowed when whole.
pub(super) fn exactly<T: Clone + Default>(v: &[T], n: usize) -> Cow<'_, [T]> {
    v.get(..n).map_or_else(
        || {
            Cow::Owned(
                v.iter()
                    .cloned()
                    .chain(repeat(T::default()))
                    .take(n)
                    .collect(),
            )
        },
        Cow::Borrowed,
    )
}

/// The four-byte words of `bytes`.
fn words(bytes: &[u8]) -> &[[u8; 4]] {
    bytes.as_chunks().0
}

/// The console's cells as the GPU reads them, their bytes words, the first lowest.
pub(super) fn draw(cells: &Cells) -> Vec<DrawFacts> {
    let n = (cells.size[0] * cells.size[1]) as usize;
    let [glyphs, fg, bg, anims] =
        [&cells.glyphs, &cells.fg, &cells.bg, &cells.anims].map(|v| exactly(words(v), n));
    let ground = exactly(cells.ground.as_chunks::<12>().0, n);
    let word = u32::from_le_bytes;
    (glyphs.iter().zip(&*fg).zip(&*bg).zip(&*anims).zip(&*ground))
        .map(
            |((((&g, &f), &b), &a), &[r0, r1, r2, r3, t0, t1, t2, t3, s0, s1, s2, s3])| DrawFacts {
                glyph: word(g),
                fg: word(f),
                bg: word(b),
                anim: word(a),
                ground: word([r0, r1, r2, r3]),
                tread: word([t0, t1, t2, t3]),
                stain: word([s0, s1, s2, s3]),
            },
        )
        .collect()
}

/// The native-endian words of `bytes`, four a cell.
fn quads(bytes: &[u8]) -> &[[u8; 16]] {
    bytes.as_chunks().0
}

/// The rest of the map's light's cells, `n` of them, as the GPU reads them.
pub(super) fn light(cells: &LightCells, n: usize) -> Vec<LightFacts> {
    let [sky, ease] = [&cells.sky, &cells.ease].map(|v| v.as_deref().unwrap_or_default());
    let [base, sky] = [&cells.base[..], sky].map(|v| exactly(quads(v), n));
    let ease = exactly(words(ease), n);
    (base.iter().zip(&*sky).zip(&*ease))
        .map(|((&base, &sky), &ease)| {
            let [r, g, b, _]: [f32; 4] = bytemuck::cast(base);
            LightFacts {
                base: [r, g, b],
                sky: bytemuck::cast(sky),
                ease: u32::from_le_bytes(ease),
            }
        })
        .collect()
}

/// The map's solid cells as the GPU reads them.
pub(super) fn solid(solid: &Solid) -> Vec<SolidFacts> {
    let n = solid.cells.len();
    let [air, casts, creatures, noise, heat] = [
        &solid.air,
        &solid.casts,
        &solid.creatures,
        &solid.height_noise,
        &solid.heat,
    ]
    .map(|v| exactly(v, n));
    let [spread, glyphs, casters] = [
        &solid.air_spread,
        &solid.creature_glyphs,
        &solid.cast_glyphs,
    ]
    .map(|v| exactly(v, n));
    let bytes = solid.cells.iter().zip(&*air).zip(&*casts).zip(&*creatures);
    (bytes
        .zip(spread.iter().zip(&*glyphs))
        .zip(noise.iter().zip(&*heat).zip(&*casters)))
    .map(
        |(((((&cell, &air), &casts), &place), (&spread, &glyph)), ((&noise, &heat), &caster))| {
            SolidFacts {
                cell: u32::from(cell != 0)
                    | u32::from(noise & HEIGHT_NOISE_BITS) << HEIGHT_NOISE_SHIFT
                    | u32::from(air) << OWN_AIR_SHIFT
                    | u32::from(spread) << AIR_WORD_SHIFT,
                stands: u32::from(glyph)
                    | u32::from(casts) << CASTS_SHIFT
                    | u32::from(place) << PLACE_SHIFT,
                heat: u32::from(heat) | u32::from(caster) << CAST_GLYPH_SHIFT,
            }
        },
    )
    .collect()
}

/// The sRGB standard's decode of a byte, correctly rounded.
fn srgb(byte: u8) -> f32 {
    let c = f64::from(byte) / 255.0;
    let linear = if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    };
    linear as f32
}

/// The table `cell_facts.wgsl`'s `srgb_texel` decodes colours by: [`srgb`] of every byte, the
/// same on every GPU (a lookup is cheaper than the curve, and hardware decodes approximate it).
pub(super) fn srgb_table(device: &wgpu::Device) -> wgpu::Buffer {
    let table: [f32; 256] = std::array::from_fn(|b| srgb(b as u8));
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("srgb table"),
        size: size_of_val(&table) as u64,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: true,
    });
    if let Ok(mut bytes) = buffer.get_mapped_range_mut(..) {
        bytes.copy_from_slice(bytemuck::cast_slice(&table));
    }
    buffer.unmap();
    buffer
}

/// The bytes in front of a plane's cells: its columns and rows, and how many of them come before
/// the console's first ([`Plane::before`]).
const HEAD: u64 = 16;
/// What a plane's struct is aligned to (its `vec2<u32>`s), so its buffer is a whole number of them.
const ALIGN: u64 = 8;

/// The length of a plane's buffer with these bytes of cells.
fn plane_len(cells: usize) -> u64 {
    (HEAD + cells as u64).next_multiple_of(ALIGN)
}

/// A plane of cell facts on the GPU: a storage buffer of its size and its cells, row-major, made
/// anew only when its size changes. One cell of zeros until the first.
#[derive(Debug)]
pub(super) struct Plane {
    label: &'static str,
    /// The bytes of a cell.
    cell: usize,
    pub size: [u32; 2],
    /// The columns and rows before the console's first, as the next [`Plane::set`] says.
    pub before: [u32; 2],
    buffer: wgpu::Buffer,
}

impl Plane {
    pub(super) fn new<T: Pod>(device: &wgpu::Device, label: &'static str) -> Self {
        Self {
            label,
            cell: size_of::<T>(),
            size: [1, 1],
            before: [0; 2],
            buffer: Self::create(device, label, plane_len(size_of::<T>())),
        }
    }

    /// A buffer of `len` bytes, a plane of one cell (wgpu gives a new buffer zeros).
    fn create(device: &wgpu::Device, label: &str, len: u64) -> wgpu::Buffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: len,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        if let Ok(mut head) = buffer.get_mapped_range_mut(..HEAD) {
            head.copy_from_slice(bytemuck::cast_slice(&[1u32, 1, 0, 0]));
        }
        buffer.unmap();
        buffer
    }

    /// Replaces the cells, `size` of them, from their structs or their bytes. True when the
    /// buffer is another one, so the bind groups that name it must be made again. Cells of the
    /// wrong length for the size are not taken (the plane stays as it was).
    #[must_use]
    pub(super) fn set<T: Pod>(&mut self, gpu: &Gpu, size: [u32; 2], cells: &[T]) -> bool {
        let n = (size[0] * size[1]) as usize;
        if n == 0 || size_of_val(cells) != n * self.cell {
            let len = size_of_val(cells);
            debug_assert!(false, "{}: {len} bytes for {size:?}", self.label);
            return false;
        }
        let len = plane_len(size_of_val(cells));
        let made = self.buffer.size() != len;
        if made {
            self.buffer = Self::create(&gpu.device, self.label, len);
        }
        // The size and the cells through one staging buffer, the whole of it (a copy is whole
        // words), zeros past the cells.
        let bytes: &[u8] = bytemuck::cast_slice(cells);
        let end = HEAD as usize + bytes.len();
        if let Some(mut view) =
            (gpu.queue).write_buffer_with(&self.buffer, 0, NonZero::new(len).expect("a head"))
        {
            view.slice(..HEAD as usize)
                .copy_from_slice(bytemuck::cast_slice(&[size, self.before]));
            view.slice(HEAD as usize..end).copy_from_slice(bytes);
            view.slice(end..).fill(0);
        }
        self.size = size;
        made
    }

    pub(super) fn binding(&self) -> wgpu::BindingResource<'_> {
        self.buffer.as_entire_binding()
    }
}

#[cfg(test)]
#[path = "cell_facts_tests.rs"]
mod tests;
