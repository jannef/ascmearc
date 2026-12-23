//! Creatures' bursts (the dread design §5.3, `creature_burst.rs`): a vortex bursts beside its
//! target instead of attacking and dies of it, and goes quietly when killed from afar; death
//! throes go off where an elemental dies, striking everyone in the radius in full but its own
//! kind, through the spells' shared burst (resistances, the floor's ruin); a wave douses, a
//! gust blows the loose things outward; the earth line throws stones and pounds up close.

use crate::action::{AttackKind, Event, parse_actions};
use crate::combat::Strike;
use crate::damage::Damage;
use crate::test_support::{
    CONTENT, all_of, attacks, first_of, hp_lost, refused, run, said, scene, times_said,
};
use crate::world::combat::fight::{Harm, Verb, Words};
use crate::world::*;

/// The maps, by scenario: each a lit hall.
const MAPS: &[(&str, &str)] = &[
    ("vortex", "#########\n#@e.....#\n#.......#\n#########\n"),
    (
        "throes",
        "#########\n#.......#\n#@FsfH..#\n#.F.H...#\n#########\n",
    ),
    ("ally", "#######\n#######\n#@.F..#\n#######\n#######\n"),
    ("wave", "#######\n#.....#\n#@W...#\n#.....#\n#######\n"),
    (
        "gust",
        "#########\n#.......#\n#@.Ap...#\n#.......#\n#########\n",
    ),
    (
        "stones",
        "###########\n#@.....E..#\n#.........#\n###########\n",
    ),
];

fn world(name: &str) -> World {
    let map = MAPS.iter().find(|(n, _)| *n == name).expect("a hall").1;
    let creatures = [
        ('e', "ember_mote"),
        ('F', "fire_elemental"),
        ('f', "lesser_fire_elemental"),
        ('W', "water_elemental"),
        ('A', "air_elemental"),
        ('E', "earth_elemental"),
        ('H', "hill_giant"),
    ];
    (creatures.iter())
        .fold(scene(map), |hall, (glyph, id)| {
            hall.legend(*glyph, &format!("creature = \"{id}\""))
        })
        .legend('s', "objects = [\"scroll_of_light*40\"]")
        .legend('p', "objects = [\"dagger\"]")
        .without_noticing()
        .world()
}

/// The player kills `id` outright; what it made, its news said.
fn kill(w: &mut World, id: ActorId) -> Vec<Event> {
    let mut events = Vec::new();
    let player = w.state.player;
    assert!(w.hurt(id, 100_000, Harm::Actor(player), &mut events));
    w.say_news();
    events
}

/// The spell blows `by` struck, by target, with how they landed.
fn struck(events: &[Event], by: ActorId) -> Vec<(ActorId, Strike)> {
    (events.iter())
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Spell,
                strike: Some(strike),
                ..
            } if attacker == by => Some((target, strike)),
            _ => None,
        })
        .collect()
}

fn hit(strike: Strike) -> bool {
    matches!(strike, Strike::Hit { .. })
}

fn full(w: &World) -> i32 {
    w.state.player().max_hp()
}

#[test]
fn a_vortex_bursts_beside_its_target_instead_of_attacking_and_dies_of_it() {
    let mut w = world("vortex");
    let (mote, player) = (first_of(&w, "ember_mote"), w.player_id());
    let mut events = Vec::new();
    w.creature_turn(mote, &mut events);
    w.perceive(&mut events);
    assert!(!w.state.actors.contains_key(&mote), "it is gone");
    let said = said(&w);
    assert!(said.contains(&"The ember mote bursts!".into()), "{said:?}");
    assert!(!said.contains(&"The ember mote dies.".into()), "{said:?}");
    // The flame alone struck the player, never a blow, and hurt them.
    let blows = attacks(&events, mote, player);
    let flame = |&(kind, s): &(_, Option<Strike>)| kind == AttackKind::Spell && s.is_some_and(hit);
    assert!(blows.len() == 1 && flame(&blows[0]), "{blows:?}");
    assert!(hp_lost(&w, player) > 0);
    assert!(
        (events.iter()).any(|e| matches!(e, Event::Spell { effect, .. } if effect == "blaze")),
        "its burst is drawn"
    );
    assert!((events.iter()).any(|e| matches!(e, Event::Died { actor, .. } if *actor == mote)));
}

#[test]
fn a_vortex_killed_from_afar_goes_quietly() {
    let mut w = world("vortex");
    let mote = first_of(&w, "ember_mote");
    let events = kill(&mut w, mote);
    assert!(struck(&events, mote).is_empty(), "no burst");
    assert!(!(events.iter()).any(|e| matches!(e, Event::Spell { .. })));
    assert!(!said(&w).iter().any(|l| l.contains("bursts")));
    assert_eq!(w.state.player().hp, full(&w));
}

#[test]
fn death_throes_strike_the_radius_in_full_but_its_own_kind() {
    let mut w = world("throes");
    let [dying, twin] = all_of(&w, "fire_elemental")[..] else {
        panic!("two fire elementals");
    };
    let lesser = first_of(&w, "lesser_fire_elemental");
    let [far, near] = all_of(&w, "hill_giant")[..] else {
        panic!("two giants");
    };
    let events = kill(&mut w, dying);
    let blows = struck(&events, dying);
    let player = w.state.player;
    let on = |id: ActorId| blows.iter().find(|&&(t, _)| t == id).map(|&(_, s)| s);
    assert!(
        on(player).is_some_and(hit),
        "the player beside it: {blows:?}"
    );
    assert_eq!(on(twin), None, "its own kind is spared");
    assert_eq!(
        on(lesser),
        Some(Strike::Resisted),
        "fire cannot hurt a fire thing"
    );
    // The near giant two cells east and a row down is within radius 2 (rounded); the far one,
    // three cells east, is not.
    assert!(on(near).is_some_and(hit), "within the radius");
    assert_eq!(on(far), None, "beyond the radius");
    let said = said(&w);
    assert!(
        said.iter()
            .any(|l| l == "The fire elemental comes apart in flame!"),
        "{said:?}"
    );
    assert!(said.iter().any(|l| l == "The flame burns you."), "{said:?}");
}

#[test]
fn who_dies_of_death_throes_is_told_once() {
    let mut w = world("throes");
    let near = all_of(&w, "hill_giant")[1];
    w.state.actors.get_mut(&near).expect("a giant").hp = 1;
    let dying = first_of(&w, "fire_elemental");
    let mut events = kill(&mut w, dying);
    w.perceive(&mut events);
    let said = said(&w);
    let told = said.iter().filter(|l| *l == "The hill giant dies.").count();
    assert_eq!(told, 1, "{said:?}");
}

#[test]
fn a_spell_that_sets_off_death_throes_says_only_its_own_blows() {
    let mut w = world("throes");
    let (player, here) = (w.state.player, w.player_pos());
    let near = all_of(&w, "hill_giant")[1];
    w.state.actors.get_mut(&near).expect("a giant").hp = 1;
    let dying = first_of(&w, "fire_elemental");
    let (mut made, mut events) = (Vec::new(), Vec::new());
    let blow = (Damage::new(100_000, None), Strike::Hit { critical: false });
    w.spell_strikes(player, dying, (here, false), blow, false, &mut made);
    let words = Words::named("fire", Verb::Burns, &CONTENT);
    w.say_spell(words, made, &mut events);
    w.perceive(&mut events);
    let said = said(&w);
    let giant: Vec<_> = said.iter().filter(|l| l.contains("giant")).collect();
    assert_eq!(
        giant,
        ["The flame burns the hill giant.", "The hill giant dies."],
        "{said:?}"
    );
    let died = |e: &&Event| matches!(e, Event::Died { actor, .. } if *actor == near);
    assert_eq!(events.iter().filter(died).count(), 1, "and it is drawn");
}

#[test]
fn a_player_killed_by_the_throes_of_anothers_kill_dies_last() {
    let mut w = world("throes");
    w.player_mut().hp = 1;
    let (dying, by) = (first_of(&w, "fire_elemental"), first_of(&w, "hill_giant"));
    let mut events = Vec::new();
    assert!(w.hurt(dying, 100_000, Harm::Actor(by), &mut events));
    w.perceive(&mut events);
    let said = said(&w);
    assert_eq!(
        said.last().map(String::as_str),
        Some("You die..."),
        "{said:?}"
    );
    let killer = w.content().creature_id("fire_elemental");
    assert_eq!(w.state.death.as_ref().expect("dead").by, killer);
}

#[test]
fn death_throes_ruin_what_lies_on_the_floor() {
    let mut w = world("throes");
    let dying = first_of(&w, "fire_elemental");
    let at = w.state.actors[&dying].pos;
    let pile = Pos::new(at.x + 1, at.y);
    let count = |w: &World| -> u32 {
        w.state
            .current()
            .objects_at(pile)
            .iter()
            .map(|s| s.count)
            .sum()
    };
    assert_eq!(count(&w), 40);
    kill(&mut w, dying);
    assert!(count(&w) < 40, "some of the scrolls burnt");
}

#[test]
fn death_throes_strike_the_players_allies_too() {
    let mut w = world("ally");
    run(&mut w, "ally:wolf");
    let wolf = first_of(&w, "wolf");
    let dying = first_of(&w, "fire_elemental");
    let events = kill(&mut w, dying);
    let blows = struck(&events, dying);
    assert!(
        blows.iter().any(|&(t, s)| t == wolf && hit(s)),
        "the wolf between them: {blows:?}"
    );
}

#[test]
fn a_waves_death_throes_douse_the_burning() {
    let mut w = world("wave");
    let burning = w.content().status_id("burning").expect("burning");
    let player = w.state.player;
    w.afflict(player, burning, 2, None, &mut Vec::new());
    assert!(w.state.player().effects.has(burning));
    let dying = first_of(&w, "water_elemental");
    let events = kill(&mut w, dying);
    assert!(
        !w.state.player().effects.has(burning),
        "the wave put it out"
    );
    assert!(struck(&events, dying).iter().any(|&(t, _)| t == player));
}

#[test]
fn a_gusts_death_throes_blow_what_lies_loose_a_cell_outward() {
    let mut w = world("gust");
    let dying = first_of(&w, "air_elemental");
    let at = w.state.actors[&dying].pos;
    let beside = Pos::new(at.x + 1, at.y);
    let beyond = Pos::new(at.x + 2, at.y);
    assert!(!w.state.current().objects_at(beside).is_empty());
    kill(&mut w, dying);
    assert!(w.state.current().objects_at(beside).is_empty(), "blown off");
    let dagger = w.content().object_id("dagger").expect("dagger");
    assert!(
        (w.state.current().objects_at(beyond).iter()).any(|s| s.object == dagger),
        "a cell farther out"
    );
    // Not out of a glass case.
    let mut w = world("gust");
    let case = w.content().case_terrain().expect("a glass case");
    w.set_terrain(beside, case);
    let dying = first_of(&w, "air_elemental");
    kill(&mut w, dying);
    assert_eq!(w.state.current().objects_at(beside).len(), 1);
}

#[test]
fn the_earth_line_hurls_stones_from_afar_and_pounds_up_close() {
    for (x, does) in [(7, AttackKind::Thrown), (2, AttackKind::Melee)] {
        let mut w = world("stones");
        let (earth, player) = (first_of(&w, "earth_elemental"), w.player_id());
        w.state.actors.set_pos(earth, Pos::new(x, 1));
        w.perceive(&mut Vec::new());
        let mut events = Vec::new();
        w.creature_turn(earth, &mut events);
        let kinds: Vec<_> = attacks(&events, earth, player)
            .iter()
            .map(|b| b.0)
            .collect();
        assert_eq!(kinds, [does], "from {x}");
        w.perceive(&mut events);
        let hurled = times_said(&w, "The earth elemental hurls a stone.");
        assert_eq!(hurled, usize::from(does == AttackKind::Thrown));
    }
}

#[test]
fn a_burst_on_touch_is_a_creatures_whole_offence() {
    refused(&[(
        "data/creatures/ember_mote.toml",
        "[creature.burst]",
        "attack = { damage = \"1d4\", name = \"touch\", verb = \"singes\" }\n[creature.burst]",
        "burst on touch",
    )]);
}

#[test]
fn a_caster_killed_by_the_burst_of_what_they_killed_died_of_the_burst() {
    let at = Pos::new(3, 1);
    let mut acts = parse_actions("read:a:3,1").expect("an action");
    acts.insert(0, Action::Cast("magic_missile".into(), Some(at)));
    for action in acts {
        let mut w = scene("#######\n#@.w..#\n#######")
            .without_decipher()
            // Too little experience for a level's hit points before the wave strikes.
            .edit("creatures", "level = 55\nxp = 285", "level = 55\nxp = 1")
            .start("carry = [\"scroll_of_magic_missile\"]")
            .legend('w', "creature = \"brimwolf\"")
            .still()
            .world();
        let spell = w.content().spell_id("magic_missile").expect("the spell");
        let me = w.player_mut();
        me.spells.insert(spell, crate::skills::Trained::at(100));
        (me.hp, me.mana) = (1, 100);
        let wolf = first_of(&w, "brimwolf");
        w.state.actors.get_mut(&wolf).expect("the wolf").hp = 1;
        crate::test_support::rig(&mut w, "miscast/check/player", |rng| {
            crate::combat::roll_natural(rng) == crate::combat::HIGHEST
        });
        w.apply(&action);
        let death = w
            .death()
            .unwrap_or_else(|| panic!("{action:?}: {:?}", said(&w)));
        let brimwolf = w.content().creature_id("brimwolf");
        assert_eq!((death.by, death.cause), (brimwolf, None), "{action:?}");
    }
}
