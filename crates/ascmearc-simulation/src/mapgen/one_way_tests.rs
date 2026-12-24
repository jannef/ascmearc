//! Floors of caves that are `one_way` (Ūtgang and the Skeul Hir): a single route between stairs
//! far apart.

use super::floors_tests::swept;
use super::tests::describe_in;
use super::*;
use crate::test_support::{CONTENT, any_way};
use ascmearc_floors::search::{pieces, walks};

fn floor(id: &str, seed: u64) -> LevelTemplate {
    generate(&CONTENT, ("ascmearc", seed), id, None).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// The most rock a floor rings round that is a pillar and no second route.
pub(super) const PILLAR: usize = 4;

fn size(level: &LevelTemplate) -> (i32, i32) {
    (level.terrain.width(), level.terrain.height())
}

#[test]
fn one_way_snapshots() {
    for id in ["utgang:1", "skeul_hir:1"] {
        let name = id.replace(':', "_");
        insta::assert_snapshot!(name, describe_in(&CONTENT, &floor(id, 1)));
    }
}

/// The Skeul Hir: one floor between Lytelscræf 2, by a portal hidden where a `<` would stand, and
/// Gimmwīc, with the stair-cutters' waystation on it every time (its statue's named place), and
/// rich: two chests at least (the waystation's and the floor's, or a mimic in its place).
#[test]
fn the_skeul_hir_always_keeps_its_waystation() {
    for seed in 0..12 {
        let level = floor("skeul_hir:1", seed);
        let ways: Vec<_> = (level.stairs.iter())
            .map(|s| (s.dir, s.to.as_deref()))
            .collect();
        assert_eq!(ways, [(StairsDir::Down, Some("gimmwic"))], "seed {seed}");
        let up = level.player_start.expect("an arrival");
        assert_eq!(level.hidden[&up].to.as_deref(), Some("lytelscraef:2"));
        let jacca = (level.places.values()).filter(|p| p.name == "Jacca's stone");
        assert_eq!(jacca.count(), 1, "seed {seed}: the waystation, once");
        // A floor's chest may be a mimic standing in for it, carrying what it would have held.
        let mimics = (level.creatures.iter())
            .filter(|c| CONTENT.creature(c.creature).id.starts_with("mimic_"))
            .count();
        assert!(
            level.chests.len() + mimics >= 2,
            "seed {seed}: {} chests, {mimics} mimics",
            level.chests.len()
        );
        assert_eq!(
            level.secrets.len(),
            1,
            "seed {seed}: the cache's door, and no other"
        );
    }
}

/// Steps from `from` over every way but `blocked`, as the player walks; `u32::MAX` where unreached.
fn steps(level: &LevelTemplate, from: Pos, blocked: Option<Pos>) -> Grid<u32> {
    let (w, h) = size(level);
    walks(w, h, [from], |p| Some(p) != blocked && any_way(level, p))
}

/// The sizes of the holes: the pieces of `rock` a floor of `size` rings round, which no 4-way step
/// joins to the map's edge (a king's move of floor stops it too, as the player walks it). A second
/// route between two places is a ring of floor round a hole as large as the rock between them; a
/// pillar is a small one.
pub(super) fn holes_of((w, h): (i32, i32), rock: impl Fn(Pos) -> bool) -> Vec<usize> {
    let edge = |p: &Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    (pieces(w, h, rock, &CARDINALS).iter())
        .filter(|hole| !hole.iter().any(edge))
        .map(Vec::len)
        .collect()
}

/// The [`holes_of`] the way from `up` to `down` alone: every side piece that hangs off one cell (a
/// vault behind its door, a pocket behind a squeeze), whose loss leaves the stairs joined but cuts
/// the piece off, counts as rock. A vault may ring round its own pillars; the way may not.
pub(super) fn way_holes(level: &LevelTemplate, (up, down): (Pos, Pos)) -> Vec<usize> {
    let reach = steps(level, up, None);
    let mut side = BTreeSet::new();
    let cells = (reach.iter()).filter(|(c, d)| **d != u32::MAX && *c != up && *c != down);
    for (c, _) in cells {
        let without = steps(level, up, Some(c));
        if without[down] != u32::MAX {
            let cut = |p: &Pos| without[*p] == u32::MAX && *p != c && reach[*p] != u32::MAX;
            side.extend(without.iter().map(|(p, _)| p).filter(cut));
        }
    }
    holes_of(size(level), |p| !any_way(level, p) || side.contains(&p))
}

/// Its stairs lie more than half the width apart, as the crow flies and on foot, and the way
/// between them rings round no rock but a pillar (a vault hangs off its one door, so what it holds
/// is no second route).
#[test]
fn a_one_way_floor_is_one_route_between_far_stairs() {
    for f in swept("utgang").chain(swept("skeul_hir")) {
        let at = format!("{} seed {}", f.level.id, f.seed);
        let (up, down) = (f.level.player_start, f.stair(StairsDir::Down));
        let (Some(up), Some(down)) = (up, down) else {
            continue;
        };
        let w = f.level.terrain.width();
        assert!((up.x - down.x).abs() * 2 > w, "{at}: {up} and {down}");
        let walk = steps(&f.level, up, None)[down];
        assert!(walk as i32 * 2 > w, "{at}: {walk} steps");
        let most = way_holes(&f.level, (up, down))
            .into_iter()
            .max()
            .unwrap_or(0);
        assert!(
            most <= PILLAR,
            "{at}: a hole of {most}\n{}",
            ascii(&f.level, &CONTENT)
        );
    }
}
