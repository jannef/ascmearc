//! The faiths (`content/faith.rs`): the loader refuses what does not hold together.

use crate::alignment::Alignment;
use crate::test_support::{refused, refused_files, scene};

/// A file of the faith `zz`, with `rest`.
const ZZ: &str = "data/faiths/999-zz.toml";

fn faith(rest: &str) -> String {
    format!("[[faith]]\nid = \"zz\"\nname = \"the Test\"\ndescription = \"\"\n{rest}\n")
}

#[test]
fn the_faiths_are_checked_when_content_loads() {
    let twice = faith("face = \"holy\"").replace("zz", "mynster");
    refused_files(&[
        (
            ZZ,
            faith("face = \"none\""),
            "a faith with no face answers nothing",
        ),
        (
            ZZ,
            faith("face = \"holy\"\nglow = \"no_such_light\""),
            "unknown light `no_such_light`",
        ),
        (ZZ, twice, "duplicate faith id `mynster`"),
        (
            ZZ,
            faith(
                "face = \"holy\"\ngifts = [{ standing = \"blessed\", talent = \"no_such_talent\" }]",
            ),
            "gift at `blessed`: no talent `no_such_talent`",
        ),
        (
            ZZ,
            faith("face = \"holy\"\ngifts = [{ standing = \"blessed\", talent = \"alert\" }]"),
            "gift at `blessed`: `alert` is no granted talent",
        ),
    ]);
}

/// A side of a faith's own overrides its face's; and a faith with no face loads that listens only
/// at altars, or answers nothing.
#[test]
fn a_faith_may_have_a_side_of_its_own_and_no_face() {
    let silent = faith("face = \"none\"\nanswers = false").replace("zz", "yy");
    let altars = faith("face = \"none\"\nlistens = \"altar\"").replace("zz", "xx");
    let own = faith("face = \"dark\"\nside = \"unaligned\"");
    let content = scene("")
        .file(ZZ, &[silent, altars, own].concat())
        .content();
    let zz = content.faith(content.faiths().id("zz").expect("zz"));
    assert_eq!(zz.side, Some(Alignment::Neutral));
}

#[test]
fn the_races_name_faiths() {
    let races = "data/races.toml";
    let faiths = "faiths = [\"glimmering\", \"howl\"]";
    refused(&[
        (
            races,
            "faith = \"spark\"\n",
            "",
            "race `dwarf`: a race professes a faith",
        ),
        (
            races,
            "faith = \"spark\"",
            "faith = \"lamp\"",
            "unknown faith `lamp`",
        ),
        (
            races,
            faiths,
            "faiths = [\"spark\", \"howl\"]",
            "race `dwarf`: `faiths` names its own `spark`",
        ),
        (
            races,
            faiths,
            "faiths = [\"glimmering\", \"glimmering\", \"howl\"]",
            "`glimmering` is listed twice",
        ),
    ]);
}
