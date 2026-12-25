//! Permanent polymorph (`world/character/polymorph.rs`): a change of
//! species for good, by a race or a creature type, with the potion and the trap that cause it.

use crate::character::CharacterSpec;
use crate::content::{CreatureId, Need, People, Trap};
use crate::object::Stack;
use crate::rng::Rng;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{builtin, level_to, replays_and_saves, rig_each, run, scene};
use crate::world::test_actors::become_race;
use crate::world::*;

/// A character of `spec` (`race,class`) in the showcase, carrying and wearing nothing.
fn world(spec: &str) -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = spec.parse().expect("a character");
    let mut w =
        World::start_run(builtin(), "showcase", Some(1), Some(&spec), None, false).expect("world");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(crate::equipment::Equipment::default(), &content);
    w
}

fn rat(w: &World) -> CreatureId {
    w.content().creature_id("rat").expect("rats")
}

/// A stack of `id` in the player's pack, at the end.
fn carry(w: &mut World, id: &str) -> usize {
    let content = w.content.clone();
    let object = w.content().object_id(id).expect(id);
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(object, 1), &content);
    me.inventory.len() - 1
}

fn carries(w: &World, id: &str) -> bool {
    let object = w.content().object_id(id).expect(id);
    (w.state.player().inventory.iter()).any(|s| s.object == object)
}

fn on_floor(w: &World, id: &str) -> bool {
    let object = w.content().object_id(id).expect(id);
    let here = w.player_pos();
    (w.state.current().objects_at(here).iter()).any(|s| s.object == object)
}

fn race(w: &World) -> String {
    w.lineage().expect("a character").to_string()
}

/// A race's adjustment to `stat`, as a change counts it: dice at their average, rounded half up.
fn adjustment(w: &World, race: &str, stat: Stat) -> i32 {
    let dice = w.content().race(race).expect(race).stats[stat];
    (dice.min() + dice.max() + 1).div_euclid(2)
}

#[test]
fn three_armed_dwarf_turned_goblin_keeps_third_hand() {
    let mut w = world("dwarf,warrior");
    w.apply(&Action::Profane("extra_arm".into()));
    let dagger = carry(&mut w, "dagger");
    run(&mut w, &format!("equip:third_hand:{dagger}"));
    let third = w.content().slot_id("third_hand").expect("a third hand");
    assert_eq!(w.state.player().equipment().get(third), Some(dagger));
    become_race(&mut w, "goblin");
    assert_eq!(race(&w), "goblin");
    assert_eq!(w.state.player().equipment().get(third), Some(dagger));
}

#[test]
fn race_change_replaces_the_table() {
    let mut w = world("human,warrior");
    // Dwarves are tougher than humans: the change moves the score by the tables' difference.
    let (from, to) = (
        adjustment(&w, "human", Stat::Toughness),
        adjustment(&w, "dwarf", Stat::Toughness),
    );
    assert_ne!(from, to);
    let before = i32::from(w.state.player().stats.score(Stat::Toughness));
    become_race(&mut w, "dwarf");
    let after = i32::from(w.state.player().stats.score(Stat::Toughness));
    assert_eq!(after, before - from + to);
}

#[test]
fn race_change_regrants_racial_talents() {
    let mut w = world("human,warrior");
    let content = w.content().clone();
    let (human, dwarf) = (
        &content.race("human").expect("humans").talents,
        &content.race("dwarf").expect("dwarves").talents,
    );
    assert!(!human.is_empty() && !dwarf.is_empty());
    become_race(&mut w, "dwarf");
    let talents = &w.state.player().rare().talents;
    assert!(dwarf.iter().all(|t| talents.has(t)), "the dwarves' come");
    assert!(human.iter().all(|t| !talents.has(t)), "the humans' go");
}

#[test]
fn species_change_drops_what_has_no_slot() {
    let mut w = world("human,warrior");
    let mail = carry(&mut w, "chain_mail");
    run(&mut w, &format!("equip:body:{mail}"));
    assert!(
        !w.state.player().equipment().is_empty(),
        "{:?}",
        w.messages()
    );
    let rat = rat(&w);
    w.change_species(People::Type(rat));
    assert!(w.state.player().equipment().is_empty());
    assert!(on_floor(&w, "chain_mail") && !carries(&w, "chain_mail"));
}

#[test]
fn species_change_drops_heaviest_over_limit() {
    let mut w = world("human,warrior");
    // A rat cannot carry a boulder: only it falls, not the stacks before and after it.
    for id in ["dagger", "boulder", "apple"] {
        carry(&mut w, id);
    }
    let rat = rat(&w);
    w.change_species(People::Type(rat));
    assert!(on_floor(&w, "boulder") && !carries(&w, "boulder"));
    assert!(carries(&w, "dagger") && carries(&w, "apple"));
    let load = crate::burden::load(w.state.player(), w.content());
    assert!(load.carried <= load.limit);
}

#[test]
fn rat_keeps_level_and_skills() {
    let mut w = world("human,warrior");
    w.add_xp(2000);
    let (level, skills) = (w.player_level(), w.state.player().skills.clone());
    assert!(level > 1);
    let rat = rat(&w);
    w.change_species(People::Type(rat));
    assert_eq!(w.state.player().creature, rat, "a rat now");
    assert_eq!(w.player_level(), level);
    assert_eq!(w.state.player().skills, skills);
}

#[test]
fn fallen_rat_is_named_by_type() {
    let mut w = world("human,warrior");
    let rat = rat(&w);
    w.change_species(People::Type(rat));
    let content = w.content().clone();
    let fallen = crate::statue::Fallen {
        name: "Brakka".into(),
        race: w.lineage().expect("a character").into(),
        ..Default::default()
    };
    assert_eq!(fallen.words(&content), "Brakka the giant rat");
}

#[test]
fn polymorph_potion_turns_the_drinker_into_another_race() {
    let mut w = world("human,warrior");
    carry(&mut w, "potion_of_polymorph");
    run(&mut w, "eat:a");
    assert_ne!(race(&w), "human");
}

#[test]
fn polymorph_trap_turns_its_victim_into_another_race() {
    let mut w = world("human,warrior");
    let kind = w.content().trap_id("polymorph").expect("the trap");
    let (player, here) = (w.state.player, w.player_pos());
    let trap = Trap {
        kind,
        known: false,
        charges: None,
        dir: None,
        rigged: false,
    };
    w.state.current_mut().traps.insert(here, trap);
    w.spring_trap(here, player, &mut Vec::new());
    assert_ne!(race(&w), "human");
}

/// One of another species may become any race, one only met among them, one of a race any but their
/// own; never a lineage.
#[test]
fn a_change_draws_any_other_race_and_no_lineage() {
    let content = builtin();
    let any = super::polymorph::other_races(&content, None);
    let others = super::polymorph::other_races(&content, Some("human"));
    assert!(any.contains(&"human") && any.contains(&"orc") && !others.contains(&"human"));
    assert_eq!(others.len(), any.len() - 1);
    let lineages = content.races().list.iter().filter(|r| r.lineage.is_some());
    let lineages: Vec<&str> = lineages.map(|r| r.id.as_str()).collect();
    assert!(!lineages.is_empty());
    assert_eq!(any.len() + lineages.len(), content.races().list.len());
    assert!(lineages.iter().all(|id| !any.contains(id)));
}

/// The race `w`'s player becomes on the draw that picks the `nth` of `of` races.
fn drawn(w: &World, nth: usize, of: usize) -> String {
    let mut w = w.clone();
    let pick = |rng: &mut Rng| rng.index(of) == nth;
    rig_each(&mut w, &[("polymorph/test/player", &pick)]);
    w.polymorph("test");
    race(&w)
}

#[test]
fn a_human_becomes_any_race_but_human_and_a_human_turned_rat_may_be_human_again() {
    let mut w = world("human,warrior");
    let content = w.content().clone();
    let any = super::polymorph::other_races(&content, None);
    for nth in 0..any.len() - 1 {
        assert_ne!(drawn(&w, nth, any.len() - 1), "human");
    }
    w.change_species(People::Type(rat(&w)));
    let human = any.iter().position(|&id| id == "human").expect("humans");
    assert_eq!(drawn(&w, human, any.len()), "human");
}

#[test]
fn half_elf_changed_keeps_the_template() {
    let mut w = world("half_elf,bard");
    become_race(&mut w, "dwarf");
    let me = w.state.player();
    assert!(
        me.rare().talents.has("half_elf") && me.rare().boons.iter().any(|b| b.id == "half_elf")
    );
}

/// A wizard changed to another race gets no second starting spell, on a level-up or a restore:
/// one raced row a level.
#[test]
fn a_polymorphed_wizard_gains_no_other_races_spell() {
    let mut w = world("human,wizard");
    let wizard = w.content().class("wizard").expect("wizard").clone();
    become_race(&mut w, "dwarf");
    w.grant_class(w.player_level(), false);
    w.grant_class(w.player_level() + 1, false);
    let held: Vec<&str> = (wizard.raced.iter())
        .map(|(t, _)| t.as_str())
        .filter(|t| w.state().player().rare().talents.has(t))
        .collect();
    assert_eq!(held.len(), 1, "{held:?}");
}

/// Whether the player meets talent `id`'s needs of a race.
fn of_the_race_of(w: &World, id: &str) -> bool {
    let content = w.content();
    let def = content.talents().get(content.talents().id(id).expect(id));
    (def.needs.iter())
        .filter(|n| matches!(n, Need::Race(_)))
        .all(|n| w.candidate().meets(content, &n, None, None))
}

#[test]
fn a_half_elf_turned_dwarf_is_a_dwarf_to_every_rule() {
    let mut w = world("half_elf,bard");
    assert!(of_the_race_of(&w, "ageless") && !of_the_race_of(&w, "stone_sense"));
    become_race(&mut w, "dwarf");
    assert_eq!(w.lineage(), Some("dwarf"));
    assert!(of_the_race_of(&w, "stone_sense") && !of_the_race_of(&w, "ageless"));
    // The template is still there: a human again, they are a half-elf.
    become_race(&mut w, "human");
    assert_eq!(w.lineage(), Some("half_elf"));
}

#[test]
fn a_ratfolk_turned_rat_is_no_ratfolk() {
    let mut w = world("ratfolk,warrior");
    assert!(w.craves());
    let rat = rat(&w);
    w.change_species(People::Type(rat));
    assert!(!w.craves());
    assert_eq!(w.lineage(), Some("rat"));
}

#[test]
fn a_change_between_paces_of_experience_keeps_the_level() {
    let mut w = world("human,warrior");
    level_to(&mut w, 5);
    let (level, xp) = (w.player_level(), w.player_xp());
    let pace = |w: &World, race: &str| w.content().race(race).expect(race).experience;
    assert!(pace(&w, "elf") > pace(&w, "human"));
    become_race(&mut w, "elf");
    assert_eq!(w.player_level(), level);
    assert!(w.player_xp() > xp, "an elf's level takes more");
    become_race(&mut w, "human");
    assert_eq!(w.player_level(), level);
}

/// Round by every race and home, through a save: what the bounds of a score and the floor under a
/// potential held back on the way comes home too.
#[test]
fn a_change_round_every_race_and_back_leaves_the_body_as_it_was() {
    let mut w = world("human,warrior");
    level_to(&mut w, 5);
    let (mut scores, mut potentials) = (PerStat::splat(14), PerStat::splat(22));
    (scores[Stat::Strength], potentials[Stat::Strength]) = (25, 39);
    (scores[Stat::Dexterity], potentials[Stat::Dexterity]) = (1, 20);
    w.edit_player().stats = Stats::new(scores, potentials);
    let body = |w: &World| {
        let me = w.state.player();
        let height = w.state.character.as_ref().expect("a character").height;
        (me.stats, me.hp_base, me.mana_base, height, w.player_xp())
    };
    let before = body(&w);
    let content = w.content().clone();
    let races = content.races().list.iter().filter(|r| r.lineage.is_none());
    for race in races.filter(|r| r.id != "human") {
        become_race(&mut w, &race.id);
        assert_ne!(body(&w), before, "{}", race.id);
        w = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
        become_race(&mut w, "human");
        assert_eq!(body(&w), before, "{}", race.id);
    }
}

#[test]
fn a_changed_player_has_the_potentials_and_the_height_of_the_race() {
    let mut w = world("human,warrior");
    let content = w.content().clone();
    let base = content.races().base_potential;
    let born = |race: &str, stat: Stat| {
        let def = content.race(race).expect(race);
        let dice = def.potential[stat];
        let average = (dice.min() + dice.max() + 1).div_euclid(2);
        i32::from(def.potential_of(stat, base, average))
    };
    let before = w.state.player().stats;
    become_race(&mut w, "halfling");
    let after = w.state.player().stats;
    for stat in Stat::ALL {
        let moved =
            i32::from(before.potential(stat)) + born("halfling", stat) - born("human", stat);
        assert_eq!(
            i32::from(after.potential(stat)),
            moved.clamp(1, 40).max(i32::from(after.score(stat))),
            "{stat:?}"
        );
    }
    let height = |w: &World| w.state.character.as_ref().expect("a character").height;
    assert_eq!(height(&w), height(&world("halfling,warrior")));
}

#[test]
fn a_new_kinds_resistance_counts_once() {
    let mut w = world("human,warrior");
    let haunt = w.content().creature_id("stone_haunt").expect("the haunt");
    let cold = w.content().damage_type_id("cold").expect("cold");
    w.change_species(People::Type(haunt));
    assert_eq!(w.resistances_of(w.state.player).get(Some(cold)), 50);
}

#[test]
fn a_change_of_people_replays_and_saves() {
    let w = (scene("###\n#@#\n###").legend('@', "objects = [\"potion_of_polymorph\"]"))
        .character("human,warrior")
        .world();
    let (w, loaded) = replays_and_saves(w, "pickup:a eat:a wait");
    assert_ne!(race(&w), "human");
    assert_eq!(race(&loaded), race(&w));
    // What they chose stays: a replay of the run starts from it.
    let chosen = crate::replay::Replay::new(&w).character.expect("one");
    assert_eq!(chosen.race, "human");
}
