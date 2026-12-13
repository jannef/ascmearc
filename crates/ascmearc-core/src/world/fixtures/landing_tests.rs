//! Random landings never wall anyone in (`landing.rs`, #2644), on the showcase's chest hall: its
//! greater treasure room is walled up, its breach a plain wall at (25, 8), so no teleport, blink,
//! or warp lands inside it while the breach stands; the lesser one, behind a secret door, is a
//! landing like the hall.

use crate::content::Trap;
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::test_support::{builtin, rig, said_text};
use crate::world::*;
use std::collections::BTreeSet;

/// The breach of the greater treasure room.
const BREACH: Pos = Pos::new(25, 8);
/// The floor beside the breach, where the pick-axe lies.
const BESIDE: Pos = Pos::new(24, 8);

fn world() -> World {
    World::new(builtin(), "chests", None).expect("the chest hall")
}

/// The level's rooms: the treasure room (behind the secret door), then the greater one.
fn room(w: &World, i: usize) -> crate::content::SpecialRoom {
    w.state.current().rooms()[i].clone()
}

/// Whether `p` is inside the walled-up greater treasure room.
fn walled_in(w: &World, p: Pos) -> bool {
    room(w, 1).contains(p)
}

/// Checks that none of `landings` is walled in, and that they are many and reach past the hall
/// into the treasure room behind the secret door: landings still happen as before elsewhere.
fn lands_free(w: &World, landings: &BTreeSet<Pos>) {
    let inside: Vec<_> = landings.iter().filter(|p| walled_in(w, **p)).collect();
    assert!(inside.is_empty(), "walled in at {inside:?}");
    assert!(landings.len() > 5, "{landings:?}");
}

#[test]
fn the_sealed_room_is_out_of_foot_reach_and_everything_else_in_it() {
    let w = world();
    let reach = w.foot_reach(w.player_pos());
    let level = w.state.current();
    let walkable = |p: Pos| level.is_walkable(w.content(), p);
    let sealed: Vec<Pos> = (room(&w, 1).cells().into_iter())
        .filter(|&p| walkable(p))
        .collect();
    assert_eq!(sealed.len(), 49, "the room's floor");
    assert!(sealed.iter().all(|&p| !reach[p]));
    // Every other floor cell, the treasure room behind the secret door too.
    let outside: Vec<Pos> = (level.terrain.iter())
        .map(|(p, _)| p)
        .filter(|&p| walkable(p) && !walled_in(&w, p) && !reach[p])
        .collect();
    assert!(outside.is_empty(), "{outside:?}");
    assert!(room(&w, 0).cells().iter().any(|&p| walkable(p) && reach[p]));
}

#[test]
fn a_broken_breach_opens_the_room_to_landings() {
    let mut w = world();
    let floor = w.content().terrain_id("floor").expect("floor");
    w.set_terrain(BREACH, floor);
    let reach = w.foot_reach(w.player_pos());
    assert!(reach[Pos::new(30, 8)], "inside, once one can walk in");
    let landings: BTreeSet<Pos> = (0..60u64)
        .map(|seed| {
            let mut w = w.clone();
            w.state.seed = seed;
            let (player, here) = (w.state.player, w.player_pos());
            w.teleport(player, here, &mut Vec::new());
            w.player_pos()
        })
        .collect();
    assert!(landings.iter().any(|&p| walled_in(&w, p)), "{landings:?}");
}

/// [`World::teleport`] itself, which a spell's and a lesson's mishap, a feature's outcome, a
/// warp, and a rod call with the victim's own cell: never walled in, the player nor a creature.
#[test]
fn a_teleport_of_the_player_or_a_creature_never_lands_walled_in() {
    let w = world();
    let mimic = (w.state.actors.values())
        .find(|a| a.pos == Pos::new(16, 4))
        .map(|a| a.id)
        .expect("the mimic");
    for victim in [w.state.player, mimic] {
        let landings: BTreeSet<Pos> = (0..60u64)
            .map(|seed| {
                let mut w = w.clone();
                w.state.seed = seed;
                let here = w.state.actors[&victim].pos;
                w.teleport(victim, here, &mut Vec::new());
                let there = w.state.actors[&victim].pos;
                assert_ne!(there, here);
                there
            })
            .collect();
        lands_free(&w, &landings);
        assert!(
            (landings.iter()).any(|&p| room(&w, 0).contains(p)),
            "behind the secret door too: {landings:?}"
        );
    }
}

#[test]
fn a_teleport_trap_never_lands_walled_in() {
    let w = world();
    let kind = w.content().trap_id("teleport").expect("a teleport trap");
    let def = w.content().trap(kind);
    let landings: BTreeSet<Pos> = (0..60u64)
        .map(|seed| {
            let mut w = w.clone();
            w.state.seed = seed;
            let at = w.player_pos().step(Dir::E);
            (w.state.current_mut().traps).insert(at, Trap::new(kind, def, false, None));
            w.apply(&Action::Move(Dir::E));
            assert_ne!(w.player_pos(), at, "sent away");
            w.player_pos()
        })
        .collect();
    lands_free(&w, &landings);
}

#[test]
fn a_potion_of_blinking_never_lands_walled_in() {
    let mut w = world();
    let content = w.content.clone();
    let potion = w.content().object_id("potion_of_blinking").expect("potion");
    w.edit_player()
        .inventory
        .set_stacks(vec![Stack::one(potion)], &content);
    let landings: BTreeSet<Pos> = (0..60u64)
        .map(|seed| {
            let mut w = w.clone();
            w.state.seed = seed;
            crate::test_support::run(&mut w, "eat:a");
            assert!(said_text(&w, "In a blink, you are elsewhere."));
            w.player_pos()
        })
        .collect();
    lands_free(&w, &landings);
}

#[test]
fn the_blink_spell_beside_the_breach_never_lands_walled_in() {
    let mut w = world();
    let content = w.content.clone();
    let blink = w.content().spell_id("blink").expect("blink");
    let me = w.player_mut();
    me.spells.insert(blink, crate::skills::Trained::at(10));
    (me.edit(&content).mana_base, me.mana) = (400, 400);
    me.pos = BESIDE;
    // A master of Spellcraft: the check, made before the spell goes off, never fizzles it
    // (#2819), so every seed blinks.
    let spellcraft = w.content().skill_id("spellcraft").expect("spellcraft");
    let me = w.player_mut();
    me.edit(&content).skills.add(spellcraft, 999);
    let landings: BTreeSet<Pos> = (0..40u64)
        .map(|seed| {
            let mut w = w.clone();
            w.state.seed = seed;
            *w.perception =
                crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
            w.apply(&Action::Cast("blink".into(), None));
            assert_ne!(w.player_pos(), BESIDE, "blinked");
            w.player_pos()
        })
        .collect();
    lands_free(&w, &landings);
}

#[test]
fn an_unstable_level_never_warps_anyone_walled_in() {
    let mut w = world();
    let unstable = w.content().room_effects().id("unstable").expect("unstable");
    w.state.current_mut().record.pervading = Some(unstable);
    let chance = u32::from(
        w.state
            .current()
            .effects_at(w.content(), w.player_pos())
            .warp(),
    );
    assert!(chance > 0);
    let landings: BTreeSet<Pos> = (0..40)
        .map(|nth| {
            let mut w = w.clone();
            // The `nth` seed under which the step warps.
            let mut found = 0;
            rig(&mut w, "warp/player", |rng| {
                rng.chance(chance) && {
                    found += 1;
                    found > nth
                }
            });
            w.apply(&Action::Move(Dir::E));
            assert!(said_text(&w, "You are wrenched elsewhere."));
            w.player_pos()
        })
        .collect();
    lands_free(&w, &landings);
}

/// A kobold at `p` on the current level.
fn kobold_at(w: &mut World, p: Pos) {
    let spawn = crate::content::CreatureSpawn {
        creature: w.content().creature_id("kobold").expect("kobold"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
}

/// An arrival beside the breach with every cell about it taken on this side of the wall: the
/// ring search's nearest free cells are the room's, behind the wall, but it is set down where it
/// can walk from (`travel.rs::free_cell_within`).
#[test]
fn an_arrival_crowded_beside_the_breach_is_never_set_down_walled_in() {
    let mut w = world();
    w.player_mut().pos = BESIDE;
    let crowd: Vec<Pos> = (w.state.current().terrain.iter())
        .map(|(p, _)| p)
        .filter(|&p| p.chebyshev(BESIDE) <= 2 && p != BESIDE && !walled_in(&w, p))
        .filter(|&p| w.state.current().is_walkable(w.content(), p))
        .collect();
    for p in crowd {
        kobold_at(&mut w, p);
    }
    let level = w.state.current_level.clone();
    let at = w.free_cell_near(&level, BESIDE);
    assert!(!walled_in(&w, at), "{at:?}");
    assert_eq!(at.chebyshev(BESIDE), 3, "the next ring out, on this side");
    // The ring around the arrival itself is a step away and never flooded.
    assert_eq!(w.free_cell_within(&level, BESIDE, 1, |_| true), None);
}
