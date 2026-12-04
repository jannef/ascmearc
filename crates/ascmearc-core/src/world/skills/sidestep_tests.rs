//! Sidestepping a known trap (#476): a willing step onto a trap the player
//! knows of may avoid it, by a check of their dodge (Dexterity capped by armour, plus Dodge) against
//! the trap's difficulty (#2582), and what Dodging adds to it (#2829); a hidden trap, a step the player did not choose, and creatures keep the old
//! rules; an avoided trap stays, trains Dodge, and replays.

use crate::action::parse_actions;
use crate::content::{ContentFiles, TrapAvoid};
use crate::replay::Replay;
use crate::skills::{SkillId, Use};
use crate::test_support::draws;
use crate::test_support::last;
use crate::world::*;

/// A lit hall on the built-in content, the player at `@` with `stats` (a scenario's TOML, no
/// character: no talents): `a` a known arrow trap, `h` a hidden one, `p` a known pit, `o` an
/// open door with a known arrow trap.
fn world(map: &str, stats: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    let legend = r#"
[legend]
"@" = { terrain = "floor", spawn = "player" }
"a" = { terrain = "floor", trap = "arrow", known = true }
"h" = { terrain = "floor", trap = "arrow" }
"p" = { terrain = "floor", trap = "pit", known = true }
"o" = { terrain = "door_open", trap = "arrow", known = true }
"#;
    files.insert(
        "levels/sidestep_hall.toml",
        &format!("name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n{legend}"),
    );
    files.insert(
        "scenarios/sidestep_hall.toml",
        &format!(
            "name = \"Hall\"\nstart_level = \"sidestep_hall\"\nseed = 7\nhp = 1000\n{stats}\n"
        ),
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let w = World::new(content, "sidestep_hall", None).expect("world");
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

/// How many of the 144 natural rolls let the player avoid the known trap east of them now.
fn ways(world: &World) -> u32 {
    let kind = world.state.current().traps[&EAST].kind;
    let difficulty = world.content().trap(kind).difficulty;
    crate::check::ways(world.sidestep_modifier(), i32::from(difficulty))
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

/// How many of `tries` fresh worlds (`map`, `stats`; one built, then copied), each on its own
/// stream, step onto the trap east without setting it off.
fn avoided(map: &str, stats: &str, tries: u64) -> u64 {
    let fresh = world(map, stats);
    (0..tries)
        .filter(|&s| {
            let mut w = fresh.clone();
            w.state.seed = s;
            !sprung(&step(&mut w))
        })
        .count() as u64
}

fn dodging(world: &World) -> SkillId {
    let i = (world.content().skills().iter())
        .position(|s| s.id == "dodging")
        .expect("Dodging");
    SkillId(u8::try_from(i).expect("few skills"))
}

#[test]
fn the_check_is_dodge_and_the_bonus_against_the_trap_s_difficulty() {
    let w = world("####\n#@a#\n####\n", AVERAGE);
    let avoid = *w.content().trap_avoid();
    assert_eq!(avoid, TrapAvoid { bonus: 2 }, "data/traps.toml's [avoid]");
    assert_eq!(avoid.modifier(3), 5);
    // The arrow trap's difficulty (14) at dodge 0: 2d12 + 2 reaching 14, 89 of 144; the pit's
    // (13) is easier, the fireball's (17) harder.
    let arrow = w.content().trap(w.state.current().traps[&EAST].kind);
    assert_eq!(arrow.difficulty, 14);
    assert_eq!(ways(&w), 89);
    assert_eq!(avoid.ways(0, 13), 99);
    assert_eq!(avoid.ways(0, 17), 55);
    // No sure ends (#2578): out of reach is never, within it always.
    assert_eq!(avoid.ways(-20, 14), 0);
    assert_eq!(avoid.ways(20, 14), 144);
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
fn a_hidden_trap_always_goes_off() {
    for s in 0..40 {
        let mut w = world("#####\n#@h.#\n#####\n", AGILE);
        w.state.seed = s;
        assert!(sprung(&step(&mut w)), "stream {s}");
    }
}

#[test]
fn dodge_sets_the_odds_and_armour_caps_it() {
    let map = "#####\n#@a.#\n#####\n";
    // Against the arrow trap (14), with the bonus (2): Dexterity 10, dodge 0, 89 of 144; 18,
    // +4, 123; 4, -3, 55.
    assert_eq!(ways(&world(map, AVERAGE)), 89);
    assert_eq!(ways(&world(map, AGILE)), 123);
    assert_eq!(ways(&world(map, CLUMSY)), 55);
    // Plate armour caps Dexterity at +1: 99.
    let mut w = world(map, AGILE);
    let content = w.content().clone();
    let me = w.player_mut();
    me.inventory = std::iter::once(crate::object::Stack::one(
        content.object_id("plate_armour").expect("plate"),
    ))
    .collect();
    me.equipment
        .put(&[content.slot_id("body").expect("body")], 0);
    assert_eq!(w.trap_dodge(), 1);
    assert_eq!(ways(&w), 99);
    // The Dodge skill adds: Dodging 40 is +2 Dodge more, and +2 to the check besides (its
    // sidestep, #2829): 2 + 3 + 2 = 7, 129.
    let id = dodging(&w);
    w.player_mut().skills.add(id, 40);
    assert_eq!(w.trap_dodge(), 3);
    assert_eq!(ways(&w), 129);
    // On many streams, the odds show; the agile sometimes still sets it off.
    let agile = avoided(map, AGILE, 200);
    let clumsy = avoided(map, CLUMSY, 200);
    assert!((150..195).contains(&agile), "{agile} of 200 at 123 of 144");
    assert!((50..105).contains(&clumsy), "{clumsy} of 200 at 55 of 144");
}

#[test]
fn dodging_adds_to_the_check_on_steps_of_its_own() {
    // Dexterity 10, no armour: no dodge but Dodging's. The check's modifier is the `[avoid]`
    // bonus (2), the Dodge Dodging gives (20, 40, 60, 80, 100, then every 25), and its sidestep
    // (10, 30, 50, 70, 90, then every 50), interleaved.
    let fresh = world("####\n#@a#\n####\n", AVERAGE);
    let id = dodging(&fresh);
    let at = |value: i32| {
        let mut w = fresh.clone();
        w.player_mut().skills.add(id, value);
        (w.trap_dodge(), w.sidestep_modifier())
    };
    assert_eq!(
        [0, 9, 10, 19, 20, 29, 30, 50, 90, 100, 139, 140, 190, 999].map(at),
        [
            (0, 2),
            (0, 2),
            (0, 3),
            (0, 3),
            (1, 4),
            (1, 4),
            (1, 5),
            (2, 7),
            (4, 11),
            (5, 12),
            (6, 13),
            (6, 14),
            (8, 17),
            (40, 65),
        ]
    );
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
    let id = dodging(&w);
    w.player_mut().skills.add(id, 10);
    assert!(w.trains(Use::Dodge));
    rig(&mut w, true);
    let training = w.state.training.clone();
    step(&mut w);
    assert_ne!(w.state.training, training, "a mark's chance drawn");
}

#[test]
fn sidestepping_saves_and_replays() {
    let mut w = world("######\n#@apa#\n######\n", AVERAGE);
    let content = w.content().clone();
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:E move:E wait*2 move:E move:W*3").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let played = replay.run(content.clone()).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
    let saved = crate::save::decode(&crate::save::encode(&w), content).expect("loads");
    assert_eq!(saved.state(), w.state());
}
