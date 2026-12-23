//! The two laws (`world/character/laws.rs`, `data/rules/laws.toml`): a sapient corpse eaten and
//! a fiend summoned are counted, the first time said once; a beast's corpse and a summoned rat are
//! not; without the file nothing is; the counts are saved and dumped. Master Ordgar's corpse
//! teaches Spellcraft up to its cap, and is a sapient eaten.

use super::craving_tests::eat;
use crate::content::Trait;
use crate::test_support::{run, said, trained};
use crate::world::*;

const EATEN: &str = "You feel as if you have gone against something fundamental.";
const WITNESSED: &str = "Your crime is witnessed.";

/// A call of one creature of `pool`, many kept.
fn call(id: &str, pool: &str) -> String {
    format!(
        r#"
[[spell]]
components = ["verbal", "somatic"]
id = "{id}"
name = "{id}"
description = "x"
difficulty = 9
school = "enchantment"
kind = "summon"
shape = "self"
resolution = "auto"
effect = {{ summon = {{ creatures = ["{pool}"], count = "1", most = 12, minutes = 5 }} }}
"#
    )
}

/// A run of `scenario` (`scene`: food underfoot, nothing else about) with the fixture calls
/// known and mana to cast them.
fn world_of(scenario: &str) -> World {
    let pantry = super::craving_tests::pantry()
        .file("data/spells/zz_call_imp.toml", &call("zz_call_imp", "imp"))
        .file("data/spells/zz_call_rat.toml", &call("zz_call_rat", "rat"));
    let mut w = pantry.seed(7).world_of(scenario);
    let content = w.content().clone();
    for id in ["zz_call_imp", "zz_call_rat"] {
        let spell = content.spell_id(id).expect("a fixture spell");
        w.player_mut()
            .spells
            .insert(spell, crate::skills::Trained::at(10));
    }
    w.player_mut().mana = 300;
    w
}

/// The lines that start with `text`: said once, it is exactly `[text]`.
fn told(w: &World, text: &str) -> Vec<String> {
    (said(w).into_iter())
        .filter(|l| l.starts_with(text))
        .collect()
}

#[test]
fn every_sapient_corpse_eaten_is_counted_and_the_first_is_felt() {
    let mut w = world_of("scene");
    eat(&mut w, "rat");
    assert_eq!(w.laws_broken().eaten(), 0, "a rat is no thinking thing");
    assert!(told(&w, EATEN).is_empty());
    eat(&mut w, "kobold");
    assert_eq!(w.laws_broken().eaten(), 1);
    assert_eq!(told(&w, EATEN), [EATEN]);
    eat(&mut w, "goblin");
    eat(&mut w, "kobold");
    assert_eq!(w.laws_broken().eaten(), 3);
    assert_eq!(told(&w, EATEN), [EATEN], "said the first time only");
    assert_eq!(w.laws_broken().summoned(), 0);
}

#[test]
fn every_fiend_the_player_summons_is_counted_and_the_first_is_witnessed() {
    let mut w = world_of("glow");
    run(&mut w, "use:zz_call_rat");
    assert_eq!(w.laws_broken().summoned(), 0, "a rat is no fiend");
    assert!(told(&w, WITNESSED).is_empty());
    run(&mut w, "use:zz_call_imp");
    assert_eq!(w.laws_broken().summoned(), 1, "{:?}", said(&w));
    assert_eq!(told(&w, WITNESSED), [WITNESSED]);
    run(&mut w, "use:zz_call_imp");
    assert_eq!(w.laws_broken().summoned(), 2);
    assert_eq!(told(&w, WITNESSED), [WITNESSED], "said the first time only");
    assert_eq!(w.laws_broken().eaten(), 0);
}

#[test]
fn the_counts_are_saved_and_dumped() {
    let mut w = world_of("scene");
    eat(&mut w, "kobold");
    let json = serde_json::to_string(&w.state).expect("saved");
    let back: WorldState = serde_json::from_str(&json).expect("restored");
    assert_eq!(back.progress.laws, w.state.progress.laws);
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Progress);
    assert!(
        rows.contains(&"laws broken: ate 1 sapient, summoned 0 fiend".to_string()),
        "{rows:?}"
    );
}

#[test]
fn every_creature_with_a_race_is_sapient() {
    let content = crate::test_support::builtin();
    for def in content.creature_defs() {
        if def.race.is_some() {
            assert!(def.traits.has(Trait::Sapient), "{}", def.id);
        }
    }
}

/// The player's Spellcraft, `None` while untrained.
fn spellcraft(w: &World) -> Option<u16> {
    let id = w.content().skill_id("spellcraft").expect("the skill");
    w.state.player().skills.value(id)
}

#[test]
fn master_ordgars_corpse_teaches_spellcraft_and_is_a_sapient_eaten() {
    const LEARN: &str = "Something stirs behind your eyes, and the shape of a spell makes sense.";
    const RISE: &str = "The shapes of spells come clearer.";
    // Untrained: learned at 5, and the first sapient eaten.
    let mut w = world_of("scene");
    trained(&mut w, "spellcraft", None);
    eat(&mut w, "ordgar");
    assert_eq!(spellcraft(&w), Some(5));
    assert_eq!(told(&w, LEARN), [LEARN]);
    assert_eq!(w.laws_broken().eaten(), 1);
    assert_eq!(told(&w, EATEN), [EATEN]);
    // Trained: raised by 5, never past 40, and nothing said once there.
    let mut w = world_of("scene");
    trained(&mut w, "spellcraft", Some(20));
    eat(&mut w, "ordgar");
    assert_eq!(spellcraft(&w), Some(25));
    trained(&mut w, "spellcraft", Some(37));
    eat(&mut w, "ordgar");
    assert_eq!(spellcraft(&w), Some(40));
    assert_eq!(told(&w, RISE).len(), 2);
    eat(&mut w, "ordgar");
    assert_eq!(spellcraft(&w), Some(40));
    assert_eq!(told(&w, RISE).len(), 2, "nothing past the cap");
    assert!(told(&w, LEARN).is_empty());
    assert_eq!(w.laws_broken().eaten(), 3);
}

#[test]
fn master_ordgars_corpse_teaches_decipher_script_too() {
    const LEARN: &str = "Strange letters swim before your eyes, and settle into sense.";
    const RISE: &str = "The letters come clearer.";
    let mut w = world_of("scene");
    let id = w.content().skill_id("decipher_script").expect("the skill");
    trained(&mut w, "decipher_script", None);
    eat(&mut w, "ordgar");
    assert_eq!(w.state.player().skills.value(id), Some(5));
    assert_eq!(told(&w, LEARN), [LEARN]);
    trained(&mut w, "decipher_script", Some(37));
    eat(&mut w, "ordgar");
    eat(&mut w, "ordgar");
    let value = w.state.player().skills.value(id);
    assert_eq!(value, Some(40), "never past the cap");
    assert_eq!(told(&w, RISE), [RISE], "to 40, then nothing");
}
