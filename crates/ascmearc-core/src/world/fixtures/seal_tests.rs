//! Seal gates, seal-stones, and levels where teleports fail (`seal.rs`), placed by hand on the
//! showcase's chest hall: a gate opens from its inner side and never from the front, a stone
//! opens exactly its mark's gates, nothing else opens a gate, the seals are saved, and on a
//! `no_teleport` level every teleport fails and says so.

use crate::content::{SealGate, SealStone, Trap};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::test_support::{builtin, last_text, rig, run, said_text};
use crate::world::*;

const HOLDS: &str = "The gate does not move. It bears the sign of the hand.";
const FAILS: &str = "Something in the air here holds you where you are.";

fn world() -> World {
    World::new(builtin(), "chests", None).expect("the chest hall")
}

fn terrain(w: &World, id: &str) -> crate::content::TerrainId {
    w.content().terrain_id(id).expect(id)
}

fn at(w: &World, p: Pos) -> String {
    let t = w.state.current().terrain[p];
    w.content().terrain(t).id.clone()
}

/// A gate of `mark` at `p`, opening from its `inner` side.
fn gate(w: &mut World, p: Pos, mark: &str, inner: Dir) {
    let shut = terrain(w, "seal_gate");
    w.set_terrain(p, shut);
    let mark = mark.to_string();
    (w.state.current_mut().record.seals.gates).insert(p, SealGate { mark, inner });
}

/// A stone of `mark` at `p`.
fn stone(w: &mut World, p: Pos, mark: &str) {
    let t = terrain(w, "seal_stone");
    w.set_terrain(p, t);
    let mark = mark.to_string();
    (w.state.current_mut().record.seals.stones).insert(
        p,
        SealStone {
            mark,
            struck: false,
        },
    );
}

/// The player's cell and the gate's east of it, with floor east of the gate: the gate opens
/// from the east.
fn east_gate(w: &mut World) -> (Pos, Pos) {
    let here = w.player_pos();
    let (g, beyond) = (here.step(Dir::E), here.step(Dir::E).step(Dir::E));
    let floor = terrain(w, "floor");
    w.set_terrain(beyond, floor);
    gate(w, g, "hand", Dir::E);
    (here, g)
}

#[test]
fn a_gate_holds_from_the_front_and_says_its_sign() {
    let mut w = world();
    let (here, g) = east_gate(&mut w);
    let time = w.state.time;
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), here);
    assert_eq!(at(&w, g), "seal_gate");
    assert_eq!(last_text(&w), HOLDS);
    assert_eq!(w.state.time, time, "no time spent");
    // A diagonal bump from the front side holds too.
    let floor = terrain(&w, "floor");
    w.set_terrain(here.step(Dir::N), floor);
    w.player_mut().pos = here.step(Dir::N);
    w.apply(&Action::Move(Dir::SE));
    assert_eq!(at(&w, g), "seal_gate");
}

#[test]
fn a_gate_opens_for_good_when_bumped_from_its_inner_side() {
    for (from, dir) in [(Dir::E, Dir::W), (Dir::NE, Dir::SW)] {
        let mut w = world();
        let (_, g) = east_gate(&mut w);
        let floor = terrain(&w, "floor");
        let inside = g.step(from);
        w.set_terrain(inside, floor);
        w.player_mut().pos = inside;
        let time = w.state.time;
        w.apply(&Action::Move(dir));
        assert_eq!(at(&w, g), "seal_gate_open", "from {from:?}");
        assert_eq!(w.player_pos(), inside, "the bump opens it, no step");
        assert!(said_text(
            &w,
            "From this side the gate swings open, and stays open."
        ));
        assert!(w.state.time > time, "it takes a door's time");
        // Open, it is walked through both ways.
        w.apply(&Action::Move(dir));
        assert_eq!(w.player_pos(), g);
        w.apply(&Action::Move(Dir::W));
        assert_eq!(w.player_pos(), g.step(Dir::W));
    }
}

#[test]
fn a_stone_opens_exactly_the_gates_of_its_mark_and_only_once() {
    let mut w = world();
    let (here, g) = east_gate(&mut w);
    // A second gate of the hand and one of the eye, somewhere else on the level.
    let (g2, eye) = (Pos::new(here.x + 4, here.y), Pos::new(here.x + 5, here.y));
    gate(&mut w, g2, "hand", Dir::S);
    gate(&mut w, eye, "eye", Dir::S);
    let s = here.step(Dir::W);
    stone(&mut w, s, "hand");
    w.apply(&Action::Move(Dir::W));
    assert_eq!(w.player_pos(), here, "struck, not stepped on");
    assert_eq!(
        last_text(&w),
        "You strike the stone with the sign of the hand. Stone grinds on stone."
    );
    assert_eq!(at(&w, g), "seal_gate_open");
    assert_eq!(at(&w, g2), "seal_gate_open");
    assert_eq!(at(&w, eye), "seal_gate", "another mark's gate stays shut");
    assert_eq!(at(&w, s), "seal_stone", "the stone stays");
    assert!(w.state.current().record.seals.stones[&s].struck);
    let time = w.state.time;
    w.apply(&Action::Move(Dir::W));
    assert_eq!(
        last_text(&w),
        "The stone has been struck; nothing more stirs."
    );
    assert_eq!(w.state.time, time);
    // The way east is open now.
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), g);
}

#[test]
fn nothing_but_its_stone_and_its_inner_side_opens_a_gate() {
    let mut w = world();
    let (here, g) = east_gate(&mut w);
    // A kick hurts, as against any wall, and leaves it standing.
    w.apply(&Action::Kick(Dir::E));
    assert_eq!(at(&w, g), "seal_gate");
    assert!(last_text(&w).contains("seal gate"), "{}", last_text(&w));
    // Opening, picking, and Knock act on doors and locks alone; digging and blasts on terrain
    // that breaks: the gate is neither.
    w.apply(&Action::Open(Dir::E));
    assert_eq!(at(&w, g), "seal_gate");
    for id in ["seal_gate", "seal_gate_open", "seal_stone"] {
        let def = w.content().terrain(terrain(&w, id));
        assert!(!def.is_closed_door() && !def.is_shut_chest(), "{id}");
        assert!(def.breaks.is_none(), "{id}: nothing digs or blasts it");
        assert!(def.burn.is_none(), "{id}");
    }
    assert!(!w.state.current().locks.contains_key(&g));
    assert_eq!(w.player_pos(), here);
}

#[test]
fn the_seals_are_saved_and_left_out_when_there_are_none() {
    let mut w = world();
    let plain = serde_json::to_string(w.state.current()).expect("saves");
    assert!(!plain.contains("seals") && !plain.contains("no_teleport"));
    let (here, _) = east_gate(&mut w);
    stone(&mut w, here.step(Dir::W), "eye");
    w.state.current_mut().record.no_teleport = true;
    w.apply(&Action::Move(Dir::W));
    let level = w.state.current();
    let saved = serde_json::to_string(level).expect("saves");
    let back: LevelState = serde_json::from_str(&saved).expect("loads");
    assert_eq!(&back, level);
    assert_eq!(back.record.seals.gates.len(), 1);
    assert!(back.record.seals.stones.values().all(|s| s.struck));
    assert!(back.record.no_teleport);
}

#[test]
fn a_run_that_strikes_a_stone_and_walks_through_plays_the_same() {
    let play = || {
        let mut w = world();
        let (here, _) = east_gate(&mut w);
        stone(&mut w, here.step(Dir::W), "hand");
        run(&mut w, "move:E move:W move:E move:E wait");
        assert_eq!(w.player_pos(), here.step(Dir::E).step(Dir::E));
        w.state_hash()
    };
    assert_eq!(play(), play());
}

/// The chest hall with teleports failing.
fn barred() -> World {
    let mut w = world();
    w.state.current_mut().record.no_teleport = true;
    w
}

#[test]
fn a_teleport_fails_for_the_player_and_a_creature() {
    let mut w = barred();
    let mimic = (w.state.actors.values())
        .find(|a| a.pos == Pos::new(16, 4))
        .map(|a| a.id)
        .expect("the mimic");
    for victim in [w.state.player, mimic] {
        let here = w.state.actors[&victim].pos;
        assert!(!w.teleport(victim, here, &mut Vec::new()));
        assert_eq!(w.state.actors[&victim].pos, here);
    }
    assert!(said_text(&w, FAILS));
}

#[test]
fn a_teleport_trap_holds_its_victim_where_it_stands() {
    let mut w = barred();
    let kind = w.content().trap_id("teleport").expect("a teleport trap");
    let content = w.content.clone();
    let to = w.player_pos().step(Dir::E);
    let trap = Trap::new(kind, content.trap(kind), false, None);
    w.state.current_mut().traps.insert(to, trap);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), to);
    assert!(said_text(&w, FAILS));
}

#[test]
fn a_potion_of_blinking_fails() {
    let mut w = barred();
    let potion = w.content().object_id("potion_of_blinking").expect("potion");
    w.player_mut().inventory = vec![Stack::one(potion)];
    let here = w.player_pos();
    run(&mut w, "eat:a");
    assert_eq!(w.player_pos(), here);
    assert!(said_text(&w, FAILS));
    assert!(!said_text(&w, "In a blink, you are elsewhere."));
}

#[test]
fn the_blink_spell_is_refused_with_nothing_spent() {
    let mut w = barred();
    let blink = w.content().spell_id("blink").expect("blink");
    let me = w.player_mut();
    me.spells.insert(blink, 1);
    (me.mana_base, me.mana) = (400, 400);
    let (here, time) = (w.player_pos(), w.state.time);
    w.apply(&Action::Cast("blink".into(), None));
    assert_eq!(w.player_pos(), here);
    assert_eq!(w.state.player().mana, 400);
    assert_eq!(w.state.time, time);
    assert_eq!(last_text(&w), FAILS);
}

#[test]
fn an_unstable_room_warps_no_one() {
    let mut w = barred();
    let unstable = w.content().room_effects().id("unstable").expect("unstable");
    w.state.current_mut().record.pervading = Some(unstable);
    let chance = u32::from(
        w.state
            .current()
            .effects_at(w.content(), w.player_pos())
            .warp(),
    );
    rig(&mut w, "warp/player", |rng| rng.chance(chance));
    let to = w.player_pos().step(Dir::E);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), to);
    assert!(said_text(&w, FAILS));
    assert!(!said_text(&w, "You are wrenched elsewhere."));
}

#[test]
fn a_teleport_works_where_the_level_lets_it() {
    let mut w = world();
    let (player, here) = (w.state.player, w.player_pos());
    assert!(w.teleport(player, here, &mut Vec::new()));
    assert_ne!(w.player_pos(), here);
    assert!(!said_text(&w, FAILS));
}

#[test]
fn look_mode_reads_a_seen_gates_sign() {
    let mut w = world();
    let (here, g) = east_gate(&mut w);
    let far = Pos::new(here.x + 30, here.y + 30);
    w.apply(&Action::Wait);
    let view = w.perception();
    let sign = view.seal_sign(g).expect("a seen gate's sign");
    let text = crate::messages::english_arg(w.content(), &sign, "");
    assert_eq!(text, "It bears the sign of the hand.");
    assert!(view.seal_sign(here).is_none(), "the floor bears none");
    assert!(view.seal_sign(far).is_none(), "nor a cell out of sight");
}

#[test]
fn a_hostile_ghost_seen_in_a_gate_is_struck_not_bumped() {
    let mut w = world();
    let (here, g) = east_gate(&mut w);
    let spawn = crate::content::CreatureSpawn {
        creature: w.content().creature_id("banshee").expect("a banshee"),
        faction: None,
        alignment: None,
        npc: None,
        pos: g,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let ghost = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    w.state.actors.get_mut(&ghost).unwrap().hp = 100_000;
    w.player_mut().hp = 100_000;
    crate::test_support::known(&mut w, ghost);
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    assert!(w.perception.sees_actors_at(g));
    let time = w.state.time;
    w.apply(&Action::Move(Dir::E));
    assert!(w.state.time > time, "a blow takes time");
    assert!(!said_text(&w, HOLDS), "not told the sign");
    assert_eq!(at(&w, g), "seal_gate");
    assert_eq!(w.player_pos(), here);
}
