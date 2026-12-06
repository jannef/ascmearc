//! Class abilities in the world (#243): the warrior's, berserker's,
//! paladin's, and ascetic's level tables. A level brings its abilities and says so, each passive changes the rule it names, and each active is used
//! from the abilities menu with its cooldown.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{Build, ClassActive, Factor, StatusId, percent_of};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, Rolled, last, rig_blow, run, said};
use crate::world::*;

/// A human of `class` in the showcase (seed 7), with their kit, every score 14.
/// A human of `class` in the showcase, born under no sign, so a sign's gifts (Rise from the
/// ashes among them) leave the class's rules as the tests rig them, professing the Mynster (as if
/// taken up at its altar: everyone starts faithless, #2810, and a god's gifts wait for a faith).
pub(in crate::world) fn world(class: &str) -> World {
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    // Creation picks that no test here reads (a human's three: Versatile adds one).
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut state = w.state().clone();
    state.character.as_mut().expect("a character").sign = None;
    let mut w = World::from_state(BUILTIN.clone(), state).expect("restores");
    w.player_mut().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max;
    crate::test_support::profess(&mut w, "mynster");
    w
}

/// The stamina pool, which pays for the ascetic's tricks (#3010).
pub(in crate::world) fn stamina(world: &World) -> crate::content::ResourceId {
    world.content().resource_id("stamina").expect("stamina")
}

/// How much stamina the player holds.
pub(in crate::world) fn held_stamina(world: &World) -> Option<u16> {
    (world.state.player().resources.get(stamina(world))).map(|p| p.value)
}

/// Sets the player's stamina to `value`.
pub(in crate::world) fn set_stamina(world: &mut World, value: u16) {
    let id = stamina(world);
    world.player_mut().resources.set(id, value);
}

/// What using `talent`'s class active costs, by its data, and in which pool.
pub(in crate::world) fn active_cost(world: &World, talent: &str) -> crate::content::ResourceCost {
    let talents = world.content().talents();
    let id = talents.id(talent).expect(talent);
    talents.get(id).resource.expect("a cost")
}

/// Grants the XP that takes the player to `level` and spends every choice it brings.
pub(in crate::world) fn reach(world: &mut World, level: u8) {
    let spec = world.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(world.content(), spec);
    let need = world.content().experience().threshold_for(level, factor);
    let more = need - world.player_xp();
    run(world, &format!("xp:{more}"));
    assert_eq!(world.player_level(), level, "reached level {level}");
    if world.due().is_some() {
        run(world, "levelup:auto");
    }
    assert_eq!(world.due(), None, "every choice spent");
    // The picks may have taken Battle trance: these tests are of the rage's own course.
    world.player_mut().talents.forget("battle_trance");
}

/// The player untrained in athletics: `levelup:auto` spends the skill rolls on the first trained
/// skill, athletics, whose speed (#548) would quicken them, and these tests time actions at
/// normal speed.
pub(in crate::world) fn at_normal_speed(world: &mut World) {
    let athletics = world.content().skill_id("athletics").expect("athletics");
    let player = world.player_mut();
    player.skills = (player.skills.iter())
        .filter(|(id, _)| *id != athletics)
        .collect();
}

fn status(world: &World, id: &str) -> StatusId {
    world.content().status_id(id).expect("a status")
}

pub(in crate::world) fn suffers(world: &World, who: ActorId, id: &str) -> bool {
    world.state.actors[&who].effects.has(status(world, id))
}

/// The names of the class abilities the player holds, in the order given.
fn class_rows(world: &World) -> Vec<String> {
    (dump::layer_rows(world, Layer::Talents).into_iter())
        .filter_map(|row| row.strip_suffix(" (class)").map(str::to_string))
        .collect()
}

fn own(world: &World, active: ClassActive) -> Option<Option<Unavailable>> {
    (world.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Class(active))
        .map(|a| a.unavailable)
}

/// A creature of type `creature` placed east of the player, with `hp` hit points; its id.
pub(in crate::world) fn beside(world: &mut World, creature: &str, hp: i32) -> ActorId {
    let content = world.content().clone();
    let at = world.player_pos().step(Dir::E);
    let template = (world.state.actors.values())
        .find(|a| a.id != world.state.player)
        .cloned()
        .expect("a creature in the showcase");
    let id = ActorId(world.state.next_actor_id);
    world.state.next_actor_id += 1;
    let creature = content.creature_id(creature).expect("a creature type");
    let def = content.creature(creature);
    let actor = Actor {
        id,
        key: format!("test/{}", id.0),
        creature,
        pos: at,
        patrol: None,
        npc: None,
        faction_override: None,
        grade: 0,
        summoner: None,
        ally: None,
        risen: None,
        alignment_override: None,
        faith: None,
        inventory: Vec::new(),
        equipment: Default::default(),
        stats: def.stats,
        skills: def.skills.clone(),
        weapon_skills: def.weapon_skills.clone(),
        effects: Default::default(),
        hp_base: hp,
        hp,
        level: world.state.current_level.clone(),
        ..template
    };
    world.state.actors.insert(id, actor);
    // The player knows it is there (`notice.rs`).
    crate::test_support::known(world, id);
    id
}

#[test]
fn a_level_brings_its_abilities_and_says_so() {
    let mut w = world("warrior");
    assert_eq!(
        class_rows(&w),
        ["Drilled", "Charge"],
        "the signature from the start"
    );
    reach(&mut w, 5);
    assert_eq!(class_rows(&w), ["Drilled", "Charge"]);
    reach(&mut w, 6);
    assert!(said(&w).contains(&"You gain Shield line.".to_string()));
    assert_eq!(
        class_rows(&w),
        ["Drilled", "Charge", "Shield line", "Vigour"]
    );
    // A restored world has them too.
    let restored = World::from_state(w.content().clone(), w.state().clone()).expect("restored");
    assert_eq!(class_rows(&restored), class_rows(&w));
    assert_eq!(restored.state_hash(), w.state_hash());
    // A run on the scenario's own character has its class's too (the showcase's thief).
    let plain = World::new(BUILTIN.clone(), "showcase", Some(7)).expect("world");
    // The thief's first comes at level 1 (Skulk).
    assert_eq!(class_rows(&plain), ["Skulk"]);
}

/// The warrior's skill or style `id`: its marks now, and the marks one miss against `foe`
/// earns it before any talent.
fn untalented_miss(w: &World, id: &str, foe: ActorId) -> (u32, u32) {
    let table = w.content().weapon_skills();
    let trained = w.state.player().weapon_skills.get(table.id(id).expect(id));
    let rules = table.marks().expect("mark rules");
    let earned = rules.earned(false, w.level_of(foe), trained.value);
    (trained.marks, earned)
}

fn marks_of(w: &World, id: &str) -> u32 {
    let table = w.content().weapon_skills();
    w.state
        .player()
        .weapon_skills
        .get(table.id(id).expect(id))
        .marks
}

/// The marks `earned` in a skill of `role` with the warrior's talents' `weapon_marks` added
/// (`OffenceMods::marks`), which must add some.
fn talented(w: &World, role: crate::content::Role, earned: u32) -> u32 {
    let mods = w.state.player().talent_mods(w.content());
    let marks = mods.offence.marks(role, earned);
    assert_ne!(marks, earned, "the warrior's talents add marks to {role:?}");
    marks
}

#[test]
fn drilled_adds_half_the_marks_to_an_armour_skill() {
    // The warrior's hardened leather jerkin is light armour; a kobold's blow misses it.
    let mut w = world("warrior");
    let kobold = beside(&mut w, "kobold", 1000);
    let (before, earned) = untalented_miss(&w, "light_armour", kobold);
    let player = w.state.player;
    w.armour_struck((kobold, player), crate::combat::Strike::Missed { by: None });
    let expected = talented(&w, crate::content::Role::Armour, earned);
    assert_eq!(marks_of(&w, "light_armour") - before, expected);
}

#[test]
fn drilled_adds_half_the_marks_to_a_style() {
    // The warrior's sword and shield: a missed blow at a kobold practises Sword and board.
    let mut w = world("warrior");
    let kobold = beside(&mut w, "kobold", 1000);
    let (before, earned) = untalented_miss(&w, "sword_and_board", kobold);
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), Rolled::Miss);
    let profile = w.state.player().melee(w.content());
    let mut events = Vec::new();
    let blow = w.attack_with(
        player,
        kobold,
        crate::action::AttackKind::Melee,
        Some(profile),
        &mut events,
    );
    assert!(blow.is_some(), "a blow");
    let expected = talented(&w, crate::content::Role::Style, earned);
    assert_eq!(marks_of(&w, "sword_and_board") - before, expected);
}

#[test]
fn shield_line_gives_the_shield_one() {
    // The class talent's own effect (the picks levelup:auto makes may add to Defence too).
    let w = world("warrior");
    let content = w.content().clone();
    let book = content.talents();
    let line = book.get(book.id("shield_line").expect("shield line"));
    let line = crate::talent::TalentMods::of(&content, line.effects.iter().cloned());
    let (benefit, _) = line
        .offence
        .weapon_benefit("", crate::content::Role::Style, 0);
    assert_eq!(benefit.shield, 1);
}

/// Armour drill (the warrior's at 25) raises both armour skills to its `weapon_values`' `to`.
#[test]
fn armour_drill_raises_both_armour_skills_to_its_value() {
    use crate::content::TalentEffect;
    use crate::talent::GrowthEffect;
    let mut w = world("warrior");
    let content = w.content().clone();
    let book = content.talents();
    let drill = book.get(book.id("armour_drill").expect("armour drill"));
    let to = (drill.effects.iter())
        .find_map(|e| match e {
            TalentEffect::Growth(GrowthEffect::WeaponValues { to, .. }) => Some(*to),
            _ => None,
        })
        .expect("a hand-out of values");
    reach(&mut w, 25);
    let table = content.weapon_skills();
    for id in ["light_armour", "heavy_armour"] {
        let skill = table.id(id).expect(id);
        assert_eq!(w.state.player().weapon_skills.value(skill), to, "{id}");
    }
}

/// The player's effective Strength.
fn strength(w: &World) -> i32 {
    i32::from((w.state.player().effective_stats(w.content())).score(Stat::Strength))
}

/// A berserker at `level` who has just flown into a rage, and their Strength before it.
fn raged(level: u8) -> (World, i32) {
    let mut w = world("berserker");
    if level > 1 {
        reach(&mut w, level);
    }
    let calm = strength(&w);
    run(&mut w, "use:rage");
    (w, calm)
}

#[test]
fn rage_is_the_berserkers_from_level_one() {
    let w = world("berserker");
    assert_eq!(own(&w, ClassActive::Rage), Some(None));
}

#[test]
fn a_rage_is_told() {
    let (w, _) = raged(1);
    assert!(said(&w).contains(&"You fly into a rage!".to_string()));
}

#[test]
fn a_rage_makes_the_berserker_raging() {
    let (w, _) = raged(1);
    assert!(suffers(&w, w.state.player, "raging"));
}

#[test]
fn a_rage_raises_strength() {
    let (w, calm) = raged(1);
    assert_eq!(strength(&w), calm + 2);
}

#[test]
fn rage_is_refused_while_raging() {
    let (mut w, _) = raged(1);
    let raging = status(&w, "raging");
    assert_eq!(
        own(&w, ClassActive::Rage),
        Some(Some(Unavailable::While(raging)))
    );
    run(&mut w, "use:rage");
    assert_eq!(last(&w), "You are still raging.");
}

#[test]
fn raging_lasts_while_the_rage_does_a_point_lost_a_turn() {
    // The rage's start, a point lost a base turn (the first in the rage's own turn).
    let (mut w, _) = raged(1);
    let start = rage_def(&w).start;
    assert_eq!(rage(&w), Some(start - 1));
    run(&mut w, &format!("wait*{}", start - 2));
    assert_eq!(rage(&w), Some(1));
    assert!(suffers(&w, w.state.player, "raging"));
}

#[test]
fn at_zero_the_rage_ends_and_exhaustion_follows() {
    let (mut w, _) = raged(1);
    let player = w.state.player;
    set_rage(&mut w, 1);
    run(&mut w, "wait");
    assert_eq!(rage(&w), None);
    assert!(!suffers(&w, player, "raging"));
    assert!(suffers(&w, player, "exhausted"));
}

#[test]
fn exhaustion_refuses_a_rage() {
    let (mut w, _) = raged(1);
    set_rage(&mut w, 1);
    run(&mut w, "wait use:rage");
    assert_eq!(last(&w), "You are still exhausted.");
}

#[test]
fn mighty_rage_gives_room_for_ten_more_rage() {
    let mut w = world("berserker");
    let content = w.content().clone();
    let rage_id = content.resource_id("rage").expect("rage");
    let before = w.state.player().resource_max(&content, rage_id, 1);
    reach(&mut w, 50);
    w.player_mut().talents.take("mighty_rage", None);
    assert_eq!(
        w.state.player().resource_max(&content, rage_id, 1),
        before + 10
    );
}

#[test]
fn mighty_rage_doubles_the_strength_a_rage_gives() {
    let (low, calm) = raged(1);
    let mut high = world("berserker");
    high.player_mut().talents.take("mighty_rage", None);
    let calm_high = strength(&high);
    run(&mut high, "use:rage");
    assert_eq!(strength(&high) - calm_high, 2 * (strength(&low) - calm));
}

/// The player's rage (the Rage resource), if they hold it.
fn rage(w: &World) -> Option<u16> {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state.player().resources.get(rage).map(|p| p.value)
}

/// The Rage resource's data.
fn rage_def(w: &World) -> &crate::content::ResourceDef {
    let content = w.content();
    content.resource(content.resource_id("rage").expect("rage"))
}

/// The rage a kill builds by the resource's own data.
fn rage_per_kill(w: &World) -> u16 {
    let builds = rage_def(w).builds.iter();
    let mut kills = builds.filter(|(on, _)| matches!(on, Build::Kill));
    kills.next().expect("a kill builds rage").1
}

/// The player's most rage.
fn rage_max(w: &World) -> u16 {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state
        .player()
        .resource_max(w.content(), rage, w.player_level())
}

/// A talent's own effects (the picks levelup:auto made may touch the same numbers).
fn own_mods(content: &Content, id: &str) -> crate::talent::TalentMods {
    let book = content.talents();
    let talent = book.get(book.id(id).expect("a talent"));
    crate::talent::TalentMods::of(content, talent.effects.iter().cloned())
}

/// Sets the player's rage, which they hold.
fn set_rage(w: &mut World, value: u16) {
    let rage = w.content().resource_id("rage").expect("rage");
    w.player_mut()
        .resources
        .get_mut(rage)
        .expect("raging")
        .value = value;
}

#[test]
fn raging_ended_otherwise_takes_the_rage_with_it() {
    let mut w = world("berserker");
    let player = w.state.player;
    run(&mut w, "use:rage");
    let raging = status(&w, "raging");
    let effect = *w.state.player().effects.get(raging).expect("raging");
    w.player_mut().effects.remove(raging);
    let mut events = Vec::new();
    w.ended(player, &[effect], &mut events);
    assert_eq!(rage(&w), None, "no Raging, no rage");
    assert!(suffers(&w, player, "exhausted"));
}

#[test]
fn a_rage_spends_no_mana() {
    let mut w = world("berserker");
    let player = w.state.player;
    w.player_mut().mana = 5;
    run(&mut w, "use:rage");
    assert!(!w.spend_mana(player, 1), "raging: no mana is spent");
    run(&mut w, "drain:1");
    assert_eq!(w.state.player().mana, 5);
}

/// What the player's Protection, a step on the floor, and a blow with the wielded weapon come
/// to now, each as the rules read it (no burden: the tests set the scores to carry plate).
fn soak_step_blow(w: &World) -> (i32, i64, i64) {
    let content = w.content();
    let player = w.state.player;
    assert_eq!(
        w.load_of(player).penalty(),
        crate::burden::Burden::Unburdened
    );
    let me = w.state.player();
    let floor = content.terrain(content.terrain_id("floor").expect("floor"));
    let with = me.weapon_item(content);
    let weapon = with.map(|i| me.inventory[i].object);
    let skills = me.attack_skills(content, crate::action::AttackKind::Melee, weapon);
    (
        me.protection(content, None).against(None),
        w.step_price(player, floor, false),
        w.attack_price(player, crate::content::ActionKind::Melee, with, skills),
    )
}

/// Battle-scarred, and Wild guard, Headlong, and Blood frenzy (#843; picks since #2999): the
/// last three read the rage through the talents' `while`, in any armour. A level-40 berserker
/// holding them, bare and in plate, measured calm and raging, against the same berserker without
/// the four.
#[test]
fn battle_scarred_and_the_rage_talents_count_while_raging_in_any_armour() {
    for plate in [false, true] {
        let mut w = world("berserker");
        reach(&mut w, 40);
        for id in ["wild_guard", "headlong", "blood_frenzy"] {
            w.player_mut().talents.take(id, None);
        }
        at_normal_speed(&mut w);
        // Strong enough that plate is no burden, raging or not.
        w.player_mut().stats = Stats::new(PerStat::splat(25), PerStat::splat(40));
        let body = w.content().slot_id("body").expect("body");
        if plate {
            let object = w.content().object_id("plate_armour").expect("plate");
            let at = w.state.player().inventory.len();
            (w.player_mut().inventory).push(crate::object::Stack::new(object, 1));
            run(&mut w, &format!("equip:body:{at}"));
            assert!(w.state.player().equipment.get(body).is_some(), "in plate");
        } else {
            // Clothes at most: no armour.
            assert!(!w.state.player().wears_body_armour(w.content()), "bare");
        }
        let without = |w: &World| {
            let mut plain = w.clone();
            for id in ["battle_scarred", "wild_guard", "headlong", "blood_frenzy"] {
                plain.player_mut().talents.forget(id);
            }
            soak_step_blow(&plain)
        };
        let (soak, step, blow) = soak_step_blow(&w);
        let (soak0, step0, blow0) = without(&w);
        let shown = w.perception().own_protection();
        assert_eq!(
            soak,
            soak0 + 1,
            "calm, Battle-scarred's one point (plate {plate})"
        );
        assert_eq!(
            (step, blow),
            (step0, blow0),
            "calm, no speed (plate {plate})"
        );
        run(&mut w, "use:rage");
        assert!(suffers(&w, w.state.player, "raging"));
        let (soak, step, blow) = soak_step_blow(&w);
        let (soak0, step0, blow0) = without(&w);
        assert_eq!(soak, soak0 + 3, "raging, three in all (plate {plate})");
        assert_eq!(
            w.perception().own_protection(),
            shown + 2,
            "the character screen's Pv while raging"
        );
        assert_eq!(step, percent_of(step0, 80), "Headlong (plate {plate})");
        assert_eq!(blow, percent_of(blow0, 80), "Blood frenzy (plate {plate})");
    }
}

/// A berserker of scores 14 and potentials 20 before and after level 32 (Mighty thews).
fn thewed() -> (Stats, Stats) {
    let mut w = world("berserker");
    w.player_mut().stats = Stats::new(PerStat::splat(14), PerStat::splat(20));
    let before = w.state.player().stats;
    reach(&mut w, 32);
    (before, w.state.player().stats)
}

#[test]
fn mighty_thews_raises_strength_and_toughness() {
    // Stat training may add more of its own.
    let (before, after) = thewed();
    for stat in [Stat::Strength, Stat::Toughness] {
        assert!(after.score(stat) >= before.score(stat) + 2, "{stat:?}");
    }
}

#[test]
fn mighty_thews_raises_their_potentials_too() {
    let (before, after) = thewed();
    for stat in [Stat::Strength, Stat::Toughness] {
        assert!(
            after.potential(stat) >= before.potential(stat) + 2,
            "{stat:?}"
        );
    }
}

#[test]
fn hardened_is_not_had_before_level_fifty() {
    let mut w = world("berserker");
    reach(&mut w, 49);
    assert!(!w.state.player().talents.has("hardened"));
}

#[test]
fn hardened_comes_at_level_fifty() {
    let mut w = world("berserker");
    reach(&mut w, 50);
    assert!(w.state.player().talents.has("hardened"));
}

#[test]
fn past_level_fifty_hardened_adds_its_hit_points_a_level() {
    let mut w = world("berserker");
    let content = w.content().clone();
    reach(&mut w, 50);
    let at_50 = w.state.player().max_hp(&content);
    reach(&mut w, 51);
    let per_level = w.level_hp(&content);
    let bonus = own_mods(&content, "hardened").vigour.hardened;
    let bonus = bonus.expect("Hardened's bonus");
    assert_eq!(w.state.player().max_hp(&content), at_50 + per_level + bonus);
}

#[test]
fn a_kill_builds_the_rage_pools_own_amount() {
    let mut w = world("berserker");
    let player = w.state.player;
    run(&mut w, "use:rage");
    let before = rage(&w).expect("raging");
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(before + rage_per_kill(&w)));
}

/// A level-60 berserker (Blood frenzy, Unstoppable, Mighty rage) who has flown into a rage.
fn frenzied() -> World {
    let mut w = world("berserker");
    reach(&mut w, 60);
    at_normal_speed(&mut w);
    run(&mut w, "use:rage");
    w
}

#[test]
fn blood_frenzy_builds_more_rage_a_kill() {
    let mut w = frenzied();
    let player = w.state.player;
    let frenzy = own_mods(w.content(), "blood_frenzy")
        .resource
        .resource_builds;
    let frenzy = (frenzy.iter().find(|(_, on, _)| matches!(on, Build::Kill)))
        .expect("Blood frenzy builds on a kill")
        .2;
    let before = rage(&w).expect("raging");
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(before + rage_per_kill(&w) + frenzy));
}

#[test]
fn a_kill_never_builds_the_rage_past_its_maximum() {
    let mut w = frenzied();
    let player = w.state.player;
    let max = rage_max(&w);
    set_rage(&mut w, max - 1);
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(max));
}

#[test]
fn while_raging_bleeding_ticks_nothing() {
    let mut w = frenzied();
    let hp = w.state.player().hp;
    run(&mut w, "afflict:bleeding wait*4");
    assert_eq!(w.state.player().hp, hp);
}

/// [`frenzied`] with `rage` rage, felled by a blow of 999 from a kobold beside: the world after,
/// and whether the blow killed them.
fn felled(rage: u16) -> (World, bool) {
    let mut w = frenzied();
    let player = w.state.player;
    set_rage(&mut w, rage);
    let kobold = beside(&mut w, "kobold", 5);
    let harm = crate::world::combat::fight::Harm::Actor(kobold);
    let died = w.hurt(player, 999, harm, &mut Vec::new());
    (w, died)
}

/// The rage Unstoppable spends to hold a felled berserker on their feet.
fn unstoppable_cost(content: &Content) -> u16 {
    let held = own_mods(content, "unstoppable").martial.unstoppable;
    held.expect("Unstoppable").cost
}

#[test]
fn unstoppable_leaves_one_hit_point_for_its_rage() {
    let cost = unstoppable_cost(&BUILTIN);
    let (w, died) = felled(2 * cost + 5);
    assert!(!died);
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(rage(&w), Some(cost + 5));
}

#[test]
fn unstoppable_keeps_the_rage_going() {
    let (w, _) = felled(2 * unstoppable_cost(&BUILTIN) + 5);
    assert!(suffers(&w, w.state.player, "raging"));
}

#[test]
fn with_too_little_rage_left_the_blow_kills() {
    let mut w = frenzied();
    let player = w.state.player;
    // This berserker is a Phoenix: its one rising spent, nothing more stands between.
    (w.state.progress.once).insert(crate::world::character::stars::RISEN.to_string());
    set_rage(&mut w, unstoppable_cost(&BUILTIN) - 1);
    let kobold = beside(&mut w, "kobold", 5);
    let harm = crate::world::combat::fight::Harm::Actor(kobold);
    assert!(w.hurt(player, 999, harm, &mut Vec::new()));
}

#[test]
fn unstoppable_spending_the_last_rage_ends_it_and_exhaustion_follows() {
    let (w, died) = felled(unstoppable_cost(&BUILTIN));
    let player = w.state.player;
    assert!(!died);
    assert_eq!((w.state.player().hp, rage(&w)), (1, None));
    assert!(!suffers(&w, player, "raging"));
    assert!(suffers(&w, player, "exhausted"));
}

#[test]
fn lay_on_hands_and_smite_are_held_by_the_good_only() {
    let mut w = world("paladin");
    let content = w.content().clone();
    let zeal = content.resource_id("zeal").expect("zeal");
    let set_zeal = |w: &mut World, value: u16| w.player_mut().resources.set(zeal, value);
    let zeal_of = |w: &World| w.state.player().resources.get(zeal).map(|p| p.value);
    w.player_mut().hp = 1;
    set_zeal(&mut w, 6);
    run(&mut w, "use:lay_on_hands");
    assert!(said(&w).contains(&"Warmth flows from your hands.".to_string()));
    assert_eq!(w.state.player().hp, 3, "2 a level at level 1");
    assert_eq!(zeal_of(&w), Some(0), "six zeal spent");
    assert_eq!(
        own(&w, ClassActive::LayOnHands),
        Some(Some(Unavailable::Short(zeal)))
    );
    // Exactly 0: not held (`side = "good"` in its data), so not listed and refused free.
    set_zeal(&mut w, 6);
    w.player_mut().alignment = Some(crate::alignment::Score::new(0));
    assert_eq!(own(&w, ClassActive::LayOnHands), None, "not listed");
    w.player_mut().hp = 1;
    let turn = w.state.turn;
    run(&mut w, "use:lay_on_hands");
    assert_eq!(last(&w), "You have no such ability.");
    assert_eq!(w.state.turn, turn, "no time");
    assert_eq!(w.state.player().hp, 1, "nothing healed");
    assert_eq!(zeal_of(&w), Some(6), "no zeal spent");
    // One point toward good is enough.
    w.player_mut().alignment = Some(crate::alignment::Score::new(1));
    run(&mut w, "use:lay_on_hands");
    assert!(said(&w).contains(&"Warmth flows from your hands.".to_string()));
    // Smite (`smite_tests.rs` has its numbers): a blow with more dice, for three zeal.
    let smite = w
        .state
        .player()
        .talent_mods(&content)
        .faith
        .smite
        .expect("smite");
    assert_eq!(smite.dice_at(12, false).to_string(), "1d6");
    assert_eq!(smite.dice_at(35, false).to_string(), "3d6");
    let kobold = beside(&mut w, "kobold", 500);
    set_zeal(&mut w, 3);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert!(said(&w).contains(&"You smite!".to_string()));
    assert_eq!(w.state.turn, turn + 1);
    assert!(w.state.actors.contains_key(&kobold));
    assert!(zeal_of(&w) < Some(3), "three zeal spent");
    set_zeal(&mut w, 2);
    run(&mut w, "use:smite:E");
    assert_eq!(last(&w), "Your zeal is not enough.");
    // Callous: the smite is not held: refused free, no blow, no zeal spent.
    set_zeal(&mut w, 3);
    w.player_mut().alignment = Some(crate::alignment::Score::new(-200));
    let (turn, hp) = (w.state.turn, w.state.actors[&kobold].hp);
    run(&mut w, "use:smite:E");
    assert_eq!(last(&w), "You have no such ability.");
    assert_eq!(w.state.turn, turn);
    assert_eq!(w.state.actors[&kobold].hp, hp, "no blow");
    assert_eq!(zeal_of(&w), Some(3), "no zeal spent");
}

/// A paladin at `level` exposed to filth fever, the check against it rigged to fail by one
/// (`disease/expose/<player>`), with Purity of body if `pure`: whether they caught it, and the
/// draws the exposure made.
fn exposed(level: u8, pure: bool) -> (bool, u64) {
    let mut w = world("paladin");
    let content = w.content().clone();
    let player = w.state.player;
    reach(&mut w, level);
    if !pure {
        w.player_mut().talents.forget("purity_of_body");
    }
    let fever = content.disease_id("filth_fever").expect("a disease");
    let def = content.disease(fever);
    let me = w.state.player().clone();
    let modifier = w.disease_modifier(&me, def.check) + w.resisting(player, None);
    let label = format!("disease/expose/{}", w.state.actors.key(player));
    crate::test_support::rig_check(&mut w, &label, modifier, def.difficulty, false);
    let before = crate::test_support::draws(&w);
    let caught = w.expose(player, fever, None);
    (caught, crate::test_support::draws(&w) - before)
}

#[test]
fn purity_of_body_never_catches_a_disease_a_failed_check_would_give() {
    assert_eq!(exposed(18, true), (false, 0), "caught, draws");
}

#[test]
fn without_purity_of_body_the_failed_check_gives_it() {
    assert!(exposed(18, false).0);
}

/// A level-60 paladin (Avatar) at 1 hit point, poisoned and bleeding, laying on hands.
fn laid_on_hands() -> World {
    let mut w = world("paladin");
    reach(&mut w, 60);
    w.player_mut().hp = 1;
    run(&mut w, "afflict:poisoned afflict:bleeding use:lay_on_hands");
    w
}

#[test]
fn avatar_lays_on_hands_to_full_hit_points() {
    let w = laid_on_hands();
    let max = w.state.player().max_hp(w.content());
    assert_eq!(w.state.player().hp, max);
}

#[test]
fn avatar_lays_on_hands_curing_what_ticks() {
    let w = laid_on_hands();
    let player = w.state.player;
    assert!(!suffers(&w, player, "poisoned"));
    assert!(!suffers(&w, player, "bleeding"));
}

#[test]
fn avatar_lays_on_hands_for_half_the_zeal() {
    let mut w = world("paladin");
    let content = w.content().clone();
    let zeal = content.resource_id("zeal").expect("zeal");
    reach(&mut w, 60);
    w.player_mut().resources.set(zeal, 3);
    assert_eq!(own(&w, ClassActive::LayOnHands), Some(None), "3 is enough");
    w.player_mut().hp = 1;
    run(&mut w, "use:lay_on_hands");
    let max = w.state.player().max_hp(&content);
    assert_eq!(w.state.player().hp, max);
    assert_eq!(
        w.state.player().resources.get(zeal).map(|p| p.value),
        Some(0)
    );
    assert_eq!(
        own(&w, ClassActive::LayOnHands),
        Some(Some(Unavailable::Short(zeal)))
    );
}

/// An ascetic with nothing in hand (their kit's gloves or staff put away), at `level`.
fn bare_ascetic(level: u8) -> World {
    let mut w = world("ascetic");
    if level > 1 {
        reach(&mut w, level);
    }
    w.player_mut().equipment = Default::default();
    w
}

#[test]
fn martial_arts_gives_the_bare_hands_its_die() {
    let w = bare_ascetic(1);
    assert_eq!(
        w.state.player().melee(w.content()).damage.to_string(),
        die_of(w.content(), "martial_arts")
    );
}

#[test]
fn martial_arts_gives_kicks_its_die_too() {
    let w = bare_ascetic(1);
    assert_eq!(
        w.state.player().kick(w.content()).damage.to_string(),
        die_of(w.content(), "martial_arts")
    );
}

/// The bare-hand die a talent's own `unarmed_die` gives, as the damage reads ("1d6").
fn die_of(content: &Content, talent: &str) -> String {
    let sides = own_mods(content, talent).offence.unarmed_die;
    format!("1d{}", sides.expect("a bare-hand die"))
}

#[test]
fn flurrys_second_blow_is_two_worse_to_hit() {
    let mut w = bare_ascetic(18);
    let content = w.content().clone();
    let kobold = beside(&mut w, "kobold", 500);
    let player = w.state.player;
    let flurry = (w.flurry(player, kobold, &mut Vec::new())).expect("a second blow");
    assert_eq!(
        flurry.profile.to_hit,
        w.state.player().melee(&content).to_hit - 2
    );
}

/// Still mind's own effects (the picks levelup:auto made may touch statuses too).
fn still_mind(content: &Content) -> crate::talent::TalentMods {
    own_mods(content, "still_mind")
}

#[test]
fn still_mind_keeps_a_status_from_lowering_intelligence() {
    let w = bare_ascetic(1);
    let mods = still_mind(w.content());
    let poisoned = status(&w, "poisoned");
    assert_eq!(mods.vigour.penalty(poisoned, Stat::Intelligence, -2), 0);
}

#[test]
fn still_mind_leaves_a_statuss_lowering_of_other_stats() {
    let w = bare_ascetic(1);
    let mods = still_mind(w.content());
    let poisoned = status(&w, "poisoned");
    assert_eq!(mods.vigour.penalty(poisoned, Stat::Strength, -2), -2);
}

#[test]
fn still_mind_raises_willpower_and_not_its_checks() {
    let w = bare_ascetic(1);
    let mods = still_mind(w.content());
    assert!(mods.vigour.stats[Stat::Willpower] > 0);
    assert_eq!(mods.vigour.check(Stat::Willpower), 0, "no bonus to checks");
}

/// A level-50 ascetic's Quivering palm at a kobold of 500 hit points beside, its blow rigged to
/// come to `rolled`: the kobold's bleeding after, if any.
fn palmed(rolled: Rolled) -> Option<u16> {
    let mut w = bare_ascetic(50);
    let kobold = beside(&mut w, "kobold", 500);
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), rolled);
    run(&mut w, "use:quivering_palm:E");
    let them = &w.state.actors[&kobold];
    assert_eq!(
        them.hp < 500,
        rolled == Rolled::Hit,
        "wounded by a hit alone"
    );
    them.effects.get(status(&w, "bleeding")).map(|e| e.severity)
}

#[test]
fn quivering_palm_leaves_a_wounded_foe_bleeding_three_degrees() {
    assert!(palmed(Rolled::Hit) >= Some(3));
}

#[test]
fn quivering_palm_that_misses_leaves_no_bleeding() {
    assert_eq!(palmed(Rolled::Miss), None);
}

#[test]
fn perfect_self_keeps_the_grown_bare_hand_die() {
    // The die grew with the level (Adamant hands at 40); Perfect self keeps it.
    let w = bare_ascetic(60);
    assert_eq!(
        w.state.player().melee(w.content()).damage.to_string(),
        die_of(w.content(), "adamant_hands")
    );
}

/// A berserker in the showcase who rages, waits, rises a level, and waits again, and its replay.
fn raged_run() -> (World, Replay) {
    let spec: CharacterSpec = "human,male,berserker".parse().expect("a character");
    let mut w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut replay = Replay::new(&w);
    for action in parse_actions("use:rage wait*3 xp:800 levelup:auto wait").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn class_actives_replay() {
    let (w, replay) = raged_run();
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(BUILTIN.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn class_actives_survive_a_save() {
    let (w, _) = raged_run();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
}

#[test]
fn a_loaded_save_dumps_its_class_actives() {
    let (w, _) = raged_run();
    let loaded = crate::save::decode(&crate::save::encode(&w), BUILTIN.clone()).expect("loads");
    assert_eq!(class_rows(&loaded), ["Rage"]);
}

#[test]
fn a_class_active_with_a_direction_is_written_as_its_action_text() {
    let action = Action::Use(ClassActive::Smite, Some(Dir::E));
    assert_eq!(action.to_string(), "use:smite:E");
}
