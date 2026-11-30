//! The altar halo from the perception snapshot (docs/dev/rendering.md "Altar halo"): each living
//! altar in sight that has a record glows about its glyph in its glow light's colour
//! (`PerceptionView::altar_glows`: its church's, else its kind's: hallowed gold, old grey,
//! unhallowed red), so its side or its church reads at a glance up close, whatever lights it.
//! Drawn by the circle renderer (`render/circles.rs`) as the spell glow's halo, with a colour of
//! its own ([`CircleInstance::tint`]): about the glyph's ink only, no glints. A spent altar, a
//! record-less one (a prop, the water garden's), and a remembered one have none. The list is
//! rebuilt when the game changes; it does not fade in or out.

use super::spell_glow::ink;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::render::atlas::{Font, GlyphAtlas};
use crate::render::circles::{CircleInstance, Circles};
use crate::render::grid::MapGrid;
use crate::render::lighting::VisualLight;
use ascmearc_core::Pos;
use bevy::prelude::*;

/// How strong an altar's halo is, against a spell glow's 1: a quiet sign, not a beacon.
pub(super) const ALTAR_HALO: f32 = 0.7;

/// The altars in sight with a glow, where they are, their glyph, and their halo's colour.
#[derive(Default)]
pub(super) struct Halos(Vec<(Pos, char, Vec4)>);

pub(super) fn emit(
    game: Res<Tracked<Game>>,
    grid: Res<MapGrid>,
    light: Res<VisualLight>,
    (font, atlas): (Res<Font>, Res<GlyphAtlas>),
    mut out: ResMut<Circles>,
    mut halos: Local<Halos>,
    mut watch: Local<Seen>,
) {
    let run_changed = watch.changed(game.revision());
    if run_changed {
        let view = game.world.perception();
        let content = view.content();
        let glyph = content
            .altars()
            .terrain
            .map_or('_', |t| content.terrain(t).glyph);
        halos.0 = (view.altar_glows().into_iter())
            .map(|(p, id)| (p, glyph, tint(content.light(id).color.rgb)))
            .collect();
    }
    for &(pos, glyph, tint) in &halos.0 {
        let ink = ink(&font.0, atlas.px, glyph, grid.cell);
        out.push(CircleInstance {
            center: grid.to_screen(Vec2::new(pos.x as f32, pos.y as f32)) + ink.center(),
            kinds: [None; 2],
            keep: light.keep(),
            cell: grid.to_console(pos),
            ink: ink.half_size(),
            glyph: Some(glyph),
            seed: 0,
            tint,
        });
    }
}

/// A light's colour as a halo's: its hue at full brightness (a light may be overbright or dim;
/// the halo shows which colour, not how strong), linear, at [`ALTAR_HALO`].
fn tint(rgb: [u16; 3]) -> Vec4 {
    let top = f32::from(rgb.into_iter().max().unwrap_or(0).max(1));
    let [r, g, b] = rgb.map(|c| f32::from(c) / top);
    let linear = Color::srgb(r, g, b).to_linear();
    Vec4::new(linear.red, linear.green, linear.blue, ALTAR_HALO)
}

#[cfg(test)]
mod tests {
    use super::*;

    // An altar's halo keeps its light's hue at full brightness, whatever the light's strength.
    #[test]
    fn a_halo_is_its_lights_hue() {
        let gold = tint([240, 190, 80]);
        assert!((gold.x - 1.0).abs() < 1e-6, "the brightest channel full");
        assert_eq!(gold.w, ALTAR_HALO);
        assert_eq!(tint([480, 380, 160]), gold, "overbright: the same hue");
        let grey = tint([180, 180, 190]);
        assert!(grey.x > 0.8 && grey.z == 1.0);
        assert_eq!(tint([0, 0, 0]).truncate(), Vec3::ZERO);
    }
}
