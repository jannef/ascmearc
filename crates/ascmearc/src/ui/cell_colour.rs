//! A cell's colours the map composer ([`super::compose`]) works out from what the snapshot tells
//! of it: its background fully lit, and a deciduous plant's colour of the hour.

use ascmearc_simulation::Pos;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{Content, Seasons, TerrainId};
use ascmearc_simulation::leaves::Leaf;
use ascmearc_simulation::perception::{CellView, PerceptionView};

/// The wall a solid feature at `p` showing `terrain` (a wall torch) is set in, among the walls
/// beside it the player sees or remembers (`ground::wall_beside`): it takes that wall's
/// background ([`bg`]) and is lit as that wall is. `None` for any other terrain, or with no such
/// wall known.
pub(crate) fn wall_of(view: &PerceptionView<'_>, p: Pos, terrain: TerrainId) -> Option<TerrainId> {
    let known = |q| match view.cell(q) {
        CellView::Visible(t) | CellView::Remembered(t) => Some(t),
        CellView::Unknown => None,
    };
    ascmearc_simulation::ground::wall_beside(view.content(), terrain, p, known)
}

/// The background of a cell showing `terrain`, fully lit: that of the `wall` it is set in
/// ([`wall_of`]), else under a feature that of the `ground` it stands on
/// (`PerceptionView::ground`; its default where none is known), else its own.
pub(super) fn bg(
    content: &Content,
    terrain: TerrainId,
    ground: Option<TerrainId>,
    wall: Option<TerrainId>,
) -> Rgb {
    content.terrain(shown(content, terrain, ground, wall)).bg
}

/// The terrain whose ground a cell shows, its background ([`bg`]) and its noise.
pub(super) fn shown(
    content: &Content,
    terrain: TerrainId,
    ground: Option<TerrainId>,
    wall: Option<TerrainId>,
) -> TerrainId {
    wall.unwrap_or_else(|| ascmearc_simulation::ground::over(content, terrain, ground))
}

/// The colour of plant `t` of `year` whose prototype's leaves are at `leaf`
/// (`PerceptionView::leaf`): its phase's colours and then the next phase's first, lerped evenly
/// by its progress (the last phase leads to the first). `None` where `t` is not that phase's
/// terrain: a plant remembered in another phase keeps its terrain's colour.
pub(super) fn leaf_colour(year: &Seasons, t: TerrainId, leaf: Leaf) -> Option<Rgb> {
    if year.look(leaf.phase) != t {
        return None;
    }
    let k = leaf.phase as usize;
    let next = year.stops[(k + 1) % year.stops.len()][0];
    let stops: Vec<Rgb> = year.stops[k].iter().copied().chain([next]).collect();
    let along = u32::from(leaf.progress.min(999)) * (stops.len() - 1) as u32;
    let (i, into) = ((along / 1000) as usize, along % 1000);
    let (a, b) = (stops[i], stops[i + 1]);
    let mix = |x: u8, y: u8| {
        let (x, y) = (i32::from(x), i32::from(y));
        (x + (y - x) * into as i32 / 1000) as u8
    };
    Some(Rgb::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::leaves::Phase;

    #[test]
    fn a_cell_s_background_is_its_wall_s_else_its_ground_s_else_its_own() {
        let content = ascmearc_assets::content().expect("content");
        let id = |name: &str| content.terrain_id(name).expect("a terrain");
        let own = |name: &str| content.terrain(id(name)).bg;
        let (planks, timber) = (Some(id("plank_floor")), Some(id("timber_wall")));
        assert_eq!(bg(&content, id("altar"), planks, None), own("plank_floor"));
        // With no ground known, its default's whole look, the noise with the colour (#4158).
        assert_eq!(shown(&content, id("tree"), None, None), id("grass"));
        let torch = id("wall_sconce");
        assert_eq!(bg(&content, torch, planks, timber), own("timber_wall"));
        // A terrain that stands on no ground (a shut door) keeps its own.
        let shut = id("door_closed");
        assert_eq!(bg(&content, shut, planks, None), own("door_closed"));
    }

    #[test]
    fn a_plant_s_colour_moves_through_its_phase_to_the_next_one_s() {
        let grey = Rgb::new(100, 100, 100);
        let green = Rgb::new(0, 200, 0);
        let (yellow, orange, red) = (
            Rgb::new(240, 200, 0),
            Rgb::new(240, 120, 0),
            Rgb::new(240, 40, 0),
        );
        let brown = Rgb::new(120, 80, 40);
        let one = |c: Rgb| vec![c];
        let year = Seasons {
            own: TerrainId(0),
            phases: [0, 0, 0, 0, 0, 0, 1].map(TerrainId),
            stops: [
                one(grey),
                one(grey),
                one(green),
                one(green),
                one(green),
                vec![yellow, orange, red],
                one(brown),
            ],
        };
        let at = |phase, progress| {
            let t = year.look(phase);
            leaf_colour(&year, t, Leaf { phase, progress }).expect("its phase's terrain")
        };
        // Each phase begins at its first colour.
        assert_eq!(at(Phase::Ruska, 0), yellow);
        assert_eq!(at(Phase::Thinning, 0), brown);
        // The ruska's three colours and the half-bare brown split it in thirds: a third in, orange.
        assert_eq!(at(Phase::Ruska, 334), orange);
        // Summer, half through (the first cold), halfway to the ruska's yellow.
        assert_eq!(at(Phase::Summer, 500), Rgb::new(120, 200, 0));
        // The half-bare brown, at its end, all but the bare grey; the year goes round.
        let end = at(Phase::Thinning, 999);
        let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(
            near(end.r, 100) && near(end.g, 100) && near(end.b, 100),
            "{end:?}"
        );
        // A plant remembered in another phase than its prototype's keeps its own colour.
        let thinning = Leaf {
            phase: Phase::Thinning,
            progress: 0,
        };
        assert_eq!(leaf_colour(&year, TerrainId(0), thinning), None);
    }
}
