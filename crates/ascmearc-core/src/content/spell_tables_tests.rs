//! The tables of the spells #1269 ranked, then of abjuration, enchantment, and restoration
//! (#3018 sorted them into D&D 3.5's schools since; the groups below are #1269's): every point
//! from 2 to 10 (values 20 to 100, #3359) adds something, no degree the table adds is lost to its
//! status's most for a caster at the base severity, and value 100 gains what each spell's role
//! wants (a roll on a heal or a damage spell, reach on an aimed one, a longer stay on a call).

use super::{Content, SpellData};
use crate::test_support::CONTENT;

/// The value the tables level at.
const TOP: u8 = 100;

const SPELLS: [&str; 21] = [
    // Abjuration.
    "blessing",
    "fire_cloak",
    "glamour",
    "rebuke",
    "silence",
    "unbinding",
    // Enchantment.
    "beguile",
    "bind",
    "call_of_the_forest",
    "call_of_the_wild",
    "call_the_elements",
    "evil_eye",
    "fear",
    "mesmerise",
    "sleep",
    "slumber",
    // Restoration.
    "benison",
    "cure_wounds",
    "mend",
    "remove_disease",
    "renewal",
];

fn spell<'a>(content: &'a Content, id: &str) -> &'a SpellData {
    content.spell(content.spell_id(id).unwrap_or_else(|| panic!("{id}")))
}

#[test]
fn every_point_from_two_to_ten_adds_something() {
    for id in SPELLS {
        let points: Vec<u8> = spell(&CONTENT, id)
            .ranks
            .steps()
            .iter()
            .map(|(r, _)| *r)
            .collect();
        assert_eq!(points, (2..=10).collect::<Vec<_>>(), "{id}");
    }
}

#[test]
fn no_degree_the_table_adds_is_lost_to_the_status_most() {
    for id in SPELLS {
        let data = spell(&CONTENT, id);
        let Some((status, base)) = data.effect.laid() else {
            continue;
        };
        let most = content.status(status).max;
        let added = data.ranks.at_value(TOP).degrees;
        let at_ten = i32::from(base) + added;
        assert!(at_ten <= i32::from(most), "{id}: {at_ten} > {most}");
    }
}

#[test]
fn value_100_gains_what_the_spell_is_for_and_is_never_free() {
    for id in SPELLS {
        let data = spell(&CONTENT, id);
        let ten = data.ranks.at_value(TOP);
        // Cheaper and quicker, never by more than half the mana or 60 percent of the time.
        assert!((-50..=-10).contains(&ten.cost), "{id}: cost {}", ten.cost);
        assert!((-60..=-20).contains(&ten.time), "{id}: time {}", ten.time);
        if data.effect.heal.is_some() {
            assert!(ten.bonus == 3 && ten.dice == 1 && ten.reroll == 1, "{id}");
        }
        if data.effect.summon.is_some() || data.effect.charm.is_some() {
            assert!(ten.degrees >= 8, "{id}: a call or charm stays longer");
        }
    }
    // The aimed ones reach farther; Rebuke burns harder.
    for id in [
        "beguile",
        "bind",
        "evil_eye",
        "fear",
        "mesmerise",
        "silence",
        "sleep",
    ] {
        assert_eq!(spell(&CONTENT, id).ranks.at_value(TOP).cells, 3, "{id}");
    }
    let rebuke = spell(&CONTENT, "rebuke").ranks.at_value(TOP);
    assert_eq!((rebuke.bonus, rebuke.dice, rebuke.reroll), (2, 1, 1));
    assert_eq!((rebuke.cells, rebuke.radius_cells), (2, 1));
}
