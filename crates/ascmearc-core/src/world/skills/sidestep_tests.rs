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
    world_with(map, stats, |_| {})
}

/// [`world`] on the built-in content with `edit` made to its files.
fn world_with(map: &str, stats: &str, edit: impl FnOnce(&mut ContentFiles)) -> World {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    edit(&mut files);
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

fn dodging(world: &World) -> SkillId {
    let i = (world.content().skills().iter())
        .position(|s| s.id == "dodging")
        .expect("Dodging");
    SkillId(u8::try_from(i).expect("few skills"))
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
    world_with(map, AVERAGE, |files| {
        files.edit_table("traps", |t| {
            let t = set_after(t, "[avoid]", "bonus", "6");
            set_after(&t, "id = \"arrow\"", "difficulty", "19")
        });
    })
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
    // #2578: out of reach is never, within it always.
    let avoid = TrapAvoid { bonus: 6 };
    assert_eq!(avoid.modifier(3), 9);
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
fn a_hidden_trap_always_goes_off() {
    for s in 0..40 {
        let mut w = world("#####\n#@h.#\n#####\n", AGILE);
        w.state.seed = s;
        assert!(sprung(&step(&mut w)), "stream {s}");
    }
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
    clumsy.state.seed = agile.state.seed;
    assert!(!sprung(&step(&mut agile)), "avoided");
    assert!(sprung(&step(&mut clumsy)), "set off");
}

#[test]
fn plate_armour_lowers_an_agile_players_dodge() {
    let map = "#####\n#@a.#\n#####\n";
    let mut w = world(map, AGILE);
    let bare = w.trap_dodge();
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(
        std::iter::once(crate::object::Stack::one(
            content.object_id("plate_armour").expect("plate"),
        ))
        .collect(),
        &content,
    );
    me.edit(&content)
        .inventory
        .put_on(&[content.slot_id("body").expect("body")], 0, &content);
    assert!(w.trap_dodge() < bare, "{} of {bare}", w.trap_dodge());
}

#[test]
fn dodging_raises_the_sidestep_modifier() {
    let mut w = world("#####\n#@a.#\n#####\n", AVERAGE);
    let before = w.sidestep_modifier();
    let id = dodging(&w);
    w.edit_player().skills.add(id, 40);
    assert!(w.sidestep_modifier() > before);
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
        w.edit_player().skills.add(id, value);
        (w.trap_dodge(), w.sidestep_modifier())
    };
    assert_eq!(
        [0, 9, 10, 19, 20, 29, 30, 50, 90, 100, 139, 140, 190, 255].map(at),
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
            (11, 21),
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
    w.edit_player().skills.add(id, 10);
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
