use super::*;
use crate::chunk::Chunk;
use crate::content::{LevelKind, LevelTemplate};
use crate::mapgen::one_way_tests::{PILLAR, way_holes};
use crate::mapgen::{Shape, terrain};
use crate::test_support::{CONTENT, any_way};
use ascmearc_floors::search::reach;

/// Place `id` in the rock of its chunk as open ground, its passage carved and its slab, if it
/// keeps one, `open`; with the chunk and the cell the player arrives on.
fn carved(plan: &Plan, seed: u64, (id, open): (&str, bool)) -> (LevelTemplate, Chunk, Pos) {
    let place = CONTENT.world_of("ascmearc").expect("a world");
    let place = place.place(id).expect("placed");
    let mut made = match CONTENT.level(id) {
        Some(level) => Terrain::local(seed, level.clone(), Vec::new()),
        None => terrain(&CONTENT, ("ascmearc", seed), id, None, Shape::default()).expect("made"),
    };
    let tunnel = super::open(&CONTENT, &mut made, (plan, place))
        .unwrap_or_else(|e| panic!("{id} seed {seed}: {e}"));
    let pal = Palette::resolve(&CONTENT).expect("its terrain");
    let mut cells = Grid::new(CHUNK, CHUNK, pal.void);
    let (chunk, level) = (place.chunk(), made.template());
    let within = |x: i32, y: i32| Pos::new(x - chunk.origin().x, y - chunk.origin().y);
    for (p, _) in level.terrain.iter() {
        let slab = open && level.hidden.contains_key(&p);
        if slab || any_way(level, p) {
            cells.set(within(place.cells.x + p.x, place.cells.y + p.y), pal.floor);
        }
    }
    for p in tunnel {
        cells.set(within(p.x, p.y), pal.floor);
    }
    let up = level.player_start.expect("an arrival");
    let up = within(place.cells.x + up.x, place.cells.y + up.y);
    let chunked = LevelTemplate::bare(&CONTENT, id, LevelKind::Dungeon, cells);
    (chunked, chunk, up)
}

/// The two halves of every passage of the Ascmearc, each made alone from the plan and its own map,
/// meet at the line: from where the player arrives in the one place, they walk to the other's. A
/// hand-made place's way in stays shut until its slab opens.
#[test]
fn the_halves_of_a_passage_meet_at_the_line() {
    for seed in 0..8 {
        let plan = Plan::of_run(&CONTENT, "ascmearc", seed).expect("a world");
        assert_eq!(plan.passages.len(), 2);
        for passage in &plan.passages {
            let (a, b) = (&passage.places.0, &passage.places.1);
            let walked = |open: bool| {
                let halves = [a, b].map(|id| carved(&plan, seed, (id, open)));
                let at = halves.each_ref().map(|(_, c, _)| c.origin());
                let corner = Pos::new(at[0].x.min(at[1].x), at[0].y.min(at[1].y));
                let within =
                    |i: usize, p: Pos| Pos::new(p.x + at[i].x - corner.x, p.y + at[i].y - corner.y);
                let mut both = Grid::new(2 * CHUNK, 2 * CHUNK, false);
                for (i, (half, _, _)) in halves.iter().enumerate() {
                    for (p, _) in half.terrain.iter() {
                        both.set(within(i, p), any_way(half, p));
                    }
                }
                let from = within(0, halves[0].2);
                reach(2 * CHUNK, 2 * CHUNK, [from], |p| both.get(p) == Some(&true))
                    [within(1, halves[1].2)]
            };
            assert!(walked(true), "{a} to {b}, seed {seed}");
            let slab = [a, b].iter().any(|id| CONTENT.level(id).is_some());
            assert_eq!(walked(false), !slab, "{a} to {b}, seed {seed}: shut");
        }
    }
}

/// Where nothing lets it round, the tunnel breaks through: no place is cut off.
#[test]
fn a_tunnel_breaks_through_what_closes_the_floor_in() {
    let (plan, id) = (Plan::of_run(&CONTENT, "ascmearc", 0), "skeul_hir:1");
    let place = CONTENT.world_of("ascmearc").and_then(|w| w.place(id));
    let mut made = terrain(&CONTENT, ("ascmearc", 0), id, None, Shape::default()).expect("made");
    let lamp = Palette::resolve(&CONTENT).expect("its lights").lamp;
    let (w, h) = (
        place.expect("placed").cells.w,
        place.expect("placed").cells.h,
    );
    let edge = |p: &Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    let (level, _) = made.parts();
    for (p, _) in level.terrain.iter().filter(|(p, _)| edge(p)) {
        level.lights.insert(p, lamp);
    }
    let at = (&plan.expect("a world"), place.expect("placed"));
    super::open(&CONTENT, &mut made, at).expect("a way");
    let level = made.template();
    let up = level.player_start.expect("an arrival");
    let walked = reach(w, h, [up], |p| any_way(level, p));
    assert!(walked.iter().any(|(p, on)| *on && edge(&p)));
}

/// A tunnel into a floor of one way is the end of that way: no second route past any of it, and no
/// short cut to it from nearer the arrival than the staircase it replaces.
#[test]
fn a_tunnel_opens_no_second_route() {
    for seed in 0..4 {
        let plan = Plan::of_run(&CONTENT, "ascmearc", seed).expect("a world");
        for (id, line, to) in (plan.passages.iter())
            .flat_map(|p| {
                [
                    (&p.places.0, p.cells.0, &p.places.1),
                    (&p.places.1, p.cells.1, &p.places.0),
                ]
            })
            .filter(|(id, ..)| ["utgang:3", "skeul_hir:1"].contains(&id.as_str()))
        {
            let (level, chunk, up) = carved(&plan, seed, (id, false));
            let line = Pos::new(line.x - chunk.origin().x, line.y - chunk.origin().y);
            let most = way_holes(&level, (up, line)).into_iter().max();
            assert!(most.unwrap_or(0) <= PILLAR, "{id} seed {seed}: {most:?}");

            let made = terrain(&CONTENT, ("ascmearc", seed), id, None, Shape::default());
            let made = made.expect("made");
            let (old, ways) = (made.template(), made.template().ways(&CONTENT));
            let (w, h) = (old.terrain.width(), old.terrain.height());
            let start = old.player_start.expect("an arrival");
            let walk = distances(w, h, [start], |p| ways.unlocked(p));
            let stair = (old.stairs.iter()).find(|s| s.to.as_deref() == Some(to));
            let least = walk[stair.expect("a staircase").pos];
            // The tunnel's last cell may touch one two steps nearer than the one it joins.
            let near = |p: Pos| {
                let on_map = Pos::new(p.x - up.x + start.x, p.y - up.y + start.y);
                let far = ways.passable(on_map) && walk[on_map].saturating_add(2) >= least;
                any_way(&level, p) && !far
            };
            let short = reach(CHUNK, CHUNK, [up], near)[line];
            assert!(!short, "{id} seed {seed}: a short cut");
        }
    }
}
