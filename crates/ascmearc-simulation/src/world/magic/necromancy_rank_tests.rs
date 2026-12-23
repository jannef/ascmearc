//! The tables of the necromancy and divination spells:
//! every spell of the part has an entry for each point from 2 to 10 (values 20 to 100), and a
//! deep value reaches the caster's own cast: Charnel burst's corpse tears two cells round from
//! value 70, Identify costs two fifths less and takes half the time at value 100.

use super::learn_tests::kitted;
use crate::test_support::spell_id;
use crate::world::*;

const PART: [&str; 14] = [
    "blight",
    "cause_wounds",
    "charnel_burst",
    "flay",
    "grave_breath",
    "grave_feast",
    "grave_spear",
    "hex_of_weakness",
    "identify",
    "leech",
    "reek",
    "rouse_the_dead",
    "see_invisible",
    "sense_the_quick",
];

#[test]
fn every_spell_of_the_part_gains_at_every_point() {
    let w = kitted("witch");
    for name in PART {
        let spell = w.content.spell(spell_id(name));
        let points: Vec<u8> = spell.ranks.steps().iter().map(|(r, _)| *r).collect();
        assert_eq!(points, (2..=10).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn charnel_burst_widens_at_value_seventy() {
    let content = kitted("witch").content().clone();
    let burst = content.spell(spell_id("charnel_burst"));
    let at = |value: u8| {
        let mut w = kitted("witch");
        let known = crate::skills::Trained::at(value);
        w.player_mut()
            .spells
            .insert(spell_id("charnel_burst"), known);
        w
    };
    let radius = |w: &World| w.state.player().spell_reach(&content, burst).radius;
    assert_eq!(radius(&at(10)), Some(1));
    assert_eq!(radius(&at(69)), Some(1), "a whole cell only");
    assert_eq!(radius(&at(70)), Some(2));
    // Value 100: +4 on the roll, a die more, 2s and 1s rolled again.
    let deep = at(100);
    let mods = deep.state.player().value_mods(&content, burst);
    assert_eq!((mods.bonus, mods.dice, mods.reroll), (4, 1, 2));
}

#[test]
fn identify_grows_cheaper_and_quicker() {
    let content = kitted("witch").content().clone();
    let identify = content.spell(spell_id("identify"));
    let at = |value: u8| {
        let mut w = kitted("witch");
        let known = crate::skills::Trained::at(value);
        w.player_mut().spells.insert(spell_id("identify"), known);
        w
    };
    let mods = at(100).state.player().value_mods(&content, identify);
    assert_eq!((mods.cost, mods.time), (-40, -50));
    let base = |w: &World| w.state.player().spell_base(&content, identify).asked;
    assert!(base(&at(100)) < base(&at(10)));
}
