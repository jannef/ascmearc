//! The damage-type talents in the world: Elemental
//! ward takes its share off the chosen element's damage, spells' and statuses' doses alike (the
//! path a poison-typed burst such as the witch's blight takes), and says so on the character
//! screen in words; and Crusher drives bludgeoning blows through Protection.

use crate::character::CharacterSpec;
use crate::damage::{Damage, ResistanceWord};
use crate::object::Stack;
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last, level_to, object, run, wear};
use crate::world::*;

/// A human warrior in the showcase, every score 14, holding nothing.
fn world() -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    // Born under no sign, so the talents held are the ones picked (a sign's gifts are talents
    // too: world/character/stars_tests.rs).
    crate::test_support::born_under(&mut w, None);
    let me = w.player_mut();
    me.edit(&content).stats = Stats::new(PerStat::splat(14), PerStat::splat(14));
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    w
}

/// Gives the player talent `id` (one rank more), for `choice`.
fn give(w: &mut World, id: &str, choice: Option<&str>) {
    w.player_takes(id, choice);
}

/// The player wields `object` in the first free slot it fits.
fn wield(w: &mut World, id: &str) {
    let stack = Stack::one(object(w, id));
    wear(w, w.state.player, stack);
}

/// What the player takes of `harm`.
fn taken(w: &World, harm: Damage) -> i32 {
    w.resistances_of(w.state.player).meets(harm).harm
}

#[test]
fn elemental_ward_takes_its_share_off_the_chosen_element_only() {
    let mut w = world();
    let content = w.content().clone();
    let kind = |id: &str| content.damage_type_id(id);
    let fire = Damage::new(10, kind("fire"));
    let cold = Damage::new(10, kind("cold"));
    let slash = Damage::new(10, kind("slashing"));
    assert_eq!(taken(&w, fire), 10);
    give(&mut w, "elemental_ward", Some("fire"));
    assert_eq!(taken(&w, fire), 8, "25 %, rounded half up");
    assert_eq!(taken(&w, cold), 10, "another element is untouched");
    assert_eq!(taken(&w, slash), 10, "a physical kind is untouched");
    // Every element gets its own ward, and the gear's share adds to it.
    give(&mut w, "elemental_ward", Some("cold"));
    assert_eq!(taken(&w, cold), 8);
}

#[test]
fn a_ward_against_poison_lessens_its_damage_and_keeps_degrees_off() {
    // A poison-typed burst (the witch's blight) does poison damage and poisons: the ward
    // meets both, the damage through the resistance, the dose through `afflict`.
    let mut w = world();
    let me = w.state.player;
    let content = w.content().clone();
    let poison = Damage::new(6, content.damage_type_id("poison"));
    let poisoned = content.status_id("poisoned").expect("poisoned");
    give(&mut w, "elemental_ward", Some("poison"));
    assert_eq!(taken(&w, poison), 5, "25 %, rounded half up");
    let mut events = Vec::new();
    let mut taken = 0;
    for _ in 0..100 {
        w.edit_player().effects.remove(poisoned);
        w.afflict(me, poisoned, 1, None, &mut events);
        taken += u32::from(w.state.player().effects.has(poisoned));
    }
    assert!((60..=90).contains(&taken), "a quarter kept off: {taken}");
}

#[test]
fn the_character_screen_says_the_ward_in_words() {
    let mut w = world();
    let fire = w.content().damage_type_id("fire").expect("fire");
    assert!(
        !(w.perception().own_resistances().iter()).any(|(kind, _)| *kind == fire),
        "nothing resisted before"
    );
    give(&mut w, "elemental_ward", Some("fire"));
    let resists = w.perception().own_resistances();
    assert!(
        resists.contains(&(fire, ResistanceWord::Resistant)),
        "{resists:?}"
    );
}

#[test]
fn crusher_drives_bludgeoning_blows_through_protection() {
    let mut w = world();
    let content = w.content().clone();
    let melee = |w: &World| w.state.player().melee(&content).penetration;
    wield(&mut w, "mace");
    let mace = melee(&w);
    give(&mut w, "crusher", None);
    assert_eq!(melee(&w), mace + 2, "a mace crushes");
    // A sword cuts and stabs: Crusher does nothing for it.
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    wield(&mut w, "long_sword");
    let sword = w.state.player().melee(&content);
    let bare = sword.penetration;
    assert!(
        !sword
            .kinds
            .iter()
            .any(|k| Some(k) == content.damage_type_id("bludgeoning"))
    );
    assert_eq!(
        bare,
        content
            .object(content.object_id("long_sword").expect("sword"))
            .penetration
    );
    // Bare hands strike.
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    assert_eq!(melee(&w), 2, "fists crush too");
}

#[test]
fn armour_breakers_criticals_drive_through_protection() {
    // Every attack of its holder carries it, weapon or none, kick and throw alike; a plain
    // blow's penetration is untouched (combat's own test soaks a critical with it).
    let mut w = world();
    let content = w.content().clone();
    wield(&mut w, "mace");
    let before = w.state.player().melee(&content);
    assert_eq!(before.critical_penetration, 0);
    give(&mut w, "armour_breaker", None);
    let after = w.state.player().melee(&content);
    assert_eq!(after.critical_penetration, 2);
    assert_eq!(after.penetration, before.penetration);
    assert_eq!(w.state.player().kick(&content).critical_penetration, 2);
}

#[test]
fn armour_breaker_asks_for_a_heavy_weapon_at_70() {
    for (skill, value, taken) in [
        ("polearms", 69, false),
        ("polearms", 70, true),
        ("daggers", 100, false),
    ] {
        let mut w = world();
        level_to(&mut w, 3);
        w.player_mut().weapon_skills = Default::default();
        let id = w.content().weapon_skills().id(skill).expect(skill);
        w.player_mut().weapon_skills.raise(id, value);
        run(&mut w, "talent:armour_breaker");
        let held = w
            .state
            .player()
            .rare()
            .talents
            .holds("armour_breaker", None);
        assert_eq!(held, taken, "{skill} {value}: {}", last(&w));
    }
}

#[test]
fn the_ward_is_chosen_for_an_element_only() {
    let mut w = world();
    level_to(&mut w, 3);
    run(&mut w, "talent:elemental_ward:slashing");
    assert_eq!(last(&w), "`slashing` is not an element.");
    assert!(
        (w.state.player().rare().talents.iter()).all(|t| t.id != "elemental_ward"),
        "a physical kind is no element"
    );
    run(&mut w, "talent:elemental_ward:fire");
    assert_eq!(last(&w), "You learn Elemental ward (fire).");
}
