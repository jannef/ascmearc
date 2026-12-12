//! The free hand (the spell components design §8, `free_hand.rs`): a spell with a somatic
//! component needs a hand that signs, empty or holding a thing made to cast with (a staff);
//! without one it is refused (no time, no mana, said), and a spoken-only spell still goes.

use super::caster_tests::{quiet, sp, world_with};
use crate::ability::{Ability, Unavailable};
use crate::equipment;
use crate::object::Stack;
use crate::test_support::{last, run};
use crate::world::*;

/// A human of class `class` who knows `spells`, with plenty of mana.
fn caster(class: &str, spells: &[&str]) -> World {
    let mut w = world_with(Arc::new(quiet()), class);
    for spell in spells {
        w.player_mut()
            .spells
            .insert(sp(spell), crate::skills::Trained::at(10));
    }
    w
}

/// The player puts down what their hands hold and takes up `objects`, each in the hand it goes
/// to first.
fn hold(w: &mut World, objects: &[&str]) {
    let content = w.content().clone();
    let me = w.player_mut();
    for slot in content.hand_slots().collect::<Vec<_>>() {
        if let Some(item) = me.equipment().get(slot) {
            me.inventory.take_off(item, &content);
        }
    }
    for id in objects {
        let object = content.object_id(id).expect(id);
        me.inventory.push(Stack::new(object, 1));
        let item = me.inventory.len() - 1;
        let slot = equipment::free_slot(&content, me.equipment(), object).expect("a free hand");
        me.inventory.put_on(
            &equipment::slots_taken(&content, object, slot),
            item,
            &content,
        );
    }
}

/// Why the abilities menu greys out `spell`, if it does.
fn greyed(w: &World, spell: &str) -> Option<Unavailable> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(sp(spell)))
        .expect("listed")
        .unavailable
}

/// Casts `action`; whether it took time, and whether mana was spent.
fn cast(w: &mut World, action: &str) -> (bool, bool) {
    let mana = w.state.player().mana;
    let out = run(w, action).remove(0);
    (out.took_turn, w.state.player().mana < mana)
}

#[test]
fn sword_and_shield_refuse_spark() {
    let mut w = caster("wizard", &["spark"]);
    hold(&mut w, &["long_sword", "small_shield"]);
    let (turn, time) = (w.state.turn, w.state.time);
    assert_eq!(cast(&mut w, "use:spark"), (false, false));
    assert_eq!((w.state.turn, w.state.time), (turn, time), "no time");
    assert_eq!(last(&w), "Your hands are full: Spark needs a free hand.");
}

#[test]
fn mace_and_buckler_refuse_mend() {
    let mut w = caster("priest", &[]);
    hold(&mut w, &["mace", "buckler"]);
    assert_eq!(greyed(&w, "mend"), Some(Unavailable::NoFreeHand));
}

#[test]
fn a_quarterstaff_casts_spark() {
    let mut w = caster("wizard", &["spark"]);
    hold(&mut w, &["quarterstaff"]);
    assert_eq!(greyed(&w, "spark"), None);
    let at = w.player_pos().step(Dir::E);
    assert_eq!(
        cast(&mut w, &format!("use:spark:{},{}", at.x, at.y)),
        (true, true)
    );
}

#[test]
fn a_great_sword_fills_both_hands() {
    let mut w = caster("wizard", &["spark"]);
    hold(&mut w, &["great_sword"]);
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::NoFreeHand));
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
    let content = Arc::new(quiet());
    for class in content.classes() {
        let spec: crate::character::CharacterSpec = format!("human,male,{}", class.id)
            .parse()
            .expect("a character");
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
                }) => content.spell_id(spell),
                _ => None,
            })
            .collect();
        for &spell in &spells {
            w.player_mut()
                .spells
                .insert(spell, crate::skills::Trained::at(10));
        }
        for spell in spells {
            let why = Ability::Spell(spell).unavailable(w.state.player(), &content);
            assert_ne!(
                why,
                Some(Unavailable::NoFreeHand),
                "{} with {}",
                class.id,
                content.spell(spell).id
            );
        }
    }
}

#[test]
fn a_staff_must_be_a_spell_hand() {
    let mut files = crate::content::ContentFiles::builtin();
    let staff = include_str!("../../../../../assets/data/objects/quarterstaff.toml");
    let plain = staff.replacen("spell_hand = true\n", "", 1);
    files.insert("data/objects/quarterstaff.toml", &plain);
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(err.contains("spell_hand"), "{err}");
}

#[test]
fn a_signing_slot_is_a_hand() {
    let mut files = crate::content::ContentFiles::builtin();
    let slots = include_str!("../../../../../assets/data/slots.toml");
    let neck = slots.replacen(
        "id = \"neck\"\nname = \"Neck\"\n",
        "id = \"neck\"\nname = \"Neck\"\nsigns = true\n",
        1,
    );
    assert_ne!(neck, slots);
    files.insert("data/slots.toml", &neck);
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(err.contains("`signs` is for a `hand` slot"), "{err}");
}

/// The player holds `value` in weapon skill `skill` (an armour skill too).
fn trained(w: &mut World, skill: &str, value: u16) {
    let id = w.content().weapon_skills().id(skill).expect(skill);
    w.player_mut().weapon_skills.raise_to(id, value);
}

#[test]
fn spell_in_hand_for_long_blades_casts_spark_beside_a_shield() {
    let mut w = caster("wizard", &["spark"]);
    trained(&mut w, "long_blades", 40);
    w.player_mut()
        .rare_mut()
        .talents
        .take("spell_in_hand", Some("long_blades"));
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), None);
}

#[test]
fn spell_in_hand_frees_no_weapon_of_another_skill() {
    let mut w = caster("wizard", &["spark"]);
    w.player_mut()
        .rare_mut()
        .talents
        .take("spell_in_hand", Some("axes"));
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::NoFreeHand));
}

#[test]
fn shield_hand_signs_with_light_armour_casts_beside_a_small_shield() {
    let mut w = caster("wizard", &["spark"]);
    trained(&mut w, "light_armour", 40);
    w.player_mut()
        .rare_mut()
        .talents
        .take("shield_hand_signs", None);
    hold(&mut w, &["long_sword", "small_shield"]);
    assert_eq!(greyed(&w, "spark"), None);
}

#[test]
fn shield_hand_signs_with_light_armour_refuses_beside_a_tower_shield() {
    let mut w = caster("wizard", &["spark"]);
    trained(&mut w, "light_armour", 40);
    w.player_mut()
        .rare_mut()
        .talents
        .take("shield_hand_signs", None);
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
    trained(&mut w, "long_blades", 40);
    assert_eq!(may_take_spell_in_hand(&w, "long_blades"), Ok(()));
}

/// A staff's hand is free already: the pick would free nothing.
#[test]
fn spell_in_hand_is_no_choice_for_staves() {
    let mut w = caster("wizard", &[]);
    trained(&mut w, "staves", 40);
    assert!(matches!(
        may_take_spell_in_hand(&w, "staves"),
        Err(crate::talent::Refusal::BadChoice(..))
    ));
}

/// A bow is held in no hand (the missile weapon slot): the pick would free nothing.
#[test]
fn spell_in_hand_is_no_choice_for_bows() {
    let mut w = caster("wizard", &[]);
    trained(&mut w, "bows", 40);
    assert!(matches!(
        may_take_spell_in_hand(&w, "bows"),
        Err(crate::talent::Refusal::BadChoice(..))
    ));
}
