//! What the GPU knows about a cell (docs/dev/rendering.md, "Cell facts"): the raw perceived facts
//! the client sends, packed here and read through `cell_facts.wgsl`'s accessors. One plane for
//! each grid the client sends over, as it sends them apart: the console's cells ([`Cells`]), the
//! map's light over the grid and a cell round it ([`Light`]: its flags, sent more often, a plane
//! of their own), its solid cells over the grid and
//! [`SOLID_MARGIN`](ascmearc_engine::SOLID_MARGIN) round it ([`Solid`]), and the particles' mask
//! over its own ([`CellMask`]). Each struct is its WGSL twin's (a test in `shaders.rs` holds the
//! offsets against the shader's), and each plane is a storage buffer of its size and its cells.

use super::gpu::Gpu;
use ascmearc_engine::{CellMask, Cells, Light, LightCells, Solid};
use bytemuck::{Pod, Zeroable};
use std::borrow::Cow;
use std::iter::repeat;
use std::num::NonZero;

/// A console's cell ([`Cells`]): the seam's four bytes of each of its grids as a word, the first
/// byte lowest, so `cell_facts.wgsl`'s shifts are the bytes' places.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub(super) struct DrawFacts {
    glyph: u32,
    fg: u32,
    bg: u32,
    anim: u32,
    ground: u32,
}

/// A cell of the map's light ([`LightCells`]) but its reach: the base light's red, green, and
/// blue, the sky's light with its alpha, and the ease's bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(super) struct LightFacts {
    base: [f32; 3],
    sky: [f32; 4],
    ease: u32,
}

/// A solid cell ([`Solid`]): solid, its own air, and the air's word; and the creature's glyph,
/// the casts, and the creature's place.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub(super) struct SolidFacts {
    cell: u32,
    stands: u32,
}

/// The places of [`SolidFacts`]' fields (`cell_facts.wgsl`'s constants of the same names).
const OWN_AIR_SHIFT: u32 = 8;
const AIR_WORD_SHIFT: u32 = 16;
const CASTS_SHIFT: u32 = 16;
const PLACE_SHIFT: u32 = 24;

/// Item `i` of `v`, or zeros past its end (an empty grid, such as no ground, has none).
fn at<T: Copy + Default>(v: &[T], i: usize) -> T {
    v.get(i).copied().unwrap_or_default()
}

/// The first `n` items of `v`, zeros past its end: whole slices walked together, which the
/// compiler packs without a bound check a cell.
fn exactly<T: Clone + Default>(v: &[T], n: usize) -> Cow<'_, [T]> {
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
    let [glyphs, fg, bg, anims, ground] = [
        &cells.glyphs,
        &cells.fg,
        &cells.bg,
        &cells.anims,
        &cells.ground,
    ]
    .map(|v| exactly(words(v), n));
    let word = u32::from_le_bytes;
    (glyphs.iter().zip(&*fg).zip(&*bg).zip(&*anims).zip(&*ground))
        .map(|((((&g, &f), &b), &a), &r)| DrawFacts {
            glyph: word(g),
            fg: word(f),
            bg: word(b),
            anim: word(a),
            ground: word(r),
        })
        .collect()
}

/// The map's light's flags as the GPU reads them: their four bytes a word, the first lowest.
pub(super) fn light_flags(light: &Light) -> Vec<u32> {
    let n = (light.size[0] * light.size[1]) as usize;
    let flags = words(&light.flags);
    (0..n).map(|i| u32::from_le_bytes(at(flags, i))).collect()
}

/// The native-endian words of `bytes`, four a cell.
fn quads(bytes: &[u8]) -> &[[u8; 16]] {
    bytes.as_chunks().0
}

/// The map's light's reach, `n` cells of it, as the GPU reads it: the four words of each.
pub(super) fn light_reach(cells: &LightCells, n: usize) -> Vec<[u32; 4]> {
    let reach = quads(cells.reach.as_deref().unwrap_or_default());
    (0..n).map(|i| bytemuck::cast(at(reach, i))).collect()
}

/// The rest of the map's light's cells, `n` of them, as the GPU reads them.
pub(super) fn light(cells: &LightCells, n: usize) -> Vec<LightFacts> {
    let [sky, ease] = [&cells.sky, &cells.ease].map(|v| v.as_deref().unwrap_or_default());
    let (base, sky, ease) = (quads(&cells.base), quads(sky), words(ease));
    (0..n)
        .map(|i| {
            let [r, g, b, _]: [f32; 4] = bytemuck::cast(at(base, i));
            LightFacts {
                base: [r, g, b],
                sky: bytemuck::cast(at(sky, i)),
                ease: u32::from_le_bytes(at(ease, i)),
            }
        })
        .collect()
}

/// The map's solid cells as the GPU reads them.
pub(super) fn solid(solid: &Solid) -> Vec<SolidFacts> {
    let n = solid.cells.len();
    let [air, casts, creatures] =
        [&solid.air, &solid.casts, &solid.creatures].map(|v| exactly(v, n));
    let [spread, glyphs] = [&solid.air_spread, &solid.creature_glyphs].map(|v| exactly(v, n));
    let bytes = solid.cells.iter().zip(&*air).zip(&*casts).zip(&*creatures);
    (bytes.zip(spread.iter().zip(&*glyphs)))
        .map(
            |((((&cell, &air), &casts), &place), (&spread, &glyph))| SolidFacts {
                cell: u32::from(cell != 0)
                    | u32::from(air) << OWN_AIR_SHIFT
                    | u32::from(spread) << AIR_WORD_SHIFT,
                stands: u32::from(glyph)
                    | u32::from(casts) << CASTS_SHIFT
                    | u32::from(place) << PLACE_SHIFT,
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

/// The particles' mask as the GPU reads it: a word a cell, its two bytes lowest.
pub(super) fn mask(mask: &CellMask) -> Vec<u32> {
    let (cells, _) = mask.bits.as_chunks::<2>();
    (cells.iter())
        .map(|&b| u32::from(u16::from_le_bytes(b)))
        .collect()
}

/// The bytes in front of a plane's cells: its columns and rows. A plane's struct is aligned to
/// them (its `vec2<u32>`), so its buffer is as long as a whole number of them.
const HEAD: u64 = 8;

/// The length of a plane's buffer with these bytes of cells.
fn plane_len(cells: usize) -> u64 {
    (HEAD + cells as u64).next_multiple_of(HEAD)
}

/// A plane of cell facts on the GPU: a storage buffer of its size and its cells, row-major, made
/// anew only when its size changes. One cell of zeros until the first.
#[derive(Debug)]
pub(super) struct Plane {
    label: &'static str,
    pub size: [u32; 2],
    buffer: wgpu::Buffer,
}

impl Plane {
    pub(super) fn new<T: Pod>(device: &wgpu::Device, label: &'static str) -> Self {
        Self {
            label,
            size: [1, 1],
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
            head.copy_from_slice(bytemuck::cast_slice(&[1u32, 1]));
        }
        buffer.unmap();
        buffer
    }

    /// Replaces the cells, `size` of them. True when the buffer is another one, so the bind
    /// groups that name it must be made again. Cells of the wrong count for the size are not
    /// taken (the plane stays as it was).
    #[must_use]
    pub(super) fn set<T: Pod>(&mut self, gpu: &Gpu, size: [u32; 2], cells: &[T]) -> bool {
        if size[0] == 0 || size[1] == 0 || cells.len() != (size[0] * size[1]) as usize {
            debug_assert!(false, "{}: {} cells for {size:?}", self.label, cells.len());
            return false;
        }
        let len = plane_len(size_of_val(cells));
        let made = self.buffer.size() != len;
        if made {
            self.buffer = Self::create(&gpu.device, self.label, len);
        }
        // The size and the cells through one staging buffer.
        let bytes = bytemuck::cast_slice(cells);
        let written = NonZero::new(HEAD + bytes.len() as u64).expect("a cell or more");
        if let Some(mut view) = gpu.queue.write_buffer_with(&self.buffer, 0, written) {
            view.slice(..HEAD as usize)
                .copy_from_slice(bytemuck::cast_slice(&size));
            view.slice(HEAD as usize..).copy_from_slice(bytes);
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
