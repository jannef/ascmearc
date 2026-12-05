//! Two-shield fighting (#611): a shield fits either hand, a plain
//! attack with two is a bash that trains shield bashing and Two Shields, the other shield
//! follows up by the style's chance, the banes (to hit, slowness, spell failure) shrink with
//! the rank to nothing at 9, the style stays hidden until its first marks, and its talents.

use crate::action::{AttackKind, Event};
use crate::content::{Grip, ObjectId};
use crate::dump::{self, Layer};
use crate::equipment::{self, Equipment};
use crate::test_support::said;
use crate::test_support::{Rolled, draws, rig_each};
use crate::weapon_skills::WeaponSkills;
use crate::world::magic::caster_tests::{kobold, reach, world_with};
use crate::world::*;

fn builtin() -> Arc<Content> {
    Arc::new(crate::world::magic::caster_tests::quiet())
}

fn shield(w: &World) -> ObjectId {
    w.content()
        .object_id("small_shield")
        .expect("a small shield")
}

/// The player puts down what they hold and takes up two small shields, the first in the off
/// hand (where a shield goes first), the second in the main hand.
fn two_shields(w: &mut World) {
    let content = w.content().clone();
    let object = shield(w);
    let me = w.player_mut();
    me.equipment = Equipment::default();
    for _ in 0..2 {
        me.inventory.push(crate::object::Stack::new(object, 1));
        let item = me.inventory.len() - 1;
        let slot = equipment::free_slot(&content, &me.equipment, object).expect("a free hand");
        me.equipment
            .put(&equipment::slots_taken(&content, object, slot), item);
    }
}

/// The player's values are exactly `values`.
fn values(w: &mut World, values: &[(&str, u16)]) {
    let content = w.content().clone();
    let table = content.weapon_skills();
    let values = values.iter().map(|&(s, v)| (table.id(s).expect(s), v));
    w.player_mut().weapon_skills = WeaponSkills::from_values(values);
}

fn style(w: &World) -> crate::content::WeaponSkillId {
    w.content()
        .weapon_skills()
        .id("two_shields")
        .expect("the style")
}

/// A priest of level 3 (Blessing), two small shields in hand, no ranks.
fn priest() -> World {
    let mut w = world_with(builtin(), "priest");
    reach(&mut w, 3);
    two_shields(&mut w);
    values(&mut w, &[]);
    w
}

/// The player's bashes (attacks made with a shield) among `events`.
fn bashes(w: &World, events: &[Event]) -> usize {
    let object = shield(w);
    (events.iter())
        .filter(|e| {
            matches!(e, Event::Attacked { attacker, kind: AttackKind::Melee, with: Some(o), .. }
                if *attacker == w.player_id() && *o == object)
        })
        .count()
}

#[test]
fn a_shield_fits_either_hand_and_goes_to_the_off_hand_first() {
    let content = builtin();
    let object = content.object_id("small_shield").expect("a shield");
    let main = content.slot_id("main_hand").expect("main hand");
    let off = content.slot_id("off_hand").expect("off hand");
    assert!(content.fits(object, main) && content.fits(object, off));
    let empty = Equipment::default();
    assert_eq!(equipment::free_slot(&content, &empty, object), Some(off));
    let w = priest();
    let me = w.state.player();
    assert_eq!(me.grip(w.content()).map(|g| g.0), Some(Grip::TwoShields));
    // Two small shields weigh 5 kg: a hindrance of 10 %, the armoured grip's (#2820), so Battle
    // caster is in use beside them.
    let battle = (w.content().weapon_skills().id("battle_caster")).expect("Battle caster");
    let mut both = vec![style(&w), battle];
    both.sort_unstable();
    assert_eq!(me.styles_in_use(w.content()), both);
}

#[test]
fn a_bump_with_two_shields_is_a_bash_and_trains_the_style_which_then_is_held() {
    let mut w = priest();
    let table = w.content().weapon_skills().clone();
    let id = style(&w);
    assert!(!w.state.player().weapon_skills.holds(id));
    let rows = dump::layer_rows(&w, Layer::WeaponSkills);
    assert!(
        !rows.iter().any(|r| r.starts_with("Two Shields")),
        "{rows:?}"
    );
    kobold(&mut w, 1, 10_000);
    let out = w.apply(&Action::Move(Dir::E));
    assert_eq!(bashes(&w, &out.events), 1, "{:?}", said(&w));
    let me = w.state.player();
    let bash = table
        .of_role(crate::content::Role::ShieldBash)
        .expect("shield bashing");
    assert!(
        me.weapon_skills.get(bash).marks > 0,
        "shield bashing trained"
    );
    assert!(me.weapon_skills.get(id).marks > 0, "the style trained");
    assert!(me.weapon_skills.holds(id));
    let rows = dump::layer_rows(&w, Layer::WeaponSkills);
    assert!(
        rows.iter()
            .any(|r| r.starts_with("Two Shields 1") && r.ends_with(", in use")),
        "{rows:?}"
    );
}

/// A priest at Two Shields `value` (shield bashing 10) bumps a kobold, the opening bash rigged to
/// `rolled` and the follow-up's chance (`two_shields/bash/player`) to be made or not: how many
/// bashes the bump made.
fn bump(value: u16, rolled: Rolled, follows: bool) -> usize {
    let mut w = priest();
    values(&mut w, &[("two_shields", value), ("shield_bash", 100)]);
    let kobold = kobold(&mut w, 1, 100_000);
    let player = w.player_id();
    let blow = crate::test_support::blow_label(&w, player, kobold);
    let opening = |rng: &mut crate::rng::Rng| rolled.rolls(rng);
    let odds = (w
        .state
        .player()
        .attack_benefit(w.content(), AttackKind::Melee, None))
    .bash;
    let chance = |rng: &mut crate::rng::Rng| rng.chance(u32::from(odds)) == follows;
    rig_each(
        &mut w,
        &[(&blow, &opening), ("two_shields/bash/player", &chance)],
    );
    let out = w.apply(&Action::Move(Dir::E));
    bashes(&w, &out.events)
}

#[test]
fn the_other_shield_follows_a_hit_when_the_styles_chance_is_made() {
    assert_eq!(bump(100, Rolled::Hit, true), 2);
}

#[test]
fn the_other_shield_does_not_follow_when_the_styles_chance_is_missed() {
    assert_eq!(bump(100, Rolled::Hit, false), 1);
}

#[test]
fn the_other_shield_never_follows_a_miss() {
    assert_eq!(bump(100, Rolled::Miss, true), 1);
}

#[test]
fn untrained_the_other_shield_never_follows() {
    // No chance, so no draw: what the rig asks of it does not matter.
    assert_eq!(bump(0, Rolled::Hit, false), 1);
}

#[test]
fn the_banes_shrink_with_the_rank_to_nothing_at_nine() {
    let mut w = priest();
    let banes = |w: &World| {
        w.state
            .player()
            .shield_banes(w.content())
            .expect("two shields")
    };
    let raw = banes(&w);
    assert_eq!((raw.to_hit, raw.slow, raw.spell_failure), (-6, 50, 75));
    values(&mut w, &[("two_shields", 50)]);
    let mid = banes(&w);
    assert!(mid.to_hit > raw.to_hit && mid.slow < raw.slow && mid.spell_failure < 75);
    values(&mut w, &[("two_shields", 90)]);
    let top = banes(&w);
    assert_eq!((top.to_hit, top.spell_failure), (0, 0));
    // The slowness eases evenly, gone only at 100 (#2834 §6).
    values(&mut w, &[("two_shields", 100)]);
    assert_eq!(banes(&w).slow, 0);
    // A shield and an empty hand: no banes, no style.
    let me = w.player_mut();
    let main = (me.equipment.items().into_iter()).map(|(s, _)| s).next();
    me.equipment
        .take_off(me.equipment.get(main.unwrap()).unwrap());
    assert_eq!(w.state.player().shield_banes(w.content()), None);
}

#[test]
fn the_slowness_makes_every_attack_dearer_until_the_rank_eases_it() {
    let mut w = priest();
    let price = |w: &World| {
        let me = w.state.player();
        let skills = me.attack_skills(w.content(), AttackKind::Melee, None);
        let with = me.blow_item(w.content());
        w.attack_price(w.player_id(), ActionKind::Melee, with, skills)
    };
    let slow = price(&w);
    values(&mut w, &[("two_shields", 100)]);
    let eased = price(&w);
    assert_eq!(slow, eased * 3 / 2, "50 % dearer untrained");
}

/// A priest at Two Shields `value`, 40 mana, casts Blessing, the shields' spoiling of it
/// (`two_shields/fumble/player`) rigged to be made or not: the world and what the cast spent.
fn bless(value: u16, spoiled: bool) -> (World, Spent) {
    let mut w = priest();
    values(&mut w, &[("two_shields", value)]);
    w.player_mut().mana = 40;
    let banes = w
        .state
        .player()
        .shield_banes(w.content())
        .expect("two shields");
    let rolled = |rng: &mut crate::rng::Rng| rng.chance(banes.spell_failure) == spoiled;
    rig_each(&mut w, &[("two_shields/fumble/player", &rolled)]);
    let spent = w.cast_spell("blessing", None, &mut Vec::new());
    (w, spent)
}

fn fumbled(w: &World) -> bool {
    (w.messages().iter()).any(|m| m.text == super::two_shields::FUMBLED)
}

#[test]
fn untrained_two_shields_spoil_three_spells_in_four() {
    let w = priest();
    let banes = w.state.player().shield_banes(w.content());
    assert_eq!(banes.map(|b| b.spell_failure), Some(75));
}

#[test]
fn a_spell_the_shields_spoil_costs_its_mana_and_time_and_is_said() {
    let (w, spent) = bless(0, true);
    assert!(matches!(spent, Spent::Turn(_)), "a cast takes its time");
    assert!(fumbled(&w));
    assert!(w.state.player().mana < 40, "the mana is spent");
}

#[test]
fn a_spell_the_shields_do_not_spoil_is_not_said_to_be_spoiled() {
    let (w, spent) = bless(0, false);
    assert!(matches!(spent, Spent::Turn(_)));
    assert!(!fumbled(&w));
}

#[test]
fn from_value_90_the_shields_spoil_no_spell() {
    let mut w = priest();
    values(&mut w, &[("two_shields", 90)]);
    let banes = w.state.player().shield_banes(w.content());
    assert_eq!(banes.map(|b| b.spell_failure), Some(0));
    w.player_mut().mana = 40;
    w.cast_spell("blessing", None, &mut Vec::new());
    assert!(!fumbled(&w));
}

#[test]
fn a_spell_without_two_shields_draws_nothing_more() {
    let mut w = world_with(builtin(), "priest");
    reach(&mut w, 3);
    let rng = draws(&w);
    let mut events = Vec::new();
    w.cast_spell("blessing", None, &mut events);
    assert_eq!(draws(&w), rng);
}

#[test]
fn the_stylists_choice_waits_for_the_styles_first_marks() {
    let mut w = priest();
    let stylist = |w: &World| {
        let book = w.content().talents();
        let def = book.get(book.id("stylist").expect("Stylist"));
        let who = crate::talent::Candidate::player(
            w.content(),
            w.state.player(),
            w.state.character.as_ref(),
            w.player_level(),
        );
        crate::talent::may_take(w.content(), &who, def, Some("two_shields"))
    };
    assert!(matches!(
        stylist(&w),
        Err(crate::talent::Refusal::BadChoice(..))
    ));
    let id = style(&w);
    w.mark_weapon(id, 1);
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    assert!(!matches!(
        stylist(&w),
        Err(crate::talent::Refusal::BadChoice(..))
    ));
}

#[test]
fn a_creature_with_two_shields_bashes() {
    let mut w = priest();
    let kobold = kobold(&mut w, 1, 10_000);
    let content = w.content().clone();
    let object = shield(&w);
    let k = w.state.actors.get_mut(&kobold).expect("the kobold");
    k.equipment = Equipment::default();
    for _ in 0..2 {
        k.inventory.push(crate::object::Stack::new(object, 1));
        let item = k.inventory.len() - 1;
        let slot = equipment::free_slot(&content, &k.equipment, object).expect("a hand");
        k.equipment
            .put(&equipment::slots_taken(&content, object, slot), item);
    }
    let mut events = Vec::new();
    w.attack(kobold, w.player_id(), AttackKind::Melee, &mut events);
    let bash = (events.iter()).any(|e| {
        matches!(e, Event::Attacked { attacker, with: Some(o), .. } if *attacker == kobold && *o == object)
    });
    assert!(bash, "{events:?}");
}
