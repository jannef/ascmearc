//! The tithe (`world/magic/malison.rs`), a fiend familiar's (tier 3): while her familiar of
//! that tier lives, a creature dying under a hex of hers, by any cause and anyone's hand, pays her
//! its level over the tier's `tithe` in mana (at least 1, to her maximum), never for her own
//! death; no draws. And `caster.rs::lore_blow` with a spell: Poison lore's bite on the poisoned
//! lands with Blight too.

use crate::combat::Strike;
use crate::damage::Damage;
use crate::test_support::draws;
use crate::test_support::run;
use crate::test_support::spoken;
use crate::world::classes::class_active_tests::world;
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::*;

/// A witch with a fiend familiar (of tier 3) and no one else on the level.
fn witch() -> World {
    let mut w = world("witch");
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    w.give_familiar();
    w.set_familiar_tier(3);
    w
}

/// What the tithe pays for a creature of type `creature` dying under her hex: its level over
/// the fiend tier's `tithe`, at least 1.
fn owed(w: &World, creature: &str) -> i32 {
    let content = w.content();
    let rules = content.familiars().expect("familiars.toml");
    let per = rules.powers(3).tithe.expect("tier 3 tithes");
    let level = content
        .creature(content.creature_id(creature).expect(creature))
        .level;
    i32::from((level / per).max(1))
}

/// Midway through level 30, so a kill's experience brings no level and its mana.
fn seasoned(w: &mut World) {
    let content = w.content().clone();
    let factor = crate::content::Factor::of(&content, w.character().map(|c| &c.spec));
    let rules = content.experience();
    w.state.experience = (rules.threshold_for(30, factor) + rules.threshold_for(31, factor)) / 2;
}

/// A `creature` `dx` cells east of the player (50 hit points), seen; its id.
fn foe(w: &mut World, creature: &str, dx: i32) -> ActorId {
    let me = w.player_pos();
    let id = foe_at(w, creature, Pos::new(me.x + dx, me.y), 10);
    w.perceive(&mut Vec::new());
    id
}

/// Lays a degree of status `id` on `on`, given by `by`.
fn lay(w: &mut World, on: ActorId, id: &str, by: Option<ActorId>) {
    let s = w.content().status_id(id).expect("a status");
    w.afflict(on, s, 1, by, &mut Vec::new());
}

fn hp(w: &World, id: ActorId) -> i32 {
    w.state.actors[&id].hp
}

/// The player's spell does `amount` (no damage type) to `target`, a sure hit.
fn spell(w: &mut World, target: ActorId, amount: i32) {
    let player = w.state.player;
    let here = w.player_pos();
    let damage = (Damage::new(amount, None), Strike::Hit { critical: false });
    w.spell_strikes(player, target, (here, true), damage, true, &mut Vec::new());
}

fn told(w: &World) -> bool {
    spoken(w, &w.action.news)
        .iter()
        .any(|n| n == "The hex comes home.")
}

/// Hit points a kobold five cells east lost to the player's cast of Blight on it, after
/// `prepare` (given the world and the kobold).
fn blighted(talent: &str, prepare: impl Fn(&mut World, ActorId)) -> i32 {
    let mut w = world("witch");
    w.player_takes(talent, None);
    w.player_takes("blight", None);
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    w.player_mut().mana = 200;
    let target = foe(&mut w, "kobold", 5);
    prepare(&mut w, target);
    let at = w.state.actors[&target].pos;
    run(&mut w, &format!("use:blight:{},{}", at.x, at.y));
    50 - hp(&w, target)
}

#[test]
fn blight_bites_harder_with_poison_lore_on_the_poisoned() {
    let none = |_: &mut World, _: ActorId| {};
    let plain = blighted("poison_lore", none);
    assert!(plain > 0, "Blight lands");
    let poisoned = blighted("poison_lore", |w, t| lay(w, t, "poisoned", None));
    assert_eq!(poisoned - plain, 2, "Poison lore with a spell");
}

#[test]
fn a_hexed_foe_dying_pays_mana_with_a_fiend_familiar() {
    let mut w = witch();
    let player = w.state.player;
    let target = foe(&mut w, "lesser_air_elemental", 2);
    lay(&mut w, target, "ill_wished", Some(player));
    seasoned(&mut w);
    w.player_mut().mana = 0;
    spell(&mut w, target, 500);
    assert!(!w.state.actors.contains_key(&target), "slain");
    assert_eq!(w.state.player().mana, owed(&w, "lesser_air_elemental"));
    assert!(told(&w));
}

#[test]
fn any_cause_pays_and_no_draw_is_made() {
    // A death by another's hand, by a status, by a trap: every death goes through `dies`.
    #[allow(clippy::type_complexity)]
    let causes: [fn(ActorId) -> (Option<ActorId>, Option<&'static str>); 3] = [
        |other| (Some(other), None),
        |_| (None, Some("poisoned")),
        |_| (None, None),
    ];
    for cause in causes {
        let mut w = witch();
        let player = w.state.player;
        // A goblin: a kobold's torch falling as it dies is a draw of its own (`torch.rs`).
        let target = foe(&mut w, "goblin", 4);
        let other = foe(&mut w, "kobold", 6);
        lay(&mut w, target, "webbed", Some(player));
        w.player_mut().mana = 0;
        let (by, of) = cause(other);
        let of = of.map(|s| w.content().status_id(s).expect("a status"));
        let rng = draws(&w);
        let when = w.state.time;
        w.dies(target, by, of, when, &mut Vec::new());
        assert_eq!(w.state.player().mana, owed(&w, "goblin"));
        assert_eq!(draws(&w), rng, "no draws");
    }
}

#[test]
fn a_sheeped_death_pays_by_its_own_kind() {
    // A lesser air elemental under her Sheep: its own level's tithe, not a sheep's.
    let mut w = witch();
    let player = w.state.player;
    let target = foe(&mut w, "lesser_air_elemental", 2);
    lay(&mut w, target, "sheeped", Some(player));
    seasoned(&mut w);
    w.player_mut().mana = 0;
    spell(&mut w, target, 500);
    assert!(!w.state.actors.contains_key(&target), "slain");
    assert_eq!(w.state.player().mana, owed(&w, "lesser_air_elemental"));
}

#[test]
fn no_tithe_without_her_hex() {
    let mut w = witch();
    let player = w.state.player;
    let other = foe(&mut w, "kobold", 6);
    // Another's hex, a status that is no hex, no hex at all.
    let preps: [(&str, Option<ActorId>); 3] = [
        ("ill_wished", Some(other)),
        ("poisoned", Some(player)),
        ("ill_wished", None),
    ];
    for (status, by) in preps {
        let target = foe(&mut w, "kobold", 2);
        lay(&mut w, target, status, by);
        w.player_mut().mana = 0;
        spell(&mut w, target, 500);
        assert_eq!(w.state.player().mana, 0, "{status} by {by:?}");
    }
    assert!(!told(&w));
}

#[test]
fn no_tithe_with_a_lesser_familiar_or_none_alive() {
    let mut w = witch();
    let player = w.state.player;
    w.set_familiar_tier(2);
    let target = foe(&mut w, "kobold", 2);
    lay(&mut w, target, "ill_wished", Some(player));
    w.player_mut().mana = 0;
    spell(&mut w, target, 500);
    assert_eq!(w.state.player().mana, 0, "a greater familiar");
    w.set_familiar_tier(3);
    let familiar = w.familiar().expect("her familiar");
    w.state.actors.remove(&familiar);
    let target = foe(&mut w, "kobold", 2);
    lay(&mut w, target, "ill_wished", Some(player));
    spell(&mut w, target, 500);
    assert_eq!(w.state.player().mana, 0, "a fiend familiar no more");
}

#[test]
fn the_tithe_stops_at_her_maximum_and_says_nothing_when_full() {
    let mut w = witch();
    let player = w.state.player;
    let max = w.state.player().max_mana();
    let target = foe(&mut w, "lesser_air_elemental", 2);
    lay(&mut w, target, "ill_wished", Some(player));
    w.player_mut().mana = max - 2;
    spell(&mut w, target, 500);
    // The kill may bring a level, and its mana with it: the maximum is read after each.
    let max = |w: &World| w.state.player().max_mana();
    assert_eq!(w.state.player().mana, max(&w), "5 owed, 2 paid");
    let target = foe(&mut w, "lesser_air_elemental", 2);
    lay(&mut w, target, "ill_wished", Some(player));
    w.action.news.clear();
    spell(&mut w, target, 500);
    assert_eq!(w.state.player().mana, max(&w));
    assert!(!told(&w), "nothing came home");
}

#[test]
fn never_for_her_own_death() {
    let mut w = witch();
    let player = w.state.player;
    lay(&mut w, player, "ill_wished", Some(player));
    w.player_mut().mana = 0;
    let when = w.state.time;
    w.dies(player, None, None, when, &mut Vec::new());
    assert!(w.state.death.is_some());
    assert_eq!(w.state.player().mana, 0);
}
