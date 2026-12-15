//! Snow on the map grid (`docs/design/snow.md` §5): a cell's colours shift toward the snow's
//! (`[snow] color` in `data/weather.toml`) by its depth band's `cover`, before the grid shader
//! lights them like the terrain beneath, so night, darkvision, memory dimming, and the palettes
//! apply as for the terrain. The glyph stays, faint under deep snow; an object or a trap on the
//! cell keeps its own colour and only the background takes the snow. Footprints and melted
//! patches need nothing of their own: a marked cell holds less snow, so it is a band lighter or
//! bare. Blood is drawn over the snow (`blood.rs` after this). Everything here reads the
//! perception snapshot ([`PerceptionView::snow`]); it is gameplay information, so no switch
//! hides it.
//!
//! [`PerceptionView::snow`]: ascmearc_core::perception::PerceptionView::snow

use ascmearc_core::color::Rgb;
use ascmearc_core::content::SnowDef;

/// A cell's glyph and background colours (`fg`, `bg`) under `mm` of snow by `def`; with an
/// `object` on top, only the background takes it.
pub fn covered((fg, bg): (Rgb, Rgb), mm: u32, def: &SnowDef, object: bool) -> (Rgb, Rgb) {
    let w = share(mm, def);
    if w == 0.0 {
        return (fg, bg);
    }
    let fg = if object { fg } else { lerp(fg, def.color, w) };
    (fg, lerp(bg, def.color, w))
}

/// How much of a cell's ground `mm` of snow by `def` covers, 0 to 1: its depth band's `cover`.
/// The shader drifts it against the walls (`ConsoleParams::drift`).
pub fn share(mm: u32, def: &SnowDef) -> f32 {
    def.band(mm)
        .map_or(0.0, |band| f32::from(band.cover.min(100)) / 100.0)
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Rgb::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRASS: (Rgb, Rgb) = (Rgb::new(80, 160, 60), Rgb::new(20, 40, 15));

    #[test]
    fn deeper_snow_covers_more_and_an_object_keeps_its_colour() {
        let content = ascmearc_assets::content().expect("builtin content");
        let def = content.climate().snow().expect("snow");
        let white = |(fg, bg): (Rgb, Rgb)| {
            let d = |c: Rgb| {
                u32::from(def.color.r.abs_diff(c.r)) + u32::from(def.color.g.abs_diff(c.g))
            };
            (d(fg), d(bg))
        };
        let bands: Vec<u32> = def.band.iter().map(|b| u32::from(b.from) * 10).collect();
        assert_eq!(
            covered(GRASS, bands[0] - 1, def, false),
            GRASS,
            "too thin to show"
        );
        let mut last = white(GRASS);
        for mm in bands {
            let now = white(covered(GRASS, mm, def, false));
            assert!(now.0 < last.0 && now.1 < last.1, "{mm} mm is whiter");
            last = now;
        }
        let (fg, bg) = covered(GRASS, 1000, def, true);
        assert_eq!(fg, GRASS.0);
        assert_ne!(bg, GRASS.1);
    }
}
