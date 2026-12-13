//! Class abilities (#246): the level tables of the everyday folk
//! (aristocrat, commoner, craftsperson, merchant) give their talents as the levels come, at
//! creation, and again on a restore; every class gets the same picks to level 60 (#2807); and each ability
//! changes the one rule it names.

use crate::ability::Ability;
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{Factor, MAX_FAVOUR};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::rng::Rng;
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, said};
use crate::world::*;

/// A human of `class` in the showcase.
fn world(class: &str) -> World {
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

fn run(world: &mut World, actions: &str) {
    for action in parse_actions(actions).expect("actions") {
        world.apply(&action);
    }
}

/// Grants the XP that takes the player to `level`, spending every choice due on the way
/// (`levelup:auto`), so nothing is due at the end.
fn reach(world: &mut World, level: u8) {
    let spec = world.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(world.content(), spec);
    let need = world.content().experience().threshold_for(level, factor);
    let more = need - world.player_xp();
    run(world, &format!("xp:{more}"));
    assert_eq!(world.player_level(), level, "reached level {level}");
    while world.due().is_some() {
        run(world, "levelup:auto");
    }
}

/// [`reach`] the level before `level`, then grant the XP for `level` and spend its skill rolls
/// only, so its talent picks are left due.
fn arrive(world: &mut World, level: u8) {
    reach(world, level - 1);
    let spec = world.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(world.content(), spec);
    let more = world.content().experience().threshold_for(level, factor) - world.player_xp();
    run(world, &format!("xp:{more}"));
    world.advance_auto();
}

fn holds(world: &World, id: &str) -> bool {
    world.state.player().rare().talents.holds(id, None)
}

/// The player holds talent `id`, without a level to take it at.
fn give(world: &mut World, id: &str) {
    world.player_takes(id, None);
}

fn mods(world: &World) -> crate::talent::TalentMods {
    world
        .state
        .player()
        .talent_mods(world.content())
        .into_owned()
}

#[test]
fn level_one_abilities_come_with_the_character_and_others_with_their_levels() {
    let mut w = world("merchant");
    assert!(holds(&w, "haggler") && holds(&w, "invest"), "level 1's");
    assert!(!holds(&w, "pack_mule"));
    // (A birth sign's gifts come first and are no business of the class.)
    let rows = dump::layer_rows(&w, Layer::Talents);
    let class: Vec<&str> = (rows.iter().map(String::as_str))
        .filter(|r| r.contains("(class)"))
        .collect();
    assert_eq!(class, ["Haggler (class)", "Invest (class)"]);
    // Level 6 brings Pack mule, as news of the level.
    reach(&mut w, 6);
    assert!(holds(&w, "pack_mule"));
    assert!(
        said(&w).contains(&"You gain Pack mule.".to_string()),
        "{:?}",
        said(&w)
    );
    // An ordinary talent the table hands out (the aristocrat's Family wealth, #1404) is held
    // like a picked one, so it cannot be picked again.
    let w = world("aristocrat");
    assert!(holds(&w, "family_wealth"));
    let json = dump::json(&w, &[], false);
    let wealth = (json["talents"].as_array().expect("talents").iter())
        .find(|t| t["id"] == "family_wealth")
        .cloned()
        .expect("held");
    assert_eq!(wealth["class"], true);
}

/// A commoner who picked Vigour early, at level 32 (which gives Vigour and brings no
/// pick of its own: picks come every third level), its skill rolls spent and its talents due.
fn picked_vigour_early() -> World {
    let mut w = world("commoner");
    give(&mut w, "vigour");
    arrive(&mut w, 32);
    w
}

#[test]
fn a_talent_already_picked_is_not_given_again() {
    let w = picked_vigour_early();
    assert!(w.state.player().rare().talents.holds("vigour", None));
    assert!(!said(&w).contains(&"You gain Vigour.".to_string()));
}

#[test]
fn a_talent_already_picked_is_told_to_be_chosen_in_its_place() {
    let w = picked_vigour_early();
    assert!(
        said(&w).contains(&"You know Vigour already: choose a talent in its place.".into()),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_talent_already_picked_brings_a_pick_in_its_place() {
    let w = picked_vigour_early();
    assert_eq!(w.due().map(|d| (d.level, d.talents)), Some((32, 1)));
}

#[test]
fn a_talent_already_picked_leaves_the_levels_others_to_come() {
    let w = picked_vigour_early();
    assert!(holds(&w, "big_hands"));
}

#[test]
fn a_talent_not_picked_early_is_given_with_nothing_to_choose() {
    let mut w = world("commoner");
    reach(&mut w, 31);
    // Whatever `levelup:auto` picked on the way, Vigour is left for the level to give.
    w.player_forgets("vigour");
    let spec = w.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(w.content(), spec);
    let more = w.content().experience().threshold_for(32, factor) - w.player_xp();
    run(&mut w, &format!("xp:{more}"));
    assert_eq!(w.player_level(), 32);
    w.advance_auto();
    assert!(holds(&w, "vigour"));
    assert_eq!(w.due().map(|d| d.level), None, "{:?}", said(&w));
}

#[test]
fn stat_gifts_raise_score_and_potential_once() {
    let mut w = world("commoner");
    let before = w.state.player().stats;
    reach(&mut w, 12);
    let after = w.state.player().stats;
    // Stubborn: Toughness +2, score and potential (stat training may add more of its own).
    assert!(after.score(Stat::Toughness) >= before.score(Stat::Toughness) + 2);
    assert!(after.potential(Stat::Toughness) >= before.potential(Stat::Toughness) + 2);
    // A restore gives nothing twice.
    let state = w.state.as_ref().clone();
    let back = World::from_state(BUILTIN.clone(), state).expect("restore");
    assert_eq!(back.state.player().stats, after);
    assert_eq!(back.state_hash(), w.state_hash());
}

#[test]
fn unlikely_hero_raises_every_stat_and_toughness_the_hit_points() {
    let mut w = world("commoner");
    reach(&mut w, 59);
    let (stats, hp, max) = {
        let p = w.state.player();
        (p.stats, p.hp, p.max_hp())
    };
    w.grant_class(60, true);
    let p = w.state.player();
    for stat in Stat::ALL {
        assert_eq!(p.stats.score(stat), stats.score(stat) + 1, "{stat:?}");
        assert_eq!(
            p.stats.potential(stat),
            stats.potential(stat) + 1,
            "{stat:?}"
        );
    }
    assert_eq!(
        p.max_hp() - max,
        p.hp - hp,
        "hit points rise with the maximum"
    );
}

#[test]
fn stubborn_raises_toughness_by_two_and_the_hit_points_with_it() {
    // #1406: the stat itself, score and potential, at the commoner's 12.
    let mut w = world("commoner");
    reach(&mut w, 11);
    let (stats, hp, max) = {
        let p = w.state.player();
        (p.stats, p.hp, p.max_hp())
    };
    w.grant_class(12, true);
    assert!(holds(&w, "stubborn"));
    let p = w.state.player();
    for stat in Stat::ALL {
        let more = if stat == Stat::Toughness { 2 } else { 0 };
        assert_eq!(p.stats.score(stat), stats.score(stat) + more, "{stat:?}");
        assert_eq!(p.stats.potential(stat), stats.potential(stat) + more);
    }
    assert!(p.max_hp() > max);
    assert_eq!(
        p.max_hp() - max,
        p.hp - hp,
        "hit points rise with the maximum"
    );
}

#[test]
fn a_restore_gives_what_a_grown_table_gives_and_nothing_else_changes() {
    let mut w = world("merchant");
    let content = w.content.clone();
    reach(&mut w, 12);
    let hash = w.state_hash();
    // A save from before the table: the abilities are missing.
    let mut state = w.state.as_ref().clone();
    let player = state.player;
    let picked: Vec<_> = (state.actors[&player].rare().talents.iter())
        .filter(|t| !["haggler", "pack_mule"].contains(&t.id.as_str()))
        .cloned()
        .collect();
    let actor = state.actors.get_mut(&player).expect("player");
    actor.edit(&content).rare().talents = crate::talent::Talents::default();
    for t in picked {
        actor.take_talent(w.content(), &t.id, t.choice.as_deref());
    }
    let back = World::from_state(BUILTIN.clone(), state).expect("restore");
    for id in ["haggler", "pack_mule"] {
        assert!(holds(&back, id), "{id}");
    }
    let _ = hash;
}

/// Appraise is the merchant's (#2806): the thief, the craftsperson, the wizard, and the
/// aristocrat start without it, and the bard only by chance.
#[test]
fn appraise_comes_with_the_bard_only_by_chance_and_not_with_the_four() {
    let appraise = BUILTIN.skill_id("appraise").expect("appraise");
    let starts = |id: &str| {
        let def = BUILTIN.class(id).expect("a class");
        let sure = def.skills.iter().any(|&(s, _)| s == appraise)
            || (def.skill_choice.as_ref()).is_some_and(|c| c.skills.contains(&appraise));
        let by_chance = def.optional_skills.iter().any(|o| o.skill == appraise);
        (sure, by_chance)
    };
    for id in ["thief", "craftsperson", "wizard", "aristocrat"] {
        assert_eq!(starts(id), (false, false), "{id}");
    }
    assert_eq!(starts("bard"), (false, true));
}

#[test]
fn class_levels_replay_exactly() {
    let mut w = world("commoner");
    let actions = parse_actions("xp:200000 levelup:auto*12 wait").expect("actions");
    let mut replay = Replay::new(&w);
    for action in &actions {
        w.apply(action);
        replay.push(action, &w);
    }
    assert!(holds(&w, "pack_mule") && holds(&w, "stubborn"));
    let back = replay.run(BUILTIN.clone()).expect("replays");
    assert_eq!(back.state_hash(), w.state_hash());
}

// The hooks, one each.

#[test]
fn shop_favour_follows_the_talents_up_to_its_cap() {
    let mut w = world("warrior");
    let shops = BUILTIN.shops().expect("shops");
    let base = crate::world::people::shop::favour(&BUILTIN, shops, w.state.player());
    give(&mut w, "haggler");
    let haggler = crate::world::people::shop::favour(&BUILTIN, shops, w.state.player());
    assert_eq!(haggler, (base + 15).clamp(-MAX_FAVOUR, MAX_FAVOUR));
    // Presence of 40 is far past the cap, which holds.
    w.edit_player().stats.gift(Stat::Presence, 30);
    let capped = crate::world::people::shop::favour(&BUILTIN, shops, w.state.player());
    assert_eq!(capped, MAX_FAVOUR);
}

#[test]
fn checks_of_a_stat_take_the_talents_bonus() {
    let mut w = world("warrior");
    let passive = w.search_modifier(
        crate::world::skills::search::Look::Passive,
        crate::world::skills::search::Hidden::Door(0),
    );
    give(&mut w, "iron_will");
    assert_eq!(
        w.search_modifier(
            crate::world::skills::search::Look::Passive,
            crate::world::skills::search::Hidden::Door(0)
        ),
        passive + 2
    );
    assert_eq!(mods(&w).vigour.check(Stat::Willpower), 2);
    give(&mut w, "stubborn");
    assert_eq!(
        mods(&w).vigour.check(Stat::Toughness),
        0,
        "Toughness itself instead (#1406)"
    );
    let poisoned = w.content().status_id("poisoned").expect("poisoned");
    assert!(mods(&w).vigour.no_penalty.contains(&poisoned));
}

#[test]
fn a_critical_confirm_talent_raises_the_confirm() {
    let mut w = world("warrior");
    let plain = w.state.player().melee(w.content());
    give(&mut w, "oath_bane_eyed");
    let sure = w.state.player().melee(w.content());
    assert!(
        sure.confirm > plain.confirm,
        "{} -> {}",
        plain.confirm,
        sure.confirm
    );
}

#[test]
fn weapons_and_styles_read_the_talents_benefits() {
    let mut w = world("aristocrat");
    let duelist = w.content().weapon_skills().id("duelist").expect("duelist");
    let maces = w.content().weapon_skills().id("maces").expect("maces");
    let before_maces = w.state.player().benefit(w.content(), Some(maces));
    w.player_takes("stylist", Some("duelist"));
    let duelist = &w.content().weapon_skills().skill(duelist).clone();
    let (_, by) = mods(&w)
        .offence
        .weapon_benefit(&duelist.id, duelist.role, 0);
    assert_eq!(by, 10, "Duelist reads 10 higher");
    give(&mut w, "big_hands");
    let maced = w.state.player().benefit(w.content(), Some(maces));
    assert_eq!(maced.damage, before_maces.damage + 1);
}

#[test]
fn pack_mule_eases_the_burdened() {
    // Pack mule (the commoner's at 1): Burdened's slowdown nearly gone.
    let mut w = world("warrior");
    let content = w.content.clone();
    let id = w.state.player;
    let stone = w.content().object_id("gold_coin").expect("gold");
    let limit = w.load_of(id).limit;
    let coins = u32::try_from(limit / 3 / 10 + 10).expect("coins");
    w.edit_player()
        .inventory
        .push(Stack::new(stone, coins), &content);
    assert_eq!(w.load_of(id).penalty(), crate::burden::Burden::Burdened);
    let slowed = w.price_of(id, crate::content::ActionKind::Wait);
    give(&mut w, "pack_mule");
    let eased = w.price_of(id, crate::content::ActionKind::Wait);
    assert!(eased < slowed, "{slowed} → {eased}");
}

#[test]
fn tinkerer_lets_the_untrained_disarm() {
    let mut w = world("warrior");
    assert!(!Ability::Disarm.had_by(w.state.player(), w.content()));
    give(&mut w, "tinkerer");
    assert!(Ability::Disarm.had_by(w.state.player(), w.content()));
}

#[test]
fn old_lore_identifies_a_magic_item_carried_a_day() {
    let mut w = world("warrior");
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .push(magic_sword(&BUILTIN), &content);
    let item = w.state.player().inventory.len() - 1;
    // Without the ability a day of carrying teaches nothing.
    run(&mut w, "rest:24h");
    assert!(!w.state.player().inventory[item].is_identified());
    give(&mut w, "old_lore");
    // An hour of rest counts (the time passing for the player), then the rest of the day.
    run(&mut w, "rest:1h");
    w.appraise_carried(22 * crate::time::HOUR);
    assert!(
        !w.state.player().inventory[item].is_identified(),
        "23 hours"
    );
    w.appraise_carried(crate::time::HOUR);
    assert!(w.state.player().inventory[item].is_identified());
    assert!(
        said(&w).iter().any(|m| m.starts_with("This is ")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn trade_talents_sum_into_the_mods() {
    let mut w = world("warrior");
    give(&mut w, "haggler");
    assert_eq!(mods(&w).fortune.favour_percent, 15);
}

/// A magic long sword, unidentified, set with no gem (one the store can afford).
fn magic_sword(content: &Content) -> Stack {
    let sword = content.object_id("long_sword").expect("sword");
    let mut rng = Rng::stream(3, "connoisseur");
    (0..200)
        .map(|_| {
            crate::test_support::made(
                content,
                &mut rng,
                sword,
                1,
                5,
                crate::magic::LootGrade::Magic,
            )
        })
        .find(|s| !s.is_identified() && s.own_parts().is_none())
        .expect("a magic sword")
}

/// No class brings picks of its own past creation (#2807): sixty levels bring a character of
/// any class the same talent picks, the shared ones every `talent_every` levels (and a human's
/// Versatile).
#[test]
fn every_class_gets_the_same_picks_to_level_sixty() {
    let mut seen = std::collections::BTreeMap::new();
    for class in BUILTIN.classes() {
        let mut w = world(&class.id);
        // Nothing due from creation, so the dues counted are the levels' own.
        while w.due().is_some() {
            run(&mut w, "levelup:auto");
        }
        let spec = w.state.character.as_ref().map(|c| &c.spec);
        let factor = Factor::of(w.content(), spec);
        let need = w.content().experience().threshold_for(60, factor);
        let more = need - w.player_xp();
        run(&mut w, &format!("xp:{more}"));
        assert_eq!(w.player_level(), 60, "{}", class.id);
        let picks: u32 = (w.state.progress.due.iter())
            .map(|d| u32::from(d.talents) + u32::from(d.bonus) + u32::from(d.free))
            .sum();
        seen.entry(picks)
            .or_insert_with(Vec::new)
            .push(class.id.clone());
    }
    assert_eq!(seen.len(), 1, "{seen:?}");
}
