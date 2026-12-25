//! The free hand (the spell components design §8, `free_hand.rs`): a spell with a somatic
//! component needs a hand that signs, empty or holding a thing made to cast with (a staff);
//! without one it is refused (no time, no mana, said), and a spoken-only spell still goes.

use crate::ability::{Ability, Fit, Unavailable};
use crate::object::Stack;
use crate::test_support::{
    act, learn, no_miscasts, object, outfit, refuses, scene, showcase_caster, spell_id,
};
use crate::world::*;

/// A human of class `class` who knows `spells`, with plenty of mana.
fn caster(class: &str, spells: &[&str]) -> World {
    let mut w = showcase_caster(no_miscasts(), class);
    for spell in spells {
        learn(&mut w, spell);
    }
    w
}

/// The player has `objects` and nothing else, each in the hand it goes to first.
fn hold(w: &mut World, objects: &[&str]) {
    let stacks: Vec<Stack> = objects.iter().map(|id| Stack::one(object(w, id))).collect();
    outfit(w, w.state.player, stacks);
    *w.perception = w.computed_perception();
}

/// The player holds `value` in weapon skill `skill` (an armour skill too).
fn weapon_trained(w: &mut World, skill: &str, value: u16) {
    let id = w.content().weapon_skills().id(skill).expect(skill);
    w.player_mut().weapon_skills.raise_to(id, value);
}

/// Why the abilities menu greys out `spell`, if it does.
fn greyed(w: &World, spell: &str) -> Option<Unavailable> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(spell_id(spell)))
        .expect("listed")
        .unavailable
}

/// Casts `action`; whether it took time, and whether mana was spent.
fn cast(w: &mut World, action: &str) -> (bool, bool) {
    let mana = w.state.player().mana;
    let out = act(w, action);
    (out.took_turn, w.state.player().mana < mana)
}

#[test]
fn a_gesture_needs_a_hand_that_is_empty_or_holds_a_staff() {
    for (hands, free) in [
        (&["long_sword"][..], true),
        (&["long_sword", "small_shield"], false),
        (&["mace", "buckler"], false),
        (&["great_sword"], false),
        (&["quarterstaff"], true),
    ] {
        let mut w = caster("wizard", &["spark"]);
        hold(&mut w, hands);
        let why = (!free).then_some(Unavailable::NoFreeHand);
        assert_eq!(greyed(&w, "spark"), why, "{hands:?}");
    }
}

#[test]
fn a_gesture_with_full_hands_is_refused() {
    let mut w = caster("wizard", &["spark"]);
    hold(&mut w, &["long_sword", "small_shield"]);
    let line = "Your hands are full: Spark needs a free hand.";
    refuses(&mut w, "use:spark", line);
}

#[test]
fn a_quarterstaff_casts_spark() {
    let mut w = caster("wizard", &["spark"]);
    hold(&mut w, &["quarterstaff"]);
    let at = w.player_pos().step(Dir::E);
    assert_eq!(
        cast(&mut w, &format!("use:spark:{},{}", at.x, at.y)),
        (true, true)
    );
}

#[test]
fn sword_and_shield_still_say_a_blessing() {
    let mut w = caster("wizard", &["blessing"]);
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "blessing"), None, "words only");
    assert_eq!(cast(&mut w, "use:blessing"), (true, true));
}

#[test]
fn an_empty_grown_third_hand_is_free() {
    let mut w = caster("wizard", &["spark"]);
    w.apply(&Action::Profane("extra_arm".into()));
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), None);
}

#[test]
fn a_tail_makes_no_sign() {
    let mut w = caster("wizard", &["spark"]);
    w.apply(&Action::Profane("prehensile_tail".into()));
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::NoFreeHand));
}

/// Every class casts each spell its level table grants in the kit it starts with (the spell
/// components design §8): no kit fills the hands its spells sign with.
#[test]
fn every_class_kit_leaves_a_hand_for_its_spells() {
    let content = no_miscasts();
    for class in content.classes() {
        let spec: crate::character::CharacterSpec =
            format!("human,{}", class.id).parse().expect("a character");
        // Creation's picks are taken at random: none of them fills a hand.
        let start = World::start_run(
            content.clone(),
            "showcase",
            Some(7),
            Some(&spec),
            None,
            true,
        );
        let mut w = start.expect("world");
        let book = content.talents();
        let spells: Vec<_> = (class.abilities.iter())
            .filter_map(|(_, talent)| book.id(talent).map(|t| book.get(t)))
            .flat_map(|def| def.effects.iter())
            .filter_map(|effect| match effect {
                crate::content::TalentEffect::Magic(crate::talent::MagicEffect::Spell {
                    spell,
                }) => Some(spell.id()),
                _ => None,
            })
            .collect();
        for &spell in &spells {
            w.player_mut()
                .spells
                .insert(spell, crate::skills::Trained::at(10));
        }
        for spell in spells {
            let why = Ability::Spell(spell).fit(w.state.player(), &content);
            assert_ne!(
                why,
                Fit::Blocked(Unavailable::NoFreeHand),
                "{} with {}",
                class.id,
                content.spell(spell).id
            );
        }
    }
}

#[test]
fn a_staff_must_be_a_spell_hand() {
    let staff = include_str!("../../../../../assets/data/objects/quarterstaff.toml");
    let plain = staff.replacen("spell_hand = true\n", "", 1);
    let err = scene("")
        .file("data/objects/quarterstaff.toml", &plain)
        .refusal();
    assert!(err.contains("spell_hand"), "{err}");
}

#[test]
fn a_signing_slot_is_a_hand() {
    let slots = include_str!("../../../../../assets/data/slots.toml");
    let neck = slots.replacen(
        "id = \"neck\"\nname = \"Neck\"\n",
        "id = \"neck\"\nname = \"Neck\"\nsigns = true\n",
        1,
    );
    assert_ne!(neck, slots);
    let err = scene("").file("data/slots.toml", &neck).refusal();
    assert!(err.contains("`signs` is for a `hand` slot"), "{err}");
}

#[test]
fn spell_in_hand_for_long_blades_casts_spark_beside_a_shield() {
    let mut w = caster("wizard", &["spark"]);
    weapon_trained(&mut w, "long_blades", 40);
    w.player_takes("spell_in_hand", Some("long_blades"));
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), None);
}

#[test]
fn spell_in_hand_frees_no_weapon_of_another_skill() {
    let mut w = caster("wizard", &["spark"]);
    w.player_takes("spell_in_hand", Some("axes"));
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::NoFreeHand));
}

#[test]
fn shield_hand_signs_with_light_armour_casts_beside_a_small_shield() {
    let mut w = caster("wizard", &["spark"]);
    weapon_trained(&mut w, "light_armour", 40);
    w.player_takes("shield_hand_signs", None);
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), None);
}

#[test]
fn shield_hand_signs_with_light_armour_refuses_beside_a_tower_shield() {
    let mut w = caster("wizard", &["spark"]);
    weapon_trained(&mut w, "light_armour", 40);
    w.player_takes("shield_hand_signs", None);
    hold(&mut w, &["long_sword", "tower_shield"]);
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::NoFreeHand));
}

/// Whether the player may take Spell in hand for weapon skill `skill` now.
fn may_take_spell_in_hand(w: &World, skill: &str) -> Result<(), crate::talent::Refusal> {
    let book = w.content().talents();
    let def = book.get(book.id("spell_in_hand").expect("Spell in hand"));
    let who = crate::talent::Candidate::player(
        w.content(),
        w.state.player(),
        w.state.character.as_ref(),
        w.player_level(),
    );
    crate::talent::may_take(w.content(), &who, def, Some(skill))
}

#[test]
fn spell_in_hand_may_be_taken_for_long_blades() {
    let mut w = caster("wizard", &[]);
    weapon_trained(&mut w, "long_blades", 40);
    assert_eq!(may_take_spell_in_hand(&w, "long_blades"), Ok(()));
}

/// A staff's hand is free already, and a bow is held in none (the missile weapon slot): the pick
/// would free nothing.
#[test]
fn spell_in_hand_is_no_choice_for_staves_and_bows() {
    for skill in ["staves", "bows"] {
        let mut w = caster("wizard", &[]);
        weapon_trained(&mut w, skill, 40);
        let taken = may_take_spell_in_hand(&w, skill);
        let bad = matches!(taken, Err(crate::talent::Refusal::BadChoice(..)));
        assert!(bad, "{skill}: {taken:?}");
    }
}
