//! Sidestepping a known trap: a willing step onto a trap the player
//! knows of may avoid it, by a check of their dodge (Dexterity capped by armour, plus Dodge) against
//! the trap's difficulty, and what Dodging adds to it; a hidden trap, a step the player did not
//! choose, and creatures keep the old
//! rules; an avoided trap stays, trains Dodge, and replays.

use crate::action::parse_actions;
use crate::content::TrapAvoid;
use crate::skills::{Effect, Use};
use crate::test_support::{Scene, draws, last, object, outfit, scene, trained};
use crate::world::*;

/// A lit hall, the player at `@` with `stats` (a scenario's TOML, no character: no talents): `a` a
/// known arrow trap, `h` a hidden one, `p` a known pit, `o` an open door with a known arrow trap.
fn hall(map: &str, stats: &str) -> Scene {
    (scene(map).without_hunger().start(stats).seed(7))
        .legend('a', "trap = \"arrow\", known = true")
        .legend('h', "trap = \"arrow\"")
        .legend('p', "trap = \"pit\", known = true")
        .legend(
            'o',
            "terrain = \"door_open\", trap = \"arrow\", known = true",
        )
}

fn world(map: &str, stats: &str) -> World {
    let w = hall(map, stats).world();
    let talents = w.state.player().talent_mods(w.content());
    assert!(
        !talents.delving.sure_step && !talents.delving.pit_proof,
        "no Light step"
    );
    w
}

const AVERAGE: &str = "stats = { dexterity = 10 }";
const AGILE: &str = "stats = { dexterity = 18 }";
const CLUMSY: &str = "stats = { dexterity = 4 }";

/// The player at (1, 1) with the trap east of them at (2, 1).
const EAST: Pos = Pos::new(2, 1);

fn step(world: &mut World) -> Outcome {
    world.apply(&parse_actions("move:E").expect("action")[0])
}

fn sprung(out: &Outcome) -> bool {
    (out.events.iter()).any(|e| matches!(e, Event::TrapSprung { .. }))
}

/// Rigs the seed so that the next sidestep's check against the trap east avoids it (`avoid`) or
/// fails.
fn rig(world: &mut World, avoid: bool) {
    let kind = world.state.current().traps[&EAST].kind;
    let difficulty = i32::from(world.content().trap(kind).difficulty);
    let modifier = world.sidestep_modifier();
    crate::test_support::rig(world, "sidestep/player", |rng| {
        crate::check::makes(crate::combat::roll_natural(rng), modifier, difficulty) == avoid
    });
}

/// `text` with the first `key = …` line after `anchor` set to `key = value`; `text` unchanged
/// without `anchor`.
fn set_after(text: &str, anchor: &str, key: &str, value: &str) -> String {
    let Some(at) = text.find(anchor) else {
        return text.to_string();
    };
    let line = format!("\n{key} =");
    let start = at + text[at..].find(&line).unwrap_or_else(|| panic!("no {key}")) + 1;
    let end = start + text[start..].find('\n').unwrap_or(text.len() - start);
    format!("{}{key} = {value}{}", &text[..start], &text[end..])
}

/// [`world`] on a fixture: the `[avoid]` bonus 6 and the arrow trap's difficulty 19.
fn fixture_world(map: &str) -> World {
    (hall(map, AVERAGE).rewrite("traps", |t| {
        let t = set_after(t, "[avoid]", "bonus", "6");
        set_after(&t, "id = \"arrow\"", "difficulty", "19")
    }))
    .world()
}

/// A step east onto the fixture's arrow trap, its check rigged on the natural roll that makes
/// dodge + 6 against 19 at its edge (`made`) or fails it by one.
fn fixture_step(made: bool) -> bool {
    let mut w = fixture_world("#####\n#@a.#\n#####\n");
    let kind = w.state.current().traps[&EAST].kind;
    assert_eq!(w.content().trap(kind).difficulty, 19, "the fixture's");
    assert_eq!(
        *w.content().trap_avoid(),
        TrapAvoid { bonus: 6 },
        "the fixture's"
    );
    let modifier = w.trap_dodge() + 6;
    crate::test_support::rig_check(&mut w, "sidestep/player", modifier, 19, made);
    !sprung(&step(&mut w))
}

#[test]
fn a_roll_reaching_the_traps_difficulty_with_dodge_and_the_bonus_avoids_it() {
    assert!(fixture_step(true));
}

#[test]
fn a_roll_one_short_of_the_traps_difficulty_with_dodge_and_the_bonus_sets_it_off() {
    assert!(!fixture_step(false));
}

#[test]
fn the_check_has_no_sure_ends() {
    // Out of reach is never, within it always.
    let avoid = TrapAvoid { bonus: 6 };
    assert_eq!([avoid.ways(-30, 19), avoid.ways(30, 19)], [0, 144]);
}

#[test]
fn a_known_trap_avoided_stays_and_costs_the_step() {
    let mut w = world("#####\n#@a.#\n#####\n", AVERAGE);
    rig(&mut w, true);
    let before = w.state.current().traps[&EAST];
    let hp = w.state.player().hp;
    let out = step(&mut w);
    assert!(!sprung(&out));
    assert_eq!(w.player_pos(), EAST);
    assert_eq!(
        w.state.current().traps[&EAST],
        before,
        "untouched, charges too"
    );
    assert_eq!(last(&w), "You deftly avoid the arrow trap.");
    assert_eq!(w.state.player().hp, hp);
}

#[test]
fn a_known_trap_not_avoided_goes_off() {
    let mut w = world("#####\n#@a.#\n#####\n", AVERAGE);
    rig(&mut w, false);
    assert!(sprung(&step(&mut w)));
}

#[test]
fn a_pit_is_stepped_over_lightly() {
    let mut w = world("#####\n#@p.#\n#####\n", AVERAGE);
    rig(&mut w, true);
    assert!(!sprung(&step(&mut w)));
    assert_eq!(last(&w), "You step lightly over the pit.");
}

#[test]
fn a_hidden_trap_goes_off_on_a_roll_that_would_avoid_a_known_one() {
    let mut w = world("#####\n#@h.#\n#####\n", AGILE);
    rig(&mut w, true);
    assert!(sprung(&step(&mut w)));
}

#[test]
fn the_agile_avoid_a_known_trap_on_a_roll_the_clumsy_set_it_off_on() {
    // The roll an agile player avoids it on at their edge: the clumsy, a lower dodge, fail on it.
    let map = "#####\n#@a.#\n#####\n";
    let mut agile = world(map, AGILE);
    let kind = agile.state.current().traps[&EAST].kind;
    let difficulty = i32::from(agile.content().trap(kind).difficulty);
    let modifier = agile.sidestep_modifier();
    crate::test_support::rig_check(&mut agile, "sidestep/player", modifier, difficulty, true);
    let mut clumsy = world(map, CLUMSY);
    assert!(clumsy.sidestep_modifier() < agile.sidestep_modifier());
    clumsy.reseed(agile.state.seed);
    assert!(!sprung(&step(&mut agile)), "avoided");
    assert!(sprung(&step(&mut clumsy)), "set off");
}

#[test]
fn plate_armour_lowers_an_agile_players_dodge() {
    let map = "#####\n#@a.#\n#####\n";
    let mut w = world(map, AGILE);
    let bare = w.trap_dodge();
    let (player, plate) = (w.state.player, object(&w, "plate_armour"));
    outfit(&mut w, player, [crate::object::Stack::one(plate)]);
    assert!(w.trap_dodge() < bare, "{} of {bare}", w.trap_dodge());
}

#[test]
fn dodging_adds_its_dodge_and_its_own_sidestep_to_the_modifier() {
    let mut w = world("#####\n#@a.#\n#####\n", AVERAGE);
    let (dodge, before) = (w.trap_dodge(), w.sidestep_modifier());
    trained(&mut w, "dodging", Some(100));
    let own = (w.state.player()).skill_effect(w.content(), Effect::Sidestep);
    let more = w.trap_dodge() - dodge;
    assert!(own > 0 && more > 0, "{own}, {more}");
    assert_eq!(w.sidestep_modifier(), before + more + own);
}

#[test]
fn a_step_not_chosen_and_a_doors_trap_get_no_chance() {
    // Set off from elsewhere than a willing step (a step the player was turned into, a
    // creature's): the old rule.
    let mut w = world("#####\n#@a.#\n#####\n", AGILE);
    rig(&mut w, true);
    let player = w.state.player;
    let mut events = Vec::new();
    w.step_onto_trap(EAST, player, &mut events);
    assert!(events.iter().any(|e| matches!(e, Event::TrapSprung { .. })));
    // Through an open door with a known trap: nothing goes off, nothing is drawn.
    let mut w = world("#####\n#@o.#\n#####\n", AGILE);
    let rng = draws(&w);
    assert!(!sprung(&step(&mut w)));
    assert_eq!(draws(&w), rng);
}

#[test]
fn avoiding_a_trap_may_train_dodge() {
    let mut w = world("#####\n#@a.#\n#####\n", AVERAGE);
    trained(&mut w, "dodging", Some(10));
    assert!(w.trains(Use::Dodge));
    rig(&mut w, true);
    let training = w.state.training.clone();
    step(&mut w);
    assert_ne!(w.state.training, training, "a mark's chance drawn");
}

#[test]
fn sidestepping_saves_and_replays() {
    let w = world("######\n#@apa#\n######\n", AVERAGE);
    crate::test_support::replays_and_saves(w, "move:E move:E wait*2 move:E move:W*3");
}
