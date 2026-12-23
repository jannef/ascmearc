//! The purse table (`data/purses.toml`): the refusals, and a row's purse
//! resolved (its own, the chest band's coins, or the caller's data).

use crate::content::Purses;
use crate::content::table::tests::refused_rules;
use crate::wealth::{Coins, Purse, Source};

#[test]
fn a_row_resolves_to_its_own_the_bands_coins_or_the_callers_data() {
    let content = crate::test_support::builtin();
    let purses = content.purses();
    // A vault cell's coins are a chest's of its level.
    for level in [1, 9, 30] {
        let band = content.chests().band_of(level).expect("a band");
        let cell = purses.purse(&content, Source::VaultCell, level, None);
        assert_eq!(cell.coins, band.loot.purse.coins, "level {level}");
    }
    // A row that defers takes the caller's purse, none without one.
    let given = Purse {
        coins: Some(Coins {
            chance: 100,
            heaps: crate::dice::Dice::fixed(1),
            dice: crate::dice::Dice::fixed(7),
            each: 1,
        }),
        gems: None,
    };
    assert_eq!(
        purses.purse(&content, Source::Quarrel, 1, Some(&given)),
        given
    );
    assert_eq!(
        purses.purse(&content, Source::Floor, 1, None),
        Purse::default()
    );
}

#[test]
fn a_missing_row_an_unknown_row_and_a_wrong_purse_are_refused() {
    let den = "den = { purse = \"room\", finder = true }\n";
    let gems = "gems = { chance = 5 } }, finder";
    refused_rules::<Purses>(&[
        (den, "", "`source.den`: the row is missing"),
        (
            den,
            &format!("{den}mimic = {{ purse = {{}}, finder = true }}\n"),
            "`source.mimic`: no such source",
        ),
        (
            "chest = { purse = \"band\"",
            "chest = { purse = {}",
            "its purse is given by its `band`",
        ),
        (
            "drop = { purse = { gems = { chance = 5 } }",
            "drop = { purse = \"band\"",
            "a purse, not \"band\"",
        ),
        (
            "coins = \"band\"",
            "coins = \"room\"",
            "coins or \"band\", not \"room\"",
        ),
        (gems, "gems = { chance = 150 } }, finder", "at most 100"),
    ]);
}
