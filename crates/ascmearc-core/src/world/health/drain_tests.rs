//! Drains (#382): a hit with a draining touch makes its target check,
//! and on a failure takes points off a stat's score for good (the potential stays), never below
//! the floor, never killing; the player is told in words; talents raise the check; a temple's
//! mending gives the points back; all of it is saved, hashed, and replayed.

use crate::action::{AttackKind, parse_actions};
use crate::combat::{Blow, Strike};
use crate::content::{Affliction, ContentFiles, Drain};
use crate::replay::Replay;
use crate::stats::{DRAIN_FLOOR, PerStat, Stat, Stats};
use crate::test_support::draws;
use crate::test_support::{CONTENT as BUILTIN, said};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false
"##;

const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "undead"
name = "undead"
hostile = ["player"]
"##;

// The drinker's touch drains a point of Strength against Willpower; the leech's five points of a
// random stat against Toughness. The drinker's 19 against the victim's Willpower 1 (−5) holds
// only on a natural 24; the leech's 40 is out of anyone's reach (no sure ends, #2578).
const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000

[[creature]]
id = "drinker"
name = "drinker"
glyph = "G"
fg = "#8c8fa8"
weight = 1000
faction = "undead"
stats = { dexterity = 30 }
attack = { damage = "1", name = "touch", verb = "touches", to_hit = 20, on_hit = [{ drain = "strength", chance = 100, difficulty = 19 }] }

[[creature]]
id = "leech"
name = "leech"
glyph = "l"
fg = "#806040"
weight = 1000
faction = "undead"
attack = { damage = "1", name = "touch", verb = "touches", on_hit = [{ drain = "random", points = 5, chance = 100, check = "toughness", difficulty = 40 }] }
"##;

const LEGEND: &str = r##"
[legend]
"." = "floor"
"#" = "wall"
"@" = { terrain = "floor", spawn = "player" }
"G" = { terrain = "floor", creature = "drinker" }
"l" = { terrain = "floor", creature = "leech" }
"##;

/// The player beside a drinker.
const BESIDE: &str = "#####\n#@G.#\n#####\n";

/// Willpower 1, Strength 12 (potential 15), and a thousand hit points more.
const VICTIM: &str =
    "stats = { willpower = 1, strength = 12 }\npotential = { strength = 15 }\nhp = 1000";

fn files(map: &str, scenario: &str) -> ContentFiles {
    let mut files = ContentFiles::default();
    for (path, text) in [
        ("data/terrain.toml", TERRAIN),
        ("data/factions.toml", FACTIONS),
        ("data/creatures.toml", CREATURES),
        ("data/legend.toml", LEGEND),
    ] {
        files.insert(path, text);
    }
    files.insert(
        "levels/crypt.toml",
        &format!("name = \"Crypt\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n"),
    );
    files.insert(
        "scenarios/crypt.toml",
        &format!("name = \"Crypt\"\nstart_level = \"crypt\"\n{scenario}\n"),
    );
    files
}

fn content(map: &str, scenario: &str) -> Arc<Content> {
    Arc::new(Content::load(&files(map, scenario)).expect("test content is valid"))
}

fn world_on(map: &str, scenario: &str, seed: u64) -> World {
    World::new(content(map, scenario), "crypt", Some(seed)).expect("world")
}

const HIT: Blow = Blow {
    strike: Strike::Hit { critical: false },
    damage: 1,
    kind: None,
};

/// The drain of creature `id`'s natural attack.
fn drain_of(content: &Content, id: &str) -> Drain {
    let creature = content.creature_id(id).expect(id);
    let attack = content
        .creature(creature)
        .attack
        .as_ref()
        .expect("an attack");
    match attack.on_hit[0].what {
        Affliction::Drain(drain) => drain,
        other => panic!("{other:?}"),
    }
}

/// The drinker's touch landing on the player of [`VICTIM`] (Willpower 1, −5, against 19), its
/// check rigged to be `made` at its edge or failed by one: the events and the draws it made.
fn touched(made: bool) -> (World, Vec<Event>, u64) {
    let mut w = world_on(BESIDE, VICTIM, 1);
    crate::test_support::rig_check(
        &mut w,
        "drain/resist/player",
        crate::stats::modifier(1),
        19,
        made,
    );
    let (player, drinker) = (w.player_id(), ActorId(1));
    let before = draws(&w);
    let mut events = Vec::new();
    let on_hit = w.state.actors[&drinker].melee(&w.content).on_hit.clone();
    w.after_blow(
        drinker,
        player,
        AttackKind::Melee,
        (&HIT, &on_hit),
        &mut events,
    );
    let drawn = draws(&w) - before;
    (w, events, drawn)
}

#[test]
fn a_sure_drain_draws_only_its_check() {
    let (_, _, drawn) = touched(false);
    assert_eq!(drawn, 1, "the check's one stream, at 100 %");
}

#[test]
fn a_failed_check_takes_points_for_good() {
    let (w, events, _) = touched(false);
    let player = w.player_id();
    assert_eq!(
        events,
        vec![Event::Drained {
            actor: player,
            stat: Some(Stat::Strength)
        }]
    );
    let me = w.state.player();
    assert_eq!(me.stats.score(Stat::Strength), 11);
    assert_eq!(me.rare().drained[Stat::Strength], 1);
}

#[test]
fn a_drain_leaves_the_potential() {
    let (w, _, _) = touched(false);
    let stats = w.state.player().stats;
    assert_eq!(stats.score(Stat::Strength), 11, "the premise: drained");
    assert_eq!(stats.potential(Stat::Strength), 15);
}

#[test]
fn a_made_check_takes_nothing() {
    let (w, events, _) = touched(true);
    let player = w.player_id();
    assert_eq!(
        events,
        vec![Event::Drained {
            actor: player,
            stat: None
        }]
    );
    let me = w.state.player();
    assert_eq!(me.stats.score(Stat::Strength), 12);
    assert_eq!(me.rare().drained[Stat::Strength], 0);
}

/// [`VICTIM`] beside the drinker, its touch rigged to land and drain in the turn a wait passes.
fn drained_in_a_turn() -> World {
    let mut w = world_on(BESIDE, VICTIM, 3);
    let player = w.player_id();
    let wait = |w: &mut World| w.apply(&Action::Wait).events;
    crate::test_support::rig_trial(&mut w, wait, |_, events| {
        events.contains(&Event::Drained {
            actor: player,
            stat: Some(Stat::Strength),
        })
    });
    w
}

#[test]
fn the_player_is_told_of_a_drain_in_words() {
    let mut w = drained_in_a_turn();
    w.apply(&Action::Wait);
    let lost = (said(&w).iter())
        .filter(|m| m.contains("You feel your strength drain away!"))
        .count();
    assert_eq!(lost, 1, "{:?}", said(&w));
}

#[test]
fn the_player_sees_the_drained_score() {
    let mut w = drained_in_a_turn();
    w.apply(&Action::Wait);
    assert_eq!(w.perception().own_scores()[Stat::Strength], 11);
}

/// It is no stat damage, which would mend a point a day.
#[test]
fn a_drain_is_no_stat_damage() {
    let mut w = drained_in_a_turn();
    w.apply(&Action::Wait);
    assert_eq!(
        w.state.player().rare().drained[Stat::Strength],
        1,
        "the premise"
    );
    assert!(!w.state.player().rare().damage.is_damaged());
}

/// A drain of five points that no check holds (40 is out of Willpower 1's reach: no sure ends,
/// #2578) of `stat`.
fn sure(stat: Stat) -> Drain {
    Drain {
        stat: Some(stat),
        points: 5,
        check: Stat::Willpower,
        difficulty: 40,
    }
}

#[test]
fn no_drain_goes_below_the_floor() {
    let mut w = world_on(
        BESIDE,
        "stats = { willpower = 1, strength = 6 }\nhp = 1000",
        1,
    );
    let player = w.player_id();
    w.drain(player, sure(Stat::Strength), None, &mut Vec::new());
    let me = w.state.player();
    assert_eq!(me.stats.score(Stat::Strength), DRAIN_FLOOR);
    assert_eq!(me.rare().drained[Stat::Strength], 6 - DRAIN_FLOOR);
}

/// At the floor, a failed check takes nothing, and says only the chill.
#[test]
fn a_failed_check_at_the_floor_takes_nothing() {
    let mut w = world_on(
        BESIDE,
        "stats = { willpower = 1, strength = 3 }\nhp = 1000",
        1,
    );
    let player = w.player_id();
    let mut events = Vec::new();
    w.drain(player, sure(Stat::Strength), None, &mut events);
    assert_eq!(
        events,
        vec![Event::Drained {
            actor: player,
            stat: None
        }]
    );
    assert_eq!(w.state.player().stats.score(Stat::Strength), DRAIN_FLOOR);
}

/// A score carries its stat damage: Dexterity 10 with 6 points of damage keeps 7.
#[test]
fn no_drain_goes_below_the_stat_damage() {
    let mut w = world_on(BESIDE, "stats = { willpower = 1 }\nhp = 1000", 1);
    let player = w.player_id();
    w.player_mut()
        .rare_mut()
        .damage
        .take(Stat::Dexterity, 6, 10);
    w.drain(player, sure(Stat::Dexterity), None, &mut Vec::new());
    w.drain(player, sure(Stat::Dexterity), None, &mut Vec::new());
    assert_eq!(w.state.player().stats.score(Stat::Dexterity), 7);
    assert!(World::from_state(w.content().clone(), w.state().clone()).is_ok());
}

#[test]
fn a_toughness_drain_lowers_the_most_hit_points_and_what_is_left_to_them() {
    let mut w = world_on(BESIDE, "stats = { willpower = 1, toughness = 12 }", 1);
    let player = w.player_id();
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max;
    w.drain(player, sure(Stat::Toughness), None, &mut Vec::new());
    let me = w.state.player();
    assert_eq!(me.stats.score(Stat::Toughness), 7);
    let now = me.max_hp(w.content());
    assert!(now < max, "{now} < {max}");
    assert_eq!(me.hp, now, "cut down to the new most");
}

#[test]
fn a_drain_never_kills() {
    let mut w = world_on(BESIDE, "stats = { willpower = 1, toughness = 12 }", 1);
    let player = w.player_id();
    w.player_mut().hp = 1;
    w.drain(player, sure(Stat::Toughness), None, &mut Vec::new());
    assert_eq!(w.state.player().hp, 1);
    assert!(w.state.actors.contains_key(&player));
}

/// The leech's touch (five points of a random stat, a check no one makes) landing on a player
/// whose stat draw (`drain/stat/player`, one of six) is rigged to pick `stat`: the scores after,
/// and the draws it made.
fn leeched(stat: Stat) -> (Stats, u64) {
    let mut w = world_on("#####\n#@l.#\n#####\n", "hp = 1000", 1);
    let (player, leech) = (w.player_id(), ActorId(1));
    let index = Stat::ALL.iter().position(|&s| s == stat).expect("a stat") as u32;
    crate::test_support::rig(&mut w, "drain/stat/player", |r| {
        r.below(Stat::COUNT as u32) == index
    });
    let before = draws(&w);
    let on_hit = w.state.actors[&leech].melee(&w.content).on_hit.clone();
    w.after_blow(
        leech,
        player,
        AttackKind::Melee,
        (&HIT, &on_hit),
        &mut Vec::new(),
    );
    (w.state.player().stats, draws(&w) - before)
}

#[test]
fn a_random_drain_draws_its_stat_then_its_check() {
    let (_, drawn) = leeched(Stat::Dexterity);
    assert_eq!(drawn, 2);
}

#[test]
fn a_random_drain_takes_from_the_stat_its_draw_picks_and_no_other() {
    let plain = world_on("#####\n#@l.#\n#####\n", "hp = 1000", 1)
        .state
        .player()
        .stats;
    for stat in Stat::ALL {
        let (after, _) = leeched(stat);
        for other in Stat::ALL {
            let was = plain.score(other);
            let expected = if other == stat {
                was.saturating_sub(5).max(DRAIN_FLOOR)
            } else {
                was
            };
            assert_ne!(was, DRAIN_FLOOR, "{other:?} has points to lose");
            assert_eq!(after.score(other), expected, "{stat:?} drawn, {other:?}");
        }
    }
}

#[test]
fn the_pale_drinker_drains_strength_against_willpower() {
    let drain = drain_of(&BUILTIN, "pale_drinker");
    assert_eq!(
        drain,
        Drain {
            stat: Some(Stat::Strength),
            points: 1,
            check: Stat::Willpower,
            difficulty: 14,
        }
    );
}

/// Whether the player, Willpower 10 (no modifier) and holding `talents`, keeps their Strength
/// against the pale drinker's touch (14) when the check's natural roll is rigged to `natural`.
fn holds_with(talents: &[&str], natural: i32) -> bool {
    let drain = drain_of(&BUILTIN, "pale_drinker");
    let mut w = World::new(BUILTIN.clone(), "showcase", Some(1)).expect("world");
    let player = w.player_id();
    let me = w.player_mut();
    me.stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    for id in talents {
        me.rare_mut().talents.take(id, None);
    }
    crate::test_support::rig(&mut w, "drain/resist/player", |r| {
        crate::combat::roll_natural(r) == natural
    });
    w.drain(player, drain, None, &mut Vec::new());
    w.state.player().stats.score(Stat::Strength) == 10
}

/// What `talents` add to a Willpower check against a drain (`drain_checks` and Iron will's).
fn talent_bonus(talents: &[&str]) -> i32 {
    let mut w = World::new(BUILTIN.clone(), "showcase", Some(1)).expect("world");
    let me = w.player_mut();
    for id in talents {
        me.rare_mut().talents.take(id, None);
    }
    let bonus = me.talent_mods(&BUILTIN);
    bonus.vigour.drain_checks + bonus.vigour.check(Stat::Willpower)
}

#[test]
fn unbroken_soul_adds_four_to_a_drains_check() {
    let book = BUILTIN.talents();
    let unbroken_soul = book.id("unbroken_soul").expect("unbroken soul");
    let mods =
        crate::talent::TalentMods::of(&BUILTIN, book.get(unbroken_soul).effects.iter().cloned());
    assert_eq!(mods.vigour.drain_checks, 4);
}

/// The roll that holds at the edge with Unbroken soul's four fails without it.
#[test]
fn the_roll_unbroken_soul_holds_on_fails_without_it() {
    let natural = crate::test_support::edge(true, 4, 14);
    assert!(holds_with(&["unbroken_soul"], natural));
    assert!(!holds_with(&[], natural));
}

/// Iron will adds to every Willpower check, a drain's too: the roll that holds at the edge with
/// both fails with Unbroken soul alone.
#[test]
fn iron_will_adds_to_a_drains_check_on_top_of_unbroken_soul() {
    let both = ["unbroken_soul", "iron_will"];
    let bonus = talent_bonus(&both);
    assert!(bonus > talent_bonus(&["unbroken_soul"]), "{bonus}");
    let natural = crate::test_support::edge(true, bonus, 14);
    assert!(holds_with(&both, natural));
    assert!(!holds_with(&["unbroken_soul"], natural));
}

#[test]
fn a_temples_mending_gives_drained_points_back() {
    let mut w = world_on(BESIDE, VICTIM, 3);
    let player = w.player_id();
    assert_eq!(w.drain_points(player, Stat::Strength, 2), 2);
    w.mend(player);
    let me = w.state.player();
    assert_eq!(me.stats.score(Stat::Strength), 12);
    assert_eq!(me.stats.potential(Stat::Strength), 15);
    assert!(crate::world::turn::actor::undrained(&me.rare().drained));
}

#[test]
fn a_save_leaves_out_drains_while_there_are_none() {
    let w = world_on(BESIDE, VICTIM, 5);
    let json = serde_json::to_string(w.state()).expect("json");
    assert!(!json.contains("drained"));
}

#[test]
fn drains_survive_a_save() {
    let mut w = world_on(BESIDE, VICTIM, 5);
    let player = w.player_id();
    w.drain_points(player, Stat::Strength, 2);
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// A replay starts where the scenario does: [`VICTIM`]'s run of the first seed whose first wait
/// brings a drain.
#[test]
fn a_turn_with_a_drain_replays() {
    let drains = |seed: &u64| {
        let mut w = world_on(BESIDE, VICTIM, *seed);
        w.apply(&Action::Wait);
        w.state.player().rare().drained[Stat::Strength] > 0
    };
    let seed = (0..2_000).find(drains).expect("a seed drains");
    let mut w = world_on(BESIDE, VICTIM, seed);
    let content = w.content().clone();
    let mut replay = Replay::new(&w);
    for action in parse_actions("wait").expect("ok") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(
        w.state.player().rare().drained[Stat::Strength],
        1,
        "the premise"
    );
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
