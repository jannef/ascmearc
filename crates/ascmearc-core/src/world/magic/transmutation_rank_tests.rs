//! The transmutation spells' tables (#1268, #3359): every one has a table, a buff's or a hex's
//! degrees from its value are not lost to its status's max at the Presence that tops its
//! ladder, and the value cuts the mana and widens the reach as written.

use super::caster_tests::sp;
use super::spell_type_tests::{files, start};
use crate::content::{School, SpellData};
use crate::stats::{PerStat, Stat, Stats};
use crate::world::*;

const SPELLS: [&str; 12] = [
    "barkskin",
    "blink",
    "bramble",
    "brand",
    "cloudburst",
    "curse_of_sloth",
    "fume",
    "haste",
    "nightsight",
    "slick",
    "water_walking",
    "web",
];

/// A caster with Presence `presence`, every transmutation spell known at `value`.
fn caster(presence: u8, value: u8) -> World {
    let mut w = start(Arc::new(Content::load(&files()).expect("content")), 7);
    let mut stats = PerStat::splat(14);
    stats[Stat::Presence] = presence;
    w.edit_player().stats = Stats::new(stats, PerStat::splat(40));
    for spell in SPELLS {
        let known = crate::skills::Trained::at(value);
        w.player_mut().spells.insert(sp(spell), known);
    }
    w
}

fn data<'a>(w: &'a World, spell: &str) -> &'a SpellData {
    w.content().spell(sp(spell))
}

#[test]
fn every_transmutation_spell_has_a_point_to_100() {
    let w = caster(14, 10);
    let school = (w.content().spells().iter()).filter(|s| s.school == School::Transmutation);
    for spell in school {
        let steps: Vec<u8> = spell.ranks.steps().iter().map(|(r, _)| *r).collect();
        assert_eq!(steps, (2..=10).collect::<Vec<u8>>(), "{}", spell.id);
    }
}

#[test]
fn degrees_from_the_value_reach_past_the_old_max_of_three() {
    // Presence 18 tops the buffs' ladders at 3 degrees; value 100 adds 3 more, which the
    // statuses' max of 6 now holds (#1268).
    for spell in [
        "barkskin",
        "brand",
        "haste",
        "water_walking",
        "curse_of_sloth",
    ] {
        let low = caster(18, 10);
        let high = caster(18, 100);
        let me = |w: &World| w.state.player().spell_degrees(w.content(), data(w, spell));
        assert_eq!(me(&low), Some(3), "{spell} at value 10");
        assert_eq!(me(&high), Some(6), "{spell} at value 100");
        let (status, _) = data(&high, spell).effect.status.expect("a status");
        assert_eq!(
            high.content().status(status).max,
            6,
            "{spell}'s status holds 6"
        );
    }
    // Nightsight has no ladder: one degree (half an hour), four at value 100.
    let me = |w: &World| (w.state.player()).spell_degrees(w.content(), data(w, "nightsight"));
    assert_eq!(me(&caster(18, 10)), Some(1));
    assert_eq!(me(&caster(18, 100)), Some(4));
}

#[test]
fn the_value_cuts_the_mana_and_widens_the_reach() {
    let low = caster(14, 10);
    let high = caster(14, 100);
    let cost = |w: &World, spell: &str| w.state.player().spell_cost(w.content(), data(w, spell));
    // The floor's 4 a half off, Haste's 11 by 35 %, Cloudburst's 20 by half.
    assert_eq!((cost(&low, "barkskin"), cost(&high, "barkskin")), (4, 2));
    assert_eq!((cost(&low, "haste"), cost(&high, "haste")), (11, 7));
    assert_eq!(
        (cost(&low, "cloudburst"), cost(&high, "cloudburst")),
        (20, 10)
    );
    let reach = |w: &World, spell: &str| w.state.player().spell_reach(w.content(), data(w, spell));
    let (a, b) = (reach(&low, "slick"), reach(&high, "slick"));
    assert_eq!((a.range, a.radius), (Some(9), Some(1)));
    assert_eq!((b.range, b.radius), (Some(12), Some(2)));
    let (a, b) = (reach(&low, "web"), reach(&high, "web"));
    assert_eq!((a.range, a.radius), (Some(9), Some(1)));
    assert_eq!((b.range, b.radius), (Some(12), Some(2)));
}
