//! The altar halo from the perception snapshot (docs/dev/rendering.md "The effects, one line each"): each living
//! altar in sight that has a record glows about its glyph in its glow light's colour
//! (`PerceptionView::altar_glows`: its church's, else its kind's: hallowed gold, old grey,
//! unhallowed red), so its side or its church reads at a glance up close, whatever lights it.
//! Drawn by the glow layer (`render/glow.rs`) as the spell glow's halo, an own one
//! ([`GlowInstance::own`]): about the glyph's ink only, no glints. A spent altar, a
//! record-less one (a prop, the water garden's), a remembered one, and one with another glyph on
//! it (a creature, something lying there) have none. The list is rebuilt when the game changes;
//! it does not fade in or out.

use super::spell_glow::ink;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::render::atlas::{Font, GlyphAtlas};
use crate::render::color::LinearRgba;
use crate::render::glow::{GlowInstance, Glows};
use crate::render::grid::MapGrid;
use crate::render::lighting::{OCCUPIED, cell_flags};
use ascmearc_core::Pos;
use ascmearc_core::content::LightId;
use ascmearc_core::perception::PerceptionView;
use glam::{Vec2, Vec4};

/// How strong an altar's halo is, against a spell glow's 1: a quiet sign, not a beacon. At 0.7
/// an old altar's grey, a pale colour about a thin gold `_` in a dark room, read as a hard grey
/// slab (#3476); a faith's colour still shows at this.
pub(super) const ALTAR_HALO: f32 = 0.4;

/// The altars in sight with a glow, where they are, their glyph, and their halo's colour.
#[derive(Default)]
pub(super) struct Halos(Vec<(Pos, char, Vec4)>);

pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    keep: f32,
    (font, atlas): (&Font, &GlyphAtlas),
    out: &mut Glows,
    halos: &mut Halos,
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    if run_changed {
        let view = game.world.perception();
        let content = view.content();
        let glyph = content
            .altars()
            .terrain
            .map_or('_', |t| content.terrain(t).glyph);
        halos.0 = (shown(&view).into_iter())
            .map(|(p, id)| (p, glyph, tint(content.light(id).color.rgb)))
            .collect();
    }
    for &(pos, glyph, tint) in &halos.0 {
        let ink = ink(&font.0, atlas.px, glyph, grid.cell);
        out.push(GlowInstance {
            center: grid.to_screen(Vec2::new(pos.x as f32, pos.y as f32)) + ink.center(),
            color: tint,
            own: true,
            keep,
            cell: grid.to_console(pos),
            glyph: Some(glyph),
            seed: 0,
        });
    }
}

/// The altars whose halo is drawn: [`PerceptionView::altar_glows`] whose glyph shows, none with
/// another glyph on its cell (a creature, something lying on it: the lighting's
/// [`OCCUPIED`]), where the halo of a `_` nobody sees would be a smear about that glyph (#3476).
fn shown(view: &PerceptionView<'_>) -> Vec<(Pos, LightId)> {
    (view.altar_glows().into_iter())
        .filter(|&(p, _)| cell_flags(view, p) & OCCUPIED == 0)
        .collect()
}

/// A light's colour as a halo's: its hue at full brightness (a light may be overbright or dim;
/// the halo shows which colour, not how strong), linear, at [`ALTAR_HALO`].
fn tint(rgb: [u16; 3]) -> Vec4 {
    let top = f32::from(rgb.into_iter().max().unwrap_or(0).max(1));
    let [r, g, b] = rgb.map(|c| f32::from(c) / top);
    let linear = LinearRgba::from_srgb(r, g, b);
    Vec4::new(linear.red, linear.green, linear.blue, ALTAR_HALO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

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

    /// The showcase's shrine after `actions`: its chapel's three altars at (9, 10), (13, 10),
    /// and (17, 10), in sight from the chapel.
    fn shrine(actions: &str) -> ascmearc_core::World {
        let content = std::sync::Arc::new(ascmearc_assets::content().expect("builtin content"));
        let mut world = ascmearc_core::World::new(content, "shrine", None).expect("the shrine");
        for action in ascmearc_core::action::parse_actions(actions).expect("actions parse") {
            world.apply(&action);
        }
        world
    }

    fn halos_at(world: &ascmearc_core::World) -> Vec<Pos> {
        shown(&world.perception())
            .into_iter()
            .map(|(p, _)| p)
            .collect()
    }

    // #3476: a halo is about the altar's own glyph, so none where another glyph hides it (a
    // creature on it, or something lying on it): the halo of a `_` nobody sees is a smear.
    #[test]
    fn an_altar_hidden_under_another_glyph_has_no_halo() {
        let chapel = [Pos::new(9, 10), Pos::new(13, 10), Pos::new(17, 10)];
        assert_eq!(
            halos_at(&shrine("goto:13,11")),
            chapel,
            "all three in sight"
        );
        let standing = shrine("goto:13,10");
        assert_eq!(
            halos_at(&standing),
            [chapel[0], chapel[2]],
            "the player on one"
        );
        let dropped = shrine("goto:13,10 wish:dagger drop:b goto:13,11");
        assert_eq!(
            halos_at(&dropped),
            [chapel[0], chapel[2]],
            "a dagger on one"
        );
    }
}
