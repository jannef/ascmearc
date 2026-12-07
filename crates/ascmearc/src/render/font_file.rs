//! The font file with a character map of only the characters the game draws (#3289).
//!
//! fontdue expands the outline of every glyph a font's character map names when it loads the
//! font: for the whole of JuliaMono, about 11 000 glyphs, 39 MB of heap, nearly all never drawn.
//! Given a copy of the file whose map names only the characters in use, it expands only those.
//! Nothing else in the file changes (the outlines, metrics, and every other table are the same
//! bytes), so each glyph draws exactly as from the whole font; the file is read here, never
//! decoded, and the copy is dropped once fontdue has loaded it.

use read_fonts::{FontRef, TableProvider, tables::cmap::Cmap};

/// The glyph `font`'s character map gives `c`, if any.
fn glyph(font: &Cmap<'_>, c: char) -> Option<u16> {
    let glyph = font.map_codepoint(c)?.to_u32();
    u16::try_from(glyph).ok().filter(|&g| g != 0)
}

/// Whether `font` maps `c` to a glyph.
pub fn has(font: &Cmap<'_>, c: char) -> bool {
    glyph(font, c).is_some()
}

/// The character map of `font`, for [`has`].
pub fn char_map(font: &[u8]) -> Result<Cmap<'_>, String> {
    (FontRef::new(font).and_then(|font| font.cmap()))
        .map_err(|e| format!("cannot read the bundled font: {e}"))
}

/// A copy of `font` whose character map holds only `chars` (those the font has): the file as
/// it is, with a new `cmap` table appended and the table directory pointed at it.
pub fn mapping_only(font: &[u8], chars: &[char]) -> Result<Vec<u8>, String> {
    let cmap_of = char_map(font)?;
    let mut map: Vec<(u32, u16)> = (chars.iter())
        .filter_map(|&c| glyph(&cmap_of, c).map(|g| (u32::from(c), g)))
        .collect();
    map.sort_unstable();
    map.dedup();
    let cmap = cmap(&map);
    let record = cmap_record(font).ok_or("the bundled font has no character map")?;
    let mut out = Vec::with_capacity(font.len() + cmap.len() + 4);
    out.extend_from_slice(font);
    out.resize(out.len().next_multiple_of(4), 0);
    let offset = out.len();
    out.extend_from_slice(&cmap);
    out.resize(out.len().next_multiple_of(4), 0);
    let entry = &mut out[record..record + 16];
    entry[4..8].copy_from_slice(&checksum(&cmap).to_be_bytes());
    entry[8..12].copy_from_slice(&(offset as u32).to_be_bytes());
    entry[12..16].copy_from_slice(&(cmap.len() as u32).to_be_bytes());
    Ok(out)
}

/// Where the table directory's `cmap` record starts in `font`.
fn cmap_record(font: &[u8]) -> Option<usize> {
    let tables = u16::from_be_bytes(font.get(4..6)?.try_into().ok()?);
    (0..usize::from(tables))
        .map(|i| 12 + 16 * i)
        .find(|&at| font.get(at..at + 4) == Some(b"cmap".as_slice()))
        .filter(|&at| at + 16 <= font.len())
}

/// A `cmap` table of one subtable, Windows Unicode full repertoire (3, 10) in format 12: one
/// group per run of consecutive characters on consecutive glyphs. `map` is sorted.
fn cmap(map: &[(u32, u16)]) -> Vec<u8> {
    let mut groups: Vec<[u32; 3]> = Vec::new();
    for &(c, glyph) in map {
        let glyph = u32::from(glyph);
        match groups.last_mut() {
            Some([start, end, first]) if c == *end + 1 && glyph == *first + (c - *start) => {
                *end = c;
            }
            _ => groups.push([c, c, glyph]),
        }
    }
    let mut out = Vec::with_capacity(12 + 16 + 12 * groups.len());
    out.extend_from_slice(&0u16.to_be_bytes()); // version
    out.extend_from_slice(&1u16.to_be_bytes()); // one subtable
    out.extend_from_slice(&3u16.to_be_bytes()); // platform: Windows
    out.extend_from_slice(&10u16.to_be_bytes()); // encoding: Unicode full repertoire
    out.extend_from_slice(&12u32.to_be_bytes()); // the subtable's offset
    out.extend_from_slice(&12u16.to_be_bytes()); // format 12
    out.extend_from_slice(&0u16.to_be_bytes()); // reserved
    let length = 16 + 12 * groups.len() as u32;
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes()); // language
    out.extend_from_slice(&(groups.len() as u32).to_be_bytes());
    for group in groups {
        group
            .iter()
            .for_each(|n| out.extend_from_slice(&n.to_be_bytes()));
    }
    out
}

/// The table checksum: the sum of its big-endian 32-bit words, the last padded with zeros.
fn checksum(table: &[u8]) -> u32 {
    table.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character the whole font maps, from all of its `cmap` subtables.
    fn mapped(font: &[u8]) -> Vec<char> {
        let cmap = char_map(font).unwrap();
        let mut chars: Vec<char> = (0..cmap.encoding_records().len() as u16)
            .filter_map(|i| cmap.subtable(i).ok())
            .flat_map(|table| table.iter().map(|(c, _)| c))
            .filter_map(char::from_u32)
            .collect();
        chars.sort_unstable();
        chars.dedup();
        chars
    }

    /// The rewritten file maps every character it was made for to the same glyph as the
    /// original, for read-fonts and for fontdue alike, and maps nothing else (characters above
    /// U+FFFF included: the map is format 12).
    #[test]
    fn the_new_map_gives_each_character_its_glyph() {
        let font = ascmearc_assets::FULL_FONT;
        let all = mapped(font);
        assert!(all.iter().any(|&c| u32::from(c) > 0xFFFF));
        let chars: Vec<char> = all.iter().copied().step_by(2).collect();
        let out = mapping_only(font, &chars).unwrap();
        let (before, after) = (char_map(font).unwrap(), char_map(&out).unwrap());
        let loaded = fontdue::Font::from_bytes(out.as_slice(), Default::default()).unwrap();
        for (i, &c) in all.iter().enumerate() {
            let wanted = (i % 2 == 0).then(|| glyph(&before, c)).flatten();
            assert_eq!(glyph(&after, c), wanted, "{c:?}");
            assert_eq!(loaded.lookup_glyph_index(c), wanted.unwrap_or(0), "{c:?}");
        }
    }

    /// The table directory points at the new map: one subtable, at a 4-byte boundary, with its
    /// length and checksum, and the file stays padded to 4 bytes.
    #[test]
    fn the_directory_points_at_the_new_map() {
        let font = ascmearc_assets::FULL_FONT;
        let out = mapping_only(font, &['@', 'a']).unwrap();
        let at = cmap_record(&out).unwrap();
        let word = |i: usize| u32::from_be_bytes(out[i..i + 4].try_into().unwrap());
        let (sum, offset, length) = (word(at + 4), word(at + 8) as usize, word(at + 12) as usize);
        assert_eq!((offset % 4, out.len() % 4), (0, 0));
        assert!(offset >= font.len());
        let table = &out[offset..offset + length];
        assert_eq!(checksum(table), sum);
        assert_eq!(char_map(&out).unwrap().encoding_records().len(), 1);
    }
}
