//! Bear shape: the druid's level-1 spell, a form they take
//! themselves, and *Resume your shape*, which ends it at will.

use crate::ability::{Ability, Unavailable};
use crate::test_support::{kobold_at, no_miscasts, showcase_caster, spell_id};
use crate::world::*;

/// A level-1 druid (the casters' tests' own: no miscasts, mana enough).
fn druid() -> World {
    showcase_caster(no_miscasts(), "druid")
}

fn bear(w: &World) -> crate::content::CreatureId {
    w.content().creature_id("bear").expect("a bear")
}

fn has(w: &World, ability: Ability) -> bool {
    (w.perception().abilities().into_iter()).any(|a| a.ability == ability)
}

#[test]
fn bear_shape_gives_the_bear_body() {
    let mut w = druid();
    w.apply(&Action::Cast("bear_shape".into(), None));
    assert_eq!(w.state.player().creature, bear(&w));
}

#[test]
fn resume_shape_ends_bear_shape() {
    let mut w = druid();
    let own = w.state.player().creature;
    w.apply(&Action::Cast("bear_shape".into(), None));
    w.apply(&Action::Resume);
    assert_eq!(w.state.player().creature, own);
}

#[test]
fn a_shape_forced_on_you_cannot_be_resumed_at_will() {
    let mut w = druid();
    let foe = kobold_at(&mut w, (3, 0), 10);
    let (player, shaped) = (
        w.state.player,
        w.content().status_id("bear_shaped").expect("it"),
    );
    w.afflict(player, shaped, 1, Some(foe), &mut Vec::new());
    w.look_round();
    assert!(!has(&w, Ability::Resume));
}

#[test]
fn a_bear_sees_its_spells_greyed_as_a_bear() {
    let mut w = druid();
    w.apply(&Action::Cast("bear_shape".into(), None));
    let spark = (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(spell_id("spark")))
        .map(|a| a.unavailable);
    assert_eq!(spark, Some(Some(Unavailable::InBody(bear(&w)))));
}

/// A beast's body may pray (`data/rules/polymorph.toml` blocks no `pray`): the menu greys it no
/// more than the rules refuse it, though a prayer is priced as a cast.
#[test]
fn a_bear_may_pray() {
    let mut w = druid();
    crate::test_support::profess(&mut w, "mynster");
    w.apply(&Action::Cast("bear_shape".into(), None));
    let pray = (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Pray)
        .map(|a| a.unavailable);
    assert_eq!(pray, Some(None));
}
