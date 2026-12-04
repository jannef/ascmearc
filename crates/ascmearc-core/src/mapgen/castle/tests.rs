//! The castle generator (#2694; `mod.rs`, `site.rs`, `roles.rs`) on the showcase's test castle
//! (`campaigns/showcase/data/dungeons/castle.toml`, four floors of 120×48, the castle
//! strong-room named on the last): snapshots of floors 1, 2, and 4; one hall, one ward, a cycle,
//! and every room reached; each floor's way on under the next floor's way in, floors made in
//! either order, in towers a long walk apart; the site the same on every floor and draw; the
//! named vault in the plot; and every role within its depth band.

use super::site::{self, CastleSite, OUTER};
use crate::content::{Content, Generator, LevelTemplate, StairsDir};
use crate::geom::Pos;
use crate::magic::loot::Finder;
use crate::mapgen::graph::{Plan, Role};
use crate::mapgen::tests::describe;
use crate::mapgen::{generate, generate_measured};
use std::sync::{Arc, LazyLock};

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(crate::test_support::builtin);

const BRANCH: &str = "castle";
const FLOORS: u32 = 4;

fn floor(seed: u64, depth: u32) -> LevelTemplate {
    generate(
        &CONTENT,
        ("showcase", seed),
        &format!("{BRANCH}:{depth}"),
        None,
    )
    .expect("generates")
}

fn plan(seed: u64, depth: u32) -> Plan {
    let id = format!("{BRANCH}:{depth}");
    let (made, effort) = generate_measured(&CONTENT, ("showcase", seed), &id, Finder::NONE);
    made.expect("generates");
    effort.plan.expect("a castle keeps its plan")
}

fn site_of(seed: u64) -> CastleSite {
    let def = CONTENT.dungeon(BRANCH).expect("the test castle");
    site::castle_site(&CONTENT, seed, def).expect("a site")
}

fn stairs(level: &LevelTemplate, dir: StairsDir) -> Option<Pos> {
    (level.stairs.iter()).find(|s| s.dir == dir).map(|s| s.pos)
}

#[test]
fn snapshots_of_the_first_second_and_last_floor() {
    for depth in [1, 2, 4] {
        insta::assert_snapshot!(
            format!("castle_seed_1_depth_{depth}"),
            describe(&floor(1, depth))
        );
    }
}

#[test]
fn one_hall_one_ward_a_cycle_and_every_room_reached() {
    for seed in 1..=8 {
        for depth in 1..=FLOORS {
            let plan = plan(seed, depth);
            let named = |l: &str| {
                (plan.rooms.iter())
                    .filter(|r| r.label.as_deref() == Some(l))
                    .count()
            };
            assert_eq!(named("hall"), 1, "seed {seed} floor {depth}");
            assert_eq!(named("ward"), 1, "seed {seed} floor {depth}");
            let arrival = plan.find(Role::Arrival).expect("the arrival's room");
            let depths = plan.depths(arrival);
            assert!(
                depths.iter().all(|d| *d != u32::MAX),
                "seed {seed} floor {depth}: a room not reached"
            );
            // Joined, with as many pairs of rooms linked as rooms: a cycle.
            let mut pairs: Vec<(usize, usize)> = (plan.links.iter())
                .map(|l| (l.room.min(l.corridor), l.room.max(l.corridor)))
                .collect();
            pairs.sort_unstable();
            pairs.dedup();
            assert!(
                pairs.len() >= plan.rooms.len(),
                "seed {seed} floor {depth}: no cycle"
            );
            // The hall the largest room.
            let hall = plan
                .rooms
                .iter()
                .find(|r| r.label.as_deref() == Some("hall"));
            let most = plan.rooms.iter().map(|r| r.cells.len()).max();
            assert_eq!(
                hall.map(|r| r.cells.len()),
                most,
                "seed {seed} floor {depth}"
            );
        }
    }
}

#[test]
fn each_way_on_stands_under_the_next_way_in_whichever_floor_is_made_first() {
    for seed in 1..=6 {
        let down: Vec<LevelTemplate> = (1..=FLOORS).map(|d| floor(seed, d)).collect();
        let up: Vec<LevelTemplate> = (1..=FLOORS).rev().map(|d| floor(seed, d)).collect();
        for (a, b) in down.iter().zip(up.iter().rev()) {
            assert_eq!(a, b, "seed {seed}: {} made in either order", a.id);
        }
        let site = site_of(seed);
        for d in 1..FLOORS as usize {
            let on = stairs(&down[d - 1], StairsDir::Down).expect("a way on");
            let back = stairs(&down[d], StairsDir::Up).expect("a way back");
            assert_eq!(on, back, "seed {seed}: floor {d}'s way on");
            let towers = [stairs(&down[d - 1], StairsDir::Up), Some(on)]
                .map(|p| p.and_then(|p| site.tower_of_stair(p)));
            assert!(towers.iter().all(Option::is_some), "seed {seed}");
            assert_ne!(towers[0], towers[1], "seed {seed}: floor {d}");
            // The way on a long walk round the curtain: a third of the passage at least.
            let (a, b) = (towers[0].expect("in"), towers[1].expect("on"));
            assert!(
                site.walked(a, b) * 3 >= site.length,
                "seed {seed}: floor {d}'s way on {} cells from its way in, passage {}",
                site.walked(a, b),
                site.length
            );
        }
        assert_eq!(
            stairs(&down[3], StairsDir::Down),
            None,
            "the last floor leads on nowhere"
        );
        // Floor 1's way in is the gatehouse's.
        assert_eq!(
            stairs(&down[0], StairsDir::Up),
            Some(site.towers[0].stair),
            "seed {seed}"
        );
    }
}

#[test]
fn the_site_is_the_same_on_every_floor_and_draw() {
    for seed in 1..=4 {
        let site = site_of(seed);
        assert_eq!(site, site_of(seed), "seed {seed}");
        let floors: Vec<LevelTemplate> = (1..=FLOORS).map(|d| floor(seed, d)).collect();
        // The outer wall stands whole, the same on every floor.
        for (p, ring) in site.ring.iter() {
            if *ring != OUTER || site.tower_at[p] != site::NONE {
                continue;
            }
            for level in &floors {
                let t = level.terrain[p];
                assert!(
                    !CONTENT.terrain(t).walkable,
                    "seed {seed}: {} at {p}",
                    level.id
                );
            }
        }
        assert_eq!(site.walk.len(), FLOORS as usize + 1);
        assert_eq!(site.walk[0], 0, "the gatehouse first");
    }
    // Other seeds draw other castles.
    assert_ne!(site_of(1).ring, site_of(2).ring);
}

#[test]
fn the_named_vault_stands_in_the_plot() {
    for seed in 1..=6 {
        let site = site_of(seed);
        let plot = site.plot.expect("a plot for the strong-room");
        let level = floor(seed, FLOORS);
        let inside = |p: &Pos| {
            (plot.min.x..=plot.max.x).contains(&p.x) && (plot.min.y..=plot.max.y).contains(&p.y)
        };
        let held = level.chests.keys().filter(|p| inside(p)).count();
        assert_eq!(
            held, 4,
            "seed {seed}: the strong-room's four chests in the plot"
        );
    }
}

#[test]
fn every_role_stands_in_its_depth_band() {
    let def = CONTENT.dungeon(BRANCH).expect("the test castle");
    let Some(Generator::Castle(p)) = def.plan(1).map(|p| &p.generator) else {
        panic!("a castle floor");
    };
    let roles = &p.spec.roles;
    let mut given = 0;
    for seed in 1..=8 {
        for depth in 1..=FLOORS {
            let plan = plan(seed, depth);
            let role_of = |r: &crate::mapgen::graph::Room| {
                roles
                    .iter()
                    .find(|k| r.label.as_deref() == Some(k.id.as_str()))
            };
            let range = |r: &crate::mapgen::graph::Room| {
                r.role == Role::Room
                    && (r.label.as_deref() == Some("range") || role_of(r).is_some())
            };
            let deepest = (plan.rooms.iter().filter(|r| range(r)))
                .filter_map(|r| r.depth)
                .max()
                .unwrap_or(0)
                .max(1);
            for room in plan.rooms.iter().filter(|r| range(r)) {
                let Some(role) = role_of(room) else {
                    continue;
                };
                given += 1;
                let d = room.depth.expect("counted") * 100 / deepest;
                assert!(
                    (role.depth[0]..=role.depth[1]).contains(&d),
                    "seed {seed} floor {depth}: {} at {d} %",
                    role.id
                );
                assert!(room.cells.len() >= role.least, "seed {seed}: {}", role.id);
                // A role that needs a neighbour has a door to it.
                if let Some(what) = role.beside.as_deref() {
                    let i = plan.rooms.iter().position(|r| std::ptr::eq(r, room));
                    let i = i.expect("a room of the plan");
                    let next = (plan.links.iter())
                        .filter_map(|l| match (l.room == i, l.corridor == i) {
                            (true, _) => Some(l.corridor),
                            (_, true) => Some(l.room),
                            _ => None,
                        })
                        .any(|j| plan.rooms[j].label.as_deref() == Some(what));
                    assert!(
                        next,
                        "seed {seed} floor {depth}: {} not beside {what}",
                        role.id
                    );
                }
            }
        }
    }
    assert!(given > 100, "roles given: {given}");
}
