//! Appraise: each game hour a player trained in it may tell one
//! unidentified thing they carry or wear for what it is, by a chance its value sets; Negotiation
//! has the shops' prices it once had.

use crate::character::CharacterSpec;
use crate::skills::Effect;
use crate::test_support::{
    CONTENT as BUILTIN, affixed, last_text, replays_and_saves, run, said, scene, skill_marks,
};
use crate::time::HOUR;
use crate::world::*;

/// A human of `class` in the showcase.
fn world(class: &str) -> World {
    let spec: CharacterSpec = format!("human,{class}").parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

/// An unidentified magic long sword, nothing of its own parts.
fn magic_sword() -> Stack {
    affixed(&BUILTIN, "long_sword", &[("keen", 1)])
}

/// The player carries a magic sword they do not know; its position.
fn carry_sword(w: &mut World) -> usize {
    let content = w.content.clone();
    w.edit_player().inventory.push(magic_sword(), &content);
    w.state.player().inventory.len() - 1
}

fn skill(id: &str) -> crate::skills::SkillId {
    BUILTIN.skill_id(id).expect("skill")
}

fn known(w: &World, item: usize) -> bool {
    w.state.player().inventory[item].is_identified()
}

#[test]
fn negotiation_moves_prices_and_appraise_no_longer_does() {
    let mut w = world("warrior");
    let content = BUILTIN.clone();
    let shops = content.shops();
    let base = crate::world::people::shop::favour(&content, shops, w.state.player());
    w.edit_player().skills.add(skill("appraise"), 100);
    assert_eq!(
        crate::world::people::shop::favour(&content, shops, w.state.player()),
        base
    );
    w.edit_player().skills.add(skill("negotiation"), 100);
    assert!(crate::world::people::shop::favour(&content, shops, w.state.player()) > base);
}

#[test]
fn the_untrained_never_appraise() {
    let mut w = world("warrior");
    assert!(w.state.player().skills.get(skill("appraise")).is_none());
    let item = carry_sword(&mut w);
    let now = w.state.time;
    w.appraise_hours(now, 2000 * HOUR);
    assert!(!known(&w, item));
    let (hash, time) = (w.state_hash(), w.state.time);
    w.appraise_hours(time, 2000 * HOUR);
    assert_eq!(w.state_hash(), hash);
}

#[test]
fn the_checks_come_on_the_hour_however_the_time_is_cut() {
    let whole = |pieces: &[u64]| {
        let mut w = world("merchant");
        let item = carry_sword(&mut w);
        let mut at = w.state.time;
        for &seconds in pieces {
            w.appraise_hours(at, seconds);
            at += crate::time::Duration::seconds(seconds);
        }
        (known(&w, item), said(&w))
    };
    let day = 300 * HOUR;
    let one = whole(&[day]);
    assert_eq!(one, whole(&[HOUR / 2, day - HOUR / 2]));
    assert_eq!(
        one,
        whole(&[7 * HOUR + 13, 100 * HOUR, day - 107 * HOUR - 13])
    );
    // Less than an hour from a time past the hour crosses no hour: nothing is checked.
    let mut w = world("merchant");
    carry_sword(&mut w);
    w.edit_player().skills.add(skill("appraise"), 999);
    let start = crate::time::GameTime::from_seconds(10 * HOUR + 1);
    let hash = w.state_hash();
    w.appraise_hours(start, HOUR - 2);
    assert_eq!(w.state_hash(), hash);
}

/// A merchant of Appraise 200 alone in the showcase (nothing comes to break a rest), carrying
/// an unknown magic sword (its position), the run seed rigged so that the next hour's look
/// (`appraise/<hour>`, its chance by Appraise) tells it when `told`, or fails.
fn appraiser(told: bool) -> (World, usize) {
    let mut w = world("merchant");
    crate::test_support::alone(&mut w);
    w.edit_player().skills.add(skill("appraise"), 200);
    let item = carry_sword(&mut w);
    let chance = (w.state.player().skill_effect(&BUILTIN, Effect::Identify)).clamp(0, 100);
    let chance = chance.unsigned_abs();
    if !told {
        assert!(chance < 100, "a look that may fail: {chance}");
    }
    let hour = w.state.time.seconds() / HOUR + 1;
    w.state.seed =
        crate::test_support::rig_seed(&format!("appraise/{hour}"), |r| r.chance(chance) == told);
    (w, item)
}

#[test]
fn a_look_that_succeeds_tells_the_thing_and_trains_appraise() {
    let (mut w, item) = appraiser(true);
    let before = w.lore().describe(&w.state.player().inventory[item]);
    let had = skill_marks(&w, "appraise");
    let now = w.state.time;
    w.appraise_hours(now, HOUR);
    assert!(known(&w, item));
    let after = w.lore().describe(&w.state.player().inventory[item]);
    let line = format!(
        "You realise your {} is {after}.",
        before.trim_start_matches("an ").trim_start_matches("a ")
    );
    assert_eq!(last_text(&w), line);
    assert!(!said(&w).iter().any(|m| m.starts_with("This is ")));
    // Marks certain by the data.
    assert!(skill_marks(&w, "appraise") > had);
}

#[test]
fn the_dev_skip_rolls_the_hour_it_passes() {
    let (mut w, item) = appraiser(true);
    run(&mut w, "skip:1h");
    assert!(known(&w, item), "{:?}", said(&w));
}

#[test]
fn a_rest_rolls_the_hour_it_passes() {
    let (mut w, item) = appraiser(true);
    run(&mut w, "rest:1h");
    assert!(known(&w, item), "{:?}", said(&w));
}

#[test]
fn an_hour_whose_look_fails_tells_nothing() {
    let (mut w, item) = appraiser(false);
    run(&mut w, "rest:1h");
    assert!(!known(&w, item));
}

#[test]
fn an_appraisal_replays_and_saves() {
    let w = scene("###\n#@#\n###")
        .legend('@', "objects = [\"flask_of_fire\"]")
        .character("human,merchant")
        .edit(
            "skills",
            "[[0, 2], [100, 12], [200, 20]]",
            "[[0, 100], [200, 100]]",
        )
        .world();
    let flask = w.content().object_id("flask_of_fire").expect("flask");
    assert!(!w.lore().is_identified(flask), "unknown to begin with");
    let (w, _) = replays_and_saves(w, "pickup skip:1h");
    assert!(w.lore().is_identified(flask), "told");
}

/// The player carries a flask of fire whose kind they do not know; its position.
fn carry_flask(w: &mut World) -> usize {
    let content = w.content.clone();
    let flask = BUILTIN.object_id("flask_of_fire").expect("flask");
    assert!(!w.lore().is_identified(flask), "unknown to begin with");
    w.edit_player()
        .inventory
        .push(Stack::new(flask, 1), &content);
    w.state.player().inventory.len() - 1
}

/// Skills the warrior has none of: whatever they are trained in now, less `ids`.
fn untrain(w: &mut World, ids: &[&str]) {
    let gone: Vec<_> = ids.iter().map(|id| skill(id)).collect();
    let kept: crate::skills::Skills = (w.state.player().skills.iter())
        .filter(|(s, _)| !gone.contains(s))
        .collect();
    w.edit_player().skills = kept;
}

#[test]
fn an_alchemist_tells_potions_and_only_potions() {
    let mut w = world("warrior");
    untrain(&mut w, &["appraise", "alchemy", "enchanting"]);
    let (sword, flask) = (carry_sword(&mut w), carry_flask(&mut w));
    let object = w.state.player().inventory[flask].object;
    let before = w.lore().describe(&w.state.player().inventory[flask]);
    w.edit_player().skills.add(skill("alchemy"), 200);
    assert_eq!(
        w.state
            .player()
            .skill_effect(&BUILTIN, Effect::IdentifyPotion),
        40
    );
    let now = w.state.time;
    w.appraise_hours(now, 200 * HOUR);
    assert!(w.lore().is_identified(object), "{:?}", said(&w));
    assert!(!known(&w, sword), "a sword is no potion");
    let line = format!(
        "You recognise your {}: a flask of fire.",
        before.trim_start_matches("an ").trim_start_matches("a ")
    );
    assert!(said(&w).contains(&line), "{line} in {:?}", said(&w));
    // No marks until brewing comes.
    let marks = w
        .state
        .player()
        .skills
        .get(skill("alchemy"))
        .map(|t| t.marks);
    assert_eq!(marks, Some(0));
}

#[test]
fn an_enchanter_tells_magic_and_not_potions() {
    let mut w = world("warrior");
    untrain(&mut w, &["appraise", "alchemy", "enchanting"]);
    let (sword, flask) = (carry_sword(&mut w), carry_flask(&mut w));
    let object = w.state.player().inventory[flask].object;
    w.edit_player().skills.add(skill("enchanting"), 200);
    let now = w.state.time;
    w.appraise_hours(now, 200 * HOUR);
    assert!(known(&w, sword), "{:?}", said(&w));
    assert!(!w.lore().is_identified(object), "a flask is no magic thing");
    assert!(
        said(&w)
            .iter()
            .any(|m| m.starts_with("You read the magic bound in your long sword")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn untrained_nobody_tells_a_potion_or_magic() {
    // Without Appraise, Alchemy, or Enchanting the hours draw nothing and tell nothing, with
    // the professions' unknown things carried.
    let mut w = world("warrior");
    untrain(&mut w, &["appraise", "alchemy", "enchanting"]);
    carry_flask(&mut w);
    carry_sword(&mut w);
    let hash = w.state_hash();
    let now = w.state.time;
    w.appraise_hours(now, 50 * HOUR);
    assert_eq!(w.state_hash(), hash, "nothing trained, nothing told");
}

/// An item's capacity (docs/dev/items.md) is told only to one trained in Appraise, and the
/// count of an unidentified item's affixes never.
#[test]
fn the_capacity_line_is_told_only_to_one_trained_in_appraise() {
    let mut w = world("warrior");
    let content = w.content.clone();
    let item = carry_sword(&mut w);
    let plain = BUILTIN.object_id("dagger").expect("dagger");
    w.edit_player().inventory.push(Stack::one(plain), &content);
    let dagger = w.state.player().inventory.len() - 1;
    let lines = |w: &World, at: usize| -> Vec<String> {
        let stack = &w.state.player().inventory[at];
        (w.perception().describe_item(stack).into_iter())
            .map(|l| l.english(w.content()))
            .collect()
    };
    let told = |lines: &[String]| lines.iter().any(|l| l.contains("bear"));
    w.edit_player().skills = Default::default();
    assert!(!told(&lines(&w, item)) && !told(&lines(&w, dagger)));
    w.edit_player().skills.add(skill("appraise"), 1);
    let sword = lines(&w, item);
    assert!(
        sword.contains(&"It can bear two enchantments.".to_string()),
        "{sword:?}"
    );
    assert!(lines(&w, dagger).contains(&"It can bear two enchantments.".to_string()));
    w.edit_player()
        .inventory
        .change(item, &content, |s| s.identify());
    let known = lines(&w, item);
    let bears = "It bears one enchantment and could bear one more.";
    assert!(known.contains(&bears.to_string()), "{known:?}");
}
