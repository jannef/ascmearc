//! A miscast's lost value and forgetting (`forget.rs`):
//! value loss stops at 10 and keeps the marks; forgetting removes a learned spell and marks a
//! class's at value 0 (not known, not cast, not listed); the grimoire teaches either again at
//! value 10 with its experience; `amnesia` takes one more, `blank` every spell; a creature loses
//! nothing; the protected half may lose value but never forget.

use super::learn_tests::{given, kitted, set_decipher};
use super::miscast::Aim;
use crate::content::Miscast;
use crate::test_support::{draws, kobold_at, run, said, scene, spell_id};
use crate::world::*;

/// The built-in entry `id`.
fn entry(w: &World, id: &str) -> Miscast {
    (w.content.miscasts().iter())
        .find(|m| m.id == id)
        .cloned()
        .expect("a built-in entry")
}

/// Miscast `id` befalls `caster` after a cast of `spell`.
fn befall(w: &mut World, caster: ActorId, spell: &str, id: &str) {
    let content = w.content.clone();
    let spell = spell_id(spell);
    let me = w.state.actors[&caster].clone();
    let cast = super::cast::Cast::by_creature(&me, &content, (spell, content.spell(spell)));
    let entry = entry(w, id);
    let aim = if caster == w.state.player {
        Aim::Player(None)
    } else {
        Aim::Creature(w.state.player)
    };
    w.miscast(caster, &cast, aim, &entry, &mut Vec::new());
}

/// The player's value in `spell`.
fn value(w: &World, spell: &str) -> Option<u8> {
    (w.state.player().spell_value(&w.content, spell_id(spell))).map(|t| t.value)
}

#[test]
fn value_loss_stops_at_10_and_keeps_the_marks() {
    let mut w = kitted("wizard");
    let player = w.state.player;
    let rule = |id: &str| match entry(&w, id).effect {
        crate::content::MishapEffect::ValueLoss { points } => points,
        other => panic!("{id}: {other:?}"),
    };
    let (stumble, falter) = (rule("stumble"), rule("falter"));
    let start = 10 + stumble + falter + 3;
    let trained = crate::skills::Trained {
        value: start,
        marks: 77,
    };
    w.player_mut()
        .spells
        .insert(spell_id("magic_missile"), trained);
    befall(&mut w, player, "magic_missile", "stumble");
    assert_eq!(value(&w, "magic_missile"), Some(start - stumble));
    befall(&mut w, player, "magic_missile", "falter");
    assert_eq!(value(&w, "magic_missile"), Some(13));
    befall(&mut w, player, "magic_missile", "falter");
    assert_eq!(value(&w, "magic_missile"), Some(10), "never below 10");
    let marks = (w
        .state
        .player()
        .spell_value(&w.content, spell_id("magic_missile")))
    .map(|t| t.marks);
    assert_eq!(marks, Some(77), "the marks kept");
    // A class's spell never trained is at 10 already: nothing more, nothing written.
    let mut w = kitted("wizard");
    befall(&mut w, player, "magic_missile", "falter");
    assert_eq!(value(&w, "magic_missile"), Some(10));
    assert!(
        !w.state
            .player()
            .spells
            .contains_key(&spell_id("magic_missile"))
    );
}

#[test]
fn forgetting_takes_a_learned_spell_and_a_class_spell_alike() {
    let mut w = kitted("wizard");
    let player = w.state.player;
    w.player_mut()
        .spells
        .insert(spell_id("spark"), crate::skills::Trained::at(30));
    befall(&mut w, player, "spark", "forgetting");
    assert!(
        !w.state.player().spells.contains_key(&spell_id("spark")),
        "gone"
    );
    assert_eq!(value(&w, "spark"), None);

    // The class's Magic missile, trained or not, is marked at value 0.
    let ray = spell_id("magic_missile");
    assert!(w.state.player().knows_spell(&w.content, ray));
    befall(&mut w, player, "magic_missile", "forgetting");
    let me = w.state.player();
    assert_eq!(me.spells.get(&ray), Some(&crate::skills::Trained::at(0)));
    assert!(!me.knows_spell(&w.content, ray), "not known");
    assert_eq!(me.spell_value(&w.content, ray), None);
    assert!(!me.known_spells(&w.content).contains(&ray), "not listed");
    assert!(
        (w.perception().abilities().iter())
            .all(|a| a.ability != crate::ability::Ability::Spell(ray)),
        "not in the abilities menu"
    );
    // Casting it is refused, with no time.
    kobold_at(&mut w, (2, 0), 1000);
    w.player_mut().mana = 40;
    let here = w.player_pos();
    let out = w.apply(&Action::Cast(
        "magic_missile".into(),
        Some(Pos::new(here.x + 2, here.y)),
    ));
    assert!(!out.took_turn, "not cast");
    // Forgotten again: nothing more happens.
    befall(&mut w, player, "magic_missile", "forgetting");
    assert_eq!(
        w.state.player().spells.get(&ray),
        Some(&crate::skills::Trained::at(0))
    );
}

#[test]
fn the_grimoire_teaches_a_forgotten_spell_again_with_its_experience() {
    let mut w = kitted("wizard");
    let player = w.state.player;
    set_decipher(&mut w, 200);
    let ray = spell_id("magic_missile");
    befall(&mut w, player, "magic_missile", "forgetting");
    let difficulty = w.content.spell(ray).difficulty;
    let xp = w.content.experience().spell_xp(difficulty);
    assert!(xp > 0);
    let item = given(&mut w, "grimoire_of_magic_missile");
    let before = w.state.experience;
    run(&mut w, &format!("read:{item}"));
    let me = w.state.player();
    assert!(me.knows_spell(&w.content, ray), "learned again");
    assert_eq!(
        me.spell_value(&w.content, ray),
        Some(crate::skills::Trained::at(10))
    );
    assert_eq!(w.state.experience - before, xp, "paid as for any learning");

    // A learned spell forgotten is learned again the same way, and paid again too.
    let trained = crate::skills::Trained {
        value: 40,
        marks: 90,
    };
    w.player_mut().spells.insert(spell_id("frost"), trained);
    befall(&mut w, player, "frost", "forgetting");
    let item = given(&mut w, "grimoire_of_frost");
    let before = w.state.experience;
    run(&mut w, &format!("read:{item}"));
    let frost = w.state.player().spell_value(&w.content, spell_id("frost"));
    assert_eq!(
        frost,
        Some(crate::skills::Trained::at(10)),
        "at value 10, no marks"
    );
    let paid = w
        .content
        .experience()
        .spell_xp(w.content.spell(spell_id("frost")).difficulty);
    assert_eq!(w.state.experience - before, paid);
}

#[test]
fn amnesia_takes_one_more_and_blank_takes_every_spell() {
    let mut w = kitted("wizard");
    let player = w.state.player;
    for s in ["spark", "frost", "fireball"] {
        w.player_mut()
            .spells
            .insert(spell_id(s), crate::skills::Trained::at(10));
    }
    let known = w.state.player().known_spells(&w.content).len();
    assert!(known >= 4, "{known}");
    befall(&mut w, player, "spark", "amnesia");
    let after = w.state.player().known_spells(&w.content);
    assert_eq!(after.len(), known - 2);
    assert!(!after.contains(&spell_id("spark")), "the spell cast first");
    let left = w.content.spell(after[0]).id.clone();
    befall(&mut w, player, &left, "blank");
    assert!(w.state.player().known_spells(&w.content).is_empty());
    // The same amnesia, from the same state and seed, takes the same second spell.
    let draw = |seed| {
        let mut w = kitted("wizard");
        w.reseed(seed);
        for s in ["spark", "frost", "fireball"] {
            w.player_mut()
                .spells
                .insert(spell_id(s), crate::skills::Trained::at(10));
        }
        befall(&mut w, player, "spark", "amnesia");
        w.state.player().known_spells(&w.content)
    };
    assert_eq!(draw(7), draw(7));
}

#[test]
fn the_player_is_told_what_was_lost_by_name() {
    let mut w = kitted("wizard");
    let player = w.state.player;
    let last = |w: &World| said(w).last().cloned().unwrap_or_default();
    // At value 10 nothing is lost, and only the entry's own line is said.
    befall(&mut w, player, "ray_of_frost", "stumble");
    assert_eq!(last(&w), entry(&w, "stumble").message);
    w.player_mut()
        .spells
        .insert(spell_id("ray_of_frost"), crate::skills::Trained::at(40));
    befall(&mut w, player, "ray_of_frost", "falter");
    assert_eq!(last(&w), "You know Ray of frost less well than you did.");
    w.player_mut()
        .spells
        .insert(spell_id("frost"), crate::skills::Trained::at(10));
    befall(&mut w, player, "frost", "forgetting");
    assert_eq!(last(&w), "You have forgotten Frost.");
}

#[test]
fn a_creatures_values_and_spells_are_its_kinds() {
    let mut w = kitted("wizard");
    let k = kobold_at(&mut w, (2, 0), 1000);
    let rng = draws(&w);
    let before = w.state.actors[&k].clone();
    for id in ["stumble", "falter", "forgetting", "amnesia", "blank"] {
        befall(&mut w, k, "spark", id);
    }
    assert_eq!(w.state.actors[&k].spells, before.spells);
    assert_eq!(draws(&w), rng, "no draw");
}

#[test]
fn the_protected_half_may_lose_value_but_never_forget() {
    let load = |effect: &str| {
        scene("")
            .file(
                "data/miscasts/glimmer.toml",
                &format!(
                    "[[miscast]]\nid = \"glimmer\"\nfrom = 1\nto = 2\nmessage = \"x\"\n\
                 seen = \"{{who:The}}\"\neffect = {{ {effect} }}\n"
                ),
            )
            .load()
    };
    for refused in [
        "kind = \"forget\", spells = 1",
        "kind = \"forget\", all = true",
        "kind = \"value_loss\", points = 0",
        "kind = \"forget\", spells = 0",
        "kind = \"forget\", all = false",
        "kind = \"forget\", spells = 1, all = true",
        "kind = \"value_loss\"",
    ] {
        assert!(load(refused).is_err(), "{refused} is refused");
    }
    assert!(load("kind = \"value_loss\", points = 20").is_ok());
    // Neither is a study's mishap.
    assert!(
        scene("")
            .file(
                "data/mishaps/zz.toml",
                "[[mishap]]\nid = \"zz\"\nband = \"slight\"\nweight = 1\nmessage = \"x\"\n\
         effect = { kind = \"value_loss\", points = 10 }\n"
            )
            .load()
            .is_err()
    );
}
