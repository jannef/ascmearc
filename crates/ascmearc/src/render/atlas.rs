//! Glyph atlas: a monospace TTF rasterized at the exact physical pixel size.
//!
//! Every glyph occupies one cell-sized slot, so the shader can address a glyph's texels with
//! integer math and draw it 1:1 without filtering. A second, supersampled copy with the same slot
//! layout (each slot exactly [`SUPERSAMPLE`] times larger) is sampled with linear filtering by
//! glyphs that move within their cell, slide, or scale.
//!
//! A third bitmap is the slots' signed distance field ([`sdf`]), which morphing free glyphs are
//! drawn from.
//!
//! This is the client's half (`docs/dev/client.md`): the metrics the layout reads, the slot
//! of each glyph, and the bitmaps as bytes, which go to the host in the next frame
//! ([`GlyphAtlas::take_bitmaps`], `Frame::atlas`). The host's half is the textures.

use crate::frontend;
use crate::looks::FILL_GLYPH;
use crate::render::{Rect, font_file, sdf};
use glam::{UVec2, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

/// JuliaMono: whole, or cut down in the web build (the `font-subset` feature); [`Font::of`]
/// loads only the outlines in use from it.
static FONT_BYTES: &[u8] = ascmearc_assets::FONT;

/// Linear size of the supersampled atlas relative to the 1:1 atlas.
pub const SUPERSAMPLE: u32 = 2;

/// Glyphs the UI may draw in addition to printable ASCII and content glyphs.
/// Unicode ranges always in the atlas besides printable ASCII and content glyphs, so UI text and
/// messages never fall back to `?` (e.g. `×`, `—`, arrows, box drawing). Characters the font lacks
/// are skipped when rasterizing. The web build's font subset keeps them all (`SAFETY_RANGES` in
/// ascmearc-assets' `font_subset.rs`: change both together).
const GLYPH_RANGES: &[(char, char)] = &[
    ('\u{00A1}', '\u{024F}'), // Latin-1 Supplement, Latin Extended-A and -B
    ('\u{0391}', '\u{03C9}'), // Greek
    ('\u{2010}', '\u{205E}'), // General Punctuation
    ('\u{2190}', '\u{21FF}'), // Arrows
    ('\u{2200}', '\u{22FF}'), // Mathematical Operators
    ('\u{2500}', '\u{25FF}'), // Box Drawing, Block Elements, Geometric Shapes
    ('\u{2600}', '\u{26FF}'), // Miscellaneous Symbols
];

/// The loaded font: the glyphs of the characters it was made for, expanded by fontdue, and
/// those characters ([`Font::of`]).
#[derive(Clone)]
pub struct Font(pub Arc<fontdue::Font>, Arc<[char]>);

impl Font {
    /// The font with the outlines of `chars` and no other (docs/dev/rendering.md "The
    /// font"): fontdue expands every glyph a font file maps when it loads it, 39 MB of heap for
    /// the whole of JuliaMono, so it is given a copy whose character map holds only `chars`
    /// (`font_file.rs`). Each draws exactly as from the whole file. The client's is made for
    /// the atlas's characters ([`glyph_set`] with the content's glyphs), again when they change.
    pub fn of(chars: &[char]) -> Result<Self, String> {
        let bytes = font_file::mapping_only(source(chars)?, chars)?;
        fontdue::Font::from_bytes(bytes.as_slice(), settings())
            .map(|font| Self(font.into(), chars.into()))
            .map_err(|e| format!("cannot load the bundled font: {e}"))
    }

    /// Whether this is the font [`Font::of`] makes for `chars`.
    pub fn is_for(&self, chars: &[char]) -> bool {
        *self.1 == *chars
    }

    /// The whole font, every outline expanded: the tests' (many contents, one parse).
    #[cfg(test)]
    pub fn load() -> Result<Self, String> {
        fontdue::Font::from_bytes(FONT_BYTES, fontdue::FontSettings::default())
            .map(|font| Self(font.into(), Arc::from([])))
            .map_err(|e| format!("cannot load the bundled font: {e}"))
    }
}

/// How fontdue loads the client's font: without the glyphs of the substitution table (GSUB),
/// which it loads by default whatever the character map names, about 4.7 MB a font for
/// JuliaMono. The game draws by character, never by glyph index, so it never reads them.
fn settings() -> fontdue::FontSettings {
    fontdue::FontSettings {
        load_substitutions: false,
        ..fontdue::FontSettings::default()
    }
}

/// The font file to draw `chars` from: the embedded one ([`FONT_BYTES`]), or, when that is the
/// subset and a character of `chars` is in the whole font only (a mod's), the whole font. The
/// web build, which loads no mods, has the subset only.
fn source(chars: &[char]) -> Result<&'static [u8], String> {
    #[cfg(all(feature = "font-subset", not(target_arch = "wasm32")))]
    {
        let (subset, whole) = (
            font_file::char_map(FONT_BYTES)?,
            font_file::char_map(ascmearc_assets::FULL_FONT)?,
        );
        let outside = |&c: &char| !font_file::has(&subset, c) && font_file::has(&whole, c);
        if let Some(c) = chars.iter().copied().find(outside) {
            tracing::info!("{c:?} is not in the font subset: drawing from the whole font");
            return Ok(ascmearc_assets::FULL_FONT);
        }
    }
    let _ = chars;
    Ok(FONT_BYTES)
}

/// A rasterized atlas in CPU memory (single-channel coverage).
#[derive(Debug)]
pub struct AtlasBitmap {
    /// Slot size in this bitmap's pixels.
    pub cell: UVec2,
    /// Slots per atlas row.
    pub columns: u32,
    pub size: UVec2,
    pub pixels: Vec<u8>,
    pub index: HashMap<char, u16>,
    /// The character of each slot, in slot order ([`frontend::Atlas::chars`]).
    pub chars: Vec<char>,
}

impl AtlasBitmap {
    fn into_bitmap(self) -> frontend::Bitmap {
        frontend::Bitmap {
            size: self.size.to_array(),
            pixels: self.pixels,
        }
    }
}

/// The atlas as the client uses it: where each glyph is, and how large a cell. Empty (no
/// glyph, a font size of 0) until the first layout builds it for the surface's scale.
#[derive(Debug, Default)]
pub struct GlyphAtlas {
    /// The bitmaps of a newly built atlas (the 1:1 one and the [`SUPERSAMPLE`]× one with the
    /// same slot layout) and its slots' characters, until the frame takes them to the host.
    fresh: Option<([frontend::Bitmap; 2], Vec<char>)>,
    /// Cell size in physical pixels.
    pub cell: UVec2,
    /// Slots per atlas row (the same in both atlases).
    pub columns: u32,
    /// Font size in physical pixels the atlas was built for.
    pub px: f32,
    /// The rows of a cell a capital letter covers, top and bottom (1:1 pixels): where a
    /// composite's colour bands lie (`free_glyph.wgsl`).
    pub cap: Vec2,
    /// A slot of the distance field in texels, and its texels a pixel of a cell
    /// ([`sdf::shrink`]): as many slots a row as the atlases have.
    pub sdf_cell: UVec2,
    pub sdf_scale: f32,
    index: HashMap<char, u16>,
    fallback: u16,
    /// How many times the atlas has been built ([`GlyphAtlas::rebuild`]): what names a slot
    /// keeps the number it last read, and reads the slots again when it differs.
    revision: u32,
}

impl GlyphAtlas {
    /// Rasterizes `chars` at `px` physical pixels into both atlases.
    pub fn new(font: &fontdue::Font, px: f32, chars: &[char]) -> Self {
        let mut crisp = rasterize(font, px, chars, 1);
        let slots = std::mem::take(&mut crisp.chars);
        let smooth = rasterize(font, px, chars, SUPERSAMPLE);
        let fallback = crisp.index.get(&'?').copied().unwrap_or(0);
        let (cell, columns, index) = (crisp.cell, crisp.columns, std::mem::take(&mut crisp.index));
        let shrink = sdf::shrink(smooth.cell);
        let sdf_cell = (smooth.cell + shrink - 1) / shrink;
        Self {
            fresh: Some(([crisp.into_bitmap(), smooth.into_bitmap()], slots)),
            cell,
            columns,
            px,
            cap: cap_rows(font, px),
            sdf_cell,
            sdf_scale: SUPERSAMPLE as f32 / shrink as f32,
            index,
            fallback,
            revision: 0,
        }
    }

    /// Builds the atlas again in place, as [`GlyphAtlas::new`] does, and counts it: every slot
    /// may be another, even at the same cell size (other content, other glyphs).
    pub fn rebuild(&mut self, font: &fontdue::Font, px: f32, chars: &[char]) {
        let revision = self.revision.wrapping_add(1);
        *self = Self {
            revision,
            ..Self::new(font, px, chars)
        };
    }

    /// The build this is: it differs after every [`GlyphAtlas::rebuild`].
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// Atlas slot for `c`; unknown characters render as `?`.
    pub fn glyph(&self, c: char) -> u16 {
        self.index.get(&c).copied().unwrap_or(self.fallback)
    }

    /// Whether a newly built atlas's bitmaps wait for [`GlyphAtlas::take_bitmaps`].
    pub fn is_fresh(&self) -> bool {
        self.fresh.is_some()
    }

    /// The bitmaps of a newly built atlas, once: the client keeps no copy of what the host
    /// has. The distance field is made here, from the supersampled bitmap, so an atlas no
    /// frame takes (a test's) is not measured.
    pub fn take_bitmaps(&mut self) -> Option<frontend::Atlas> {
        let ([crisp, smooth], chars) = self.fresh.take()?;
        let cell = self.cell * SUPERSAMPLE;
        let field = sdf::field(&smooth.pixels, smooth.size.into(), cell, sdf::shrink(cell));
        debug_assert_eq!(field.cell, self.sdf_cell);
        let sdf = frontend::Bitmap {
            size: field.size.to_array(),
            pixels: field.pixels,
        };
        Some(frontend::Atlas {
            crisp,
            smooth,
            sdf,
            chars,
        })
    }
}

/// The glyph set: blank first, then printable ASCII, UI glyphs, and `extra`.
pub fn glyph_set(extra: impl IntoIterator<Item = char>) -> Vec<char> {
    let mut chars = vec![' '];
    chars.extend((0x21u8..0x7f).map(char::from));
    chars.extend(GLYPH_RANGES.iter().flat_map(|&(a, b)| a..=b));
    chars.extend(extra);
    let mut seen = std::collections::BTreeSet::new();
    chars.retain(|c| seen.insert(*c));
    chars
}

/// Whether the UI draws `c` as itself, never as the `?` of a missing glyph: it is in the glyph
/// set (without content glyphs) and the font has it. What text fields accept (the name).
pub fn draws(c: char) -> bool {
    static DRAWN: std::sync::OnceLock<std::collections::BTreeSet<char>> =
        std::sync::OnceLock::new();
    DRAWN
        .get_or_init(|| {
            let Ok(font) = font_file::char_map(FONT_BYTES) else {
                return Default::default();
            };
            (glyph_set([]).into_iter())
                .filter(|&c| c == ' ' || font_file::has(&font, c))
                .collect()
        })
        .contains(&c)
}

/// The rows of a 1:1 cell that the capital `A` covers, top and bottom, at `px` (the baseline as
/// [`rasterize`] places it).
fn cap_rows(font: &fontdue::Font, px: f32) -> Vec2 {
    let ascent = font
        .horizontal_line_metrics(px)
        .map_or(px * 0.8, |l| l.ascent);
    let baseline = ascent.round();
    let m = font.metrics('A', px);
    let bottom = baseline - m.ymin as f32;
    Vec2::new(bottom - m.height as f32, bottom)
}

/// The box of `c`'s ink in its 1:1 cell at `px`, in pixels from the cell's top-left, as
/// [`rasterize`] places it (a character the font lacks is drawn as `?`); `None` for a blank.
/// Where the glow layer (the spell glow) centres on its actor's glyph.
pub fn ink_box(font: &fontdue::Font, px: f32, c: char) -> Option<Rect> {
    let c = if font.lookup_glyph_index(c) == 0 {
        '?'
    } else {
        c
    };
    let ascent = font
        .horizontal_line_metrics(px)
        .map_or(px * 0.8, |l| l.ascent);
    let baseline = ascent.round();
    let m = font.metrics(c, px);
    if m.width == 0 || m.height == 0 {
        return None;
    }
    let top = baseline - (m.height as i32 + m.ymin) as f32;
    let min = Vec2::new(m.xmin as f32, top);
    Some(Rect::from_corners(
        min,
        min + Vec2::new(m.width as f32, m.height as f32),
    ))
}

/// Rasterizes `chars` at `px` physical pixels into cell-sized slots, `supersample` times larger
/// (1 for the 1:1 atlas). Cell size and baseline are fixed at `px` and then scaled, so a
/// supersampled slot holds exactly the same outline as its 1:1 slot. Characters the font lacks
/// are left out, so they fall back to `?`.
pub fn rasterize(font: &fontdue::Font, px: f32, chars: &[char], supersample: u32) -> AtlasBitmap {
    let chars: Vec<char> = chars
        .iter()
        .copied()
        .filter(|&c| c == ' ' || font.lookup_glyph_index(c) != 0)
        .collect();
    let line = font.horizontal_line_metrics(px);
    let (ascent, descent) = line.map_or((px * 0.8, -px * 0.2), |l| (l.ascent, l.descent));
    let cell_w = font.metrics('M', px).advance_width.round().max(1.0) as u32 * supersample;
    let cell_h = (ascent - descent).ceil().max(1.0) as u32 * supersample;
    let baseline = ascent.round() as i32 * supersample as i32;
    let px = px * supersample as f32;

    let columns = atlas_columns(chars.len(), cell_w, cell_h);
    let rows = (chars.len() as u32).div_ceil(columns).max(1);
    let size = UVec2::new(columns * cell_w, rows * cell_h);
    let mut pixels = vec![0u8; (size.x * size.y) as usize];
    let mut index = HashMap::new();

    for (i, &c) in chars.iter().enumerate() {
        let slot = i as u32;
        index.insert(c, slot as u16);
        if c == ' ' {
            continue;
        }
        let origin_x = (slot % columns * cell_w) as i32;
        let origin_y = (slot / columns * cell_h) as i32;
        // The full block is its whole slot: the font's stops short of a cell rounded up to
        // whole pixels, a seam in a see-through wash.
        if c == FILL_GLYPH {
            for y in origin_y as u32..origin_y as u32 + cell_h {
                let start = (y * size.x) as usize + origin_x as usize;
                pixels[start..start + cell_w as usize].fill(u8::MAX);
            }
            continue;
        }
        let (m, bitmap) = font.rasterize(c, px);
        let top = baseline - (m.height as i32 + m.ymin);
        for gy in 0..m.height as i32 {
            for gx in 0..m.width as i32 {
                let (x, y) = (m.xmin + gx, top + gy);
                if x < 0 || y < 0 || x >= cell_w as i32 || y >= cell_h as i32 {
                    continue;
                }
                let dst = ((origin_y + y) as u32 * size.x + (origin_x + x) as u32) as usize;
                pixels[dst] = bitmap[(gy * m.width as i32 + gx) as usize];
            }
        }
    }
    AtlasBitmap {
        cell: UVec2::new(cell_w, cell_h),
        columns,
        size,
        pixels,
        index,
        chars,
    }
}

/// Slots per row that keep the atlas roughly square, so large fonts on high-DPI displays stay
/// within GPU texture size limits. Depends only on the glyph count and the cell's aspect ratio,
/// so the 1:1 and supersampled atlases share one layout.
fn atlas_columns(glyphs: usize, cell_w: u32, cell_h: u32) -> u32 {
    let n = glyphs.max(1) as f64;
    let aspect = f64::from(cell_h.max(1)) / f64::from(cell_w.max(1));
    ((n * aspect).sqrt().ceil() as u32).clamp(1, glyphs.max(1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Coverage of texel `(x, y)` of `c`'s slot.
    fn texel(atlas: &AtlasBitmap, c: char, x: u32, y: u32) -> u8 {
        let slot = u32::from(atlas.index[&c]);
        let (ox, oy) = (
            slot % atlas.columns * atlas.cell.x,
            slot / atlas.columns * atlas.cell.y,
        );
        atlas.pixels[((oy + y) * atlas.size.x + ox + x) as usize]
    }

    #[test]
    fn rasterizes_into_cell_slots() {
        let font = Font::load().unwrap();
        let chars = glyph_set(['≈']);
        let atlas = rasterize(&font.0, 20.0, &chars, 1);
        assert!(atlas.cell.x >= 8 && atlas.cell.y >= atlas.cell.x);
        assert_eq!(atlas.index[&' '], 0);
        assert_eq!(atlas.size.x, atlas.columns * atlas.cell.x);
        // '#' has ink; ' ' has none.
        let slot_ink = |c: char| {
            (0..atlas.cell.y)
                .flat_map(|y| (0..atlas.cell.x).map(move |x| (x, y)))
                .map(|(x, y)| u32::from(texel(&atlas, c, x, y)))
                .sum::<u32>()
        };
        assert!(slot_ink('#') > 0);
        assert!(slot_ink('≈') > 0);
        assert_eq!(slot_ink(' '), 0);
    }

    // A see-through wash of full blocks (the way to the cursor) shows any texel short of full as a
    // seam between cells.
    #[test]
    fn the_full_block_fills_its_slot() {
        let font = Font::load().unwrap();
        for px in [18.0, 27.0, 36.0] {
            for supersample in [1, SUPERSAMPLE] {
                let atlas = rasterize(&font.0, px, &glyph_set([]), supersample);
                for y in 0..atlas.cell.y {
                    for x in 0..atlas.cell.x {
                        let a = texel(&atlas, FILL_GLYPH, x, y);
                        assert_eq!(a, u8::MAX, "({x}, {y}) at {px} px, {supersample}x");
                    }
                }
            }
        }
    }

    // The glow layer centres on its actor's ink: the box `ink_box` gives is where the
    // atlas drew the glyph, and it is not the cell's middle.
    #[test]
    fn ink_boxes_are_where_the_atlas_draws_the_ink() {
        let font = Font::load().unwrap();
        for px in [18.0, 36.0] {
            let atlas = rasterize(&font.0, px, &glyph_set([]), 1);
            for c in ['@', 'k', 'A', 'g', '#'] {
                let inked = |x: u32, y: u32| texel(&atlas, c, x, y) > 0;
                let (w, h) = (atlas.cell.x, atlas.cell.y);
                let rows: Vec<u32> = (0..h).filter(|&y| (0..w).any(|x| inked(x, y))).collect();
                let cols: Vec<u32> = (0..w).filter(|&x| (0..h).any(|y| inked(x, y))).collect();
                let b = ink_box(&font.0, px, c).unwrap();
                let (top, bottom) = (rows[0] as f32, (rows[rows.len() - 1] + 1) as f32);
                let (left, right) = (cols[0] as f32, (cols[cols.len() - 1] + 1) as f32);
                assert!(
                    (b.min.y - top).abs() <= 1.0,
                    "{c} at {px}: top {b:?} vs {top}"
                );
                assert!((b.max.y - bottom).abs() <= 1.0, "{c} at {px}: bottom");
                assert!((b.min.x - left).abs() <= 1.0, "{c} at {px}: left");
                assert!((b.max.x - right).abs() <= 1.0, "{c} at {px}: right");
            }
            // The `@` hangs below the baseline: its ink is centred lower than a `k`'s.
            let mid = |c| ink_box(&font.0, px, c).unwrap().center().y;
            assert!(mid('@') > mid('k'), "at {px}");
        }
        assert_eq!(ink_box(&font.0, 18.0, ' '), None);
    }

    /// The frame's atlas names each slot's character (`frontend::Atlas::chars`): a host that
    /// draws characters, the terminal's, draws a cell as `chars[slot]`.
    #[test]
    fn the_atlas_names_each_slots_character() {
        let font = Font::load().unwrap();
        let mut atlas = GlyphAtlas::new(&font.0, 18.0, &glyph_set(['≈']));
        let sent = atlas.take_bitmaps().unwrap();
        for c in [' ', '@', '#', 'A', '≈', '─'] {
            assert_eq!(sent.chars[usize::from(atlas.glyph(c))], c);
        }
    }

    #[test]
    fn supersampled_slots_downsample_to_the_crisp_atlas() {
        let font = Font::load().unwrap();
        let chars = glyph_set([]);
        let crisp = rasterize(&font.0, 18.0, &chars, 1);
        let smooth = rasterize(&font.0, 18.0, &chars, SUPERSAMPLE);
        assert_eq!(smooth.cell, crisp.cell * SUPERSAMPLE);
        assert_eq!(smooth.index, crisp.index);
        // A box filter over each supersampled block reproduces the 1:1 coverage up to rounding:
        // the outline sits in exactly the same place, so switching atlases never shifts a glyph.
        for c in ['@', '#', '_', '~', 'r'] {
            let worst = (0..crisp.cell.y)
                .flat_map(|y| (0..crisp.cell.x).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let block: u32 = (0..SUPERSAMPLE * SUPERSAMPLE)
                        .map(|i| {
                            let (sx, sy) = (x * SUPERSAMPLE + i % SUPERSAMPLE, y * SUPERSAMPLE);
                            u32::from(texel(&smooth, c, sx, sy + i / SUPERSAMPLE))
                        })
                        .sum();
                    (block / (SUPERSAMPLE * SUPERSAMPLE))
                        .abs_diff(u32::from(texel(&crisp, c, x, y)))
                })
                .max();
            assert!(
                worst <= Some(2),
                "{c:?}: worst coverage difference {worst:?}"
            );
        }
    }

    #[test]
    fn large_fonts_stay_within_texture_limits() {
        let font = Font::load().unwrap();
        let set = glyph_set([]);
        // Largest font setting (36 px) on a 3x display, supersampled.
        let a = rasterize(&font.0, 108.0, &set, SUPERSAMPLE);
        assert!(
            a.size.x <= 8192 && a.size.y <= 8192,
            "{}x{}",
            a.size.x,
            a.size.y
        );
        // Both atlases share one slot layout.
        let crisp = rasterize(&font.0, 108.0, &set, 1);
        assert_eq!(crisp.columns, a.columns);
    }

    #[test]
    fn every_content_glyph_is_in_the_font() {
        let font = Font::load().unwrap();
        let content = crate::test_support::GAME.clone();
        let glyphs = content.glyphs();
        let set = glyph_set(glyphs.iter().copied());
        let atlas = rasterize(&font.0, 18.0, &set, 1);
        let missing: String = glyphs
            .into_iter()
            .filter(|c| !atlas.index.contains_key(c))
            .collect();
        assert!(missing.is_empty(), "missing from the font: {missing:?}");
    }

    #[test]
    fn ui_text_glyphs_are_covered() {
        let font = Font::load().unwrap();
        let atlas = rasterize(&font.0, 18.0, &glyph_set([]), 1);
        // `◌` is the heard-sound marker (`ui::sounds`), then the moon phase glyphs, then the
        // weapon skills bar (`━`, `─`).
        for c in "×—–…·•←↑→↓↔≈≠≤≥°±─│┌┐└┘█░♥♦♣♠☼◌○●◐◑☽☾━".chars()
        {
            assert!(
                atlas.index.contains_key(&c),
                "`{c}` is missing from the atlas"
            );
        }
    }

    /// The characters the game's atlas draws as themselves: the glyph set with the built-in
    /// content's glyphs, less what the font lacks.
    fn drawn() -> std::collections::BTreeSet<char> {
        let font = Font::load().unwrap();
        let content = crate::test_support::GAME.clone();
        let atlas = rasterize(&font.0, 18.0, &glyph_set(content.glyphs()), 1);
        atlas.index.keys().copied().collect()
    }

    /// The characters of `text` the atlas would draw as `?`, each with where it is.
    fn undrawn(drawn: &std::collections::BTreeSet<char>, text: &str, at: &str, out: &mut String) {
        for c in text
            .chars()
            .filter(|c| !c.is_whitespace() && !drawn.contains(c))
        {
            out.push_str(&format!("{c:?} (U+{:04X}) in {at}\n", c as u32));
        }
    }

    /// Every string in the built-in content (names, messages, notes, descriptions, the test world
    /// included) draws without a `?` (`ȳ` in "Līgetdrȳ" did not).
    #[test]
    fn every_content_string_draws() {
        fn strings<'a>(value: &'a toml::Value, out: &mut Vec<&'a str>) {
            match value {
                toml::Value::String(s) => out.push(s),
                toml::Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
                toml::Value::Table(table) => table.values().for_each(|v| strings(v, out)),
                _ => {}
            }
        }
        fn walk(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, files);
                } else if path.extension().is_some_and(|e| e == "toml")
                    // The phonetic alphabet's signs are sung, never drawn.
                    && !path.ends_with("data/sounds/ipa.toml")
                {
                    files.push(path);
                }
            }
        }
        let drawn = drawn();
        let mut files = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
            &mut files,
        );
        assert!(files.len() > 100, "found the content files");
        let mut missing = String::new();
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            let value: toml::Value = toml::from_str(&text).unwrap();
            let mut found = Vec::new();
            strings(&value, &mut found);
            for s in found {
                undrawn(&drawn, s, &path.display().to_string(), &mut missing);
            }
        }
        assert!(missing.is_empty(), "drawn as `?`:\n{missing}");
    }

    /// Every string literal in the game's and the core's code outside their test modules (the UI
    /// text and the messages) draws without a `?`. A plain scan: lines that are comments are
    /// skipped, and a file's tests are taken to start at its inline `mod tests`,
    /// whoever may use it.
    #[test]
    fn every_ui_string_draws() {
        fn walk(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, files);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(path);
                }
            }
        }
        let drawn = drawn();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        walk(&root.join("ascmearc/src"), &mut files);
        walk(&root.join("ascmearc-simulation/src"), &mut files);
        let mut missing = String::new();
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            let code = ["", "pub(super) ", "pub(crate) "]
                .iter()
                .fold(&*text, |code, seen| {
                    let tests = format!("\n#[cfg(test)]\n{seen}mod tests {{");
                    code.split(&tests).next().unwrap_or_default()
                });
            for (n, line) in code.lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                // The text between quotes, a character literal of a quote left out.
                let line = line.replace("'\"'", "").replace("'\\\"'", "");
                let at = format!("{}:{}", path.display(), n + 1);
                for literal in line.split('"').skip(1).step_by(2) {
                    undrawn(&drawn, literal, &at, &mut missing);
                }
            }
        }
        assert!(missing.is_empty(), "drawn as `?`:\n{missing}");
    }

    #[test]
    fn glyph_set_has_no_duplicates() {
        let set = glyph_set(['#', 'é']);
        let unique: std::collections::BTreeSet<_> = set.iter().collect();
        assert_eq!(unique.len(), set.len());
        assert_eq!(set[0], ' ');
    }

    #[test]
    fn text_fields_take_what_the_font_draws() {
        for c in [
            'a', 'Z', '7', ' ', '\'', '-', 'é', 'Å', 'ß', 'ł', 'Ω', 'ā', 'ȳ', 'ǣ', 'Ǣ', 'þ', 'ð',
            'ƿ',
        ] {
            assert!(draws(c), "{c:?}");
        }
        for c in ['\n', '\u{7}', '日', '😀'] {
            assert!(!draws(c), "{c:?}");
        }
    }

    /// The web build's subset draws exactly what the whole font draws, pixel for pixel: every
    /// character of the glyph set with the built-in content's glyphs, every character of every
    /// language's files under `assets/lang/` (the Finnish text), and a line of Finnish with its
    /// loan-word letters. It checks something with the
    /// feature on, `cargo test -p ascmearc --features font-subset the_subset`; without it the
    /// two fonts are one.
    #[test]
    fn the_subset_draws_what_the_full_font_draws() {
        let load = |bytes| fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default());
        let full = load(ascmearc_assets::FULL_FONT).unwrap();
        let subset = load(FONT_BYTES).unwrap();
        let content = crate::test_support::GAME.clone();
        let px = 16.0;
        assert_eq!(
            full.horizontal_line_metrics(px),
            subset.horizontal_line_metrics(px)
        );
        let finnish = "Osut karhuun. Näet kolme peikkoa. Å Ä Ö Š Ž š ž";
        for c in finnish.chars().filter(|c| !c.is_whitespace()) {
            assert_ne!(full.lookup_glyph_index(c), 0, "{c:?} is in the font");
        }
        fn lang_chars(dir: &std::path::Path, chars: &mut std::collections::BTreeSet<char>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    lang_chars(&path, chars);
                } else if path.extension().is_some_and(|e| e == "toml") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    chars.extend(text.chars().filter(|c| !c.is_control()));
                }
            }
        }
        let mut languages = std::collections::BTreeSet::new();
        let lang = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lang");
        lang_chars(&lang, &mut languages);
        assert!(languages.contains(&'ä'), "read the Finnish files");
        for c in glyph_set(content.glyphs())
            .into_iter()
            .chain(finnish.chars())
            .chain(languages)
        {
            let has = |font: &fontdue::Font| font.lookup_glyph_index(c) != 0;
            assert_eq!(has(&full), has(&subset), "{c:?} (U+{:04X})", c as u32);
            if has(&full) {
                assert_eq!(full.rasterize(c, px), subset.rasterize(c, px), "{c:?}");
            }
        }
    }

    /// A character the whole font has but the glyph set does not (a mod's creature could use
    /// it): Cyrillic capital Zhe, written as a number so that no source file holds it and the
    /// web build's subset, which keeps the characters of the sources, lacks it.
    fn zhe() -> char {
        char::from_u32(0x0416).unwrap()
    }

    /// Whether the whole font file maps `c` to a glyph, read without expanding any outline.
    fn whole_font_has(c: char) -> bool {
        font_file::has(&font_file::char_map(ascmearc_assets::FULL_FONT).unwrap(), c)
    }

    /// The font made for a set of characters expands their outlines and no other (
    /// the whole font's are 39 MB of heap).
    #[test]
    fn the_font_holds_only_the_characters_it_is_made_for() {
        let other = zhe();
        assert!(whole_font_has(other));
        let chars = glyph_set([]);
        assert!(!chars.contains(&other));
        let font = Font::of(&chars).unwrap();
        assert_eq!(
            font.0.lookup_glyph_index(other),
            0,
            "{other:?} was expanded"
        );
        assert_ne!(font.0.lookup_glyph_index('@'), 0);
    }

    /// The font made for a set of characters loads the glyphs its character map names and no
    /// other: none of the substitution table's (GSUB) alternates either, which fontdue loads by
    /// default and the game, drawing by character only, never reads. A glyph fontdue
    /// did not load has no advance; every glyph of the file has one.
    #[test]
    fn the_font_loads_no_glyph_beyond_its_characters() {
        let font = Font::of(&glyph_set([])).unwrap();
        let mapped: std::collections::BTreeSet<u16> =
            font.0.chars().values().map(|g| g.get()).collect();
        let loaded: Vec<u16> = (1..font.0.glyph_count())
            .filter(|&g| !mapped.contains(&g))
            .filter(|&g| font.0.metrics_indexed(g, 16.0).advance_width != 0.0)
            .collect();
        assert!(
            loaded.is_empty(),
            "{} glyphs loaded beyond the {} mapped ones",
            loaded.len(),
            mapped.len()
        );
    }

    /// A content set (a mod's) whose creature is drawn with a character outside the font
    /// subset and the fixed glyph set still draws it as itself, not as `?`, as the
    /// whole font draws it. With the `font-subset` feature the embedded font lacks it.
    #[test]
    fn a_content_glyph_outside_the_subset_draws() {
        let zhe = zhe();
        assert!(whole_font_has(zhe));
        let path = "data/creatures/kobold.toml";
        let disk = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let text = std::fs::read_to_string(disk.join(path)).unwrap();
        let modded = text.replace("glyph = \"k\"", &format!("glyph = \"{zhe}\""));
        assert_ne!(modded, text, "the kobold's glyph replaced");
        let mut files = ascmearc_assets::files();
        files.insert(path, &modded);
        let content = ascmearc_simulation::content::Content::load(&files).unwrap();
        let chars = glyph_set(content.glyphs());
        let font = Font::of(&chars).unwrap();
        let atlas = GlyphAtlas::new(&font.0, 18.0, &chars);
        assert_ne!(atlas.glyph(zhe), atlas.glyph('?'), "{zhe:?} draws as `?`");
        let whole =
            fontdue::Font::from_bytes(ascmearc_assets::FULL_FONT, fontdue::FontSettings::default())
                .unwrap();
        assert_eq!(font.0.rasterize(zhe, 18.0), whole.rasterize(zhe, 18.0));
    }

    /// The font made for the atlas's characters draws each of them exactly as the whole font
    /// file does, and lacks only what that lacks: the character map is all that differs.
    #[test]
    fn the_font_draws_what_the_whole_file_draws() {
        let content = crate::test_support::GAME.clone();
        let chars = glyph_set(content.glyphs());
        let font = Font::of(&chars).unwrap();
        let whole =
            fontdue::Font::from_bytes(FONT_BYTES, fontdue::FontSettings::default()).unwrap();
        let px = 16.0;
        assert_eq!(
            font.0.horizontal_line_metrics(px),
            whole.horizontal_line_metrics(px)
        );
        for &c in &chars {
            let has = |f: &fontdue::Font| f.lookup_glyph_index(c) != 0;
            assert_eq!(has(&font.0), has(&whole), "{c:?} (U+{:04X})", c as u32);
            if has(&whole) {
                assert_eq!(font.0.rasterize(c, px), whole.rasterize(c, px), "{c:?}");
            }
        }
    }

    /// The app icon (drawn in the client's font for the window, `desktop.rs`) draws the same in
    /// the font made for the atlas's characters as in the whole font: every glyph it uses is
    /// in the atlas.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn the_icon_draws_the_same_in_the_clients_font() {
        let content = crate::test_support::GAME.clone();
        let ours = Font::of(&glyph_set(content.glyphs())).unwrap();
        let whole = Font::load().unwrap();
        let draw = |font| {
            (ascmearc_icon::Generator::built_in_with(font).unwrap())
                .set(&[512, 256, 32], ascmearc_icon::Shape::Rounded)
                .into_iter()
                .map(|image| image.rgba)
                .collect::<Vec<_>>()
        };
        assert!(draw(&ours.0) == draw(&whole.0), "the icons differ");
    }

    /// The chests' glyphs (shut, open, smashed) and the glass cases' are in the font.
    #[test]
    fn the_font_draws_the_chests() {
        for c in ['⊟', '⊔', '⊠', '⊓', '⊏'] {
            assert!(draws(c), "{c:?}");
        }
    }
}
