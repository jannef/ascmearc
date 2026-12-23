//! Snow on the map grid: the snow each cell holds as the
//! player perceives it ([`PerceptionView::snow`]), sent to the host as raw facts
//! (`Console::set_ground`), which the map shader draws over the ground per pixel: patchy when thin,
//! whole when deeper, white in light and blue-white in shade (`console.wgsl`'s `snow_white`).
//! A ground's glyph pales as the snow buries it, down to a faint trace at its terrain's
//! `snow_hides`, so the land still reads as what it is; a thing standing in the snow (no
//! `snow_hides`: a fence, a hedge, a tree, a stone) keeps its glyph with a little snow on top;
//! and what the player acts on or finds the way by (an object, a trap, a flat feature, a door,
//! stairs) is left as it is ([`left_whole`]). It is gameplay information, so no switch hides it.
//!
//! [`PerceptionView::snow`]: ascmearc_simulation::perception::PerceptionView::snow

use ascmearc_simulation::content::{Form, TerrainDef};

/// [`bytes`]' glyph byte for a glyph the snow leaves as it is.
const KEEP: u8 = 255;

/// The cell's snow for the shader (the first two bytes of `frontend::Cells::ground`): `mm` deep
/// in units of 2 mm, and what it does to the glyph: [`KEEP`] it with `keep`; 0 with no `hides` (it
/// stands out of the snow, a little on top); else how deeply the snow buries it, from 1 to 254 at
/// `hides` cm.
pub fn bytes(mm: u32, hides: Option<u8>, keep: bool) -> [u8; 2] {
    let depth = mm.div_ceil(2).min(255) as u8;
    let glyph = match hides {
        _ if keep => KEEP,
        None => 0,
        Some(cm) => (1 + mm * 253 / (u32::from(cm.max(1)) * 10)).min(254) as u8,
    };
    [depth, glyph]
}

/// Whether the snow leaves the glyph of terrain `def` whole: what the player acts on or finds
/// the way by, a door or a gate, stairs, and a feature flat on its ground that the player walks
/// onto (an altar, a rune). What stands up on its cell (a tree, a bush, a stone, a fence) stands
/// in the snow with a little on top, as a wall does.
pub fn left_whole(def: &TerrainDef) -> bool {
    def.form == Form::Lies
        || def.stairs.is_some()
        || def.opens_to.is_some()
        || def.closes_to.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snow_buries_a_ground_glyph_and_leaves_what_the_player_uses() {
        assert_eq!(bytes(15, Some(3), false), [8, 127], "half way buried");
        assert_eq!(bytes(30, Some(3), false), [15, 254], "buried at 3 cm");
        assert_eq!(bytes(300, Some(3), false)[1], 254, "never past it");
        assert_eq!(
            bytes(300, None, false),
            [150, 0],
            "a fence stands out of 30 cm"
        );
        assert_eq!(
            bytes(300, Some(3), true)[1],
            KEEP,
            "a gate is left as it is"
        );
    }

    #[test]
    fn stairs_and_a_door_that_stand_up_on_their_cell_are_left_whole() {
        // What `left_whole` adds to `stands_up`: steps and a gate that stand up, yet the
        // player finds the way by them.
        let mut files = ascmearc_assets::files();
        let terrain = |id: &str, fields: &str| {
            format!(
                "[[terrain]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"x\"\nfg = \"#808080\"\n{fields}\n"
            )
        };
        let text = [
            terrain("steps", "form = { stands = \"grass\" }\nstairs = \"down\""),
            terrain(
                "gate",
                "form = { stands = \"grass\" }\nwalkable = false\nopens_to = \"gap\"",
            ),
            terrain("gap", "form = { lies = \"grass\" }\ncloses_to = \"gate\""),
        ]
        .concat();
        files.insert("data/terrain/999-snow.toml", &text);
        let content = ascmearc_simulation::content::Content::load(&files).expect("content");
        let def = |id: &str| content.terrain(content.terrain_id(id).expect(id));
        for id in ["steps", "gate"] {
            assert!(def(id).stands_up() && left_whole(def(id)), "{id}");
        }
    }
}
