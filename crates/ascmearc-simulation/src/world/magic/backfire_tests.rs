//! Miscast backfires (`backfire.rs`): the rebound
//! heal on the nearest hostile, the buff on it, the hostile summon, and the fallback harm.

use super::miscast_tests::{befalls, entry};
use crate::content::{MishapEffect, Stance};
use crate::dice::Dice;
use crate::test_support::{builtin, kobold_at, peek, said, scene, showcase_caster, spell_id};
use crate::world::*;

/// A wizard on the showcase with no one else about, at full hit points.
fn alone() -> World {
    let mut w = showcase_caster(builtin(), "wizard");
    crate::test_support::alone(&mut w);
    w
}

/// A hurt kobold `dx` east of the player, at 1 of its 50 hit points.
fn hurt_kobold(w: &mut World, dx: i32) -> ActorId {
    let k = kobold_at(w, (dx, 0), 50);
    w.state.actors.get_mut(&k).expect("the kobold").hp = 1;
    k
}

/// The player's `spell` backfires by entry `id` (`backlash` or `rebound`); the lines said.
fn backfire(w: &mut World, spell: &str, id: &str) -> Vec<String> {
    let before = said(w).len();
    let player = w.state.player;
    befalls(w, player, spell, &entry(id));
    said(w)[before..].to_vec()
}

/// The harm the fallback is about to do the player, by `id`, for `spell`'s difficulty.
fn fallback(w: &World, spell: &str, id: &str) -> i32 {
    let rules = w.content.miscast_rules();
    let difficulty = w.content.spell(spell_id(spell)).difficulty;
    let full = matches!(entry(id).effect, MishapEffect::Backfire { full: true });
    let dice = Dice::of(rules.backfire_dice(difficulty, full), 6);
    dice.roll(&mut peek(w, "backfire/harm/player"))
}

#[test]
fn a_heal_rebounds_on_the_nearest_hostile() {
    let mut w = alone();
    let far = hurt_kobold(&mut w, 4);
    let near = hurt_kobold(&mut w, 2);
    w.player_mut().hp -= 3;
    let hp = w.state.player().hp;
    let lines = backfire(&mut w, "cure_wounds", "backlash");
    assert!(w.state.actors[&near].hp > 1, "the nearer kobold is mended");
    assert_eq!(w.state.actors[&far].hp, 1, "the farther one is not");
    assert_eq!(
        w.state.player().hp,
        hp,
        "the caster is neither mended nor harmed"
    );
    assert!(
        lines.contains(&"Your healing flows into the kobold.".to_string()),
        "{lines:?}"
    );
}

/// Healing magic sears the undead however it comes.
#[test]
fn a_heal_that_rebounds_on_an_undead_sears_it() {
    let mut w = alone();
    let foe = kobold_at(&mut w, (2, 0), 1000);
    let skeleton = w.content().creature_id("skeleton").expect("a skeleton");
    w.edit_actor(foe).expect("there").creature = skeleton;
    w.state.actors.get_mut(&foe).expect("there").hp = 500;
    let lines = backfire(&mut w, "cure_wounds", "backlash");
    assert!(w.state.actors[&foe].hp < 500, "{lines:?}");
    let sears = "The light of mending sears the skeleton.";
    assert!(lines.iter().any(|l| l == sears), "{lines:?}");
}

#[test]
fn a_heal_with_no_hostile_in_sight_and_a_cleanse_harm_the_caster() {
    for (spell, id) in [("cure_wounds", "rebound"), ("remove_disease", "backlash")] {
        let mut w = alone();
        w.player_mut().hp = 200;
        let harm = fallback(&w, spell, id);
        backfire(&mut w, spell, id);
        assert_eq!(w.state.player().hp, 200 - harm, "{spell}");
    }
}

#[test]
fn a_backfire_can_kill() {
    let mut w = alone();
    w.player_mut().hp = 1;
    backfire(&mut w, "cure_wounds", "rebound");
    w.perceive(&mut Vec::new());
    assert_eq!(crate::test_support::last(&w), "You die...");
}

#[test]
fn a_buff_takes_hold_of_the_nearest_hostile() {
    let mut w = alone();
    let k = kobold_at(&mut w, (2, 0), 50);
    let hasted = w.content().status_id("hasted").expect("hasted");
    let lines = backfire(&mut w, "haste", "backlash");
    assert!(w.state.actors[&k].effects.has(hasted), "{lines:?}");
    assert!(!w.state.player().effects.has(hasted));
    assert!(lines.contains(&"Your spell takes hold of the kobold instead.".to_string()));
}

/// Two kobolds called, three at once.
const KOBOLDS: &str = r#"
[[spell]]
components = ["verbal", "somatic"]
id = "zz_call_kobolds"
name = "Call kobolds"
description = "x"
difficulty = 9
school = "enchantment"
kind = "summon"
shape = "self"
resolution = "auto"
effect = { summon = { creatures = ["kobold"], count = "2", most = 3, minutes = 5 } }
"#;

/// Those come to a backfired `spell` of the player's, who stands alone.
fn come(w: &mut World, spell: &str, id: &str) -> Vec<ActorId> {
    backfire(w, spell, id);
    let player = w.state.player;
    w.state
        .actors
        .keys()
        .copied()
        .filter(|&a| a != player)
        .collect()
}

/// Berserk: hostile to the caster, to its own kind, and to each other, and no one's ally.
#[test]
fn a_backfired_call_comes_berserk() {
    let content = scene("").file("data/spells/zz_call_kobolds.toml", KOBOLDS);
    let mut w = showcase_caster(content.content(), "wizard");
    crate::test_support::alone(&mut w);
    let came = come(&mut w, "zz_call_kobolds", "backlash");
    let said = "Two kobolds come to your call, but not to your side!";
    assert_eq!(crate::test_support::last(&w), said);
    assert_eq!(came.len(), 2);
    let kin = kobold_at(&mut w, (3, 0), 50);
    let factions = w.content().factions();
    for (it, other) in [(came[0], came[1]), (came[1], came[0])] {
        let actor = &w.state.actors[&it];
        assert_eq!(w.content().creature(actor.creature).id, "kobold");
        assert!(actor.rare().ally.is_none() && actor.rare().summoner.is_none());
        let faction = actor.rare().faction_override.expect("a faction");
        assert_eq!(factions.def(faction).id, "berserk");
        for on in [w.state.player, other, kin] {
            assert_eq!(w.stance(it, on), Stance::Hostile);
        }
    }
}

#[test]
fn a_backfired_wolf_is_no_wildlife() {
    let mut w = alone();
    let came = come(&mut w, "call_of_the_wild", "rebound");
    assert_eq!(came.len(), 1);
    assert_eq!(w.stance(came[0], w.state.player), Stance::Hostile);
    assert!(w.allies_of(w.state.player).is_empty());
}

#[test]
fn a_damage_spell_bursts_on_its_caster() {
    let mut w = alone();
    let max = w.state.player().hp;
    backfire(&mut w, "spark", "backlash");
    assert!(w.state.player().hp < max);
}

#[test]
fn a_creatures_heal_rebounds_on_the_player() {
    let mut w = alone();
    let shaman = kobold_at(&mut w, (2, 0), 50);
    w.player_mut().hp = 1;
    befalls(&mut w, shaman, "cure_wounds", &entry("backlash"));
    assert!(w.state.player().hp > 1, "{:?}", said(&w));
    assert_eq!(w.state.actors[&shaman].hp, 50);
}

#[test]
fn a_hostile_call_of_several_types_reads_as_the_strings_did() {
    use crate::lang::{Arg, Msg, Phrase};
    use crate::msg::magic;
    use crate::test_support::english_of;
    let c = builtin();
    let creature = |id: &str, n: u32| Phrase::id(format!("creature:{id}")).count(n);
    let item = |p: Phrase| Arg::from(Msg::new(magic::HOSTILE_CREATURES).role("who", p));
    let one = Msg::new(magic::HOSTILE_CALL).role("who", creature("kobold", 1));
    assert_eq!(
        english_of(&c, &one),
        "A kobold comes to your call, but not to your side!"
    );
    let mixed = Arg::List(vec![item(creature("wolf", 1)), item(creature("rat", 13))]);
    let seen = Msg::new(magic::HOSTILE_CALL_SEEN_MIXED)
        .role("who", mixed)
        .role("caster", creature("kobold", 1));
    assert_eq!(
        english_of(&c, &seen),
        "A wolf and 13 giant rats come to the kobold's call, but not to its side!"
    );
}
