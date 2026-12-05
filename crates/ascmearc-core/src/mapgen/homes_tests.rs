//! Homes of animated things (#487, animated objects A5): the armoury and the workshop, special
//! rooms with their own populations and their dressing. Racks and benches stand along the walls,
//! never beside a door or cutting the room apart; the sleepers come from the room's own
//! population whatever the branch's; a room is drawn only where its population weighs something;
//! and Fyrdelf's bottom-floor armouries are where panoplies stand.

use super::*;
use crate::content::{ContentFiles, Swarm, danger};
use crate::test_support::rig_level;
use std::collections::{BTreeSet, VecDeque};
use std::sync::LazyLock;

/// Built-in content with two fixture branches of kobolds only, every room special and an armoury
/// or a workshop: one at danger 3, one at danger 30 (too deep for anything of a workshop).
static FIXTURE: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    let branch = |id: &str, danger: u8| {
        format!(
            "\n[[dungeon]]\nid = \"{id}\"\ndepth = 1\n[dungeon.level]\ngenerator = {{ kind = \"rooms\" }}\nsize = [80, 21]\n\
             danger = {danger}\npopulation = [\"kobold\"]\n\
             room_effects = {{ chance = 100, per_level = 3, favoured = {{ armoury = 50, \
             workshop = 50 }} }}\nshops = {{ chance = 0 }}\n"
        )
    };
    let fixture = format!(
        "{}{}",
        branch("fixture_homes", 3),
        branch("fixture_deep_homes", 30)
    );
    let mut once = Some(fixture);
    files.edit_table("dungeons", |text| {
        format!("{text}{}", once.take().unwrap_or_default())
    });
    Content::load(&files).expect("fixture content")
});

fn effect(content: &Content, id: &str) -> RoomEffectId {
    content.room_effects().id(id).expect("effect")
}

fn swarm<'c>(content: &'c Content, id: &str) -> &'c Swarm {
    let def = content.room_effect(effect(content, id));
    def.swarm.as_ref().expect("a den")
}

/// The sleepers lying in `room` of `level`.
fn sleepers<'l>(level: &'l LevelTemplate, room: &SpecialRoom) -> Vec<&'l CreatureSpawn> {
    (level.creatures.iter())
        .filter(|c| c.asleep && room.contains(c.pos))
        .collect()
}

/// The homes (rooms with dressing) of `level`.
fn homes<'l>(content: &Content, level: &'l LevelTemplate) -> Vec<&'l SpecialRoom> {
    (level.rooms.iter())
        .filter(|r| content.room_effect(r.effect).dressing.is_some())
        .collect()
}

/// The kobolds' floor from the first seed with both an armoury and a workshop.
fn kobold_homes() -> LevelTemplate {
    let content = &*FIXTURE;
    let (armoury, workshop) = (effect(content, "armoury"), effect(content, "workshop"));
    let has = |l: &LevelTemplate, e| l.rooms.iter().any(|r| r.effect == e);
    let (_, level) = rig_level(content, ("showcase", "fixture_homes:1"), None, |_, l| {
        has(l, armoury) && has(l, workshop)
    });
    level
}

/// The pieces of `room`'s dressing on `level`.
fn pieces(content: &Content, level: &LevelTemplate, room: &SpecialRoom) -> Vec<Pos> {
    let dressing = content.room_effect(room.effect).dressing.expect("dressing");
    (room.cells().into_iter())
        .filter(|p| level.terrain.get(*p) == Some(&dressing.terrain))
        .collect()
}

#[test]
fn a_homes_dressing_stands_along_its_walls_never_beside_a_door() {
    let content = &*FIXTURE;
    let level = kobold_homes();
    let terrain = |p: Pos| level.terrain.get(p).map(|&t| content.terrain(t));
    for room in homes(content, &level) {
        let pieces = pieces(content, &level, room);
        assert!(!pieces.is_empty(), "no dressing in {room:?}");
        for p in pieces {
            let walled = [Dir::N, Dir::E, Dir::S, Dir::W]
                .iter()
                .any(|&d| terrain(p.step(d)).is_some_and(|t| !t.walkable));
            assert!(walled, "a piece at {p:?} stands off the walls");
            let by_door =
                (Dir::ALL.iter()).any(|&d| terrain(p.step(d)).is_some_and(|t| t.is_door()));
            assert!(!by_door, "a piece at {p:?} stands beside a door");
        }
    }
}

#[test]
fn a_homes_dressing_never_cuts_its_floor_apart() {
    let content = &*FIXTURE;
    let level = kobold_homes();
    for room in homes(content, &level) {
        let open: Vec<Pos> = (room.cells().into_iter())
            .filter(|&p| (level.terrain.get(p)).is_some_and(|&t| content.terrain(t).walkable))
            .collect();
        assert!(joined(&open), "{room:?}: its floor is cut apart");
    }
}

/// A branch of kobolds only still gets armouries and workshops full of animated things: a
/// home's sleepers are its own population's, whatever the branch's.
#[test]
fn homes_in_a_branch_of_kobolds_hold_their_own_sleepers() {
    let content = &*FIXTURE;
    let level = kobold_homes();
    for room in homes(content, &level) {
        let def = content.room_effect(room.effect);
        let swarm = def.swarm.as_ref().expect("a home is a den");
        let sleepers = sleepers(&level, room);
        assert!(!sleepers.is_empty(), "{}: an empty home", def.id);
        for c in sleepers {
            let family = content.family(c.creature);
            let id = &content.creature(c.creature).id;
            assert!(
                swarm.kinds.contains(&family),
                "{}: {id} is none of its own",
                def.id
            );
        }
    }
}

/// Whether `cells` are all joined, 4-connected.
fn joined(cells: &[Pos]) -> bool {
    let Some(&first) = cells.first() else {
        return true;
    };
    let mut seen = BTreeSet::from([first]);
    let mut queue = VecDeque::from([first]);
    while let Some(p) = queue.pop_front() {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(d);
            if cells.contains(&q) && seen.insert(q) {
                queue.push_back(q);
            }
        }
    }
    seen.len() == cells.len()
}

#[test]
fn the_homes_name_their_own_populations_and_dressing() {
    let content = &*FIXTURE;
    let family = |id: &str| content.creature_id(id).map(|c| content.family(c));
    let armoury = swarm(content, "armoury");
    for id in ["animated_blade", "animated_armour", "animated_panoply"] {
        assert!(armoury.kinds.contains(&family(id).expect(id)), "{id}");
    }
    assert_eq!(armoury.danger, 4);
    let workshop = swarm(content, "workshop");
    assert!(
        workshop
            .kinds
            .contains(&family("animated_broom").expect("broom"))
    );
    assert!((workshop.kinds.iter()).all(|&c| content.creature(c).animated.is_some()));
    let rack = content.terrain_id("weapon_rack").expect("rack");
    let bench = content.terrain_id("workbench").expect("bench");
    let dressing = |id: &str| content.room_effect(effect(content, id)).dressing;
    assert_eq!(dressing("armoury").map(|d| d.terrain), Some(rack));
    assert_eq!(dressing("workshop").map(|d| d.terrain), Some(bench));
}

/// Too deep for every household thing (danger 30, all of them more than eight levels weaker), a
/// workshop is never drawn; an armoury still is (its families reach level 70).
#[test]
fn a_home_is_eligible_only_where_its_population_weighs_something() {
    let content = &*FIXTURE;
    let kobold = content.creature_id("kobold").expect("kobold");
    let peopled = |id: &str| den::peopled(content, swarm(content, id), &[kobold], 30);
    assert!(!peopled("workshop"));
    assert!(peopled("armoury"));
    let shallow = |id: &str| den::peopled(content, swarm(content, id), &[kobold], 3);
    assert!(shallow("workshop") && shallow("armoury"));
}

#[test]
fn no_workshop_stands_too_deep_for_its_population() {
    let content = &*FIXTURE;
    let workshop = effect(content, "workshop");
    for seed in 0..3 {
        let id = "fixture_deep_homes:1";
        let level = generate(content, ("showcase", seed), id, None).expect("gen");
        assert!(
            level.rooms.iter().all(|r| r.effect != workshop),
            "seed {seed}"
        );
    }
}

/// Fyrdelf favours armouries; on its bottom floor (danger 16, drawn at 20) panoplies weigh
/// something among the hollow armour and the blades.
#[test]
fn fyrdelf_bottom_armouries_may_hold_panoplies() {
    let content = &*FIXTURE;
    let armoury = swarm(content, "armoury");
    let (rule, depth, _) = content.spawning("fyrdelf:12").expect("spawning");
    let danger = rule.at(depth, 1);
    let at = danger.saturating_add(armoury.danger);
    assert_eq!((danger, at), (16, 20));
    let none = Default::default();
    let id = |c: CreatureId| content.creature(c).id.clone();
    for kind in ["animated_panoply", "animated_armour", "animated_blade"] {
        let family = content.family(content.creature_id(kind).expect(kind));
        let candidate = (content.candidates(&armoury.kinds, &none).into_iter())
            .find(|c| c.0 == family)
            .unwrap_or_else(|| panic!("{} in the armoury", id(family)));
        assert!(danger::weighs(candidate, at), "{kind} at {at}");
    }
    let odds = (content.dungeon("fyrdelf").and_then(|d| d.room_odds(12))).expect("odds");
    assert_eq!(odds.share(effect(content, "armoury")), Some(20), "favoured");
}
