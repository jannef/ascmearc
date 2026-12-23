//! Floors of caves that are `one_way` (Ūtgang and the Skeul Hir): connected, a single route
//! between stairs far apart, their vaults too.

use super::tests::describe_in;
use super::*;
use crate::test_support::CONTENT;
use proptest::prelude::*;
use std::collections::VecDeque;

fn floor(id: &str, seed: u64) -> LevelTemplate {
    generate(&CONTENT, ("ascmearc", seed), id, None).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// Walkable, a door, or a secret door (a vault's cache behind one is reached).
fn walkable(level: &LevelTemplate, p: Pos) -> bool {
    level.secrets.contains_key(&p)
        || level.terrain.get(p).is_some_and(|t| {
            let def = CONTENT.terrain(*t);
            def.walkable || def.is_closed_door()
        })
}

/// Steps from `from` over walkable cells but `blocked`, 8-way as the player walks; `u32::MAX`
/// where unreached.
fn steps(level: &LevelTemplate, from: Pos, blocked: Option<Pos>) -> Grid<u32> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let mut dist = Grid::new(w, h, u32::MAX);
    dist[from] = 0;
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for d in Dir::ALL {
            let q = p.step(d);
            if Some(q) != blocked && walkable(level, q) && dist[q] == u32::MAX {
                dist[q] = dist[p] + 1;
                queue.push_back(q);
            }
        }
    }
    dist
}

fn stairs_at(level: &LevelTemplate, dir: StairsDir) -> Option<Pos> {
    (level.stairs.iter()).find(|s| s.dir == dir).map(|s| s.pos)
}

fn stairs(level: &LevelTemplate, dir: StairsDir) -> Pos {
    stairs_at(level, dir).expect("stairs")
}

/// Every walkable cell, and the stairs down if any, are reached from the up stairs; but a
/// special room's, which may be a sealed box with no way in but its breach (`treasury.rs`).
fn connected(level: &LevelTemplate) -> Result<(), TestCaseError> {
    let dist = steps(level, stairs(level, StairsDir::Up), None);
    for (p, _) in level.terrain.iter() {
        if walkable(level, p) && !level.rooms.iter().any(|r| r.contains(p)) {
            prop_assert!(dist[p] != u32::MAX, "{}: {p} cut off", level.id);
        }
    }
    if let Some(down) = stairs_at(level, StairsDir::Down) {
        prop_assert!(dist[down] != u32::MAX, "{}: no way down", level.id);
    }
    Ok(())
}

/// The [`holes_of`] the way between the stairs alone: every side piece that hangs off one cell (a
/// vault behind its door, a pocket behind a squeeze), whose loss leaves the stairs joined but
/// cuts the piece off, counts as rock. A vault may ring round its own pillars; the way may not.
fn way_holes(level: &LevelTemplate) -> Vec<usize> {
    let (up, down) = (stairs(level, StairsDir::Up), stairs(level, StairsDir::Down));
    let reach = steps(level, up, None);
    let mut side = Grid::new(level.terrain.width(), level.terrain.height(), false);
    for (c, _) in level.terrain.iter() {
        if c == up || c == down || reach[c] == u32::MAX {
            continue;
        }
        let without = steps(level, up, Some(c));
        if without[down] == u32::MAX {
            continue;
        }
        for (p, d) in without.iter() {
            if *d == u32::MAX && p != c && reach[p] != u32::MAX {
                side[p] = true;
            }
        }
    }
    holes_of(size(level), |p| {
        !walkable(level, p) || side.get(p) == Some(&true)
    })
}

/// The most rock a floor rings round that is a pillar and no second route.
pub(super) const PILLAR: usize = 4;

fn size(level: &LevelTemplate) -> (i32, i32) {
    (level.terrain.width(), level.terrain.height())
}

/// The sizes of the holes: the pieces of `rock` a floor of `size` rings round, which a 4-way flood
/// of rock from beyond the map's edge never reaches (a king's move of floor stops it too, as the
/// player walks it). A second route between two places is a ring of floor round a hole as large as
/// the rock between them; a pillar is a small one.
pub(super) fn holes_of((w, h): (i32, i32), rock: impl Fn(Pos) -> bool) -> Vec<usize> {
    let mut seen = Grid::new(w, h, false);
    let fill = |seen: &mut Grid<bool>, start: Pos| {
        seen[start] = true;
        let mut queue = VecDeque::from([start]);
        let mut size = 0;
        while let Some(p) = queue.pop_front() {
            size += 1;
            for d in CARDINALS {
                let q = p.step(d);
                if seen.get(q) == Some(&false) && rock(q) {
                    seen[q] = true;
                    queue.push_back(q);
                }
            }
        }
        size
    };
    // Rock on the edge is outside; the edge is all rock.
    for p in (0..h).flat_map(|y| (0..w).map(move |x| Pos::new(x, y))) {
        let edge = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
        if edge && !seen[p] && rock(p) {
            fill(&mut seen, p);
        }
    }
    let mut sizes = Vec::new();
    for p in (0..h).flat_map(|y| (0..w).map(move |x| Pos::new(x, y))) {
        if !seen[p] && rock(p) {
            sizes.push(fill(&mut seen, p));
        }
    }
    sizes
}

#[test]
fn one_way_snapshots() {
    for id in ["utgang:1", "skeul_hir:1"] {
        let name = id.replace(':', "_");
        insta::assert_snapshot!(name, describe_in(&CONTENT, &floor(id, 1)));
    }
}

/// The Skeul Hir: one floor between Lytelscræf 2 and Gimmwīc, whichever way it is
/// entered, with the stair-cutters' waystation on it every time (its statue's named place), and
/// rich: two chests at least (the waystation's and the floor's, or a mimic in its place) and its random vaults' finds.
#[test]
fn the_skeul_hir_always_keeps_its_waystation() {
    for seed in 0..12 {
        let level = floor("skeul_hir:1", seed);
        let ways: Vec<_> = (level.stairs.iter())
            .map(|s| (s.dir, s.to.as_deref()))
            .collect();
        assert_eq!(
            ways,
            [
                (StairsDir::Up, Some("lytelscraef:2")),
                (StairsDir::Down, Some("gimmwic"))
            ],
            "seed {seed}"
        );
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// One route: connected, its stairs more than half the width apart, as the crow flies and on
    /// foot, and its way between them rings round no rock but a pillar (a vault hangs off its one
    /// door, so what it holds is no second route).
    #[test]
    fn a_one_way_floor_is_one_route_between_far_stairs(seed: u64) {
        for id in ["utgang:1", "utgang:3", "skeul_hir:1"] {
            let level = floor(id, seed);
            connected(&level)?;
            let w = level.terrain.width();
            let (up, down) = (stairs(&level, StairsDir::Up), stairs(&level, StairsDir::Down));
            prop_assert!((up.x - down.x).abs() * 2 > w, "{}: {up} and {down}", id);
            let walk = steps(&level, up, None)[down];
            prop_assert!(walk as i32 * 2 > w, "{}: {walk} steps", id);
            let most = way_holes(&level).into_iter().max().unwrap_or(0);
            prop_assert!(most <= PILLAR, "{}: a hole of {most}\n{}", id, ascii(&level, &CONTENT));
        }
    }
}
