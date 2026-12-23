//! Protection in the world: what is worn and a hide add up (a shield adds
//! none), a hit soaked to nothing does nothing else and glances off what soaked it, weapons and
//! missiles carry their penetration, and fights against protected targets still replay.

use crate::action::Event;
use crate::combat::Strike;
use crate::content::Role;
use crate::magic::{Affix, Magic, Rarity};
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{
    CONTENT, Rolled, Scene, blow_label, outfit, replays_and_saves, rig_blow, rig_each, scene,
    times_said_part,
};
use crate::world::*;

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

fn shell() -> Scene {
    (scene(MAP.trim_end()).file("data/creatures/tortoise.toml", TORTOISE))
        .legend('t', "creature = \"tortoise\"")
        .legend('r', "creature = \"rat\"")
        .start("hp = 30")
}

fn world() -> World {
    shell().world()
}

/// The actor of creature type `id`.
fn actor_of(w: &World, id: &str) -> ActorId {
    let creature = w.content().creature_id(id).expect(id);
    (w.state().actors.values())
        .find(|a| a.creature == creature)
        .map(|a| a.id)
        .expect("on the level")
}

/// The player wears `items` alone.
fn wear<const N: usize>(w: &mut World, items: [Stack; N]) {
    let player = w.state.player;
    outfit(w, player, items);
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
fn protection_adds_up_across_what_is_worn_but_a_shield() {
    let mut w = world();
    assert_eq!(w.perception().own_protection(), 0);
    let own = |id: &str| CONTENT.object(CONTENT.object_id(id).expect(id)).protection;
    let (mail, boots) = ("chain_mail", "iron_shod_boots");
    let cap = hardened("leather_cap", 2);
    wear(&mut w, [one(mail), one(boots), cap, one("small_shield")]);
    // The affix counts, known or not: the total is all the player is shown.
    let sum = own(mail) + own(boots) + own("leather_cap") + 2;
    assert!(own(mail) > own(boots) && own(boots) > 0);
    assert_eq!(w.protection_of(w.state.player).base, sum);
    w.perceive(&mut Vec::new());
    assert_eq!(w.perception().own_protection(), sum);
    // What soaks the most names a blow it soaked.
    let me = w.state.player();
    assert_eq!(me.soaked_by(w.content(), None), Some("chain mail shirt"));
}

#[test]
fn a_hide_protects_and_names_the_blow_it_soaked() {
    let w = world();
    let (tortoise, rat) = (actor_of(&w, "tortoise"), actor_of(&w, "rat"));
    let protection = [tortoise, rat].map(|id| w.protection_of(id).base);
    assert_eq!(protection, [20, 0]);
    let shell = w.state.actors[&tortoise].soaked_by(w.content(), None);
    assert_eq!(shell, Some("carapace"));
}

#[test]
fn a_known_hardened_cap_says_its_bonus_and_no_protection_of_its_own() {
    let mut cap = hardened("leather_cap", 2);
    cap.identify();
    let lines: Vec<String> = (crate::magic::describe::lines(&cap, &CONTENT).into_iter())
        .map(|l| l.english(&CONTENT))
        .collect();
    let bonus = "Hardened: +2 to Protection".into();
    assert!(lines.contains(&bonus), "{lines:?}");
    let own = |l: &String| l.starts_with("Protection");
    assert!(!lines.iter().any(own), "{lines:?}");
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
        wear(&mut w, [one("leather_jerkin")]);
    }
    let player = w.state.player;
    let tortoise = actor_of(&w, "tortoise");
    // The bite hits, and the player's check against its poison (`drain/resist/<key>`) fails.
    let bite = blow_label(&w, tortoise, player);
    let resist = format!("drain/resist/{}", w.state.actors.key(player));
    rig_each(
        &mut w,
        &[
            (&bite, &|rng: &mut Rng| Rolled::Hit.rolls(rng)),
            (&resist, &|rng: &mut Rng| {
                crate::combat::roll_natural(rng) == crate::combat::FUMBLE
            }),
        ],
    );
    let blow = w.attack(tortoise, player, &mut Vec::new());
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
    wear(&mut w, [one("leather_jerkin")]);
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
    // Rage builds on hits taken before mitigation.
    let mut w = world();
    wear(&mut w, [one("leather_jerkin")]);
    w.apply(&"resource:rage".parse().expect("action"));
    let rage = w.content().resource_id("rage").expect("rage");
    let held = |w: &World| (w.state.player().rare().resources.get(rage)).map(|p| p.value);
    let start = held(&w).expect("raging");
    let hp = w.state.player().hp;
    let player = w.state.player;
    let tortoise = actor_of(&w, "tortoise");
    rig_blow(&mut w, (tortoise, player), Rolled::Hit);
    let blow = w.attack(tortoise, player, &mut Vec::new());
    assert_eq!(blow.map(|b| b.strike), Some(Strike::Soaked));
    assert_eq!(held(&w), Some(start + 1));
    assert_eq!(w.state.player().hp, hp, "and it did not hurt");
}

#[test]
fn weapons_and_missiles_carry_their_penetration() {
    let mut w = world();
    let own = |id: &str| CONTENT.object(CONTENT.object_id(id).expect(id)).penetration;
    assert_eq!(w.state.player().melee(&CONTENT).penetration, 0, "fists");
    for id in ["war_hammer", "mace"] {
        wear(&mut w, [one(id)]);
        assert_eq!(
            w.state.player().melee(&CONTENT).penetration,
            own(id),
            "{id}"
        );
    }
    // A shot's is the launcher's and the ammunition's together.
    for (launcher, missile) in [("crossbow", "bolt"), ("short_bow", "arrow")] {
        wear(&mut w, [one(launcher), one(missile)]);
        let shot = w.state.player().ranged(&CONTENT).expect(launcher);
        assert_eq!(shot.penetration, own(launcher) + own(missile), "{launcher}");
    }
    wear(&mut w, [one("stiletto")]);
    let throw = w.state.player().thrown(0, &CONTENT).expect("thrown");
    assert_eq!(throw.penetration, own("stiletto"));
    assert!(
        [
            own("war_hammer"),
            own("crossbow") + own("bolt"),
            own("stiletto")
        ]
        .iter()
        .all(|&p| p > 0)
    );
}

#[test]
fn a_fight_against_protection_replays_exactly() {
    let glances = |w: &World| times_said_part(w, "glances off") > 0;
    // The seed is the run's own from its start: a replay begins there.
    let fought = |seed: u64| replays_and_saves(shell().seed(seed).world(), "move:E*3").0;
    assert!(
        (0..50).map(fought).any(|w| glances(&w)),
        "a blow the shell stopped"
    );
}
