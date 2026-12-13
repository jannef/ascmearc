//! Protection in the world: what is worn and a hide add up (a shield adds
//! none), a hit soaked to nothing does nothing else and glances off what soaked it, weapons and
//! missiles carry their penetration, and fights against protected targets still replay.

use crate::action::{AttackKind, Event};
use crate::combat::Strike;
use crate::content::{ContentFiles, Role};
use crate::magic::{Affix, Magic, Rarity};
use crate::object::Stack;
use crate::test_support::{Rolled, rig_blow};
use crate::world::*;
use std::sync::LazyLock;

/// A lit test level beside the built-in content: the player (`@`) next to an iron tortoise
/// (`t`), hostile, whose carapace soaks everything bare hands do and whose bite always
/// poisons, and a giant rat (`r`) walled in, out of the way.
const MAP: &str = "\
############
#........#r#
#.@t.....###
#..........#
############
";

/// The iron tortoise: Protection 20 from its carapace, a weak bite (1 damage a hit, Strength
/// 1) that always poisons, and hit points enough to outlast the test.
const TORTOISE: &str = r##"
[[creature]]
id = "tortoise"
level = 1
xp = 1
name = "iron tortoise"
glyph = "t"
fg = "#808080"
faction = "vermin"
vision = "normal"
sight = 6
ears = -4
weight = 20000
base_hp = 100
stats = { strength = 1 }
natural = { protection = 20, name = "carapace" }
[creature.attack]
damage = "1d2"
name = "bite"
verb = "bites"
on_hit = [{ status = "poisoned", chance = 100, severity = 1 }]
"##;

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/tortoise.toml", TORTOISE);
    files.insert(
        "levels/pvtest.toml",
        &format!(
            "name = \"Shell\"\nambient = [255, 255, 255, 0]\nmap = '''\n{MAP}'''\n\n\
             [legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"t\" = {{ terrain = \"floor\", creature = \"tortoise\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/pvtest.toml",
        "name = \"Shell\"\nstart_level = \"pvtest\"\nhp = 30\n",
    );
    files
}

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("test content is valid")));

fn world() -> World {
    World::new(CONTENT.clone(), "pvtest", None).expect("world")
}

/// The actor of creature type `id`.
fn actor_of(w: &World, id: &str) -> ActorId {
    let creature = w.content().creature_id(id).expect(id);
    (w.state().actors.values())
        .find(|a| a.creature == creature)
        .map(|a| a.id)
        .expect("on the level")
}

/// Puts `items` (object id, slot id) on the player, replacing what they carry.
fn wear(w: &mut World, items: &[(Stack, &str)]) {
    let content = w.content().clone();
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.edit(&content)
        .inventory
        .set_stacks(items.iter().map(|(s, _)| s.clone()).collect(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    for (i, (_, slot)) in items.iter().enumerate() {
        me.edit(&content)
            .inventory
            .put_on(&[content.slot_id(slot).expect(slot)], i, &content);
    }
}

fn one(id: &str) -> Stack {
    Stack::one(CONTENT.object_id(id).expect(id))
}

/// A Hardened `id` (+`value` Protection), unidentified.
fn hardened(id: &str, value: i32) -> Stack {
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 4,
        affixes: vec![Affix {
            id: "hardened".into(),
            tier: 2,
            value,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let object = CONTENT.object_id(id).expect(id);
    (magic.check(CONTENT.object(object), &CONTENT)).expect("a valid item");
    Stack::with_magic(object, 1, magic)
}

#[test]
fn protection_adds_up_across_what_is_worn_and_the_hide() {
    let mut w = world();
    assert_eq!(w.perception().own_protection(), 0);
    // Chain mail 3, an iron helm, gauntlets, iron-shod boots, and a fur cloak 1 each; the
    // shield none (its is Defence only).
    wear(
        &mut w,
        &[
            (one("chain_mail"), "body"),
            (one("iron_helm"), "head"),
            (one("gauntlets"), "hands"),
            (one("iron_shod_boots"), "feet"),
            (one("fur_cloak"), "cloak"),
            (one("small_shield"), "off_hand"),
        ],
    );
    let player = w.state.player;
    assert_eq!(w.protection_of(player).base, 7);
    w.perceive(&mut Vec::new());
    assert_eq!(w.perception().own_protection(), 7);
    // A Hardened leather cap adds its affix, identified or not (the total is all the player is
    // shown); the iron helm it replaces took its 1 with it.
    wear(
        &mut w,
        &[
            (one("chain_mail"), "body"),
            (hardened("leather_cap", 2), "head"),
        ],
    );
    assert_eq!(w.protection_of(player).base, 5);
    // Identified, its description says so; the base item has none of its own.
    let mut cap = hardened("leather_cap", 2);
    cap.identify();
    let lines: Vec<String> = (crate::magic::describe::lines(&cap, &CONTENT).into_iter())
        .map(|l| l.english(&CONTENT))
        .collect();
    assert!(
        lines.contains(&"Hardened: +2 to Protection".into()),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("Protection")),
        "{lines:?}"
    );
    let helm = crate::magic::describe::lines(&one("great_helm"), &CONTENT);
    assert!(helm.iter().any(|l| l.english(&CONTENT) == "Protection 2"));
    // What soaks the most names a blow it soaked: the mail.
    let me = w.state.player();
    assert_eq!(me.soaked_by(w.content(), None), Some("chain mail shirt"));
    // A creature's hide adds to what it wears; the beetle's shell is 3, the rat has none.
    let tortoise = actor_of(&w, "tortoise");
    assert_eq!(w.protection_of(tortoise).base, 20);
    assert_eq!(w.protection_of(actor_of(&w, "rat")).base, 0);
    let shell = w.state.actors[&tortoise].soaked_by(w.content(), None);
    assert_eq!(shell, Some("carapace"));
    let beetle = CONTENT.creature(CONTENT.creature_id("beetle").expect("beetle"));
    let hide = beetle.natural.as_ref().expect("a shell");
    assert_eq!((hide.defence, hide.protection), (1, 3));
}

/// The player beside the tortoise, which has noticed them (no surprise, `notice.rs`), their
/// next blow at it rigged to `rolled`: the tortoise.
fn at_the_tortoise(w: &mut World, rolled: Rolled) -> ActorId {
    let tortoise = actor_of(w, "tortoise");
    crate::test_support::noticed(w);
    let player = w.state.player;
    rig_blow(w, (player, tortoise), rolled);
    tortoise
}

/// The player's bare-handed blow at the tortoise: what came of it.
fn punch(w: &mut World, tortoise: ActorId) -> Option<Strike> {
    let mut events = Vec::new();
    w.state.messages = Default::default();
    w.player_attacks(tortoise, true, &mut events);
    events.iter().find_map(|e| match e {
        Event::Attacked { strike, .. } => *strike,
        _ => None,
    })
}

#[test]
fn a_bare_handed_hit_on_the_carapace_glances_off_it() {
    let mut w = world();
    let tortoise = at_the_tortoise(&mut w, Rolled::Hit);
    // Bare hands do at most 3 against a soak of 10 to 20.
    assert_eq!(punch(&mut w, tortoise), Some(Strike::Soaked));
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert_eq!(
        said.first().map(String::as_str),
        Some("Your fist glances off the iron tortoise's carapace."),
        "{said:?}"
    );
}

#[test]
fn even_a_bare_handed_critical_is_soaked_by_the_carapace() {
    let mut w = world();
    let tortoise = at_the_tortoise(&mut w, Rolled::Critical);
    assert_eq!(punch(&mut w, tortoise), Some(Strike::Soaked));
}

#[test]
fn a_hit_soaked_to_nothing_trains_as_a_hit_does() {
    let mut w = world();
    let tortoise = at_the_tortoise(&mut w, Rolled::Hit);
    let unarmed = (CONTENT.weapon_skills().of_role(Role::Unarmed)).expect("unarmed fighting");
    let before = w.state.player().weapon_skills.get(unarmed);
    assert_eq!(punch(&mut w, tortoise), Some(Strike::Soaked));
    let after = w.state.player().weapon_skills.get(unarmed);
    assert!(after.marks > before.marks || after.value > before.value);
}

#[test]
fn a_hit_soaked_to_nothing_does_no_damage_and_draws_no_blood_nor_wound() {
    let mut w = world();
    let tortoise = at_the_tortoise(&mut w, Rolled::Hit);
    assert_eq!(punch(&mut w, tortoise), Some(Strike::Soaked));
    let shell = &w.state.actors[&tortoise];
    assert_eq!(shell.hp, shell.max_hp());
    assert!(shell.effects.is_empty());
    assert!(w.state().current().blood.is_empty());
}

/// The tortoise bites the player, the bite rigged to hit, the player in a leather jerkin
/// (Protection 1, soaking exactly the bite's 1) when `armoured`: the world and the blow.
fn bitten(armoured: bool) -> (World, crate::combat::Blow) {
    let mut w = world();
    if armoured {
        wear(&mut w, &[(one("leather_jerkin"), "body")]);
    }
    let player = w.state.player;
    let tortoise = actor_of(&w, "tortoise");
    rig_blow(&mut w, (tortoise, player), Rolled::Hit);
    let blow = w.attack(tortoise, player, AttackKind::Melee, &mut Vec::new());
    (w, blow.expect("a blow"))
}

#[test]
fn an_unsoaked_bite_hurts_and_poisons() {
    let (w, blow) = bitten(false);
    assert!(matches!(blow.strike, Strike::Hit { .. }), "{blow:?}");
    let me = w.state.player();
    assert!(me.hp < me.max_hp(), "hurt");
    assert!(!me.effects.is_empty(), "poisoned");
}

#[test]
fn a_soaked_bite_neither_hurts_nor_poisons() {
    let (w, blow) = bitten(true);
    assert_eq!(blow.strike, Strike::Soaked);
    let me = w.state.player();
    assert_eq!(me.hp, me.max_hp(), "unhurt");
    assert!(me.effects.is_empty(), "not poisoned");
}

#[test]
fn a_soaked_bite_is_said_to_glance_off_what_soaked_it() {
    // As the turn is perceived: "The iron tortoise's bite glances off your leather jerkin."
    let mut w = world();
    wear(&mut w, &[(one("leather_jerkin"), "body")]);
    let tortoise = actor_of(&w, "tortoise");
    // The bite comes in the tortoise's own turn: rigged by trying the wait.
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Wait),
        |_, out| {
            (out.events.iter()).any(|e| {
                matches!(e, Event::Attacked { attacker, strike: Some(Strike::Soaked), .. }
                    if *attacker == tortoise)
            })
        },
    );
    w.apply(&Action::Wait);
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    let glanced = "The iron tortoise's bite glances off your leather jerkin.";
    assert!(said.iter().any(|m| m == glanced), "{said:#?}");
    assert!(!said.iter().any(|m| m == "The iron tortoise bites you."));
}

#[test]
fn a_soaked_bite_still_feeds_the_rage() {
    // Rage builds on hits taken before mitigation (#842): in a leather jerkin every bite that
    // lands glances off, and each is a point of rage all the same.
    let mut w = world();
    wear(&mut w, &[(one("leather_jerkin"), "body")]);
    w.apply(&"resource:rage".parse().expect("action"));
    let rage = w.content().resource_id("rage").expect("rage");
    let held = |w: &World| (w.state.player().rare().resources.get(rage)).map(|p| p.value);
    let start = held(&w).expect("raging");
    let hp = w.state.player().hp;
    let player = w.state.player;
    let tortoise = actor_of(&w, "tortoise");
    let mut soaked = 0;
    for _ in 0..8 {
        let mut events = Vec::new();
        if let Some(blow) = w.attack(tortoise, player, AttackKind::Melee, &mut events)
            && blow.strike.is_hit()
        {
            assert_eq!(blow.strike, Strike::Soaked);
            soaked += 1;
        }
    }
    assert!(soaked > 0);
    assert_eq!(held(&w), Some(start + soaked), "{soaked} bites soaked");
    assert_eq!(w.state.player().hp, hp, "and none of them hurt");
}

#[test]
fn weapons_and_missiles_carry_their_penetration() {
    let mut w = world();
    let content = w.content().clone();
    let profile = |w: &World| w.state.player().melee(&content);
    assert_eq!(profile(&w).penetration, 0, "bare hands");
    wear(&mut w, &[(one("war_hammer"), "main_hand")]);
    assert_eq!(profile(&w).penetration, 2);
    wear(&mut w, &[(one("mace"), "main_hand")]);
    assert_eq!(profile(&w).penetration, 0);
    // A shot's is the launcher's and the ammunition's together; arrows have none.
    let mut bolts = one("bolt");
    bolts.count = 10;
    wear(
        &mut w,
        &[(one("crossbow"), "missile_weapon"), (bolts, "missiles")],
    );
    let shot = w.state.player().ranged(&content).expect("a crossbow ready");
    assert_eq!(shot.penetration, 2);
    let mut arrows = one("arrow");
    arrows.count = 10;
    wear(
        &mut w,
        &[(one("short_bow"), "missile_weapon"), (arrows, "missiles")],
    );
    let shot = w.state.player().ranged(&content).expect("a bow ready");
    assert_eq!(shot.penetration, 0);
    // A stiletto thrown keeps its own.
    wear(&mut w, &[(one("stiletto"), "main_hand")]);
    let throw = w.state.player().thrown(0, &content).expect("thrown");
    assert_eq!(throw.penetration, 2);
}

/// A fight with the tortoise and its replay: the run's seed the first (from 0) under which the
/// player's first blow glances off its carapace, so the replay starts from the same seed.
fn fight() -> (World, crate::replay::Replay) {
    let play = |seed: u64| {
        let mut w = World::new(CONTENT.clone(), "pvtest", Some(seed)).expect("world");
        let mut replay = crate::replay::Replay::new(&w);
        for action in crate::action::parse_actions("move:E*3").expect("actions") {
            w.apply(&action);
            replay.push(&action, &w);
        }
        (w, replay)
    };
    let glanced = |w: &World| (w.messages().iter()).any(|m| m.display().contains("glances off"));
    let seed = (0..1000).find(|&s| glanced(&play(s).0)).expect("a seed");
    play(seed)
}

#[test]
fn a_fight_against_protection_plays_the_same_twice() {
    let ((a, _), (b, _)) = (fight(), fight());
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.messages(), b.messages());
}

#[test]
fn a_fight_against_protection_replays_exactly() {
    let (a, replay) = fight();
    let verified = (crate::replay::Replay::from_json(&replay.to_json()))
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), a.state_hash());
}
