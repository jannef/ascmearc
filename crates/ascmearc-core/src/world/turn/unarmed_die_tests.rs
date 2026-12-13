//! The bare-hand die (#3011, `docs/design/martial-arts.md` §3): bare hands and kicks roll one die
//! whose sides grow with the Unarmed value (the skill's `die` curve), Clawed's `unarmed_die` a
//! floor under it, and a `kick_die` (Mighty kick) the bigger of the two, its bonus on top when
//! the bare hands' die is at least as big.

use crate::character::CharacterSpec;
use crate::content::Role;
use crate::dice::Dice;
use crate::test_support::CONTENT;
use crate::weapon_skills::Trained;
use crate::world::*;

/// A human warrior with nothing in hand, no talents, and Unarmed at `value`.
fn bare(value: u16) -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(CONTENT.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.weapon_skills = Default::default();
    me.edit(&content).rare().talents = Default::default();
    me.weapon_skills.set(
        unarmed(),
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    );
    w
}

fn unarmed() -> crate::content::WeaponSkillId {
    (CONTENT.weapon_skills().of_role(Role::Unarmed)).expect("a skill of bare hands")
}

/// The sides of the Unarmed curve's die at `value`.
fn curve_die(value: u16) -> u32 {
    u32::from(CONTENT.weapon_skills().benefit(unarmed(), value).die)
}

fn fists(w: &World) -> String {
    w.state.player().melee(&CONTENT).damage.to_string()
}

fn kick(w: &World) -> String {
    w.state.player().kick(&CONTENT).damage.to_string()
}

fn one_die(sides: u32) -> String {
    Dice::of(1, sides).to_string()
}

#[test]
fn bare_hands_roll_the_unarmed_curves_die() {
    assert_eq!(fists(&bare(45)), one_die(curve_die(45)));
}

#[test]
fn a_kick_rolls_the_unarmed_curves_die() {
    assert_eq!(kick(&bare(45)), one_die(curve_die(45)));
}

/// Mighty kick's die and bonus, as its effects give them.
fn mighty_kick(w: &mut World) -> (u32, i32) {
    w.player_takes("mighty_kick", None);
    let mods = w.state.player().talent_mods(&CONTENT);
    let offence = &mods.offence;
    (
        u32::from(offence.kick_die.expect("a kick die")),
        offence.kick_bonus,
    )
}

#[test]
fn a_kick_die_adds_its_bonus_over_an_equal_bare_hand_die() {
    let probe = &mut bare(0);
    let (sides, bonus) = mighty_kick(probe);
    let value = (0..=100)
        .find(|&v| curve_die(v) == sides)
        .expect("a value whose die equals Mighty kick's");
    let mut w = bare(value);
    mighty_kick(&mut w);
    assert_eq!(kick(&w), Dice::of(1, sides).plus(bonus).to_string());
}

#[test]
fn a_kick_die_bigger_than_the_bare_hands_rolls_without_its_bonus() {
    let mut w = bare(0);
    let (sides, _) = mighty_kick(&mut w);
    assert!(
        sides > curve_die(0),
        "the premise: Mighty kick's die is bigger"
    );
    assert_eq!(kick(&w), one_die(sides));
}

/// The player grows claws (the dev action).
fn clawed(w: &mut World) -> u32 {
    w.apply(&crate::action::Action::Profane("clawed".into()));
    let sides = w.state.player().talent_mods(&CONTENT).offence.unarmed_die;
    u32::from(sides.expect("Clawed's die"))
}

#[test]
fn clawed_raises_a_smaller_bare_hand_die() {
    let mut w = bare(0);
    let claws = clawed(&mut w);
    assert!(claws > curve_die(0), "the premise: the claws are bigger");
    assert_eq!(fists(&w), one_die(claws));
}

#[test]
fn a_bigger_bare_hand_die_than_clawed_counts() {
    let mut w = bare(100);
    let claws = clawed(&mut w);
    assert!(curve_die(100) > claws, "the premise: the curve is bigger");
    assert_eq!(fists(&w), one_die(curve_die(100)));
}
