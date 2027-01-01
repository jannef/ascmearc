//! Surprise (`world/combat/surprise.rs`): unaware both ways round, the target of a sneak attack
//! aware after it with no draw of its own and no status (the thief design: no initiative check,
//! no Surprised), a second blow plain, flat-footed by a status (Stunned), the unseen archer and
//! the player's memory, and no draw while nobody is unaware.

use crate::action::{AttackKind, parse_actions};
use crate::combat::{Category, Defence, Target};
use crate::test_support::{Scene, afflict, draws, lull, scene};
use crate::world::*;

/// A hall split by a wall: the player in the west part, a goblin at `k` beside them, another
/// at `K` behind the wall.
const HALL: &str = "\
############
#....#.....#
#@k..#..K..#
#....#.....#
############
";

/// [`HALL`] at `ambient` light.
pub(super) fn world(ambient: u8) -> World {
    hall(ambient).world()
}

fn hall(ambient: u8) -> Scene {
    (scene(HALL.trim_end()).level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]")))
        .legend('k', "creature = \"goblin\"")
        .legend('K', "creature = \"goblin\"")
}

/// The goblin standing in column `x`.
pub(super) fn goblin(w: &World, x: i32) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature && a.pos.x == x)
        .expect("a goblin")
        .id
}

/// How many turns one noticed is remembered unseen.
fn memory(w: &World) -> u64 {
    let rules = w.content.surprise().notice.expect("noticing is on");
    rules.memory_turns
}

/// The player's melee blow at `id`, the reach aside: the events.
fn strike(w: &mut World, id: ActorId) -> Vec<Event> {
    let player = w.state.player;
    let profile = w.state.player().melee(&w.content);
    let mut events = Vec::new();
    w.attack_with(player, id, AttackKind::Melee, profile, &mut events);
    events
}

#[test]
fn the_player_is_unaware_of_what_they_have_not_noticed() {
    let mut w = world(120);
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
    // Brought into view in the light, 2 cells off, it is noticed this turn: no throw misses it.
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
    w.state.turn = turn + memory(&w) - 1;
    w.apply(&Action::Wait);
    assert!(!w.unaware(player, far), "its last turn");
    w.apply(&Action::Wait);
    assert!(w.unaware(player, far), "forgotten");
}

/// The unsleeping (`never_unaware`): nothing unnoticed finds the player off their guard.
#[test]
fn the_unsleeping_are_never_unaware() {
    let mut w = world(120);
    let (player, far) = (w.state.player, goblin(&w, 8));
    assert!(w.unaware(player, far), "behind the wall, never seen");
    let gift = w.content.talents().id("the_unsleeping").expect("the gift");
    w.bestow_gift(gift);
    assert!(!w.unaware(player, far));
}

#[test]
fn a_creature_is_unaware_of_what_its_eyes_miss() {
    let mut w = world(120);
    // Every goblin has noticed the player: only its eyes decide (`notice.rs`).
    crate::test_support::noticed(&mut w);
    let player = w.state.player;
    assert!(w.unaware(goblin(&w, 8), player), "the wall between");
    assert!(
        !w.unaware(goblin(&w, 2), player),
        "beside them in the light"
    );
    // Hunting the player, it is unaware of them all the same while it does not see them.
    let far = goblin(&w, 8);
    w.state.actors.get_mut(&far).expect("goblin").mind.last_seen = Some(Pos::new(1, 2));
    assert!(w.unaware(far, player));
}

#[test]
fn a_sneak_attack_leaves_its_target_aware_with_no_draw_of_its_own() {
    let mut w = world(120);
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
        w.state.actors[&near].mind.last_seen,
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
    let mut w = world(120);
    let far = goblin(&w, 8);
    w.state.actors.get_mut(&far).expect("goblin").hp = 1000;
    strike(&mut w, far);
    assert_eq!(w.state.actors[&far].mind.last_seen, Some(me));
    assert!(w.unaware(far, player));
}

#[test]
fn a_creature_out_of_the_dark_strikes_unseen() {
    // In the dark the goblin sees the player (darkvision) and the player sees nothing.
    let mut w = world(0);
    let (player, id) = (w.state.player, goblin(&w, 2));
    assert!(w.unaware(player, id));
    w.apply(&Action::Wait);
    assert!(!w.off_guard(player), "no status");
    assert!(
        !w.unaware(player, id),
        "struck, the player knows it is there"
    );
}

#[test]
fn the_stunned_are_flat_footed() {
    let mut w = world(120);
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
    afflict(&mut w, id, "stunned", 1);
    assert_eq!(w.flat_footed(id, false, target.clone()), flat, "Stunned");
}

#[test]
fn the_stunned_strike_nothing_out_of_their_turn() {
    let mut w = world(120);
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
    afflict(&mut w, id, "stunned", 1);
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
fn an_unseen_archer_sneak_attacks_once_until_the_memory_lapses() {
    // In the dark the player never sees the goblin (asleep: it takes no turn of its own); its
    // shots are struck at them straight.
    let mut w = world(0);
    let (player, archer) = (w.state.player, goblin(&w, 2));
    lull(&mut w, archer);
    // Whether the shot found the player unaware.
    let shoot = |w: &mut World| {
        let unaware = w.unaware(player, archer);
        let profile = w.state.actors[&archer].melee(&w.content);
        w.attack_with(archer, player, AttackKind::Ranged, profile, &mut Vec::new());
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
    w.state.turn = turn + memory(&w) - 1;
    w.apply(&Action::Wait);
    assert!(!w.unaware(player, archer), "its last turn");
    w.apply(&Action::Wait);
    assert!(w.unaware(player, archer), "forgotten");
    assert!(shoot(&mut w), "forgotten: a sneak attack again");
}

#[test]
fn no_draws_while_nothing_is_unaware() {
    // A fight in plain sight, in the light, where the player stands: a blow at the goblin beside
    // them and its answers. The same rolls as where nobody hides from anyone.
    let actions = parse_actions("move:E wait*2").expect("actions");
    let mut with = world(120);
    let mut without = hall(120).without_noticing().world();
    // Noticed already, nobody makes a noticing check (`notice.rs`).
    crate::test_support::noticed(&mut with);
    for action in &actions {
        with.apply(action);
        without.apply(action);
        assert_eq!(draws(&with), draws(&without), "{action}");
        let hp = |w: &World| {
            (w.state.actors.values())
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

/// The music's cue (`SeenActor::engaged`): a foe that names some, up and knowing of the player.
#[test]
fn only_a_foe_that_names_music_and_is_set_on_the_player_is_engaged() {
    let boss = "[[creature]]\nid = \"boss\"\nname = \"boss\"\nglyph = \"B\"\nfg = \"#7ab05a\"\n\
        weight = 70000\nfaction = \"undead\"\nmusic = { when_engaged = { pieces = [\"theme\"] } }\n";
    type Change = fn(&mut World, ActorId);
    let cases: [(&str, Change, Option<bool>); 6] = [
        ("boss", |_, _| {}, Some(true)),
        ("goblin", |_, _| {}, Some(false)),
        (
            "boss",
            |w, id| w.state.actors.get_mut(&id).expect("it").noticed.clear(),
            Some(false),
        ),
        ("boss", lull, Some(false)),
        (
            "boss",
            |w, id| {
                let peaceful = w.content.factions().id("peaceful");
                let boss = w.state.actors.get_mut(&id).expect("it");
                boss.rare_mut().faction_override = peaceful;
            },
            Some(false),
        ),
        ("boss", |w, id| afflict(w, id, "disguised", 1), None),
    ];
    for (i, (creature, change, engaged)) in cases.into_iter().enumerate() {
        let mut w = (scene("#####\n#@.k#\n#####"))
            .legend('k', &format!("creature = \"{creature}\""))
            .file("data/creatures/zz_boss.toml", boss)
            .world();
        crate::test_support::noticed(&mut w);
        let foe = goblin(&w, 3);
        change(&mut w, foe);
        *w.perception = w.computed_perception();
        let seen = w.perception().actors().iter().find(|a| a.id == foe);
        assert_eq!(seen.map(|a| a.engaged), engaged, "case {i}");
    }
}
