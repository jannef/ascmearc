//! The actor map's remaining readers over focus (`docs/design/continuous-world.md` §6.1, §6.3,
//! §13 S4c), on the world-sized fixture ([`crate::test_support::chunked_run`]) with 10,000
//! actors in stored chunks ([`crate::test_support::stored_crowd`]): a rule reads none of them,
//! as the actor map's probe sees ([`super::actors::probe`]). A whole turn there still panics in
//! perception (#3089), and a blow or a step also makes noise and is noticed (S4b's readers,
//! #3096), so each test calls the rule it checks.

use super::actors::probe;
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Burst, CreatureSpawn};
use crate::dice::Roll;
use crate::geom::Pos;
use crate::test_support::{chunked_run, stored_crowd};
use crate::world::magic::spell::Caster;
use crate::world::{ActorId, Ally, AllySource, CompanionData, Order, World};

/// A rat at `p` on the current level.
fn rat_at(w: &mut World, p: Pos) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("rat").expect("a rat"),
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
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn)
}

/// The fixture's four first chunks loaded and in focus around (0, 0), the player at (60, 60),
/// a rat at `rat`, and 10,000 rats in stored chunks, watched.
fn crowded(rat: Pos) -> (World, ActorId) {
    let loaded = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| Chunk::new(x, y));
    let mut w = chunked_run(&loaded, Pos::new(60, 60));
    w.state.current_mut().anchor = Some(Chunk::new(0, 0));
    let rat = rat_at(&mut w, rat);
    probe::watch(stored_crowd(&mut w, rat, 10_000));
    (w, rat)
}

#[test]
fn who_stands_on_a_cell_is_read_from_its_chunk_alone() {
    let (w, _) = crowded(Pos::new(61, 60));
    // No one stands there: every actor the reader is handed is looked at.
    let at = w.state.actor_at("world:0", Pos::new(62, 60)).map(|a| a.id);
    assert_eq!((at, probe::touched()), (None, 0));
}

#[test]
fn the_free_blows_of_a_step_read_none_of_the_actors_in_stored_chunks() {
    // Beside no one, so no reader stops at the first it meets.
    let (mut w, rat) = crowded(Pos::new(70, 60));
    let (from, to) = (Pos::new(70, 60), Pos::new(71, 60));
    w.flees(rat, to);
    w.step_away(rat, to, &mut Vec::new());
    w.step_up(rat, from, &mut Vec::new());
    assert_eq!(probe::touched(), 0);
}

#[test]
fn the_rest_watch_reads_none_of_the_actors_in_stored_chunks() {
    // The rat stands in focus, too far to disturb a rest: no one is looked at.
    let (mut w, _) = crowded(Pos::new(200, 200));
    assert_eq!(w.watched_in_sight(&mut None), Some(Vec::new()));
    assert_eq!(probe::touched(), 0);
}

#[test]
fn how_long_no_one_can_come_near_a_rest_reads_none_of_the_actors_in_stored_chunks() {
    // Frozen out of focus, they cannot come; the rat in focus is the one that can.
    let (w, _) = crowded(Pos::new(200, 200));
    assert!(w.out_of_view_for() < crate::time::Duration::seconds(u64::MAX));
    assert_eq!(probe::touched(), 0);
}

#[test]
fn the_player_companion_is_found_among_the_allies_alone() {
    let (mut w, rat) = crowded(Pos::new(61, 60));
    let companion = AllySource::Companion(CompanionData {
        lift: 0,
        name: "Snel".into(),
        grade: 1,
        scent: None,
        quarry: None,
    });
    let ally = Ally {
        master: w.state.player,
        source: companion,
        order: Order::Follow,
        retinue: false,
        until: None,
        rooted: false,
    };
    w.state.actors.set_ally(&w.content, rat, Some(ally));
    assert_eq!((w.companion(), probe::touched()), (Some(rat), 0));
}

#[test]
fn a_burst_touches_no_creature_outside_focus() {
    let loaded = [(0, 0), (1, 0), (2, 0)].map(|(x, y)| Chunk::new(x, y));
    let mut w = chunked_run(&loaded, Pos::new(60, 60));
    w.state.current_mut().anchor = Some(Chunk::new(0, 0));
    // Focus around (0, 0) ends at column 2 × CHUNK − 1.
    let inside = rat_at(&mut w, Pos::new(2 * CHUNK - 2, 60));
    let outside = rat_at(&mut w, Pos::new(2 * CHUNK, 60));
    let hp = |w: &World, id: ActorId| w.state.actors[&id].hp;
    let (before_in, before_out) = (hp(&w, inside), hp(&w, outside));
    let burst = Burst {
        spell: String::new(),
        radius: 2,
        damage: Roll::fixed(1),
        reroll: 0,
        kind: None,
        blast: 0,
        ice: None,
    };
    let center = Pos::new(2 * CHUNK - 1, 60);
    w.cast_burst(Caster::Place, (center, center), &burst, &mut Vec::new());
    assert!(hp(&w, inside) < before_in, "the burst reaches in focus");
    assert_eq!(hp(&w, outside), before_out);
}
