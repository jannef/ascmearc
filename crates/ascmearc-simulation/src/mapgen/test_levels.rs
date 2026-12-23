//! What the map tests read off a generated level, named from `crate::test_support`: they live
//! here because they reach what only `mapgen` sees.

use super::*;
use crate::content::Turn;
use ascmearc_floors::search;

/// The cells of `level` the player walks to from `from` ([`search::reach`]: 8 ways, a diagonal
/// between two walls too), over the cells that are a `way`: a test says itself whether a door, a
/// secret, or water is one ([`open_ground`], [`any_way`]).
pub(crate) fn walked(level: &LevelTemplate, from: Pos, way: impl Fn(Pos) -> bool) -> Grid<bool> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    search::reach(w, h, [from], way)
}

/// Whether `p` of `level` is ground the player walks on as it is, no door opened.
pub(crate) fn open_ground(level: &LevelTemplate, p: Pos) -> bool {
    (level.terrain.get(p)).is_some_and(|t| crate::test_support::CONTENT.terrain(*t).walkable)
}

/// Whether `p` of `level` is a way to a player who opens every door, a locked one too, and finds
/// every secret one: never deep water.
pub(crate) fn any_way(level: &LevelTemplate, p: Pos) -> bool {
    let content = &crate::test_support::CONTENT;
    level.secrets.contains_key(&p)
        || (level.terrain.get(p)).is_some_and(|t| content.terrain(*t).is_way())
}

/// Every way `vault` lies stamped on `level`: its top-left corner and its turn. Its terrain is
/// read as it was laid: open ground (`void`) stamps nothing, and shallows the floor graded deeper
/// (`shallows.rs`) are still its `shallow_water`.
pub(crate) fn stamps(level: &LevelTemplate, vault: &Vault) -> Vec<(Pos, Turn)> {
    let void = crate::test_support::CONTENT.terrain_id("void");
    let (lw, lh) = (level.terrain.width(), level.terrain.height());
    let mut found = Vec::new();
    for turn in Turn::ALL {
        let turned = vault.turned(turn);
        let v = &turned.template.terrain;
        for y in 0..=lh - v.height() {
            for x in 0..=lw - v.width() {
                let same = v.iter().all(|(p, t)| {
                    let here = level.terrain.get(Pos::new(x + p.x, y + p.y));
                    Some(*t) == void || here.map(|h| shallows::laid(*h)) == Some(*t)
                });
                if same {
                    found.push((Pos::new(x, y), turn));
                }
            }
        }
    }
    found
}
