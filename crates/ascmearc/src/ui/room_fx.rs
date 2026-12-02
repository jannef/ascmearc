//! Rooms you can feel (docs/design/fx-eye-candy.md 4.16): a known special room whose effect
//! has a `glint` (a cold hall's frost) glints now and then on some of its bare floor, and one
//! with a `haze` (a hot room) wavers faintly. Written into the map grid after the map and its
//! cell effects are drawn (`ui/effects.rs::draw_cell_fx`).
//!
//! Perception only: `PerceptionView::room` names a room only once the player has been inside
//! it, and only cells the player sees take either. The glint is the water's (`water::glint`, in
//! the shader): the light on the cell times its strength, so a cell in the dark never glints.
//! The haze moves where glyphs are sampled; it lights nothing. The glint is off without glyph
//! animation (the table has no room entries then), the haze without distortion.

use crate::render::Effects;
use crate::render::anim::AnimTable;
use crate::render::console::CellFx;
use crate::render::grid::MapGrid;
use ascmearc_core::Pos;
use ascmearc_core::perception::{CellView, PerceptionView};

/// Writes the glint and the haze of the special rooms the player knows over the cells they see.
pub(super) fn draw(
    grid: &mut MapGrid,
    view: &PerceptionView<'_>,
    anims: &AnimTable,
    effects: &Effects,
) {
    let content = view.content();
    let (cols, rows) = (grid.console.cols() as i32, grid.console.rows() as i32);
    let origin = grid.level_origin;
    for y in 0..rows {
        for x in 0..cols {
            let p = Pos::new(origin.x + x, origin.y + y);
            let CellView::Visible(t) = view.cell(p) else {
                continue;
            };
            let Some(room) = view.room(p) else {
                continue;
            };
            let i = (y * cols + x) as usize;
            if room.haze > 0 && effects.distortion {
                let fx = grid.console.fx()[i];
                let haze = (u32::from(room.haze) * 255 / 100) as u8;
                grid.console.set_fx(
                    x,
                    y,
                    CellFx {
                        haze: fx.haze.max(haze),
                        ..fx
                    },
                );
            }
            // Bare floor only: plain ground (no feature, door, or stairs), not a glyph that
            // animates already, nor an object, a trap, or a chest.
            let bare = content.terrain(t).is_ground()
                && grid.console.anims()[i].entry == 0
                && view.objects(p).is_empty()
                && view.trap(p).is_none()
                && view.chest_at(p).is_none();
            if let Some(anim) = anims.room(room, p).filter(|_| bare) {
                grid.console.animate(x, y, anim);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::anim::ROOM_GLINT_ONE_IN;
    use crate::settings::{EffectSwitches as Switches, Palette};
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;
    use ascmearc_core::content::Content;
    use std::sync::Arc;

    /// Two lit rooms joined by a door: a cold hall on the left (the player in it) and a hot
    /// room on the right, which the player has not been inside.
    fn halls() -> World {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/halls.toml",
            "name = \"Halls\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             #################\n#.......#.......#\n#...@...+.......#\n#.......#.......#\n\
             #################\n'''\n\
             [[room]]\neffect = \"cold\"\narea = [1, 1, 7, 3]\n\
             [[room]]\neffect = \"hot\"\narea = [9, 1, 15, 3]\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/halls.toml",
            "name = \"Halls\"\nstart_level = \"halls\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        World::new(Arc::new(content), "halls", None).expect("scenario starts")
    }

    fn drawn(world: &World, switches: Switches) -> MapGrid {
        let view = world.perception();
        let anims = AnimTable::new(
            view.content(),
            |_| 0,
            switches.glyph_animation,
            Palette::Default,
        );
        let mut grid = MapGrid::default();
        grid.console
            .resize(view.width() as u32, view.height() as u32);
        draw(&mut grid, &view, &anims, &switches);
        grid
    }

    fn glinting(grid: &MapGrid, xs: std::ops::RangeInclusive<usize>) -> usize {
        let cols = grid.console.cols() as usize;
        (1..=3)
            .flat_map(|y| xs.clone().map(move |x| y * cols + x))
            .filter(|&i| grid.console.anims()[i].entry != 0)
            .count()
    }

    #[test]
    fn a_known_cold_hall_glints_on_some_of_its_floor() {
        let world = halls();
        let grid = drawn(&world, Switches::ALL_ON);
        let n = glinting(&grid, 1..=7);
        // 21 floor cells (the player's among them: still floor under the free glyph), about one
        // in `ROOM_GLINT_ONE_IN` picked by its position.
        let about = 21 / ROOM_GLINT_ONE_IN as usize;
        assert!(n > 0 && n.abs_diff(about) <= 4, "{n} of 21 glint");
        // No haze in the cold.
        assert!(grid.console.fx().iter().all(|fx| fx.haze == 0));
        // Without glyph animation, nothing glints.
        let still = Switches {
            glyph_animation: false,
            ..Switches::ALL_ON
        };
        assert_eq!(glinting(&drawn(&world, still), 1..=7), 0);
    }

    #[test]
    fn features_in_a_cold_hall_never_glint() {
        // The cold hall's two bottom rows are open doors (a feature: walkable and open, but
        // no bare floor), one of which the position picks for a glint were it floor.
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/frost.toml",
            "name = \"Frost\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             #########\n#...@...#\n#DDDDDDD#\n#DDDDDDD#\n#########\n'''\n\
             [[room]]\neffect = \"cold\"\narea = [1, 1, 7, 3]\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"D\" = \"door_open\"\n",
        );
        files.insert(
            "scenarios/frost.toml",
            "name = \"Frost\"\nstart_level = \"frost\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let world = World::new(Arc::new(content), "frost", None).expect("scenario starts");
        let cold = world.content().room_effects().id("cold").expect("cold");
        let anims = AnimTable::new(world.content(), |_| 0, true, Palette::Default);
        let picked = (2..=3)
            .flat_map(|y| (1..=7).map(move |x| Pos::new(x, y)))
            .any(|p| anims.room(world.content().room_effect(cold), p).is_some());
        assert!(picked, "some door would glint were it bare floor");
        let grid = drawn(&world, Switches::ALL_ON);
        let cols = grid.console.cols() as usize;
        let lit = (2..=3)
            .flat_map(|y| (1..=7).map(move |x| y * cols + x))
            .filter(|&i| grid.console.anims()[i].entry != 0)
            .count();
        assert_eq!(lit, 0, "a door never glints");
    }

    #[test]
    fn a_hot_room_wavers_once_the_player_has_been_inside() {
        let mut world = halls();
        let cols = world.perception().width() as usize;
        let haze_at = |grid: &MapGrid, x: usize, y: usize| grid.console.fx()[y * cols + x].haze;
        // Seen through the open door, but never entered: not known, so still.
        for action in parse_actions("move:E*3 open:E").expect("actions") {
            world.apply(&action);
        }
        let grid = drawn(&world, Switches::ALL_ON);
        assert!(world.perception().is_visible(Pos::new(10, 2)));
        assert_eq!(haze_at(&grid, 10, 2), 0);
        // Inside it, its seen cells waver at the data's strength; it has no glint.
        for action in parse_actions("move:E*3").expect("actions") {
            world.apply(&action);
        }
        let grid = drawn(&world, Switches::ALL_ON);
        let hot = world.content().room_effects().id("hot").expect("hot");
        let want = world.content().room_effect(hot).haze;
        assert!(want > 0);
        assert_eq!(
            u32::from(haze_at(&grid, 12, 2)),
            u32::from(want) * 255 / 100
        );
        assert_eq!(glinting(&grid, 9..=15), 0);
        // Without distortion, no haze.
        let calm = Switches {
            distortion: false,
            ..Switches::ALL_ON
        };
        assert_eq!(haze_at(&drawn(&world, calm), 12, 2), 0);
    }
}
