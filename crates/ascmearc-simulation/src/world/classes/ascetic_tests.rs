//! The ascetic's tricks (the ki tricks design §6.2, §9), paid in stamina: each
//! refused before its stamina is spent, the spend, and what it gives.

use super::class_active_tests::{
    active_cost, at_normal_speed, held_stamina, reach, set_stamina, stamina, suffers, world,
};
use crate::ability::{Ability, Unavailable};
use crate::action::{AttackKind, parse_actions};
use crate::character::CharacterSpec;
use crate::combat::Strike;
use crate::content::ClassActive;
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::rng::Rng;
use crate::test_support::{
    Noticed, Rolled, beside, blow_label, builtin, last, rig_each, run, scene, spoken, wear,
};
use crate::world::*;

/// Why the player cannot use `active` now, as the abilities menu has it; `None` without it.
fn own(w: &World, active: ClassActive) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Class(active))
        .map(|a| a.unavailable)
}

/// An ascetic with nothing in hand at `level`.
fn ascetic(level: u8) -> World {
    let mut w = world("ascetic");
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    if level > 1 {
        reach(&mut w, level);
    }
    at_normal_speed(&mut w);
    w
}

/// The melee blows in `outcome`: who struck whom, and what came of it, in order.
fn strikes(outcome: &Outcome) -> Vec<(ActorId, ActorId, Option<Strike>)> {
    (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Melee,
                strike,
                ..
            } => Some((*attacker, *target, *strike)),
            _ => None,
        })
        .collect()
}

// Roundhouse.

const ROUNDHOUSE: ClassActive = ClassActive::Roundhouse;

/// A kobold of `hp` beside the player at `dir`.
fn kobold_at(w: &mut World, dir: Dir, hp: i32) -> ActorId {
    let id = beside(w, "kobold", Dir::E, hp, Noticed::ByPlayer);
    let at = w.player_pos().step(dir);
    w.state.actors.get_mut(&id).expect("the kobold").pos = at;
    id
}

#[test]
fn roundhouse_is_refused_before_the_spend_with_nobody_hostile_beside() {
    let mut w = ascetic(18);
    let (turn, time) = (w.state.turn, w.state.time);
    let before = held_stamina(&w);
    run(&mut w, "use:roundhouse");
    assert_eq!(last(&w), "There is nobody beside you to kick.");
    // A peaceful creature beside the player is no foe to kick.
    let friend = kobold_at(&mut w, Dir::W, 50);
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    w.state
        .actors
        .get_mut(&friend)
        .expect("friend")
        .rare_mut()
        .faction_override = Some(peaceful);
    run(&mut w, "use:roundhouse");
    assert_eq!(last(&w), "There is nobody beside you to kick. (×2)");
    assert_eq!(w.state.actors[&friend].hp, 50, "untouched");
    assert_eq!((w.state.turn, w.state.time), (turn, time), "no time");
    assert_eq!(held_stamina(&w), before, "no stamina");
}

/// An ascetic with a foe beside, a point short of `talent`'s stamina, using `action`: refused
/// in the menu and when used, in no time, nothing spent. Before Still mind's Stillness, the
/// player is stunned, so that it has something to end.
fn refused_short(level: u8, talent: &str, active: ClassActive, action: &str) {
    let mut w = ascetic(level);
    let cost = active_cost(&w, talent);
    assert_eq!(cost.resource, stamina(&w), "paid in stamina");
    kobold_at(&mut w, Dir::E, 5000);
    if active == STILL {
        run(&mut w, "afflict:stunned");
    }
    set_stamina(&mut w, cost.amount - 1);
    assert_eq!(own(&w, active), Some(Some(Unavailable::Short(stamina(&w)))));
    let (turn, time) = (w.state.turn, w.state.time);
    run(&mut w, action);
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!((w.state.turn, w.state.time), (turn, time), "no time");
    assert_eq!(held_stamina(&w), Some(cost.amount - 1), "nothing spent");
}

/// An ascetic with a foe beside and stamina to spare uses `action`: what it spent.
fn spent(level: u8, setup: &str, action: &str) -> u16 {
    let mut w = ascetic(level);
    kobold_at(&mut w, Dir::E, 5000);
    if !setup.is_empty() {
        run(&mut w, setup);
    }
    set_stamina(&mut w, 10);
    run(&mut w, action);
    10 - held_stamina(&w).expect("stamina")
}

#[test]
fn roundhouse_is_refused_short_of_stamina() {
    refused_short(18, "roundhouse", ROUNDHOUSE, "use:roundhouse");
}

#[test]
fn roundhouse_spends_its_stamina() {
    let cost = active_cost(&ascetic(1), "roundhouse").amount;
    assert_eq!(spent(18, "", "use:roundhouse"), cost);
}

#[test]
fn roundhouse_kicks_every_hostile_beside_once_clockwise_from_the_north_for_one_kicks_time() {
    let mut w = ascetic(18);
    let player = w.state.player;
    // Placed out of order; kicked clockwise from the north. A peaceful one is left alone.
    let south = kobold_at(&mut w, Dir::S, 5000);
    let east = kobold_at(&mut w, Dir::E, 5000);
    let north = kobold_at(&mut w, Dir::N, 5000);
    let friend = kobold_at(&mut w, Dir::W, 5000);
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    w.state
        .actors
        .get_mut(&friend)
        .expect("friend")
        .rare_mut()
        .faction_override = Some(peaceful);
    // One kick's time, as `kick:E` at the same foe takes.
    let kick = {
        let mut other = ascetic(18);
        kobold_at(&mut other, Dir::E, 5000);
        other
            .apply(&parse_actions("kick:E").expect("an action")[0])
            .elapsed
    };
    let outcome = w.apply(&parse_actions("use:roundhouse").expect("an action")[0]);
    assert_eq!(outcome.elapsed, kick, "the time of one kick");
    let kicked: Vec<ActorId> = (strikes(&outcome).into_iter())
        .filter(|&(by, ..)| by == player)
        .map(|(_, at, _)| at)
        .collect();
    assert_eq!(
        kicked,
        [north, east, south],
        "each once, clockwise from the north"
    );
    assert_eq!(
        w.state.actors[&friend].hp, 5000,
        "the peaceful one untouched"
    );
}

#[test]
fn roundhouse_reaches_the_diagonals() {
    let mut w = ascetic(18);
    let player = w.state.player;
    let a = kobold_at(&mut w, Dir::NE, 5000);
    let b = kobold_at(&mut w, Dir::SW, 5000);
    let outcome = w.apply(&parse_actions("use:roundhouse").expect("an action")[0]);
    assert!(outcome.elapsed > Duration::seconds(0), "it was used");
    let kicked: Vec<ActorId> = (strikes(&outcome).into_iter())
        .filter(|&(by, ..)| by == player)
        .map(|(_, at, _)| at)
        .collect();
    assert_eq!(kicked, [a, b]);
}

#[test]
fn roundhouse_replays() {
    let content = builtin();
    let spec: CharacterSpec = "human,ascetic".parse().expect("a character");
    let mut w =
        World::start_run(content, "showcase", Some(7), Some(&spec), None, true).expect("world");
    let mut replay = Replay::new(&w);
    let text = "xp:200000 levelup:auto use:roundhouse wait use:roundhouse";
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.player_level() >= 18, "level {}", w.player_level());
    assert_eq!(own(&w, ROUNDHOUSE), Some(None));
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

// Step of the wind.

const STEP: ClassActive = ClassActive::StepOfTheWind;

#[test]
fn step_of_the_wind_comes_at_level_six_with_fleets_quicker_steps() {
    let w = ascetic(5);
    assert_eq!(own(&w, STEP), None, "not before level 6");
    let w = ascetic(6);
    assert_eq!(own(&w, STEP), Some(None), "in the menu, ready");
    let rows = dump::layer_rows(&w, Layer::Talents);
    assert!(
        rows.iter().any(|r| r == "Step of the wind (class)"),
        "{rows:?}"
    );
    assert!(
        w.content().talents().id("fleet").is_none(),
        "Fleet is folded in"
    );
    let mods = w.state.player().talent_mods(w.content());
    assert_eq!(
        mods.movement.step_percent(false, false, false),
        -10,
        "unarmoured"
    );
    assert_eq!(
        mods.movement.step_percent(true, false, false),
        0,
        "armoured"
    );
    assert_eq!(
        mods.movement.step_percent(false, false, true),
        0,
        "with a shield"
    );
}

#[test]
fn step_of_the_wind_is_refused_short_of_stamina() {
    refused_short(6, "step_of_the_wind", STEP, "use:step_of_the_wind");
}

#[test]
fn step_of_the_wind_is_refused_while_light_footed() {
    let mut w = ascetic(6);
    let player = w.state.player;
    let (turn, time) = (w.state.turn, w.state.time);
    run(&mut w, "use:step_of_the_wind");
    assert!(suffers(&w, player, "light_footed"));
    let before = held_stamina(&w);
    run(&mut w, "use:step_of_the_wind");
    assert_eq!(last(&w), "You are already light on your feet.");
    assert_eq!(held_stamina(&w), before, "nothing spent");
    assert_eq!((w.state.turn, w.state.time), (turn, time), "no time at all");
}

#[test]
fn step_of_the_wind_spends_its_stamina() {
    let cost = active_cost(&ascetic(1), "step_of_the_wind").amount;
    assert_eq!(spent(6, "", "use:step_of_the_wind"), cost);
}

#[test]
fn step_of_the_wind_takes_no_time_and_halves_the_next_action_once() {
    let mut w = ascetic(6);
    let player = w.state.player;
    let outcome = w.apply(&parse_actions("use:step_of_the_wind").expect("an action")[0]);
    assert_eq!(outcome.elapsed, crate::time::Duration::ZERO, "no time");
    assert!(suffers(&w, player, "light_footed"));
    // The next action, whatever it is, costs half, and ends it.
    let quick = w.apply(&Action::Wait).elapsed;
    assert!(!suffers(&w, player, "light_footed"), "spent by one action");
    let slow = w.apply(&Action::Wait).elapsed;
    assert_eq!(quick * 2, slow, "the next action costs half");
}

#[test]
fn step_of_the_wind_replays() {
    let content = builtin();
    let spec: CharacterSpec = "human,ascetic".parse().expect("a character");
    let mut w =
        World::start_run(content, "showcase", Some(7), Some(&spec), None, true).expect("world");
    let mut replay = Replay::new(&w);
    let text = "xp:20000 levelup:auto use:step_of_the_wind move:E use:step_of_the_wind wait";
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.player_level() >= 6, "level {}", w.player_level());
    let max = (w.state.player()).resource_max(w.content(), stamina(&w), w.player_level());
    assert!(held_stamina(&w) < Some(max), "stamina spent");
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

// Stillness.

const STILL: ClassActive = ClassActive::Stillness;

/// The statuses Stillness ends, in its data's order.
const STILLED: [&str; 12] = [
    "held",
    "engulfed",
    "swallowed",
    "latched",
    "pinned",
    "staggered",
    "stunned",
    "transfixed",
    "frightened",
    "drowsy",
    "webbed",
    "stiffening",
];

/// Everything said since `from` messages were in the log.
fn said_since(w: &World, from: usize) -> Vec<String> {
    (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect()
}

#[test]
fn stillness_comes_with_still_mind_at_level_twenty_five() {
    let w = ascetic(24);
    assert_eq!(own(&w, STILL), None, "not before level 25");
    let mut w = ascetic(25);
    let rows = dump::layer_rows(&w, Layer::Talents);
    assert!(rows.iter().any(|r| r == "Still mind (class)"), "{rows:?}");
    let row = (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Class(STILL))
        .expect("in the menu");
    assert_eq!(row.ability.name(w.content()), "Stillness");
    assert_eq!(row.unavailable, Some(Unavailable::Still), "nothing to end");
    run(&mut w, "afflict:stunned");
    assert_eq!(own(&w, STILL), Some(None), "ready with a stun to end");
    let mods = w.state.player().talent_mods(w.content());
    let ends: Vec<&str> = (mods.martial.stillness.as_ref().expect("stillness").iter())
        .map(|&s| w.content().status(s).id.as_str())
        .collect();
    assert_eq!(ends, STILLED);
}

#[test]
fn stillness_is_refused_before_the_spend() {
    let mut w = ascetic(25);
    let player = w.state.player;
    let (turn, time) = (w.state.turn, w.state.time);
    // Nothing to end: refused, the stamina kept, no time.
    set_stamina(&mut w, 5);
    run(&mut w, "use:stillness");
    assert_eq!(last(&w), "Your mind is already still.");
    assert_eq!(held_stamina(&w), Some(5), "nothing spent");
    // Suffering only what it does not end (poison) is nothing to end either.
    run(&mut w, "afflict:poisoned use:stillness");
    assert_eq!(last(&w), "Your mind is already still.");
    assert_eq!(held_stamina(&w), Some(5));
    assert!(!suffers(&w, player, "stunned"));
    assert_eq!((w.state.turn, w.state.time), (turn, time), "no time at all");
}

#[test]
fn stillness_is_refused_short_of_stamina() {
    refused_short(25, "still_mind", STILL, "use:stillness");
}

#[test]
fn stillness_spends_its_stamina() {
    let cost = active_cost(&ascetic(1), "still_mind").amount;
    assert_eq!(spent(25, "afflict:stunned", "use:stillness"), cost);
}

#[test]
fn stillness_ends_what_holds_and_clouds_at_once_and_no_more() {
    let mut w = ascetic(25);
    let player = w.state.player;
    run(
        &mut w,
        "afflict:held afflict:stunned afflict:frightened afflict:webbed afflict:poisoned",
    );
    for id in ["held", "stunned", "frightened", "webbed", "poisoned"] {
        assert!(suffers(&w, player, id), "{id}");
    }
    let from = w.messages().len();
    let outcome = w.apply(&parse_actions("use:stillness").expect("an action")[0]);
    assert_eq!(outcome.elapsed, crate::time::Duration::ZERO, "no time");
    for id in ["held", "stunned", "frightened", "webbed"] {
        assert!(!suffers(&w, player, id), "{id} ended");
    }
    assert!(suffers(&w, player, "poisoned"), "not in its list");
    let said = said_since(&w, from);
    assert_eq!(
        said.first().map(String::as_str),
        Some("You still your mind.")
    );
    for words in [
        "You are free to move.",
        "Your head clears.",
        "You master your fear.",
        "You tear free of the web.",
    ] {
        assert!(said.iter().any(|s| s.contains(words)), "{words}: {said:?}");
    }
    // The stun is gone before the next action: it costs its plain price.
    let freed = w.apply(&Action::Wait).elapsed;
    let plain = w.apply(&Action::Wait).elapsed;
    assert_eq!(freed, plain, "no stun left to slow it");
}

#[test]
fn stillness_names_only_statuses_the_content_has() {
    let still = include_str!("../../../../../assets/data/talents/still_mind.toml");
    let bad = still.replace("\"webbed\",", "\"befuddled\",");
    let err = scene("")
        .file("data/talents/still_mind.toml", &bad)
        .refusal();
    assert!(err.contains("unknown status `befuddled`"), "{err}");
}

#[test]
fn stillness_replays() {
    let content = builtin();
    let spec: CharacterSpec = "human,ascetic".parse().expect("a character");
    let mut w =
        World::start_run(content, "showcase", Some(7), Some(&spec), None, true).expect("world");
    let mut replay = Replay::new(&w);
    let text = "xp:3000000 levelup:auto afflict:held afflict:stunned use:stillness move:E \
                use:stillness wait";
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.player_level() >= 25, "level {}", w.player_level());
    let player = w.state.player;
    assert!(!suffers(&w, player, "held") && !suffers(&w, player, "stunned"));
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

// Diamond soul's catch.

/// Arrows lying on cell `at`.
fn arrows_at(w: &World, at: Pos) -> u32 {
    let arrow = w.content().object_id("arrow").expect("arrows");
    (w.state.current().objects_at(at).iter())
        .filter(|s| s.object == arrow)
        .map(|s| s.count)
        .sum()
}

/// How often the player has been told an arrow was plucked from the air.
fn plucked(w: &World) -> usize {
    (spoken(w, &w.action.news).into_iter())
        .filter(|n| n == "You pluck the arrow from the air.")
        .count()
}

/// A kobold east of the player shoots one arrow at them ([`shot_by`]).
fn shot_at(w: &mut World, rolled: Rolled) -> Option<Strike> {
    let shooter = beside(w, "kobold", Dir::E, 50, Noticed::ByPlayer);
    shot_by(w, shooter, rolled)
}

/// `shooter` shoots one arrow at the player, as if from a weapon that keeps a Tally, its attack
/// roll rigged to come to `rolled`, and to be negated if they wear what negates; its strike.
fn shot_by(w: &mut World, shooter: ActorId, rolled: Rolled) -> Option<Strike> {
    let player = w.state.player;
    let content = w.content().clone();
    let arrow = content.object_id("arrow").expect("arrows");
    // The arrow trap's attack, as any arrow's: the roll is rigged, so its numbers matter not.
    let trap = content.trap_id("arrow").expect("the arrow trap");
    let crate::content::TrapEffect::Shot { attack, .. } = &content.trap(trap).effect else {
        panic!("the arrow trap shoots");
    };
    let flight = crate::world::combat::shoot::Flight {
        kind: AttackKind::Ranged,
        with: arrow,
        flies: arrow,
        profile: crate::combat::Profile {
            power: Some(crate::content::Power::Tally { cap_per_level: 3 }),
            ..crate::combat::Profile::bare(attack)
        },
        range: 10,
        lands: Some(crate::object::Stack::one(arrow)),
        breaks: 0,
    };
    let blow = blow_label(w, shooter, player);
    let negate = format!("negate/{}", w.state.actors.key(player));
    rig_each(
        w,
        &[
            (&blow, &|rng: &mut Rng| rolled.rolls(rng)),
            (&negate, &|rng: &mut Rng| rng.chance(50)),
        ],
    );
    let at = w.player_pos();
    let mut events = Vec::new();
    w.fly(shooter, at, flight, &mut events);
    (events.iter())
        .find_map(|e| match e {
            Event::Attacked { target, strike, .. } if *target == player => Some(*strike),
            _ => None,
        })
        .expect("the arrow reached the player")
}

/// What Diamond soul's catch costs, by its data, and in which pool.
fn catch_cost(w: &World) -> crate::content::ResourceCost {
    let mods = w.state.player().talent_mods(w.content());
    mods.martial.catch_missiles.expect("Diamond soul's catch")
}

/// A level-40 ascetic, bare-handed with ten stamina, shot at once by an arrow rigged to come to
/// `rolled`: the world after, the strike, and where they stood.
fn caught(rolled: Rolled) -> (World, Option<Strike>, Pos) {
    let mut w = ascetic(40);
    set_stamina(&mut w, 10);
    let here = w.player_pos();
    let strike = shot_at(&mut w, rolled);
    (w, strike, here)
}

#[test]
fn a_shot_that_hits_is_caught_for_its_stamina() {
    let (w, _, _) = caught(Rolled::Hit);
    let cost = catch_cost(&w);
    assert_eq!(cost.resource, stamina(&w), "paid in stamina");
    assert_eq!(held_stamina(&w), Some(10 - cost.amount));
}

#[test]
fn a_caught_shot_is_a_miss() {
    let (_, strike, _) = caught(Rolled::Hit);
    assert!(!strike.is_some_and(|s| s.is_hit()), "{strike:?}");
}

#[test]
fn a_caught_shot_does_no_harm() {
    let mut w = ascetic(40);
    set_stamina(&mut w, 10);
    let hp = w.state.player().hp;
    shot_at(&mut w, Rolled::Hit);
    assert_eq!(w.state.player().hp, hp);
}

#[test]
fn a_caught_shot_falls_at_the_feet() {
    let (w, _, here) = caught(Rolled::Hit);
    assert_eq!(arrows_at(&w, here), 1);
}

#[test]
fn a_caught_shot_is_told() {
    let (w, _, _) = caught(Rolled::Hit);
    assert_eq!(plucked(&w), 1, "{:?}", w.action.news);
}

/// A sneak shot, by a shooter under Savage and owed a debt: caught, it neither loses what
/// Fǣgerfōt gathered, nor spends Savage, nor pays the debt, as a hit would.
#[test]
fn a_caught_shot_counts_as_a_miss_for_both_sides() {
    let mut w = ascetic(40);
    set_stamina(&mut w, 10);
    let content = w.content.clone();
    let player = w.state.player;
    let shooter = beside(&mut w, "kobold", Dir::E, 50, Noticed::ByPlayer);
    let boots = content.unique("faegerfot").expect("Fǣgerfōt").stack.clone();
    wear(&mut w, player, boots);
    w.player_mut().rare_mut().gathered = Some(Gathered::Dodge(7));
    let them = w.state.actors.get_mut(&shooter).expect("the shooter");
    them.rare_mut().tallies.owed = 5;
    let status = |id: &str| content.status_id(id).expect(id);
    w.afflict(player, status("stunned"), 1, None, &mut Vec::new());
    w.afflict(shooter, status("savage"), 2, None, &mut Vec::new());
    shot_by(&mut w, shooter, Rolled::Hit);
    assert_eq!(plucked(&w), 1);
    let gathered = w.state.player().rare().gathered;
    assert_eq!(gathered, Some(Gathered::Dodge(8)));
    let savage = w.state.actors[&shooter].effects.get(status("savage"));
    assert_eq!(savage.map(|e| e.severity), Some(2));
    assert_eq!(w.state.actors[&shooter].rare().tallies.owed, 5);
}

#[test]
fn a_negated_shot_costs_no_stamina() {
    let mut w = ascetic(40);
    set_stamina(&mut w, 10);
    let mail = w.content.unique("masterpiece").expect("the mail");
    let (player, mail) = (w.state.player, mail.stack.clone());
    wear(&mut w, player, mail);
    let strike = shot_at(&mut w, Rolled::Hit);
    assert!(!strike.is_some_and(|s| s.is_hit()), "{strike:?}");
    assert_eq!(held_stamina(&w), Some(10), "nothing spent");
    assert_eq!(plucked(&w), 0);
}

#[test]
fn a_shot_that_misses_is_not_caught() {
    let (w, strike, _) = caught(Rolled::Miss);
    assert!(!strike.is_some_and(|s| s.is_hit()), "{strike:?}");
    assert_eq!(held_stamina(&w), Some(10), "nothing spent");
    assert_eq!(plucked(&w), 0);
}

#[test]
fn short_of_stamina_a_hit_stands() {
    let mut w = ascetic(40);
    let short = catch_cost(&w).amount - 1;
    set_stamina(&mut w, short);
    let hp = w.state.player().hp;
    let strike = shot_at(&mut w, Rolled::Hit);
    assert!(strike.is_some_and(|s| s.is_hit()), "{strike:?}");
    assert!(w.state.player().hp < hp, "struck");
    assert_eq!(plucked(&w), 0, "{:?}", w.action.news);
}

#[test]
fn with_a_weapon_in_hand_a_hit_stands_and_the_stamina_is_kept() {
    let mut w = ascetic(40);
    let content = w.content.clone();
    let dagger = w.content().object_id("dagger").expect("a dagger");
    w.edit_player()
        .inventory
        .push(crate::object::Stack::one(dagger), &content);
    let item = w.state.player().inventory.len() - 1;
    run(&mut w, &format!("equip:main_hand:{item}"));
    assert!(w.state.player().weapon_item(w.content()).is_some());
    set_stamina(&mut w, 10);
    let strike = shot_at(&mut w, Rolled::Hit);
    assert!(strike.is_some_and(|s| s.is_hit()), "{strike:?}");
    assert_eq!(held_stamina(&w), Some(10), "nothing spent");
}

#[test]
fn before_diamond_soul_a_hit_stands() {
    let mut w = ascetic(39);
    set_stamina(&mut w, 10);
    let strike = shot_at(&mut w, Rolled::Hit);
    assert!(strike.is_some_and(|s| s.is_hit()), "{strike:?}");
    assert_eq!(held_stamina(&w), Some(10), "nothing spent");
}

/// A level-40 ascetic with ten stamina springs a known arrow trap where they stand, its attack
/// rigged to come to `rolled` (`trap/strike/<player>`): the world after, the trap's events, and
/// the cell.
fn trap_shot(rolled: Rolled) -> (World, Vec<Event>, Pos) {
    trap_shot_at(ascetic(40), rolled)
}

/// [`trap_shot`] in `w`, a hit rigged to be negated too, if they wear what negates.
fn trap_shot_at(mut w: World, rolled: Rolled) -> (World, Vec<Event>, Pos) {
    let player = w.state.player;
    let here = w.player_pos();
    set_stamina(&mut w, 10);
    let trap = w.content().trap_id("arrow").expect("the arrow trap");
    let content = w.content().clone();
    let set = crate::content::Trap::new(trap, content.trap(trap), false, None);
    w.state.current_mut().traps.insert(here, set);
    let label = format!("trap/strike/{}", w.state.actors.key(player));
    let negate = format!("negate/{}", w.state.actors.key(player));
    rig_each(
        &mut w,
        &[
            (&label, &|rng: &mut Rng| rolled.rolls(rng)),
            (&negate, &|rng: &mut Rng| rng.chance(50)),
        ],
    );
    let mut events = Vec::new();
    w.spring_trap(here, player, &mut events);
    (w, events, here)
}

/// Whether `events` hold a trap's blow that struck home.
fn trap_hit(events: &[Event]) -> bool {
    (events.iter()).any(|e| matches!(e, Event::TrapStruck { strike, .. } if strike.is_hit()))
}

#[test]
fn diamond_soul_catches_a_traps_arrow_that_hits_for_its_stamina() {
    let (w, events, _) = trap_shot(Rolled::Hit);
    assert_eq!(held_stamina(&w), Some(10 - catch_cost(&w).amount));
    assert!(!trap_hit(&events), "a caught hit is a miss");
}

#[test]
fn a_caught_traps_arrow_does_no_harm() {
    let (w, _, _) = trap_shot(Rolled::Hit);
    assert_eq!(w.state.player().hp, ascetic(40).state.player().hp);
}

#[test]
fn a_caught_traps_arrow_falls_at_the_feet() {
    let (w, _, here) = trap_shot(Rolled::Hit);
    assert_eq!(arrows_at(&w, here), 1);
}

#[test]
fn a_caught_traps_arrow_is_told() {
    let (w, _, _) = trap_shot(Rolled::Hit);
    assert_eq!(plucked(&w), 1, "{:?}", w.action.news);
}

#[test]
fn a_negated_traps_arrow_costs_no_stamina() {
    let mut w = ascetic(40);
    let mail = w.content.unique("masterpiece").expect("the mail");
    let (player, mail) = (w.state.player, mail.stack.clone());
    wear(&mut w, player, mail);
    let (w, events, _) = trap_shot_at(w, Rolled::Hit);
    assert!(!trap_hit(&events));
    assert_eq!(held_stamina(&w), Some(10), "nothing spent");
    assert_eq!(plucked(&w), 0);
}

#[test]
fn a_traps_arrow_that_misses_is_not_caught() {
    let (w, events, _) = trap_shot(Rolled::Miss);
    assert!(!trap_hit(&events));
    assert_eq!(held_stamina(&w), Some(10), "nothing spent");
    assert_eq!(plucked(&w), 0);
}

/// The cell south of the trap hall's known arrow trap in the proving row
/// (`showcase/levels/trap_hall.toml`'s `a`, at (16, 2)).
const BELOW_IT: Pos = Pos::new(16, 3);

/// A bare-handed ascetic past level 40 in the trap hall, from run seed `seed`, put below the
/// proving row's arrow trap and stepping on and off it: the world and its replay.
fn catch_run(seed: u64) -> (World, Replay) {
    let spec: CharacterSpec = "human,ascetic".parse().expect("a character");
    let mut w =
        World::start_run(builtin(), "traps", Some(seed), Some(&spec), None, true).expect("world");
    let mut replay = Replay::new(&w);
    let text = format!(
        "remove:main_hand xp:5000000 levelup:auto goto:{},{} {}",
        BELOW_IT.x,
        BELOW_IT.y,
        "move:N move:S ".repeat(3)
    );
    for action in parse_actions(&text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn the_catch_replays() {
    // The run's seed the first (from 0) under which an arrow is caught on the way, so the replay
    // starts from the same seed.
    let caught = |w: &World| {
        (w.messages().iter()).any(|m| m.display() == "You pluck the arrow from the air.")
    };
    let seed = (0..200)
        .find(|&s| caught(&catch_run(s).0))
        .expect("a seed whose arrow is caught");
    let (w, replay) = catch_run(seed);
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
