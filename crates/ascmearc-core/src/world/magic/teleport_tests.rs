//! Teleports (`world/magic/teleport.rs`): a landing on a creature shunts the lander and
//! harms both by the rule; the anchor holds everyone; a teleport frees a rooted type and ends
//! every hold.

use super::caster_tests::kobold_at;
use super::spell_type_tests::{pond_hall, start};
use crate::test_support::{run, said, stand_at, world};
use crate::world::*;
use proptest::prelude::*;

/// What a landing on someone costs one of `max` hit points (`[teleport]` in tuning).
fn collision(w: &World, max: i32) -> i32 {
    let percent = w
        .content()
        .tuning()
        .teleport
        .expect("the rule")
        .collision_percent;
    (max * i32::from(percent) + 99) / 100
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The hall's floor east of the pond (x 8 to 18, y 1 to 5): wherever the kobold stands, the
    /// player teleported onto it lands on the nearest free cell, the same one each time, and both
    /// lose the rule's share of their own maximum hit points.
    #[test]
    fn a_landing_on_someone_shunts_the_lander_and_harms_both(x in 8..=18i32, y in 1..=5i32) {
        let mut w = start(pond_hall(), 1);
        let (player, here) = (w.state.player, w.player_pos());
        let at = Pos::new(x, y);
        let kobold = kobold_at(&mut w, (at.x - here.x, at.y - here.y), 1000);
        w.player_mut().hp = 1000;
        let before = |w: &World, id: ActorId| w.state.actors[&id].max_hp();
        let harm = (collision(&w, before(&w, player)), collision(&w, before(&w, kobold)));
        let mut again = w.clone();
        prop_assert!(w.teleport(&[(player, at)], &mut Vec::new()));
        again.teleport(&[(player, at)], &mut Vec::new());
        let to = w.player_pos();
        prop_assert_eq!(to, again.player_pos(), "deterministic");
        prop_assert_ne!(to, at);
        prop_assert!(w.lands_on(to));
        prop_assert_eq!(w.state.actor_at(&w.state.current_level, to).map(|a| a.id), Some(player));
        prop_assert_eq!(w.state.actors[&kobold].pos, at);
        prop_assert_eq!(1000 - w.state.player().hp, harm.0);
        prop_assert_eq!(1000 - w.state.actors[&kobold].hp, harm.1);
    }
}

#[test]
fn the_anchor_holds_everyone_a_swap_would_move() {
    let mut w = start(pond_hall(), 1);
    let (player, here) = (w.state.player, w.player_pos());
    let kobold = kobold_at(&mut w, (6, 0), 1000);
    let there = w.state.actors[&kobold].pos;
    let anchor = w.content().tuning().teleport.expect("the rule").anchor;
    w.afflict(kobold, anchor, 1, None, &mut Vec::new());
    let moves = [(player, there), (kobold, here)];
    assert!(!w.teleport(&moves, &mut Vec::new()));
    assert_eq!((w.player_pos(), w.state.actors[&kobold].pos), (here, there));
}

#[test]
fn a_level_where_teleports_fail_anchors_everyone_on_it() {
    let mut w = start(pond_hall(), 1);
    let kobold = kobold_at(&mut w, (6, 0), 1000);
    w.state.current_mut().record.no_teleport = true;
    assert!(w.anchored(w.state.player) && w.anchored(kobold));
    // Held through stretches as long as its easing while they stay; eased that long after.
    let anchor = w.content().tuning().teleport.expect("the rule").anchor;
    let eases = u64::from(w.content().status(anchor).eases.expect("it eases"));
    let player = w.state.player;
    let mut now = w.state.time;
    for no_teleport in [true, false] {
        w.state.current_mut().record.no_teleport = no_teleport;
        for _ in 0..2 {
            w.pass_time(std::iter::once(player), now, eases, &mut Vec::new());
            now += crate::time::Duration::seconds(eases);
        }
        assert_eq!(w.anchored(player), no_teleport);
    }
}

#[test]
fn a_teleport_moves_a_rooted_one_and_ends_its_holds() {
    let mut w = start(pond_hall(), 1);
    let kobold = kobold_at(&mut w, (6, 0), 1000);
    let content = w.content.clone();
    let rooted = (content.creature_defs().iter())
        .position(|c| c.traits.has(crate::content::Trait::Rooted))
        .expect("a rooted type");
    w.state
        .actors
        .get_mut(&kobold)
        .expect("there")
        .edit(&content)
        .creature = crate::content::CreatureId(u16::try_from(rooted).expect("an id"));
    assert!(w.has_trait(kobold, crate::content::Trait::Rooted));
    let holds: Vec<_> = (content.status_ids())
        .filter(|(_, s)| s.blocks.contains(&crate::content::ActionKind::Step))
        .map(|(id, _)| id)
        .collect();
    for &s in &holds {
        w.afflict(kobold, s, 1, None, &mut Vec::new());
    }
    // A hold needs its holder: those that take with none (a web, a pin).
    let holds: Vec<_> = (holds.into_iter())
        .filter(|&s| w.state.actors[&kobold].effects.has(s))
        .collect();
    assert!(!holds.is_empty());
    let to = Pos::new(12, 5);
    assert!(w.teleport(&[(kobold, to)], &mut Vec::new()));
    assert_eq!(w.state.actors[&kobold].pos, to);
    let effects = &w.state.actors[&kobold].effects;
    assert!(holds.iter().all(|&s| !effects.has(s)), "{holds:?}");
}

#[test]
fn a_landing_that_kills_the_player_is_the_teleport_s_doing() {
    let mut w = start(pond_hall(), 1);
    let player = w.state.player;
    let kobold = kobold_at(&mut w, (6, 0), 1000);
    let at = w.state.actors[&kobold].pos;
    w.player_mut().hp = 1;
    w.state.actors.get_mut(&kobold).expect("there").hp = 1;
    let mut events = Vec::new();
    w.teleport(&[(player, at)], &mut events);
    w.perceive(&mut events);
    let death = w.state.death.as_ref().expect("dead");
    assert_eq!(death.cause, Some(Cause::Teleport));
    let said = said(&w);
    let died: Vec<_> = said.iter().filter(|l| l.contains(" die")).collect();
    assert_eq!(died, ["The kobold dies.", "You die..."], "{said:?}");
}

#[test]
fn a_level_where_teleports_fail_says_so_on_arrival() {
    let mut w = world("showcase");
    let hub = w.state.current_level.clone();
    let down = w.content().terrain_id("stairs_down").expect("stairs");
    let level = w.state.current();
    let (at, to) = (level.record.stairs.iter())
        .filter(|s| level.terrain.get(s.pos) == Some(&down))
        .find_map(|s| Some((s.pos, s.to.as_deref()?.to_owned())))
        .expect("a way down");
    w.visit(&to, Some(&hub)).expect("a level");
    let below = w.state.levels.get_mut(&to).expect("made");
    below.record.no_teleport = true;
    stand_at(&mut w, at);
    run(&mut w, "descend");
    assert_eq!(w.state.current_level, to);
    let anchor = w.content().tuning().teleport.expect("the rule").anchor;
    let line = w.content().status(anchor).start.clone().expect("a line");
    assert_eq!(said(&w).iter().filter(|l| **l == line).count(), 1);
}

#[test]
fn a_teleport_onto_a_cell_one_may_not_stand_on_lands_on_the_nearest_one_may() {
    for (kind, terrain) in [("fetch", "wall"), ("nightwing", "deep_water")] {
        let mut w = start(pond_hall(), 1);
        let (player, here) = (w.state.player, w.player_pos());
        let other = kobold_at(&mut w, (8, 0), 1000);
        let there = w.state.actors[&other].pos;
        let content = w.content.clone();
        let terrain = content.terrain_id(terrain).expect("a terrain");
        // All round it too, so no floor is beside it.
        for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
            w.set_terrain(Pos::new(there.x + dx, there.y + dy), terrain);
        }
        let creature = content.creature_id(kind).expect("a creature");
        let them = w.state.actors.get_mut(&other).expect("there");
        them.edit(&content).creature = creature;
        assert!(w.teleport(&[(player, there), (other, here)], &mut Vec::new()));
        let to = w.player_pos();
        assert!(w.lands_on(to), "{kind}: on {to:?}");
        assert_eq!(to.chebyshev(there), 2, "{kind}: the nearest");
        assert_eq!(w.state.actors[&other].pos, here, "{kind}");
        // Where it may stand itself, it lands.
        assert!(w.teleport(&[(other, there)], &mut Vec::new()));
        assert_eq!(w.state.actors[&other].pos, there, "{kind}: back");
    }
}

#[test]
fn a_teleport_into_a_wall_never_lands_behind_it() {
    let mut w = start(pond_hall(), 1);
    let (player, here) = (w.state.player, w.player_pos());
    let wall = w.content().terrain_id("wall").expect("a wall");
    // A wall right across the hall, the player east of it: row order alone would pick the west.
    let there = Pos::new(here.x + 5, here.y);
    let across: Vec<Pos> = (w.state.current().margin().cells())
        .filter(|p| p.x == there.x)
        .collect();
    for p in across {
        w.set_terrain(p, wall);
    }
    stand_at(&mut w, Pos::new(there.x + 3, there.y));
    assert!(w.lands_on(Pos::new(there.x - 1, there.y - 1)));
    assert!(w.teleport(&[(player, there)], &mut Vec::new()));
    assert_eq!(w.player_pos(), Pos::new(there.x + 1, there.y - 1));
}
