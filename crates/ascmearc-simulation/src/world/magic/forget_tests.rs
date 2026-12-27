//! A miscast's lost value and forgetting (`forget.rs`). What the loader lets an entry of the
//! protected half do is `miscast_tests.rs`'.

use super::learn_tests::{kitted, set_decipher};
use super::miscast_tests::{self, does};
use crate::content::MishapEffect;
use crate::skills::Trained;
use crate::test_support::{draws, first_of, gives, kobold_at, last, run, scene, spell_id};
use crate::world::*;

/// `effect` befalls the player after a cast of `spell`.
fn befalls(w: &mut World, spell: &str, effect: MishapEffect) {
    let player = w.state.player;
    miscast_tests::befalls(w, player, spell, &does(effect, false));
}

/// The spell cast is forgotten, and no other.
const FORGETTING: MishapEffect = MishapEffect::Forget { spells: Some(1) };

/// The player's hold of `spell`.
fn known(w: &World, spell: &str) -> Option<Trained> {
    w.state.player().spell_value(&w.content, spell_id(spell))
}

/// A wizard who knows each of `spells` at its value, beside the class's.
fn knowing(spells: &[(&str, u8)]) -> World {
    let mut w = kitted("wizard");
    let trained = |&(spell, value): &(&str, u8)| (spell_id(spell), Trained { value, marks: 77 });
    w.player_mut().spells.extend(spells.iter().map(trained));
    w
}

#[test]
fn value_loss_stops_at_10_and_keeps_the_marks() {
    let mut w = knowing(&[("magic_missile", 33)]);
    for left in [13, 10, 10] {
        befalls(
            &mut w,
            "magic_missile",
            MishapEffect::ValueLoss { points: 20 },
        );
        let trained = Trained {
            value: left,
            marks: 77,
        };
        assert_eq!(known(&w, "magic_missile"), Some(trained));
    }
}

#[test]
fn a_class_spell_never_trained_has_no_value_to_lose() {
    let mut w = kitted("wizard");
    befalls(
        &mut w,
        "magic_missile",
        MishapEffect::ValueLoss { points: 20 },
    );
    assert_eq!(known(&w, "magic_missile"), Some(Trained::at(10)));
    assert!(w.state.player().spells.is_empty(), "nothing written");
}

#[test]
fn a_learned_spell_forgotten_is_gone() {
    let mut w = knowing(&[("spark", 30)]);
    befalls(&mut w, "spark", FORGETTING);
    assert!(w.state.player().spells.is_empty());
    assert_eq!(known(&w, "spark"), None);
}

/// It is marked at value 0: not known, not listed, not cast.
#[test]
fn a_class_spell_forgotten_is_no_longer_known() {
    let mut w = kitted("wizard");
    let missile = spell_id("magic_missile");
    // Forgotten twice, it is forgotten once.
    for _ in 0..2 {
        befalls(&mut w, "magic_missile", FORGETTING);
        let me = w.state.player();
        assert_eq!(me.spells.get(&missile), Some(&Trained::at(0)));
        assert_eq!(known(&w, "magic_missile"), None);
        assert!(!me.known_spells(&w.content).contains(&missile));
    }
    let ability = crate::ability::Ability::Spell(missile);
    let listed = w.perception().abilities();
    assert!(listed.iter().all(|a| a.ability != ability));
    let kobold = kobold_at(&mut w, (2, 0), 1000);
    let at = w.state.actors[&kobold].pos;
    w.player_mut().mana = 60;
    let out = w.apply(&Action::Cast("magic_missile".into(), Some(at)));
    assert!(!out.took_turn, "not cast");
    assert_eq!(last(&w), "You have no such ability.");
}

/// At value 10 with no marks, and paid for as any learning.
#[test]
fn the_grimoire_teaches_a_forgotten_spell_again_with_its_experience() {
    for (spell, mut w) in [
        ("magic_missile", kitted("wizard")),
        ("frost", knowing(&[("frost", 40)])),
    ] {
        set_decipher(&mut w, 200);
        befalls(&mut w, spell, FORGETTING);
        let item = gives(&mut w, &format!("grimoire_of_{spell}"), 1);
        let before = w.state.experience;
        run(&mut w, &format!("read:{item}"));
        assert_eq!(known(&w, spell), Some(Trained::at(10)), "{spell}");
        let difficulty = w.content.spell(spell_id(spell)).difficulty;
        let paid = w.content.experience().spell_xp(difficulty);
        assert_eq!(w.state.experience - before, paid, "{spell}");
    }
}

#[test]
fn a_miscast_may_take_more_spells_than_the_one_cast_or_all_of_them() {
    let mut w = knowing(&[("spark", 10), ("frost", 10), ("fireball", 10)]);
    let known = |w: &World| w.state.player().known_spells(&w.content);
    let (before, drawn) = (known(&w).len(), draws(&w));
    befalls(&mut w, "spark", MishapEffect::Forget { spells: Some(2) });
    assert_eq!(known(&w).len(), before - 2);
    assert!(
        !known(&w).contains(&spell_id("spark")),
        "the one cast first"
    );
    assert_eq!(draws(&w), drawn + 1, "a draw for the other");
    let left = w.content.spell(known(&w)[0]).id.clone();
    befalls(&mut w, &left, MishapEffect::Forget { spells: None });
    assert!(known(&w).is_empty());
    assert_eq!(draws(&w), drawn + 1);
}

#[test]
fn the_player_is_told_what_was_lost_by_name() {
    let mut w = knowing(&[("frost", 11)]);
    let loss = MishapEffect::ValueLoss { points: 1 };
    let entry = does(loss, true).message;
    for (effect, said) in [
        (loss, "You know Frost less well than you did."),
        // At value 10 nothing is lost, and only the entry's own line is said.
        (loss, entry.as_str()),
        (FORGETTING, "You have forgotten Frost."),
    ] {
        befalls(&mut w, "frost", effect);
        assert_eq!(last(&w), said);
    }
}

/// A creature forgets as the player does: it knows the spell less well, then not at all.
#[test]
fn a_creature_that_casts_forgets_as_the_player_does() {
    let mut w = scene("#####\n#@.k#\n#####")
        .legend('k', "creature = \"kobold+shaman\"")
        .world();
    let k = first_of(&w, "kobold+shaman");
    let (spark, mend) = (spell_id("spark"), spell_id("mend"));
    let me = w.state.actors.get_mut(&k).expect("there");
    me.set_spell(spark, Trained::at(33));
    miscast_tests::befalls(
        &mut w,
        k,
        "spark",
        &does(MishapEffect::ValueLoss { points: 20 }, false),
    );
    let knows = |w: &World, s| w.state.actors[&k].spell_value(&w.content, s);
    assert_eq!(knows(&w, spark), Some(Trained::at(13)));
    miscast_tests::befalls(&mut w, k, "spark", &does(FORGETTING, false));
    assert_eq!(knows(&w, spark), None);
    assert_eq!(knows(&w, mend), Some(Trained::at(10)));
}
