//! Surprise (`world/combat/surprise.rs`): unaware both ways round, the target of a sneak attack
//! aware after it with no draw of its own and no status (the thief design, #2562: no initiative
//! check, no Surprised), a second blow plain, flat-footed by a status (Stunned), hidden traps that
//! surprise nobody, the unseen archer and the player's memory, saves and replays, no draw while
//! nobody is unaware, and Stalker's eye's word in the snapshot.

use crate::action::{AttackKind, parse_actions};
use crate::combat::{Category, Defence, Target};
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::test_support::draws;
use crate::test_support::texts;
use crate::world::*;

/// A hall split by a wall: the player in the west part, a goblin at `k` beside them, another
/// at `K` behind the wall, a hidden alarm trap at `^` and a known one at `!`.
const HALL: &str = "\
############
#....#.....#
#@k^!#..K..#
#....#.....#
############
";

/// What `data/surprise.toml` says in a fixture.
#[derive(Clone, Copy)]
pub(super) enum Rules {
    /// The shipped file.
    Shipped,
    /// No file: the player is never unaware.
    Without,
}

/// The built-in content with [`HALL`] at `ambient` light, the surprise rules `rules`.
pub(super) fn world(ambient: u8, rules: Rules) -> World {
    let mut files = ContentFiles::builtin();
    let path = "data/surprise.toml";
    match rules {
        Rules::Shipped => {}
        Rules::Without => {
            files.remove(path);
        }
    }
    files.insert(
        "levels/test_surprise.toml",
        &format!(
            "name = \"Test\"\nambient = [{ambient}, {ambient}, {ambient}, 0]\nmap = \'\'\'\n{HALL}\'\'\'\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
             \"K\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
             \"^\" = {{ terrain = \"floor\", trap = \"alarm\" }}\n\
             \"!\" = {{ terrain = \"floor\", trap = \"alarm\", known = true }}\n"
        ),
    );
    files.insert(
        "scenarios/test_surprise.toml",
        "name = \"T\"\nstart_level = \"test_surprise\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_surprise", None).expect("world")
}

/// The goblin standing in column `x`.
pub(super) fn goblin(w: &World, x: i32) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature && a.pos.x == x)
        .expect("a goblin")
        .id
}

/// Puts `id` to sleep: it takes no turn.
pub(super) fn lull(w: &mut World, id: ActorId) {
    let asleep = w.content.sleep_status().expect("asleep");
    let def = w.content.status(asleep).clone();
    w.state
        .actors
        .get_mut(&id)
        .expect("actor")
        .effects
        .add(asleep, &def, 1, None);
}

/// The Stunned status, flat-footed in data.
pub(super) fn stunned_status(w: &World) -> crate::content::StatusId {
    w.content.status_id("stunned").expect("stunned")
}

/// The player's melee blow at `id`, the reach aside: the events.
fn strike(w: &mut World, id: ActorId) -> Vec<Event> {
    let player = w.state.player;
    let profile = w.state.player().melee(&w.content);
    let mut events = Vec::new();
    w.attack_with(player, id, AttackKind::Melee, Some(profile), &mut events);
    events
}

#[test]
fn the_player_is_unaware_of_what_they_have_not_noticed() {
    let mut w = world(120, Rules::Shipped);
    let player = w.state.player;
    let far = goblin(&w, 8);
    for id in [goblin(&w, 2), far] {
        lull(&mut w, id);
    }
    let key = w.state.actors[&far].key;
    assert!(w.unaware(player, far), "behind the wall, never seen");
    assert!(
        !w.unaware(player, goblin(&w, 2)),
        "beside them in the light: noticed at their first look"
    );
    // Brought into view in the light, 2 cells off, it is noticed this turn: needed 4 + 1 − 2 − 4
    // (Dexterity, distance, light 120), under the least throw.
    w.state.actors.get_mut(&far).expect("goblin").pos = Pos::new(3, 1);
    w.apply(&Action::Wait);
    let turn = w.state.turn;
    assert_eq!(w.state.player().noticed.get(&key), Some(&turn));
    // Out of sight again, it is kept for `memory_turns` turns, and forgotten at the next look.
    w.state.actors.get_mut(&far).expect("goblin").pos = Pos::new(8, 2);
    w.apply(&Action::Wait);
    assert_eq!(
        w.state.player().noticed.get(&key),
        Some(&turn),
        "not seen again"
    );
    assert!(!w.unaware(player, far), "noticed a turn ago");
    w.state.turn = turn + 19;
    w.apply(&Action::Wait);
    assert!(!w.unaware(player, far), "twenty turns ago");
    w.apply(&Action::Wait);
    assert!(w.unaware(player, far), "forgotten");
    // Without the rules the player is never unaware, and notices nothing.
    let mut w = world(120, Rules::Without);
    let far = goblin(&w, 8);
    assert!(!w.unaware(player, far));
    w.apply(&Action::Wait);
    assert!(w.state.player().noticed.is_empty());
}

#[test]
fn a_creature_is_unaware_of_what_its_eyes_miss() {
    let mut w = world(120, Rules::Shipped);
    // Every goblin has noticed the player: only its eyes decide (`notice.rs`).
    crate::test_support::noticed(&mut w);
    let player = w.state.player;
    assert!(w.unaware(goblin(&w, 8), player), "the wall between");
    assert!(
        !w.unaware(goblin(&w, 2), player),
        "beside them in the light"
    );
    // Hunting the player, it is unaware of them all the same while it does not see them (#2656).
    let far = goblin(&w, 8);
    w.state
        .actors
        .get_mut(&far)
        .expect("goblin")
        .rare_mut()
        .mind
        .last_seen = Some(Pos::new(1, 2));
    assert!(w.unaware(far, player));
}

#[test]
fn a_sneak_attack_leaves_its_target_aware_with_no_draw_of_its_own() {
    let mut w = world(120, Rules::Shipped);
    let (player, near) = (w.state.player, goblin(&w, 2));
    w.state.actors.get_mut(&near).expect("goblin").hp = 1000;
    // The same blow at the goblin that has noticed the player: the draws it makes.
    let mut aware = w.clone();
    crate::test_support::noticed(&mut aware);
    assert!(!aware.unaware(near, player));
    let rng = draws(&aware);
    strike(&mut aware, near);
    let plain = draws(&aware) - rng;
    // Beside the player in the light but not noticing them yet (`notice.rs`): a sneak attack,
    // and no check.
    assert!(w.unaware(near, player));
    let rng = draws(&w);
    strike(&mut w, near);
    assert_eq!(draws(&w) - rng, plain, "no draw for a check");
    assert!(!w.unaware(near, player), "aware after it");
    let me = w.player_pos();
    assert_eq!(
        w.state.actors[&near].rare().mind.last_seen,
        Some(me),
        "it hunts the player"
    );
    assert!(!w.off_guard(near), "no status");
    assert!(
        w.state.actors[&near].effects.is_empty(),
        "nothing put on it"
    );
    // The next blow finds it aware: plain, no longer flat-footed.
    let unaware = w.unaware(near, player);
    assert!(!w.sneaks(player, near, unaware, false), "a plain blow");
    // Behind the wall, struck all the same, it notices and hunts the player but still does not
    // see them: unaware, so the next blow is a sneak attack too (the stealth design's §7.2).
    let mut w = world(120, Rules::Shipped);
    let far = goblin(&w, 8);
    w.state.actors.get_mut(&far).expect("goblin").hp = 1000;
    strike(&mut w, far);
    assert_eq!(w.state.actors[&far].rare().mind.last_seen, Some(me));
    assert!(w.unaware(far, player));
    // An intent rolls nothing, and the one behind the wall stays unaware.
    let mut w = world(120, Rules::Shipped);
    let rng = draws(&w);
    w.attack_with(player, far, AttackKind::Melee, None, &mut Vec::new());
    assert!(w.unaware(far, player));
    assert_eq!(draws(&w), rng);
}

#[test]
fn a_creature_out_of_the_dark_strikes_unseen_and_says_no_surprise() {
    // In the dark the goblin sees the player (darkvision) and the player sees nothing.
    let mut w = world(0, Rules::Shipped);
    let (player, id) = (w.state.player, goblin(&w, 2));
    assert!(w.unaware(player, id));
    w.apply(&Action::Wait);
    let said = texts(&w);
    assert!(
        said.iter()
            .all(|t| !t.contains("surprise") && !t.contains("wits")),
        "{said:?}"
    );
    assert!(!w.off_guard(player), "no status");
    assert!(
        !w.unaware(player, id),
        "struck, the player knows it is there"
    );
}

#[test]
fn the_stunned_are_flat_footed() {
    let mut w = world(120, Rules::Shipped);
    let id = goblin(&w, 2);
    let defence = Defence::from_bonuses([
        (Category::Dexterity, 3),
        (Category::Dodge, 2),
        (Category::Armour, 4),
    ]);
    let target = Target::bare(defence);
    let flat = Target::bare(Defence::from_bonuses([(Category::Armour, 4)]));
    assert_eq!(w.flat_footed(id, false, target.clone()), target);
    assert_eq!(
        w.flat_footed(id, true, target.clone()),
        flat,
        "caught unawares"
    );
    let stunned = stunned_status(&w);
    w.afflict(id, stunned, 1, None, &mut Vec::new());
    assert_eq!(w.flat_footed(id, false, target.clone()), flat, "Stunned");
    // Without the rules nobody is caught flat-footed for being unaware.
    let w = world(120, Rules::Without);
    assert_eq!(w.flat_footed(id, true, target.clone()), target);
}

#[test]
fn the_stunned_strike_nothing_out_of_their_turn() {
    let mut w = world(120, Rules::Shipped);
    let id = goblin(&w, 2);
    let all = FreeBlows {
        cleave: true,
        riposte: true,
        opportunist: true,
        gatekeeper: true,
        ..FreeBlows::default()
    };
    w.state
        .actors
        .get_mut(&id)
        .expect("goblin")
        .rare_mut()
        .free_blows = all;
    assert_eq!(w.free_blows_of(&w.state.actors[&id]), all);
    let stunned = stunned_status(&w);
    w.afflict(id, stunned, 1, None, &mut Vec::new());
    let blows = w.free_blows_of(&w.state.actors[&id]);
    assert_eq!(
        blows,
        FreeBlows {
            cleave: true,
            ..FreeBlows::default()
        },
        "its own attack's cleave stays"
    );
}

#[test]
fn a_hidden_trap_springs_and_surprises_nobody() {
    let mut w = world(120, Rules::Shipped);
    let (player, beside) = (w.state.player, goblin(&w, 2));
    lull(&mut w, beside);
    w.player_mut().pos = Pos::new(3, 1);
    // South onto the hidden alarm, the sleeping goblin beside it.
    w.apply(&Action::Move(Dir::S));
    assert_eq!(w.state.player().pos, Pos::new(3, 2));
    assert!(w.sprung > 0, "it went off");
    assert!(!w.off_guard(player), "nothing flat-footed");
    let said = texts(&w);
    assert!(said.iter().all(|t| !t.contains("surprise")), "{said:?}");
}

#[test]
fn an_unseen_archer_sneak_attacks_once_until_the_memory_lapses() {
    // In the dark the player never sees the goblin (asleep: it takes no turn of its own); its
    // shots are struck at them straight.
    let mut w = world(0, Rules::Shipped);
    let (player, archer) = (w.state.player, goblin(&w, 2));
    lull(&mut w, archer);
    // Whether the shot found the player unaware.
    let shoot = |w: &mut World| {
        let unaware = w.unaware(player, archer);
        let profile = w.state.actors[&archer].melee(&w.content);
        w.attack_with(
            archer,
            player,
            AttackKind::Ranged,
            Some(profile),
            &mut Vec::new(),
        );
        // Healed after each shot: the goblin hits hard enough to end the test.
        let me = w.state.actors.get_mut(&player).expect("player");
        me.hp = me.hp.max(10);
        unaware
    };
    assert!(shoot(&mut w), "the first shot out of the dark");
    let turn = w.state.turn;
    let key = w.state.actors[&archer].key;
    assert_eq!(
        w.state.player().noticed.get(&key),
        Some(&turn),
        "struck, they know"
    );
    assert!(!shoot(&mut w), "the next shot finds them aware");
    // Unseen in the dark, it lapses at the look `memory_turns` turns on.
    w.state.turn = turn + 19;
    w.apply(&Action::Wait);
    assert!(!w.unaware(player, archer), "twenty turns on, still");
    w.apply(&Action::Wait);
    assert!(w.unaware(player, archer), "forgotten");
    assert!(shoot(&mut w), "forgotten: a sneak attack again");
}

#[test]
fn no_draws_while_nothing_is_unaware() {
    // A fight in plain sight, in the light, where the player stands: a blow at the goblin beside
    // them and its answers. The same rolls with and without the rules.
    let actions = parse_actions("move:E wait*2").expect("actions");
    let mut with = world(120, Rules::Shipped);
    let mut without = world(120, Rules::Without);
    // Noticed already, nobody makes a noticing check (`notice.rs`).
    crate::test_support::noticed(&mut with);
    for action in &actions {
        with.apply(action);
        without.apply(action);
        assert_eq!(draws(&with), draws(&without), "{action}");
        let hp = |w: &World| {
            w.state
                .actors
                .values()
                .map(|a| (a.id, a.hp))
                .collect::<Vec<_>>()
        };
        assert_eq!(hp(&with), hp(&without), "{action}");
    }
    // Only what the player noticed differs.
    let mut state = with.state.clone();
    for actor in state.actors.values_mut() {
        actor.noticed.clear();
    }
    assert_eq!(state.hash(), without.state.hash());
}

#[test]
fn what_the_player_noticed_survives_saves_and_replays() {
    let mut w = world(120, Rules::Shipped);
    let mut replay = Replay::new(&w);
    let actions = parse_actions("wait*3").expect("actions");
    for action in &actions {
        w.apply(action);
        replay.push(action, &w);
    }
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    let replayed = replay.run(w.content.clone()).expect("the replay verifies");
    assert_eq!(replayed.state_hash(), w.state_hash());
}

#[test]
fn stalkers_eye_tells_who_is_unaware_and_nothing_leaks_without_it() {
    let unaware = |w: &mut World, id: ActorId| {
        *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
        (w.perception().actors().iter())
            .find(|a| a.id == id)
            .expect("the goblin in view")
            .unaware
    };
    let mut w = world(120, Rules::Shipped);
    let id = goblin(&w, 2);
    crate::test_support::noticed(&mut w);
    // Beside the player in the light, having noticed them, it sees them.
    w.player_mut().rare_mut().talents.take("stalkers_eye", None);
    assert!(!unaware(&mut w, id));
    // Asleep, it has noticed no one.
    lull(&mut w, id);
    assert!(unaware(&mut w, id), "a sleeper is unaware");
    // Awake again and hunting the player, it is aware.
    let asleep = w.content.sleep_status().expect("asleep");
    let me = w.state.actors.get_mut(&id).expect("goblin");
    me.effects.remove(asleep);
    me.rare_mut().mind.last_seen = Some(Pos::new(1, 2));
    assert!(!unaware(&mut w, id));
    // Without the talent the snapshot never says.
    let mut plain = world(120, Rules::Shipped);
    lull(&mut plain, id);
    assert!(plain.unaware(id, plain.state.player));
    assert!(!unaware(&mut plain, id));
    assert!(plain.perception().actors().iter().all(|a| !a.unaware));
}
