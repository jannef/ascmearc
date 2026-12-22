//! Rigging traps (the craftsperson design §7.6): one trained in
//! Disable device rigs a tripwire, stakes, or a pitfall beside them; the refusals, the wall rule,
//! the check and its failure by `snaps_by`, the kill credited, the sidestep of one's own trap, the
//! menu, saves and replays.

use super::rigged::{natural_for, rig_naturals};
use crate::ability::Ability;
use crate::action::parse_actions;
use crate::content::{ClassActive, Trap};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::{
    Rolled, builtin, carried, gives, last_text, refuses, rig, run, said as texts, scene,
    times_said_part,
};
use crate::world::*;

/// A lit hall on the built-in content, the player at `@` as a human craftsperson trained in
/// Disable device, every score 10, born under no sign (no gift of theirs saves them); `r` a rat.
fn world(map: &str) -> World {
    world_with(map, true)
}

/// [`world`], trained in Disable device (`trained`) or not.
fn world_with(map: &str, trained: bool) -> World {
    world_as(map, trained, "human", "craftsperson")
}

/// [`world_with`] as a character of `race` and `class`.
fn world_as(map: &str, trained: bool, race: &str, class: &str) -> World {
    world_asking(map, trained, race, class, "apple")
}

/// [`world_as`], the showcase gardener's quest asking for `asked` in place of apples
/// (a fixed quest: its object is kept from the start, `untakeable.rs`).
fn world_asking(map: &str, trained: bool, race: &str, class: &str, asked: &str) -> World {
    let mut w = (scene(map).without_hunger().in_campaign("showcase"))
        .legend('r', "creature = \"rat\"")
        .legend('+', "terrain = \"door_closed\"")
        .legend('~', "terrain = \"shallow_water\"")
        .legend('_', "terrain = \"altar\"")
        .character(&format!("{race},{class}"))
        .edit(
            "quests",
            "target = \"apple\"",
            &format!("target = \"{asked}\""),
        )
        .seed(7)
        .world();
    crate::test_support::born_under(&mut w, None);
    if trained {
        let disable = w
            .content
            .skill_id("disable_device")
            .expect("disable_device");
        w.edit_player().skills.add(disable, 10);
    }
    w.edit_player().stats = crate::stats::Stats::new(
        crate::stats::PerStat::splat(10),
        crate::stats::PerStat::splat(40),
    );
    w
}

const HALL: &str = "#######\n#.....#\n#.@...#\n#.....#\n#######\n";

/// East of the player in [`HALL`].
const EAST: Pos = Pos::new(3, 2);

/// A billet of wood and a knife.
fn billet(world: &mut World) {
    let content = world.content.clone();
    gives(world, "knife", 1);
    let wood = world.content.material_id("wood").expect("wood");
    let stack = crate::piece::make(&world.content, wood, 1).expect("a billet");
    world.edit_player().inventory.push(stack, &content);
}

/// Rigs the check of `rig`, drawn as its listed time is up, to come to `margin` (0: made at
/// the edge, -1: failed at it, `-snaps_by`: sprung on the rigger).
fn rig_check(w: &mut World, rig: &str, margin: i32) {
    let content = w.content.clone();
    let rules = content.rigs();
    let def = rules.rig(rules.id(rig).expect(rig));
    let time = (w.perception().rigs().into_iter())
        .find(|r| r.id == rig)
        .expect(rig)
        .time;
    let modifier = w.rig_modifier();
    let natural = natural_for(margin, modifier, rules.difficulty(def));
    rig_naturals(w, time.as_seconds(), "rig/player", [natural]);
}

/// `rig` (`rig:<rig>:<dir>`) rigged with its check made at the edge.
fn rigged(w: &mut World, rig: &str, dir: &str) {
    rig_check(w, rig, 0);
    run(w, &format!("rig:{rig}:{dir}"));
}

/// [`HALL`] with five arrows carried and a tripwire rigged east, made.
fn tripwire() -> World {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 5);
    rigged(&mut w, "tripwire", "E");
    w
}

#[test]
fn a_tripwire_takes_up_to_three_arrows_as_its_charges() {
    let w = tripwire();
    assert!(times_said_part(&w, "You rig a tripwire across the way.") > 0);
    let trap = w.state.current().traps[&EAST];
    assert_eq!(trap.charges, Some(3));
    assert_eq!(w.content.trap(trap.kind).id, "rigged_arrows");
    assert_eq!(carried(&w, "arrow"), 2);
}

#[test]
fn a_rigged_trap_is_known_and_rigged() {
    let w = tripwire();
    let trap = w.state.current().traps[&EAST];
    assert!(trap.known && trap.rigged);
    assert_eq!(w.perception().known_traps(), vec![(EAST, trap.kind)]);
    assert!(w.perception().rigged(EAST));
}

#[test]
fn a_rig_takes_its_listed_time() {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 3);
    let listed = w.perception().rigs()[0].time;
    assert_eq!(listed, crate::time::Duration::seconds(300));
    let start = w.state.time;
    rigged(&mut w, "tripwire", "E");
    assert_eq!(w.state.time.since(start), listed);
}

#[test]
fn the_truth_dump_names_a_rigged_trap_and_its_charges() {
    let w = tripwire();
    let truth = crate::dump::layer_rows(&w, crate::dump::Layer::Truth).join("\n");
    assert!(
        truth.contains("trap rigged_arrows at (3, 2): 3 charges (rigged)"),
        "{truth}"
    );
}

/// Rigging is Disable device's: one trained in it rigs, whatever their class.
#[test]
fn one_trained_in_disable_device_may_rig() {
    let mut w = world_as(HALL, true, "human", "warrior");
    gives(&mut w, "arrow", 3);
    rigged(&mut w, "tripwire", "E");
    assert!(w.state.current().traps[&EAST].rigged);
}

/// One untrained in Disable device rigs nothing: no rig is listed, and none is rigged; a
/// craftsperson of level 25 too, the class's level table giving no rigging.
#[test]
fn one_untrained_may_not() {
    let mut w = world_as(HALL, false, "human", "craftsperson");
    w.grant_class(25, false);
    gives(&mut w, "arrow", 3);
    assert!(w.perception().rigs().is_empty());
    run(&mut w, "rig:tripwire:E");
    assert!(w.state.current().traps.is_empty());
}

/// A kobold of any class rigs from level 1, by the Disable device their race trains.
#[test]
fn a_kobold_warrior_rigs_a_tripwire() {
    let mut w = world_as(HALL, false, "kobold", "warrior");
    gives(&mut w, "arrow", 3);
    rigged(&mut w, "tripwire", "E");
    assert!(w.state.current().traps[&EAST].rigged);
}

#[test]
fn a_rig_trains_dexterity() {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 3);
    let spent = w.start_rig("tripwire", Some(crate::geom::Dir::E));
    assert_eq!(
        super::work::stat_of(&w, spent),
        Some(crate::stats::Stat::Dexterity)
    );
}

#[test]
fn quick_hands_rigs_in_half_the_time() {
    let took = |quick: bool| {
        let mut w = world(HALL);
        if quick {
            w.player_takes("quick_hands", None);
        }
        gives(&mut w, "arrow", 3);
        let listed = w.perception().rigs()[0].time;
        let start = w.state.time;
        rigged(&mut w, "tripwire", "E");
        assert!(times_said_part(&w, "You rig a tripwire") > 0);
        (listed, w.state.time.since(start))
    };
    let (plain_listed, plain) = took(false);
    let (quick_listed, quick) = took(true);
    assert_eq!(quick_listed.as_seconds() * 2, plain_listed.as_seconds());
    assert_eq!(quick.as_seconds() * 2, plain.as_seconds());
}

#[test]
fn two_arrows_give_two_charges() {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 2);
    rigged(&mut w, "tripwire", "E");
    assert_eq!(w.state.current().traps[&EAST].charges, Some(2));
    assert_eq!(carried(&w, "arrow"), 0);
}

#[test]
fn stakes_take_a_billet_and_keep_the_knife() {
    let mut w = world(HALL);
    billet(&mut w);
    rigged(&mut w, "stakes", "E");
    let w2 = w;
    assert!(times_said_part(&w2, "You set sharpened stakes") > 0);
    let trap = w2.state.current().traps[&EAST];
    assert_eq!(w2.content.trap(trap.kind).id, "rigged_stakes");
    assert_eq!(trap.charges, Some(2));
    assert!(
        w2.state
            .player()
            .inventory
            .iter()
            .all(|s| { w2.content.object(s.object).id != crate::piece::ID })
    );
    assert_eq!(carried(&w2, "knife"), 1);
}

/// A pitfall: the pick-axe ready in the Tool slot, kept.
#[test]
fn a_pitfall_takes_a_digging_tool_ready_and_keeps_it() {
    let mut w = world(HALL);
    gives(&mut w, "pick_axe", 1);
    let pick = (w.state.player().inventory.iter())
        .position(|s| w.content.object(s.object).id == "pick_axe")
        .expect("the pick");
    run(&mut w, &format!("equip:tool:{pick}"));
    rigged(&mut w, "pitfall", "W");
    assert!(times_said_part(&w, "You dig a pit") > 0);
    let west = Pos::new(1, 2);
    let trap = w.state.current().traps[&west];
    assert_eq!(w.content.trap(trap.kind).id, "rigged_pit");
    assert_eq!(trap.charges, Some(3));
    assert_eq!(carried(&w, "pick_axe"), 1);
}

#[test]
fn a_failed_check_rigs_nothing_and_keeps_the_arrows() {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 3);
    rig_check(&mut w, "tripwire", -1);
    run(&mut w, "rig:tripwire:E");
    assert!(times_said_part(&w, "The rig will not hold.") > 0);
    assert!(!w.state.current().traps.contains_key(&EAST));
    assert_eq!(carried(&w, "arrow"), 3);
}

#[test]
fn a_check_failed_by_snaps_by_springs_it_on_the_rigger_and_leaves_it_a_charge_less() {
    let mut w = world(HALL);
    // Dexterity 1 (−5): only so clumsy a rigger can fail by `snaps_by` (10) against 10.
    let mut scores = crate::stats::PerStat::splat(10);
    scores[crate::stats::Stat::Dexterity] = 1;
    w.edit_player().stats = crate::stats::Stats::new(scores, crate::stats::PerStat::splat(40));
    billet(&mut w);
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    let snaps_by = w.content.rigs().snaps_by;
    rig_check(&mut w, "stakes", -snaps_by);
    run(&mut w, "rig:stakes:E");
    assert!(times_said_part(&w, "A stake springs loose as you set it!") > 0);
    let trap = w.state.current().traps[&EAST];
    assert_eq!(trap.charges, Some(1));
    assert!(trap.rigged && trap.known);
    assert!(
        texts(&w)
            .iter()
            .any(|t| t.contains("Sharpened stakes spring up!"))
    );
}

/// What a rig would use up is never a quest's object (`untakeable.rs`).
#[test]
fn a_quests_arrows_are_never_rigged() {
    let mut w = world_asking(HALL, true, "human", "craftsperson", "arrow");
    gives(&mut w, "arrow", 3);
    refuses(&mut w, "rig:tripwire:E", "You keep 3 arrows for a quest.");
    assert_eq!(carried(&w, "arrow"), 3);
    assert!(!w.state.current().traps.contains_key(&EAST));
}

#[test]
fn refusals_take_no_time() {
    // Empty-handed, then with arrows.
    let mut w = world(HALL);
    refuses(&mut w, "rig:tripwire:E", "You have nothing to rig it with.");
    refuses(&mut w, "rig:pitfall:E", "You have no digging tool ready.");
    gives(&mut w, "arrow", 3);
    refuses(&mut w, "rig:tripwire", "Which way?");
    refuses(&mut w, "rig:snare:E", "There is no rig `snare`.");
    // A tripwire with no wall within two cells in a straight line.
    let open = "#########
#.......#
#.......#
#.......#
#...@...#
#.......#
#.......#
\
                #.......#
#########
";
    let no_room = "There is no room to rig a trap there.";
    // A wall, an altar (no bare ground), a door, water, someone seen there.
    for (map, line) in [
        (
            "#####
#@#.#
#####
",
            no_room,
        ),
        (
            "#####
#@_.#
#####
",
            no_room,
        ),
        (
            "#####
#@+.#
#####
",
            "A trap cannot be rigged in a way through.",
        ),
        (
            "#####
#@~.#
#####
",
            "A trap cannot be rigged in water or on ice.",
        ),
        (
            "#####
#@r.#
#####
",
            "Someone is in the way.",
        ),
        (open, "There is no wall near enough to fix it to."),
    ] {
        let mut w = world(map);
        gives(&mut w, "arrow", 3);
        refuses(&mut w, "rig:tripwire:E", line);
    }
    // A known trap there already.
    let mut w = world(HALL);
    gives(&mut w, "arrow", 6);
    let kind = w.content.trap_id("rigged_arrows").expect("arrows");
    w.state.current_mut().traps.insert(
        EAST,
        Trap {
            kind,
            known: true,
            charges: Some(3),
            dir: None,
            rigged: true,
        },
    );
    refuses(&mut w, "rig:tripwire:E", "There is a trap there already.");
}

#[test]
fn untrained_it_is_refused() {
    let mut w = world_with(HALL, false);
    gives(&mut w, "arrow", 3);
    refuses(&mut w, "rig:tripwire:E", "You have no such ability.");
}

#[test]
fn the_menu_and_the_rig_list_say_what_is_lacking() {
    let mut w = world(HALL);
    let view = w.perception();
    let own = (view.abilities().into_iter())
        .find(|a| a.ability == Ability::Class(ClassActive::Rig))
        .expect("Rig a trap in the menu");
    assert_eq!(own.unavailable, None);
    let rows = view.rigs();
    let words = |why: &crate::lang::MessageId| {
        crate::test_support::english_of(w.content(), &why.clone().into())
    };
    let lacking: Vec<_> = (rows.iter())
        .map(|r| (r.id.as_str(), r.lacking.as_ref().map(words)))
        .collect();
    let lacking: Vec<_> = (lacking.iter())
        .map(|(id, why)| (*id, why.as_deref()))
        .collect();
    assert_eq!(
        lacking,
        [
            ("tripwire", Some("nothing to rig it with")),
            ("stakes", Some("no knife")),
            ("pitfall", Some("no digging tool ready")),
        ]
    );
    assert_eq!(
        crate::test_support::english_of(&w.content, &rows[0].takes),
        "up to 3 arrows"
    );
    assert_eq!(
        crate::test_support::english_of(&w.content, &rows[1].takes),
        "a wood billet and a knife"
    );
    assert_eq!(
        crate::test_support::english_of(&w.content, &rows[2].takes),
        "a digging tool ready"
    );
    gives(&mut w, "arrow", 1);
    assert_eq!(w.perception().rigs()[0].lacking, None);
}

/// The experience before and after stakes, `rigged` or not, spring on a rat of 1 hit point
/// with a blow rigged to land.
fn stakes_kill_a_rat(rigged: bool) -> (u32, u32) {
    let mut w = world("#######\n#.@.r.#\n#######\n");
    let rat = (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .map(|a| a.id)
        .expect("the rat");
    w.state.actors.get_mut(&rat).expect("the rat").hp = 1;
    let at = Pos::new(4, 1);
    let kind = w.content.trap_id("rigged_stakes").expect("stakes");
    w.state.current_mut().traps.insert(
        at,
        Trap {
            kind,
            known: true,
            charges: Some(2),
            dir: None,
            rigged,
        },
    );
    let label = format!("trap/strike/{}", w.state.actors.key(rat));
    rig(&mut w, &label, |r| Rolled::Hit.rolls(r));
    let before = w.state.experience;
    w.spring_trap(at, rat, &mut Vec::new());
    assert!(!w.state.actors.contains_key(&rat), "the rat dies");
    (before, w.state.experience)
}

#[test]
fn a_rigged_traps_kill_is_the_players() {
    let (before, after) = stakes_kill_a_rat(true);
    assert!(after > before);
}

#[test]
fn a_plain_traps_kill_is_no_ones() {
    let (before, after) = stakes_kill_a_rat(false);
    assert_eq!(after, before);
}

#[test]
fn ones_own_trap_springs_on_the_rigger_as_a_trap() {
    let mut w = world(HALL);
    let kind = w.content.trap_id("rigged_stakes").expect("stakes");
    let here = w.player_pos();
    w.state.current_mut().traps.insert(
        here,
        Trap {
            kind,
            known: true,
            charges: Some(2),
            dir: None,
            rigged: true,
        },
    );
    let player = w.state.player;
    w.player_mut().hp = 1;
    let before = w.state.experience;
    let label = format!("trap/strike/{}", w.state.actors.key(player));
    rig(&mut w, &label, |r| Rolled::Hit.rolls(r));
    w.spring_trap(here, player, &mut Vec::new());
    let death = w.death().expect("the rigger dies of it");
    assert_eq!(death.cause, Some(crate::world::Cause::Trap(kind)));
    assert_eq!(w.state.experience, before);
}

#[test]
fn rigging_is_deterministic_and_saves() {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 4);
    let content = w.content().clone();
    let mut again = w.clone();
    let actions = "rig:tripwire:E wait rig:tripwire:W";
    run(&mut w, actions);
    run(&mut again, actions);
    assert_eq!(again.state_hash(), w.state_hash());
    let saved = crate::save::decode(&crate::save::encode(&w), content).expect("loads");
    assert_eq!(saved.state(), w.state());
}

/// A replay of a kobold of the showcase rigging (trained in Disable device by their race)
/// replays to the same hash.
#[test]
fn rigging_replays() {
    let content = builtin();
    let spec: crate::character::CharacterSpec = "kobold,warrior".parse().expect("a character");
    let mut w =
        World::with_character(content.clone(), "showcase", Some(3), Some(&spec)).expect("world");
    let mut replay = Replay::new(&w);
    let actions = "rig:pitfall:N rig:stakes:S use:rig";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let played = replay.run(content).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
}

/// Rigging is a craft like the others: its stat in data, and a rig's own `difficulty`
/// over the file's.
#[test]
fn a_rigs_own_difficulty_overrides_the_files() {
    let content = builtin();
    let rules = content.rigs();
    let tripwire = rules.rig(rules.id("tripwire").expect("tripwire"));
    assert_eq!(rules.difficulty(tripwire), rules.difficulty);
    let mut own = tripwire.clone();
    own.difficulty = Some(rules.difficulty + 5);
    assert_eq!(rules.difficulty(&own), rules.difficulty + 5);
}

/// A mark on the rigs' skill (Disable device) for every attempt, a failed one too, by its rule
/// for the rigs' `mark`: the training draws rigged to come up.
#[test]
fn a_failed_rig_marks_disable_device() {
    let mut w = world(HALL);
    gives(&mut w, "arrow", 3);
    let disable = w
        .content
        .skill_id("disable_device")
        .expect("disable_device");
    let marks = |w: &World| (w.state.player().skills.get(disable)).map_or(0, |t| t.marks);
    let before = marks(&w);
    rig_check(&mut w, "tripwire", -1);
    let rig = |w: &mut World| {
        run(w, "rig:tripwire:E");
    };
    crate::test_support::rig_training(&mut w, rig, |d| d < 20);
    run(&mut w, "rig:tripwire:E");
    assert!(times_said_part(&w, "The rig will not hold.") > 0);
    assert!(marks(&w) > before, "a failed rig marks Disable device");
}

/// A rig's `difficulty` and the file's `stat` load, and a stat that is none is refused.
#[test]
fn a_rig_may_name_its_own_difficulty() {
    let content = scene("")
        .edit(
            "rigs",
            "seconds = 300\n",
            "seconds = 300\ndifficulty = 14\n",
        )
        .content();
    let rules = content.rigs();
    let tripwire = rules.rig(rules.id("tripwire").expect("tripwire"));
    assert_eq!(rules.difficulty(tripwire), 14);
    assert!(
        scene("")
            .edit("rigs", "stat = \"dexterity\"", "stat = \"luck\"")
            .load()
            .is_err()
    );
}
