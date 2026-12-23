//! The purse table (`data/purses.toml`): the shipped rows, the refusals, and a row's purse
//! resolved (its own, the chest band's coins, or the caller's data).

use crate::wealth::{Coins, Purse, Source};

#[test]
fn the_shipped_table_has_a_row_for_every_source() {
    let content = crate::test_support::builtin();
    let purses = content.purses();
    for source in Source::ALL {
        let row = purses.row(source);
        assert_eq!(row.purse.is_none(), source.given().is_some(), "{source:?}");
        assert_eq!(row.finder, source != Source::Quarrel, "{source:?}");
    }
}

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
    crate::test_support::refused(&[
        ("purses", den, "", "`source.den`: the row is missing"),
        (
            "purses",
            den,
            &format!("{den}mimic = {{ purse = {{}}, finder = true }}\n"),
            "`source.mimic`: no such source",
        ),
        (
            "purses",
            "chest = { purse = \"band\"",
            "chest = { purse = {}",
            "its purse is given by its `band`",
        ),
        (
            "purses",
            "drop = { purse = { gems = { chance = 5 } }",
            "drop = { purse = \"band\"",
            "a purse, not \"band\"",
        ),
        (
            "purses",
            "coins = \"band\"",
            "coins = \"room\"",
            "coins or \"band\", not \"room\"",
        ),
        (
            "purses",
            gems,
            "gems = { chance = 150 } }, finder",
            "at most 100",
        ),
    ]);
}
