//! The last duke and his ring (#2715; docs/design/first-victory.md §4, §8): the duke in his hall on
//! Heretogaburg's last floor, carrying the ducal ring of Ascmearc, a unique quest object
//! (`quest = true`) whose ward keeps its wearer from turning to stone; the duke immune to it too;
//! the ring left where he dies; and every quest-object rule covering it once the player holds it.

use crate::content::CreatureId;
use crate::object::Stack;
use crate::test_support::{CONTENT, last_text, run, said, world};
use crate::world::combat::fight::Harm;
use crate::world::*;

const HALL: &str = "heretogaburg:8";

fn duke_type() -> CreatureId {
    CONTENT.creature_id("last_duke").expect("the last duke")
}

fn ring_object() -> crate::content::ObjectId {
    CONTENT.unique("ducal_ring").expect("the ducal ring").object
}

fn is_ring(stack: &Stack) -> bool {
    stack.magic().and_then(|m| m.unique.as_deref()) == Some("ducal_ring")
}

/// The Ascmearc's run with the player in the duke's hall; the duke's id.
fn in_the_hall() -> (World, ActorId) {
    let mut w = world("ascmearc");
    w.travel(HALL, None).expect("the hall");
    let duke = (w.state.actors.values())
        .find(|a| a.level == HALL && a.creature == duke_type())
        .map(|a| a.id)
        .expect("the duke is in his hall");
    (w, duke)
}

/// The player carries the ring and wears it on a finger; where it lies in the pack.
fn wear_the_ring(w: &mut World) -> usize {
    run(w, "wish:unique:ducal_ring");
    let content = w.content().clone();
    let me = w.player_mut();
    let item = (me.inventory.iter().position(is_ring)).expect("wished for");
    let slot = content.slot_id("left_ring").expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.equipment.put(&taken, item);
    item
}

fn stiffening(w: &World, id: ActorId) -> Option<u16> {
    let status = CONTENT.status_id("stiffening").expect("Stiffening");
    (w.state.actors.get(&id)).and_then(|a| a.effects.get(status).map(|e| e.severity))
}

#[test]
fn the_ring_is_a_quest_object_from_the_first_turn_and_no_gold_ring_is() {
    let w = world("ascmearc");
    let quest = w.quest_objects();
    assert!(quest.contains(&ring_object()));
    let gold = CONTENT.object_id("gold_ring").expect("a gold ring");
    assert!(!quest.contains(&gold));
    // Its own object: loot never rolls it.
    assert_eq!(CONTENT.object(ring_object()).frequency, 0);
    let marked: Vec<_> = CONTENT
        .uniques()
        .filter(|u| u.quest)
        .map(|u| &u.id)
        .collect();
    assert_eq!(marked, ["ducal_ring"]);
}

#[test]
fn the_duke_keeps_his_hall_and_carries_the_ring_in_his_pockets() {
    let (w, duke) = in_the_hall();
    let def = CONTENT.creature(duke_type());
    assert!(def.unique);
    assert_eq!(def.budge, crate::content::Budge::Never);
    let a = &w.state.actors[&duke];
    let rings: Vec<usize> = (a.inventory.iter().enumerate())
        .filter(|(_, s)| is_ring(s))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(rings.len(), 1, "one ring");
    // Carried, not worn: it is all his pockets hold (what a pilfering blow takes; Steal asks
    // for someone not hostile, and he always is).
    assert_eq!(w.pockets(duke), rings);
}

#[test]
fn the_duke_never_turns_to_stone() {
    let (mut w, duke) = in_the_hall();
    let status = CONTENT.status_id("stiffening").expect("Stiffening");
    w.afflict(duke, status, 4, None, &mut Vec::new());
    assert_eq!(stiffening(&w, duke), None);
    assert!(w.state.actors.contains_key(&duke), "still standing");
}

#[test]
fn the_ring_wards_its_wearer_off_the_stone() {
    let status = CONTENT.status_id("stiffening").expect("Stiffening");
    // As a basilisk's gaze lays it (its rider is `afflict`'s): every degree to the last, which is
    // stone.
    let stone = |ring: bool| {
        let mut w = world("ascmearc");
        if ring {
            wear_the_ring(&mut w);
        }
        let player = w.state.player;
        w.afflict(player, status, 4, None, &mut Vec::new());
        w
    };
    let warded = stone(true);
    assert_eq!(stiffening(&warded, warded.state.player), None);
    assert!(warded.death().is_none());
    assert_eq!(last_text(&warded), "The stone finds no hold on you.");
    // Without it, the same turns the player to stone.
    let bare = stone(false);
    assert!(bare.death().is_some(), "{:?}", said(&bare));
}

#[test]
fn the_duke_leaves_the_ring_where_he_dies_by_a_blow_a_trap_or_a_wasting() {
    let trap = CONTENT.trap_id("arrow").expect("an arrow trap");
    let status = CONTENT.status_id("bleeding").expect("Bleeding");
    for harm in ["blow", "trap", "status"] {
        let (mut w, duke) = in_the_hall();
        let at = w.state.actors[&duke].pos;
        let harm = match harm {
            "blow" => Harm::Actor(w.state.player),
            "trap" => Harm::Trap(trap),
            _ => Harm::Status {
                of: Some(status),
                by: None,
                when: w.state.time,
            },
        };
        assert!(w.hurt(duke, 100_000, harm, &mut Vec::new()), "he dies");
        assert!(!w.state.actors.contains_key(&duke));
        let rings = (w.state.current().objects_at(at).iter()).filter(|s| is_ring(s));
        assert_eq!(rings.count(), 1, "the ring lies where he fell");
        assert!(w.state.quests.slain_set().contains("last_duke"));
    }
}

#[test]
fn held_by_the_player_it_is_never_taken_nor_parted_with() {
    let mut w = world("ascmearc");
    let item = wear_the_ring(&mut w);
    let ring = w.state.player().inventory[item].clone();
    // No thief takes it, no keeper buys it, no throw looses it, no altar takes it: all of them
    // ask this one check.
    assert!(w.untakeable(&ring));
    assert!(w.keeps_for_quest(item));
    assert_eq!(
        last_text(&w),
        "You keep a heavy gold ring (unique) for a quest."
    );
    // Nothing harms it.
    assert!(w.item_protected(&ring));
}

#[test]
fn left_on_a_forgotten_floor_it_lies_on_the_mynsters_altar_step() {
    let mut w = World::new(CONTENT.clone(), "grundleas", Some(1)).expect("Grundlēas");
    run(&mut w, "wish:unique:ducal_ring drop:b");
    let here = w.player_pos();
    assert_eq!(
        (w.state.current().objects_at(here).iter())
            .filter(|s| is_ring(s))
            .count(),
        1
    );
    w.travel("grundleas:2", None).expect("the next floor");
    w.forget_floors(&[Event::LevelChanged {
        from: String::new(),
        to: "grundleas:2".to_string(),
    }]);
    assert!(!w.state.levels.contains_key("grundleas:1"), "forgotten");
    w.travel("ceaptun", None).expect("Cēaptūn");
    let lost = (CONTENT.campaign("ascmearc"))
        .and_then(|c| c.lost_and_found.as_ref())
        .expect("a lost and found");
    let step = (CONTENT.level(&lost.level).expect("Cēaptūn").places.iter())
        .find(|(_, p)| p.name == lost.at)
        .map(|(&at, _)| at)
        .expect("the altar step");
    let there = w.state.levels["ceaptun"].objects_at(step);
    assert_eq!(there.iter().filter(|s| is_ring(s)).count(), 1);
}
