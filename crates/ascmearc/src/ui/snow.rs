//! Snow on the map grid (#3544; `docs/design/snow.md` §5): the snow each cell holds as the
//! player perceives it ([`PerceptionView::snow`]), sent to the host as raw facts
//! (`Console::set_snow`), which the map shader draws over the ground per pixel: patchy when thin,
//! whole when deeper, white in light and blue-white in shade (`console.wgsl`'s `snow_white`).
//! Here only the glyph is chosen: the ground's own until the snow is as deep as its terrain's
//! `snow_hides`, then the snow's own (`[snow] glyph`); a thing standing in the snow (no
//! `snow_hides`: a fence, a hedge, a tree, a feature, an object) keeps its glyph. It is gameplay
//! information, so no switch hides it.
//!
//! [`PerceptionView::snow`]: ascmearc_core::perception::PerceptionView::snow

/// [`bytes`]' glyph byte for the snow's own glyph, drawn as it is.
const SNOW_GLYPH: u8 = 255;

/// Whether `mm` of snow hides a glyph that `hides` cm of it hides.
pub fn hidden(mm: u32, hides: Option<u8>) -> bool {
    hides.is_some_and(|cm| mm >= u32::from(cm.max(1)) * 10)
}

/// The cell's snow for the shader (`frontend::Cells::snow`): `mm` deep in units of 2 mm, and
/// what it does to a glyph `hides` cm of it hides: 0 none (it stands out of the snow), the snow's
/// own glyph once hidden, else how near to hiding it the snow is.
pub fn bytes(mm: u32, hides: Option<u8>) -> [u8; 2] {
    let depth = mm.div_ceil(2).min(255) as u8;
    let glyph = match hides {
        _ if hidden(mm, hides) => SNOW_GLYPH,
        None => 0,
        Some(cm) => (mm * 254 / (u32::from(cm.max(1)) * 10)).clamp(1, 254) as u8,
    };
    [depth, glyph]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snow_hides_a_glyph_at_its_depth_and_never_a_standing_one() {
        assert_eq!(bytes(15, Some(3)), [8, 127], "half way to hiding it");
        assert_eq!(bytes(30, Some(3)), [15, SNOW_GLYPH], "hidden at 3 cm");
        assert!(hidden(30, Some(3)) && !hidden(29, Some(3)));
        assert_eq!(bytes(300, None), [150, 0], "a fence stands out of 30 cm");
        assert!(!hidden(10_000, None));
    }
}
