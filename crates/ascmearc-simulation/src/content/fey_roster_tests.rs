//! A type's `factions`: which it counts as, and what is refused when content loads.

use crate::test_support::{refused_files, scene};

const PATH: &str = "data/creatures/zz_test_fey.toml";

/// The creature `id`, with `line`.
fn fey(id: &str, line: &str) -> String {
    format!(
        "[[creature]]\nid = \"{id}\"\nname = \"test fey\"\nglyph = \"f\"\nfg = \"#ffffff\"\n\
         weight = 1000\n{line}\n"
    )
}

/// It counts as its heaviest, an even one as the first by id.
#[test]
fn a_type_of_two_factions_counts_as_its_heaviest() {
    let types = fey("zz_even", "factions = { unseelie = 50, seelie = 50 }")
        + &fey("zz_uneven", "factions = { seelie = 40, unseelie = 60 }");
    let content = scene("").file(PATH, &types).content();
    let faction = |id: &str| {
        let def = content.creature(content.creature_id(id).expect(id));
        &*content.factions().def(def.faction.expect("one")).id
    };
    assert_eq!(faction("zz_even"), "seelie");
    assert_eq!(faction("zz_uneven"), "unseelie");
}

#[test]
fn factions_are_checked_when_content_loads() {
    refused_files(&[
        (
            PATH,
            fey("zz", "factions = { seelie = 50, elves = 50 }"),
            "unknown faction `elves`",
        ),
        (
            PATH,
            fey("zz", "factions = { seelie = 0, unseelie = 50 }"),
            "weighs 0",
        ),
        (
            PATH,
            fey(
                "zz",
                "faction = \"seelie\"\nfactions = { seelie = 50, unseelie = 50 }",
            ),
            "replaces `faction`",
        ),
    ]);
}
