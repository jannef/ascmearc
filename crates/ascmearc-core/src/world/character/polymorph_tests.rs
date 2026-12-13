//! Permanent polymorph (`world/character/polymorph.rs`, docs/design/polymorph.md §5): a change of
//! species for good, by a race or a creature type, with the potion and the trap that cause it.

use crate::character::CharacterSpec;
use crate::content::{CreatureId, Species, Trap};
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{builtin, run};
use crate::world::*;

/// A character of `spec` (`race,gender,class`) in the showcase, carrying and wearing nothing.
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
    w.state
        .character
        .as_ref()
        .expect("a character")
        .spec
        .race
        .clone()
}

/// A race's adjustment to `stat`, as a change counts it: dice at their average, rounded half up.
fn adjustment(w: &World, race: &str, stat: Stat) -> i32 {
    let dice = w.content().race(race).expect(race).stats[stat];
    (dice.min() + dice.max() + 1).div_euclid(2)
}

#[test]
fn three_armed_dwarf_turned_goblin_keeps_third_hand() {
    let mut w = world("dwarf,male,warrior");
    w.apply(&Action::Profane("extra_arm".into()));
    let dagger = carry(&mut w, "dagger");
    run(&mut w, &format!("equip:third_hand:{dagger}"));
    let third = w.content().slot_id("third_hand").expect("a third hand");
    assert_eq!(w.state.player().equipment().get(third), Some(dagger));
    w.change_species(Species::Race("goblin"));
    assert_eq!(race(&w), "goblin");
    assert_eq!(w.state.player().equipment().get(third), Some(dagger));
}

#[test]
fn race_change_replaces_the_table() {
    let mut w = world("human,male,warrior");
    // Dwarves are tougher than humans: the change moves the score by the tables' difference.
    let (from, to) = (
        adjustment(&w, "human", Stat::Toughness),
        adjustment(&w, "dwarf", Stat::Toughness),
    );
    assert_ne!(from, to);
    let before = i32::from(w.state.player().stats.score(Stat::Toughness));
    w.change_species(Species::Race("dwarf"));
    let after = i32::from(w.state.player().stats.score(Stat::Toughness));
    assert_eq!(after, before - from + to);
}

#[test]
fn race_change_regrants_racial_talents() {
    let mut w = world("human,male,warrior");
    let content = w.content().clone();
    let (human, dwarf) = (
        &content.race("human").expect("humans").talents,
        &content.race("dwarf").expect("dwarves").talents,
    );
    assert!(!human.is_empty() && !dwarf.is_empty());
    w.change_species(Species::Race("dwarf"));
    let talents = &w.state.player().rare().talents;
    assert!(dwarf.iter().all(|t| talents.has(t)), "the dwarves' come");
    assert!(human.iter().all(|t| !talents.has(t)), "the humans' go");
}

#[test]
fn species_change_drops_what_has_no_slot() {
    let mut w = world("human,male,warrior");
    let mail = carry(&mut w, "chain_mail");
    run(&mut w, &format!("equip:body:{mail}"));
    assert!(
        !w.state.player().equipment().is_empty(),
        "{:?}",
        w.messages()
    );
    let rat = rat(&w);
    w.change_species(Species::Type(rat));
    assert!(w.state.player().equipment().is_empty());
    assert!(on_floor(&w, "chain_mail") && !carries(&w, "chain_mail"));
}

#[test]
fn species_change_drops_heaviest_over_limit() {
    let mut w = world("human,male,warrior");
    // A rat cannot carry a boulder: only it falls, not the stacks before and after it.
    for id in ["dagger", "boulder", "apple"] {
        carry(&mut w, id);
    }
    let rat = rat(&w);
    w.change_species(Species::Type(rat));
    assert!(on_floor(&w, "boulder") && !carries(&w, "boulder"));
    assert!(carries(&w, "dagger") && carries(&w, "apple"));
    let load = w.state.load(w.content(), w.state.player());
    assert!(load.carried <= load.limit);
}

#[test]
fn rat_keeps_level_and_skills() {
    let mut w = world("human,male,warrior");
    w.add_xp(2000);
    let (level, skills) = (w.player_level(), w.state.player().skills.clone());
    assert!(level > 1);
    let rat = rat(&w);
    w.change_species(Species::Type(rat));
    assert_eq!(w.state.player().creature, rat, "a rat now");
    assert_eq!(w.player_level(), level);
    assert_eq!(w.state.player().skills, skills);
}

#[test]
fn fallen_rat_is_named_by_type() {
    let mut w = world("human,male,warrior");
    let rat = rat(&w);
    w.change_species(Species::Type(rat));
    let content = w.content().clone();
    let character = w.state.character.as_ref().expect("a character");
    let fallen = crate::statue::Fallen {
        name: "Brakka".into(),
        race: character.species_id(&content),
        ..Default::default()
    };
    assert_eq!(fallen.words(&content), "Brakka the giant rat");
}

#[test]
fn polymorph_potion_turns_the_drinker_into_another_race() {
    let mut w = world("human,male,warrior");
    carry(&mut w, "potion_of_polymorph");
    run(&mut w, "eat:a");
    assert_ne!(race(&w), "human");
}

#[test]
fn polymorph_trap_turns_its_victim_into_another_race() {
    let mut w = world("human,male,warrior");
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

#[test]
fn polymorph_never_draws_a_lineage() {
    // A lineage (the half-elf) is a race and a template, no race of its own: whatever the draw,
    // the drinker becomes a race.
    for seed in 0..32 {
        let mut w = world("human,male,warrior");
        w.state_mut().seed = seed;
        carry(&mut w, "potion_of_polymorph");
        run(&mut w, "eat:a");
        let new = race(&w);
        let def = w.content().race(&new).expect("a race");
        assert!(def.lineage.is_none(), "seed {seed}: became {new}");
    }
}

#[test]
fn half_elf_changed_keeps_the_template() {
    let mut w = world("half_elf,female,bard");
    w.change_species(Species::Race("dwarf"));
    let me = w.state.player();
    assert!(
        me.rare().talents.has("half_elf") && me.rare().boons.iter().any(|b| b.id == "half_elf")
    );
}

/// A wizard changed to another race gets no second starting spell, on a level-up or a restore:
/// one raced row a level (#3113).
#[test]
fn a_polymorphed_wizard_gains_no_other_races_spell() {
    let mut w = world("human,male,wizard");
    let wizard = w.content().class("wizard").expect("wizard").clone();
    w.change_species(Species::Race("dwarf"));
    w.grant_class(w.player_level(), false);
    w.grant_class(w.player_level() + 1, false);
    let held: Vec<&str> = (wizard.raced.iter())
        .map(|(t, _)| t.as_str())
        .filter(|t| w.state().player().rare().talents.has(t))
        .collect();
    assert_eq!(held.len(), 1, "{held:?}");
}
