//! Class abilities in the world (#243): the warrior's, berserker's,
//! paladin's, and ascetic's level tables. A level brings its abilities and says so, the bonus picks
//! come from the class's trees, each passive changes the rule it names, and each active is used
//! from the abilities menu with its cooldown.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{Build, ClassActive, Factor, StatusId, percent_of};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last, run, said};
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
        ["Weapon drill", "Charge"],
        "the signature from the start"
    );
    reach(&mut w, 5);
    assert_eq!(class_rows(&w), ["Weapon drill", "Charge"]);
    reach(&mut w, 6);
    assert!(said(&w).contains(&"You gain Shield line.".to_string()));
    assert_eq!(class_rows(&w), ["Weapon drill", "Charge", "Shield line"]);
    reach(&mut w, 12);
    assert_eq!(
        class_rows(&w),
        ["Weapon drill", "Charge", "Shield line", "Veteran's wind"]
    );
    // A restored world has them too.
    let restored = World::from_state(w.content().clone(), w.state().clone()).expect("restored");
    assert_eq!(class_rows(&restored), class_rows(&w));
    assert_eq!(restored.state_hash(), w.state_hash());
    // A run on the scenario's own character has its class's too (the showcase's thief).
    let plain = World::new(BUILTIN.clone(), "showcase", Some(7)).expect("world");
    // The thief gains its first at level 6 (Lurk): none at 1.
    assert!(class_rows(&plain).is_empty());
}

#[test]
fn the_bonus_picks_come_from_the_classs_trees() {
    let mut w = world("warrior");
    reach(&mut w, 3);
    // Level 4 brings the warrior's first bonus pick: Weaponcraft or Guard only.
    let need = w
        .content()
        .experience()
        .threshold_for(4, Factor::of(w.content(), None));
    let more = need - w.player_xp();
    run(&mut w, &format!("xp:{more}"));
    run(&mut w, "advance:athletics*5");
    let due = w.due().expect("a pick due");
    assert_eq!((due.level, due.talents, due.bonus), (4, 0, 1));
    run(&mut w, "talent:lean");
    assert_eq!(
        last(&w),
        "You must choose a talent of Weaponcraft or Guard."
    );
    assert_eq!(w.due().map(|d| d.bonus), Some(1), "nothing spent");
    run(&mut w, "talent:armour_training");
    assert_eq!(last(&w), "You learn Armour training.");
    assert_eq!(w.due(), None);
    let progress = dump::layer_rows(&w, Layer::Progress);
    assert!(
        !progress.iter().any(|r| r.contains("bonus")),
        "{progress:?}"
    );
    // A berserker has none until 10, then from Might and Vigour; levelup:auto spends it there.
    let mut b = world("berserker");
    reach(&mut b, 9);
    let need = (b.content().experience()).threshold_for(
        10,
        Factor::of(b.content(), b.state.character.as_ref().map(|c| &c.spec)),
    );
    let more = need - b.player_xp();
    run(&mut b, &format!("xp:{more}"));
    assert_eq!(b.due().map(|d| d.bonus), Some(1));
    run(&mut b, "levelup:auto");
    assert_eq!(b.due(), None);
}

#[test]
fn weapon_drill_shield_line_and_armour_drill() {
    let mut w = world("warrior");
    let content = w.content().clone();
    let mods = w.state.player().talent_mods(&content);
    let melee = crate::content::Role::Melee;
    assert_eq!(
        mods.offence.marks(melee, 100),
        125,
        "Weapon drill: a quarter more marks"
    );
    assert_eq!(mods.offence.marks(crate::content::Role::Launcher, 100), 100);
    // A blow earns so few marks that only rounding to the nearest lets the quarter count: a
    // hit's 3 are 4, a miss's 1 stays 1 (#1704).
    assert_eq!(mods.offence.marks(melee, 3), 4, "a hit");
    assert_eq!(mods.offence.marks(melee, 1), 1, "a miss");
    // Shield line: the class talent's own effect gives the shield +1 (the picks levelup:auto
    // makes on the way may add to Defence too).
    let book = content.talents();
    let line = book.get(book.id("shield_line").expect("shield line"));
    let line = crate::talent::TalentMods::of(&content, line.effects.iter().cloned());
    let (benefit, _) = line
        .offence
        .weapon_benefit("", crate::content::Role::Style, 0);
    assert_eq!(benefit.shield, 1, "Shield line");
    let protection = w.state.player().protection(&content, None).against(None);
    reach(&mut w, 25);
    assert_eq!(
        w.state.player().protection(&content, None).against(None),
        protection + 1,
        "Armour drill, in the warrior's leathers"
    );
}

#[test]
fn veterans_wind_heals_by_the_level_then_winds() {
    let mut w = world("warrior");
    run(&mut w, "use:veterans_wind");
    assert_eq!(last(&w), "You have no such ability.");
    reach(&mut w, 12);
    assert_eq!(own(&w, ClassActive::VeteransWind), Some(None));
    w.player_mut().hp = 1;
    let turn = w.state.turn;
    run(&mut w, "use:veterans_wind");
    assert_eq!(w.state.player().hp, 13, "12 at level 12 (at least 10)");
    assert_eq!(w.state.turn, turn + 1);
    let winded = status(&w, "winded");
    assert_eq!(
        own(&w, ClassActive::VeteransWind),
        Some(Some(Unavailable::While(winded)))
    );
    run(&mut w, "use:veterans_wind");
    assert_eq!(last(&w), "You are still winded.");
    assert_eq!(w.state.turn, turn + 1, "refused: no time");
}

#[test]
fn rage_raises_strength_blocks_reading_and_exhausts() {
    let mut w = world("berserker");
    let content = w.content().clone();
    let player = w.state.player;
    let strength = |w: &World| (w.state.player().effective_stats(&content)).score(Stat::Strength);
    assert_eq!(
        own(&w, ClassActive::Rage),
        Some(None),
        "the signature at level 1"
    );
    let calm = strength(&w);
    run(&mut w, "use:rage");
    assert!(said(&w).contains(&"You fly into a rage!".to_string()));
    assert!(suffers(&w, player, "raging"));
    assert_eq!(strength(&w), calm + 2);
    let raging = status(&w, "raging");
    assert_eq!(
        own(&w, ClassActive::Rage),
        Some(Some(Unavailable::While(raging)))
    );
    // Raging lasts while the Rage resource does: twelve points, a point lost a base turn (the
    // first in the rage's own turn).
    assert_eq!(rage(&w), Some(11));
    run(&mut w, "use:rage");
    assert_eq!(last(&w), "You are still raging.");
    run(&mut w, "wait*10");
    assert_eq!(rage(&w), Some(1));
    assert!(suffers(&w, player, "raging"));
    // At zero the rage ends, its bar with it, and exhaustion follows: no rage until that passes.
    run(&mut w, "wait");
    assert_eq!(rage(&w), None);
    assert!(!suffers(&w, player, "raging") && suffers(&w, player, "exhausted"));
    run(&mut w, "use:rage");
    assert_eq!(last(&w), "You are still exhausted.");
    // Mighty rage: twice the Strength, and room for ten more rage.
    let mut w = world("berserker");
    let rage_id = content.resource_id("rage").expect("rage");
    assert_eq!(w.state.player().resource_max(&content, rage_id, 1), 20);
    reach(&mut w, 50);
    assert_eq!(w.state.player().resource_max(&content, rage_id, 1), 30);
    let calm = strength(&w);
    run(&mut w, "use:rage");
    assert_eq!(strength(&w), calm + 4);
}

/// The player's rage (the Rage resource), if they hold it.
fn rage(w: &World) -> Option<u16> {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state.player().resources.get(rage).map(|p| p.value)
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

/// Battle-scarred, Headlong, and Blood frenzy (#843): each reads the rage through the talents'
/// `while`, in any armour. A level-40 berserker, bare and in plate, measured calm and raging,
/// against the same berserker without the three.
#[test]
fn battle_scarred_headlong_and_blood_frenzy_count_while_raging_in_any_armour() {
    for plate in [false, true] {
        let mut w = world("berserker");
        reach(&mut w, 40);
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
            for id in ["battle_scarred", "headlong", "blood_frenzy"] {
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

#[test]
fn hardened_and_mighty_thews() {
    let mut w = world("berserker");
    let content = w.content().clone();
    // Mighty thews: scores and potentials, once.
    w.player_mut().stats = Stats::new(PerStat::splat(14), PerStat::splat(20));
    let stats = w.state.player().stats;
    reach(&mut w, 32);
    let after = w.state.player().stats;
    for stat in [Stat::Strength, Stat::Toughness] {
        assert!(after.score(stat) >= stats.score(stat) + 2, "{stat:?}");
        assert!(
            after.potential(stat) >= stats.potential(stat) + 2,
            "{stat:?}"
        );
    }
    // Hardened: the level-50 row (#842), not before; past level 50 levels add hit points
    // again, three more each.
    reach(&mut w, 49);
    assert!(
        !w.state.player().talents.has("hardened"),
        "not at 25 any more"
    );
    reach(&mut w, 50);
    assert!(w.state.player().talents.has("hardened"));
    let at_50 = w.state.player().max_hp(&content);
    reach(&mut w, 51);
    let per_level = w.level_hp(&content);
    assert_eq!(w.state.player().max_hp(&content), at_50 + per_level + 3);
}

#[test]
fn blood_frenzy_and_unstoppable_keep_the_rage() {
    // Before Blood frenzy a kill builds the pool's own three rage.
    let mut w = world("berserker");
    let player = w.state.player;
    run(&mut w, "use:rage");
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(14));
    // With it, five more a kill, eight in all (up to Mighty rage's thirty).
    let mut w = world("berserker");
    reach(&mut w, 60);
    at_normal_speed(&mut w);
    run(&mut w, "use:rage");
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(19));
    set_rage(&mut w, 28);
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(30), "never past the maximum");
    // While raging, bleeding ticks nothing.
    let hp = w.state.player().hp;
    run(&mut w, "afflict:bleeding wait*4");
    assert_eq!(w.state.player().hp, hp, "no blood lost while raging");
    // A blow that would fell the raging berserker leaves 1 hit point for ten rage.
    set_rage(&mut w, 25);
    let kobold = beside(&mut w, "kobold", 5);
    let mut events = Vec::new();
    assert!(!w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Actor(kobold),
        &mut events
    ));
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(rage(&w), Some(15));
    assert!(suffers(&w, player, "raging"), "the rage goes on");
    assert!(!w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Actor(kobold),
        &mut events
    ));
    assert_eq!(rage(&w), Some(5));
    // (This berserker is a Phoenix: its one rising spent, nothing more stands between.)
    w.state
        .progress
        .once
        .insert(crate::world::character::stars::RISEN.to_string());
    assert!(
        w.hurt(
            player,
            999,
            crate::world::combat::fight::Harm::Actor(kobold),
            &mut events
        ),
        "too little rage left to hold on"
    );
    // Spending the last of it ends the rage: exhaustion follows.
    let mut w = world("berserker");
    reach(&mut w, 60);
    at_normal_speed(&mut w);
    run(&mut w, "use:rage");
    set_rage(&mut w, 10);
    let kobold = beside(&mut w, "kobold", 5);
    assert!(!w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Actor(kobold),
        &mut events
    ));
    assert_eq!((w.state.player().hp, rage(&w)), (1, None));
    assert!(!suffers(&w, player, "raging") && suffers(&w, player, "exhausted"));
}

#[test]
fn lay_on_hands_smite_and_radiance_work_for_the_good_side_only() {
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
    // Neutral: nothing bars it, and it does nothing: a cast's time, no healing, no zeal spent.
    set_zeal(&mut w, 6);
    w.player_mut().alignment = Some(crate::alignment::Score::new(0));
    assert_eq!(own(&w, ClassActive::LayOnHands), Some(None), "usable");
    w.player_mut().hp = 1;
    let turn = w.state.turn;
    run(&mut w, "use:lay_on_hands");
    assert_eq!(
        last(&w),
        "You lay on your hands, but no warmth flows from them."
    );
    assert_eq!(w.state.turn, turn + 1, "it takes its time");
    assert_eq!(w.state.player().hp, 1, "nothing healed");
    assert_eq!(zeal_of(&w), Some(6), "no zeal spent");
    // Kind is enough (`alignment = { min = "kind" }` in its data).
    w.player_mut().alignment = Some(crate::alignment::Score::new(200));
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
    // Callous: the smite is still used, and no wrath answers it: no blow, no zeal spent.
    set_zeal(&mut w, 3);
    w.player_mut().alignment = Some(crate::alignment::Score::new(-200));
    let (turn, hp) = (w.state.turn, w.state.actors[&kobold].hp);
    run(&mut w, "use:smite:E");
    assert!(said(&w).contains(&"You call for holy wrath, but none answers.".to_string()));
    assert_eq!(w.state.turn, turn + 1);
    assert_eq!(w.state.actors[&kobold].hp, hp, "no blow");
    assert!(
        zeal_of(&w) >= Some(3),
        "no zeal spent (the kobold's blows may build it)"
    );
    w.state.actors.remove(&kobold);
    // Holy radiance: a light of the paladin's own, on and off.
    reach(&mut w, 40);
    let lit = |w: &World| {
        let me = w.state.player();
        let (status, _) = me.talent_mods(&content).faith.radiance.expect("radiance");
        me.effects.has(status)
    };
    run(&mut w, "use:holy_radiance");
    assert!(!lit(&w), "no light for the callous");
    assert!(said(&w).contains(&"You will a holy light, but none comes.".to_string()));
    w.player_mut().alignment = Some(crate::alignment::Score::new(800));
    run(&mut w, "use:holy_radiance");
    assert!(lit(&w));
    assert!(said(&w).contains(&"A soft light shines about you.".to_string()));
    // Fallen to Wicked while it shines: nothing tracks it, and putting it out still works.
    w.player_mut().alignment = Some(crate::alignment::Score::new(-900));
    run(&mut w, "use:holy_radiance");
    assert!(!lit(&w));
    assert_eq!(last(&w), "Your light fades.");
}

#[test]
fn purity_of_body_and_avatar() {
    let mut w = world("paladin");
    let content = w.content().clone();
    let player = w.state.player;
    let fever = content.disease_id("filth_fever").expect("a disease");
    reach(&mut w, 18);
    for _ in 0..20 {
        assert!(!w.expose(player, fever, None), "never caught");
    }
    // Avatar: lay on hands heals fully and cures what ticks.
    reach(&mut w, 60);
    w.player_mut().hp = 1;
    run(&mut w, "afflict:poisoned afflict:bleeding use:lay_on_hands");
    let max = w.state.player().max_hp(&content);
    assert_eq!(w.state.player().hp, max);
    assert!(!suffers(&w, player, "poisoned") && !suffers(&w, player, "bleeding"));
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

#[test]
fn martial_arts_flurry_still_mind_and_quivering_palm() {
    let mut w = world("ascetic");
    let content = w.content().clone();
    // The ascetic's own kit: gloves (Brawler) or a staff (Staff fighter); bare hands either way.
    w.player_mut().equipment = Default::default();
    let fists = |w: &World| w.state.player().melee(&content).damage.to_string();
    assert_eq!(fists(&w), "1d6", "Martial arts");
    assert_eq!(
        w.state.player().kick(&content).damage.to_string(),
        "1d6",
        "kicks too"
    );
    reach(&mut w, 18);
    let kobold = beside(&mut w, "kobold", 500);
    let player = w.state.player;
    let flurry = (w.flurry(player, kobold, &mut Vec::new())).expect("a second blow");
    assert_eq!(
        flurry.profile.to_hit,
        w.state.player().melee(&content).to_hit - 2
    );
    // Still mind: Willpower +4, and a status's lowering of Intelligence never applies.
    reach(&mut w, 25);
    // Still mind's own effects (the picks levelup:auto made may touch statuses too).
    let book = content.talents();
    let mind = book.get(book.id("still_mind").expect("still mind"));
    let mods = crate::talent::TalentMods::of(&content, mind.effects.iter().cloned());
    let poisoned = status(&w, "poisoned");
    assert_eq!(mods.vigour.penalty(poisoned, Stat::Intelligence, -2), 0);
    assert_eq!(mods.vigour.penalty(poisoned, Stat::Strength, -2), -2);
    assert_eq!(mods.vigour.check(Stat::Willpower), 0, "no bonus to checks");
    assert_eq!(mods.vigour.stats[Stat::Willpower], 4);
    // Quivering palm: a wounding blow leaves the foe bleeding three degrees.
    reach(&mut w, 50);
    run(&mut w, "use:quivering_palm:E");
    let bleeding = status(&w, "bleeding");
    let wounded =
        (w.state.actors.get(&kobold)).map(|k| (k.hp, k.effects.get(bleeding).map(|e| e.severity)));
    match wounded {
        Some((hp, severity)) if hp < 500 => assert!(severity >= Some(3), "{severity:?}"),
        _ => {}
    }
    // The die grew with the level (Adamant hands at 40); Perfect self keeps it.
    reach(&mut w, 60);
    assert_eq!(fists(&w), "1d12");
}

#[test]
fn class_actives_replay_and_dump_the_same() {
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
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(BUILTIN.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(class_rows(&loaded), ["Rage"]);
    let abilities = (Action::Use(ClassActive::Smite, Some(Dir::E))).to_string();
    assert_eq!(abilities, "use:smite:E");
}
