//! The racial talents (the Racial tree): each asks for its race and
//! changes the one rule it names; Versatile, the humans', is granted and adds a pick at
//! creation and at level 30.

use crate::character::CharacterSpec;
use crate::combat::Category;
use crate::content::Role;
use crate::stats::{PerStat, Stats};
use crate::talent;
use crate::test_support::{CONTENT, refused, replays_and_saves, run, scene, take};
use crate::world::*;

fn spec(text: &str) -> CharacterSpec {
    text.parse().expect("a character")
}

/// The showcase as `character`, every score 14, on the scenario's own pack (no picks).
fn world(character: &str) -> World {
    let mut w = World::with_character(CONTENT.clone(), "showcase", Some(7), Some(&spec(character)))
        .expect("world");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w
}

/// A kitted run of the showcase as `character`, its creation picks at random.
fn kitted(character: &str) -> World {
    World::start_run(
        CONTENT.clone(),
        "showcase",
        Some(3),
        Some(&spec(character)),
        None,
        true,
    )
    .expect("starts")
}

fn mods(w: &World) -> talent::TalentMods {
    w.state.player().talent_mods(w.content()).clone()
}

/// The talents picked at creation (granted ones left out).
fn picked(w: &World) -> usize {
    let book = w.content().talents();
    // A pickable the class's table gives at level 1 (the warrior's Charge) was not picked.
    let class = (w.character()).and_then(|c| c.spec.class(w.content()).ok());
    let tabled =
        |id: &str| class.is_some_and(|c| c.abilities.iter().any(|(l, t)| *l == 1 && t == id));
    (w.state.player().rare().talents.iter())
        .filter(|t| book.id(&t.id).is_some_and(|id| !book.get(id).granted))
        .filter(|t| !tabled(&t.id))
        .count()
}

#[test]
fn every_talent_of_the_racial_tree_is_a_races_own() {
    let book = CONTENT.talents();
    let tree = book.tree_id("racial").expect("the racial tree");
    let racial: Vec<_> = book.of_tree(tree).map(|(_, t)| t).collect();
    assert!(!racial.is_empty());
    for talent in racial {
        assert!(
            talent.granted || !talent.needs.race.is_empty(),
            "{}",
            talent.id
        );
    }
}

#[test]
fn half_elves_may_take_the_elves_talents_but_humans_and_drow_may_not() {
    let take = |race: &str| {
        let mut w = world(&format!("{race},ranger"));
        w.edit_player().stats = Stats::new(PerStat::splat(18), PerStat::splat(40));
        let bows = CONTENT.weapon_skills().id("bows").expect("bows");
        w.player_mut().weapon_skills.raise(bows, 30);
        let book = w.content().talents();
        let mut who = w.candidate();
        who.level = 9;
        let mut ids: Vec<String> = (talent::offers(w.content(), &who).into_iter())
            .map(|(id, _)| book.get(id).id.clone())
            .filter(|id| ["elven_accuracy", "ageless"].contains(&id.as_str()))
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(take("elf"), ["ageless", "elven_accuracy"]);
    assert_eq!(take("half_elf"), ["ageless", "elven_accuracy"]);
    assert!(take("human").is_empty());
    assert!(take("drow").is_empty());
}

#[test]
fn humans_are_granted_versatile_and_pick_one_more_at_creation_and_at_level_30() {
    let human = kitted("human,warrior");
    let book = human.content().talents();
    assert!(human.state.player().rare().talents.has("versatile"));
    let own = human.perception().own_talents();
    let versatile = own.iter().find(|t| t.name == "Versatile").expect("held");
    assert!(versatile.granted && versatile.race && !versatile.class);
    assert_eq!(picked(&human), 3, "two and Versatile's");
    let bard = kitted("human,bard");
    assert_eq!(picked(&bard), 4, "the bard's and Versatile's");
    assert_eq!(creation_count(&CONTENT, &spec("human,bard")), 4);
    assert_eq!(creation_count(&CONTENT, &spec("elf,bard")), 3);
    let dwarf = kitted("dwarf,warrior");
    assert_eq!(picked(&dwarf), 3, "two and Old grudges' Sworn foe");
    assert!(!dwarf.state.player().rare().talents.has("versatile"));
    let versatile = book.id("versatile").expect("versatile");
    assert!(book.get(versatile).granted, "never on a pick list");
    // Level 30 brings two picks to a human, one to anyone else.
    let at_30 = |mut w: World| {
        w.state.progress.due.clear();
        w.level_up(29, 30);
        (w.state.progress.due.iter())
            .find(|d| d.level == 30)
            .map_or(0, |d| d.talents)
    };
    assert_eq!(at_30(kitted("human,warrior")), 2);
    assert_eq!(at_30(kitted("dwarf,warrior")), 1);
    // Level 29 brings nothing more.
    let mut w = kitted("human,warrior");
    w.state.progress.due.clear();
    w.level_up(28, 29);
    assert!(w.state.progress.due.iter().all(|d| d.talents == 0));
}

#[test]
fn versatile_is_granted_again_on_a_restore_and_saves_keep_it() {
    let w = kitted("human,thief");
    let json = serde_json::to_string(&w.state).expect("serializes");
    let restored = World::from_state(CONTENT.clone(), serde_json::from_str(&json).expect("loads"))
        .expect("restores");
    assert!(restored.state.player().rare().talents.has("versatile"));
    assert_eq!(restored.state_hash(), w.state_hash());
}

#[test]
fn elven_accuracy_threatens_more_with_bows_and_ageless_slows_hunger_and_disease() {
    let mut w = world("elf,ranger");
    take(&mut w, "elven_accuracy");
    let m = mods(&w);
    assert_eq!(
        m.offence.weapon_benefit("bows", Role::Launcher, 3).0.threat,
        1
    );
    assert_eq!(
        m.offence
            .weapon_benefit("slings", Role::Launcher, 3)
            .0
            .threat,
        0
    );
    // Ageless: hunger 20 % slower, a disease's progressions twice as far apart.
    let hunger = w.hunger_percent();
    take(&mut w, "ageless");
    assert_eq!(w.hunger_percent(), hunger * 80 / 100);
    let interval = |w: &mut World| {
        let player = w.state.player;
        run(w, "infect:filth_fever");
        let fever = w.content().disease_id("filth_fever").expect("filth fever");
        let when = w.state.time;
        w.disease_turn(player, fever, when, &mut Vec::new());
        let left = w.state.player().rare().diseases.get(fever).map(|i| i.left);
        (left, w.content().disease(fever).interval_seconds())
    };
    let (left, every) = interval(&mut w);
    assert_eq!(left, Some(u32::try_from(every * 2).expect("fits")));
    let mut plain = world("elf,ranger");
    let (left, every) = interval(&mut plain);
    assert_eq!(left, Some(u32::try_from(every).expect("fits")));
}

#[test]
fn stone_sense_finds_what_is_hidden_in_stone() {
    let mut w = world("dwarf,warrior");
    let level = w.state.current();
    let stone = |content: &Content, stone: bool| {
        (level.terrain.iter())
            .find(|(_, t)| content.terrain(**t).stone == stone)
            .map(|(p, _)| p)
            .expect("a cell")
    };
    let (rock, other) = (stone(&CONTENT, true), stone(&CONTENT, false));
    assert_eq!((w.stone_find(rock), w.stone_find(other)), (0, 0));
    take(&mut w, "stone_sense");
    assert_eq!((w.stone_find(rock), w.stone_find(other)), (4, 0));
}

#[test]
fn slinger_throws_harder_and_farther_with_a_sling_only() {
    let mut w = world("halfling,thief");
    take(&mut w, "slinger");
    let offence = mods(&w).offence;
    for (skill, damage, range) in [("slings", 1, 2), ("bows", 0, 0)] {
        let benefit = offence.weapon_benefit(skill, Role::Launcher, 2).0;
        assert_eq!(benefit.damage, damage, "{skill}");
        assert_eq!(offence.launcher_range_for(Some(skill)), range, "{skill}");
    }
}

#[test]
fn a_small_target_is_harder_to_hit_for_what_is_larger_only() {
    // A halfling is small, a human medium.
    for (race, creature, dodge) in [
        ("halfling", "kobold", 0),
        ("halfling", "hobgoblin", 1),
        ("human", "hobgoblin", 0),
    ] {
        let mut w = (scene("####\n#@c#\n####"))
            .legend('c', &format!("creature = \"{creature}\""))
            .character(&format!("{race},thief"))
            .world();
        let (me, by) = (w.state.player, crate::test_support::actor_at(&w, 2, 1));
        let gained = |w: &World| {
            let struck = w.target_against(me, false);
            let before = struck.defence.bonus(Category::Dodge);
            let against = w.small_target(by, me, struck).defence;
            against.bonus(Category::Dodge) - before
        };
        assert_eq!(gained(&w), 0, "without the talent");
        take(&mut w, "small_target");
        assert_eq!(gained(&w), dodge, "a {creature} at a {race}");
    }
}

#[test]
fn half_orcs_hit_harder_when_badly_hurt_and_have_a_thicker_hide() {
    let mut w = world("half_orc,berserker");
    let content = w.content().clone();
    let bonus = |w: &World| w.state.player().melee(&content).bonus;
    let max = w.state.player().max_hp();
    let whole = bonus(&w);
    take(&mut w, "ferocity");
    assert_eq!(bonus(&w), whole, "not while hale");
    w.player_mut().hp = (max - 1) / 3;
    assert_eq!(bonus(&w), whole + 2, "below a third");
    let protection = |w: &World| mods(w).defence.protection_with(false, 0);
    let before = protection(&w);
    take(&mut w, "orcish_hide");
    assert_eq!(protection(&w), before + 1);
}

#[test]
fn a_race_grants_a_known_talent_and_none_of_a_class_tree() {
    let grants = "talents = [\"versatile\"]";
    let row = |to, why| ("races", grants, to, why);
    refused(&[
        row("talents = [\"versatiler\"]", "unknown talent `versatiler`"),
        row("talents = [\"patron\"]", "grants class talent `patron`"),
    ]);
}

#[test]
fn a_racial_talent_picked_replays_and_saves() {
    // The scenario's own character, a halfling here: no creation picks, the level's pick Lucky.
    let halfling = spec("halfling,thief");
    let w = World::with_character(CONTENT.clone(), "showcase", Some(7), Some(&halfling));
    let w = w.expect("world");
    let need = (w.content().experience()).threshold_for(3, w.experience_factor());
    let steps = format!("xp:{need} talent:lucky levelup:auto move:E wait");
    let (w, _) = replays_and_saves(w, &steps);
    assert!(mods(&w).offence.reroll_fumble);
}

/// Kobolds rig from level 1, whatever their class: their race trains them in Disable device,
/// whose use rigging is.
#[test]
fn kobolds_may_rig() {
    let w = world("kobold,warrior");
    assert!(!w.perception().rigs().is_empty());
}
