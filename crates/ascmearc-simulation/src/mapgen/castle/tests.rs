//! The castle generator (`mod.rs`, `site.rs`, `roles.rs`) on the showcase's test castle
//! (`campaigns/showcase/data/dungeons/castle.toml`, four floors of 120×48, the castle
//! strong-room named on the last): snapshots of floors 1, 2, and 4; one hall, one ward, and a
//! cycle; each floor's way on under the next floor's way in, in towers a long walk apart; the
//! outer wall whole; the named vault in the plot; and every role within its depth band.

use super::site::{self, CastleSite, OUTER};
use crate::content::{Generator, LevelTemplate, StairsDir};
use crate::geom::Pos;
use crate::mapgen::floors_tests::{Made, swept};
use crate::mapgen::generate;
use crate::mapgen::graph::{Plan, Role, Room};
use crate::mapgen::tests::describe;
use crate::test_support::{CONTENT, stamps};
use std::collections::BTreeSet;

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

fn site_of(seed: u64) -> CastleSite {
    let def = CONTENT.dungeon(BRANCH).expect("the test castle");
    site::castle_site(&CONTENT, seed, def).expect("a site")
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

/// The plan `f` was built by.
fn plan(f: &Made) -> &Plan {
    f.effort.plan.as_ref().expect("a castle keeps its plan")
}

fn labelled<'a>(plan: &'a Plan, label: &str) -> Vec<&'a Room> {
    (plan.rooms.iter())
        .filter(|r| r.label.as_deref() == Some(label))
        .collect()
}

#[test]
fn every_floor_has_one_ward_and_one_hall_its_largest_room() {
    for f in swept(BRANCH) {
        let plan = plan(f);
        let at = format!("{} seed {}", f.level.id, f.seed);
        assert_eq!(labelled(plan, "ward").len(), 1, "{at}");
        let [hall] = labelled(plan, "hall")[..] else {
            panic!("{at}: not one hall");
        };
        let most = plan.rooms.iter().map(|r| r.cells.len()).max();
        assert_eq!(Some(hall.cells.len()), most, "{at}");
    }
}

/// Every room is joined to the arrival's, and as many pairs of rooms are linked as there are
/// rooms: there is a way round.
#[test]
fn every_floor_s_rooms_are_joined_in_a_cycle() {
    for f in swept(BRANCH) {
        let plan = plan(f);
        let arrival = plan.find(Role::Arrival).expect("the arrival's room");
        let joined = plan.depths(arrival).iter().all(|d| *d != u32::MAX);
        let pairs: BTreeSet<_> = (plan.links.iter())
            .map(|l| (l.room.min(l.corridor), l.room.max(l.corridor)))
            .collect();
        let round = pairs.len() >= plan.rooms.len();
        assert!(joined && round, "{} seed {}", f.level.id, f.seed);
    }
}

/// Floor 1 is entered at the gatehouse; each floor's way on stands in another tower, a third of
/// the passage round the curtain away at least, on the cell of the next floor's way in; and the
/// last floor leads nowhere.
#[test]
fn each_way_on_stands_under_the_next_way_in_a_long_walk_round() {
    for seed in 0..4 {
        let site = site_of(seed);
        let floors: Vec<&Made> = swept(BRANCH).filter(|f| f.seed == seed).collect();
        let mut way_in = Some(site.towers[0].stair);
        for f in floors {
            let at = format!("{} seed {seed}", f.level.id);
            assert_eq!(f.stair(StairsDir::Up), way_in, "{at}");
            let on = f.stair(StairsDir::Down);
            assert_eq!(on.is_some(), f.depth < FLOORS, "{at}");
            if let (Some(back), Some(on)) = (way_in, on) {
                let tower = |p| site.tower_of_stair(p).expect("in a tower");
                let walk = site.walked(tower(back), tower(on));
                assert!(walk * 3 >= site.length, "{at}: {walk} of {}", site.length);
            }
            way_in = on;
        }
    }
}

/// The outer wall stands whole, the site's own on every floor.
#[test]
fn the_outer_wall_is_the_site_s_on_every_floor() {
    for f in swept(BRANCH) {
        let site = site_of(f.seed);
        let wall = (site.ring.iter())
            .filter(|(p, ring)| **ring == OUTER && site.tower_at[*p] == site::NONE);
        for (p, _) in wall {
            let solid = !CONTENT.terrain(f.level.terrain[p]).walkable;
            assert!(solid, "{} seed {}: {p}", f.level.id, f.seed);
        }
    }
}

#[test]
fn another_seed_draws_another_castle() {
    assert_ne!(site_of(1).ring, site_of(2).ring);
}

#[test]
fn the_named_vault_stands_in_the_plot() {
    let v = CONTENT.vault("castle_strongroom").expect("the strong-room");
    for f in swept(BRANCH).filter(|f| f.depth == FLOORS) {
        let plot = site_of(f.seed).plot.expect("a plot for the strong-room");
        let (at, turn) = *stamps(&f.level, v).first().expect("it stands");
        let v = v.turned(turn);
        let end = Pos::new(at.x + v.width() - 1, at.y + v.height() - 1);
        let held = |p: Pos| {
            (plot.min.x..=plot.max.x).contains(&p.x) && (plot.min.y..=plot.max.y).contains(&p.y)
        };
        assert!(held(at) && held(end), "seed {}: {at}", f.seed);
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
    for f in swept(BRANCH) {
        let plan = plan(f);
        let at = format!("{} seed {}", f.level.id, f.seed);
        let role_of = |r: &Room| {
            roles
                .iter()
                .find(|k| r.label.as_deref() == Some(k.id.as_str()))
        };
        let range = |r: &Room| {
            r.role == Role::Room && (r.label.as_deref() == Some("range") || role_of(r).is_some())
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
                "{at}: {} at {d} %",
                role.id
            );
            assert!(room.cells.len() >= role.least, "{at}: {}", role.id);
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
                assert!(next, "{at}: {} not beside {what}", role.id);
            }
        }
    }
    assert!(given > 0);
}
