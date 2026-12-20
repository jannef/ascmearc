//! Placement by walking distance (#2683, docs/design/level-generators.md §2.4): on `rooms`
//! floors the key of a locked room lies at least a third of the floor's longest walk from that
//! room's door (the `>`: `rooms_tests.rs`); on every kind of floor the initial population keeps
//! [`population::AWAY`] steps on foot from every staircase.

use super::connect::{longest_walk, walks};
use super::*;
use crate::test_support::CONTENT;
use proptest::prelude::*;

/// A showcase depths floor (1, 2, 6, 7, 8 are `rooms` floors), made as [`generate`] makes it,
/// with its vaults' cells (`Canvas::stamped`).
fn depths(seed: u64, depth: u32) -> (LevelTemplate, Grid<bool>) {
    let id = format!("depths:{depth}");
    let visit = Visit::default();
    let shape = Shape::of(&CONTENT, &id, &visit);
    let made = terrain(&CONTENT, ("showcase", seed), &id, Some("vast"), shape).expect("generates");
    let stamped = made.stamped().expect("a branch floor").clone();
    (contents(&CONTENT, made, &visit), stamped)
}

/// Walkable or a door that opens.
fn open(level: &LevelTemplate, p: Pos) -> bool {
    (level.terrain.get(p)).is_some_and(|t| {
        let def = CONTENT.terrain(*t);
        def.walkable || def.is_closed_door()
    })
}

/// Walkable, a door that opens, or a secret one: what the population measures its steps from
/// the stairs over (`population::near_stairs`).
fn passable(level: &LevelTemplate) -> impl Fn(Pos) -> bool + '_ {
    |p| level.secrets.contains_key(&p) || open(level, p)
}

/// What a `rooms` floor measures its key's walks over (`Canvas::is_passable`, in
/// `rooms::lock_rooms` and `rooms::keep_key_far`): walkable or a door that opens. The secret
/// doors hidden after that (`hide_secrets`, `treasury::seal`) were doors then and count; a
/// vault's, on a `stamped` cell, already had its wall's look and does not (#3187).
fn key_passable<'a>(
    level: &'a LevelTemplate,
    stamped: &'a Grid<bool>,
) -> impl Fn(Pos) -> bool + 'a {
    |p| open(level, p) || (level.secrets.contains_key(&p) && !stamped[p])
}

fn walk_from(level: &LevelTemplate, from: Pos) -> Grid<u32> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    walks(w, h, from, passable(level))
}

fn stair(level: &LevelTemplate, dir: StairsDir) -> Option<Pos> {
    (level.stairs.iter()).find(|s| s.dir == dir).map(|s| s.pos)
}

/// Each locked door of a `depths` floor's rooms with its walk to the key and the floor's longest
/// walk from the `<`, both as the generator measured them ([`key_passable`]); `None` when no key
/// lies on the floor (and so no door is locked).
fn key_walks((level, stamped): &(LevelTemplate, Grid<bool>)) -> Option<Vec<(Pos, u32, u32)>> {
    let key = CONTENT.object_id("rusty_key").expect("rusty key");
    let doors: Vec<Pos> = (level.locks.iter())
        .filter(|(_, l)| l.id.as_deref() == Some("depths"))
        .map(|(p, _)| *p)
        .collect();
    let Some(at) = (level.objects.iter())
        .find(|(_, pile)| pile.iter().any(|s| s.object == key))
        .map(|(p, _)| *p)
    else {
        assert!(doors.is_empty(), "a locked door but no key");
        return None;
    };
    let up = stair(level, StairsDir::Up).expect("a <");
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let most = longest_walk(w, h, up, key_passable(level, stamped));
    Some(
        doors
            .into_iter()
            .map(|door| {
                (
                    door,
                    walks(w, h, door, key_passable(level, stamped))[at],
                    most,
                )
            })
            .collect(),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// The key a `rooms` floor locks its rooms with lies at least a third of the floor's longest
    /// walk from each locked door.
    #[test]
    fn rooms_keys_lie_far_from_their_doors(seed: u64) {
        for depth in [1, 2, 6, 7, 8] {
            for (door, d, most) in key_walks(&depths(seed, depth)).unwrap_or_default() {
                prop_assert!(
                    d * 3 >= most,
                    "depths:{} seed {}: key {} steps from {} of {}",
                    depth, seed, d, door, most
                );
            }
        }
    }
}

/// A vault's secret door is wall to the key's walks, as it was to the generator when it placed
/// the key; a secret door hidden later was a door then, and is walked through (#3187).
#[test]
fn the_key_walks_through_only_the_secret_doors_hidden_after_it() {
    let (mut level, mut stamped) = depths(0, 1);
    let walls: Vec<Pos> = (level.terrain.iter())
        .filter(|&(p, _)| !open(&level, p) && !level.secrets.contains_key(&p))
        .map(|(p, _)| p)
        .take(2)
        .collect();
    let [vaults, hidden] = walls[..] else {
        panic!("no walls");
    };
    let door = CONTENT.terrain_id("door_closed").expect("a door");
    for at in [vaults, hidden] {
        level.secrets.insert(
            at,
            Secret {
                door,
                difficulty: 1,
            },
        );
    }
    stamped.set(vaults, true);
    let walk = key_passable(&level, &stamped);
    assert!(
        !walk(vaults),
        "the vault's secret door at {vaults} is walked through"
    );
    assert!(
        walk(hidden),
        "the hidden secret door at {hidden} is not walked through"
    );
}

/// #3180: `depths:6` at this seed left its key 26 steps from the locked door at (44, 16), placed
/// for a longest walk of 78 that the armoury made after it lengthened to 79. A special room
/// lengthens no walk past the key's third.
#[test]
fn a_special_room_leaves_no_key_near_its_door() {
    for (door, d, most) in key_walks(&depths(7794897545351835990, 6)).unwrap_or_default() {
        assert!(d * 3 >= most, "key {d} steps from {door} of {most}");
    }
}

/// #3333: `depths:8` at this seed stood a chest at (4, 4) in the far corner's room, across the
/// diagonal the floor's longest walk took, after its key had been placed: the walk grew from 84
/// to 85 steps and left the key 28 steps from the locked door at (73, 16). The chest now stands
/// where it lengthens no walk past the key's third.
#[test]
fn a_chest_leaves_no_key_near_its_door() {
    for (door, d, most) in key_walks(&depths(4626698185946113847, 8)).unwrap_or_default() {
        assert!(d * 3 >= most, "key {d} steps from {door} of {most}");
    }
}

/// The levels of a few branches of every generator kind, with their campaign.
fn floors() -> Vec<(String, String)> {
    (CONTENT.dungeons())
        .filter(|def| def.portal.is_none() && def.tower.is_none())
        .flat_map(|def| {
            let campaign = def.campaign.clone().unwrap_or_else(|| "showcase".into());
            [1, def.depth].map(|depth| (campaign.clone(), def.level_id(depth)))
        })
        .collect()
}

/// Laid down again on a floor emptied of its creatures, the initial population keeps `AWAY` steps
/// on foot from every staircase, on every kind of floor; and a wall between does count: somewhere
/// a creature stands nearer a stair than that as the crow flies.
#[test]
fn the_population_keeps_its_steps_from_the_stairs() {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let mut behind_a_wall = 0;
    for (campaign, id) in floors() {
        let Some((rule, depth, spawning)) = CONTENT.spawning(&id) else {
            continue;
        };
        for seed in 0..3 {
            let mut level = generate(&CONTENT, (&campaign, seed), &id, None).expect("generates");
            level.creatures.clear();
            let stamped = Grid::new(level.terrain.width(), level.terrain.height(), false);
            let fill = (pal, rule.at(depth, 1), spawning);
            population::populate(
                &mut level,
                &CONTENT,
                seed,
                fill,
                (&Visit::default(), &[], &stamped),
            );
            let walks: Vec<Grid<u32>> = (level.stairs.iter())
                .map(|s| walk_from(&level, s.pos))
                .collect();
            for c in &level.creatures {
                for (s, dist) in level.stairs.iter().zip(&walks) {
                    assert!(
                        dist[c.pos] >= population::AWAY,
                        "{id} seed {seed}: a creature at {} {} steps from the stair at {}",
                        c.pos,
                        dist[c.pos],
                        s.pos
                    );
                    behind_a_wall += usize::from(s.pos.chebyshev(c.pos) < 8);
                }
            }
        }
    }
    assert!(
        behind_a_wall > 0,
        "no creature nearer a stair than 8 cells through a wall"
    );
}
