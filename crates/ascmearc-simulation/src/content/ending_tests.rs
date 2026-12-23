//! The ending rows' load checks (`ending.rs`).

use super::parsed::Parsed;
use super::table::tests::in_builtin;
use super::*;
use crate::test_support::{builtin, refused_by, refused_files};

const PATH: &str = "campaigns/showcase/data/endings/zz_test.toml";

/// A row on the showcase quarry's cart road, with `extra` lines.
fn row(id: &str, rank: u32, extra: &str) -> String {
    format!(
        "[[ending]]\nid = \"{id}\"\nrank = {rank}\noutcome = \"loss\"\nlevel = \"quarry\"\n\
         at = \"the cart road\"\ntitle = \"T\"\nask = \"A?\"\nrecord = \"R.\"\n{extra}\n"
    )
}

/// The rows of `text`, a file of endings at `path` read alone.
fn read_at(path: &str, text: &str) -> Result<Table<EndingDef>, ContentError> {
    in_builtin(|| {
        let file = Parsed::new(path, text)?;
        let mut endings = Table::default();
        endings.name_rows([&file], "ending")?;
        Ok(ending::parse(vec![file], endings, &builtin())?.0)
    })
}

#[test]
fn a_rows_conditions_are_read() {
    let text = [
        row("sure", 9, ""),
        row(
            "lives",
            5,
            "carries = \"unique:stonebiter\"\nlives = [\"quarrel_maker\"]",
        ),
        row("slain", 6, "slain = [\"quarrel_maker\"]"),
    ];
    let endings = read_at(PATH, &text.concat()).expect("valid");
    let [_, lives, slain] = &endings[..] else {
        panic!("three rows");
    };
    assert_eq!(lives.carries.as_deref(), Some("stonebiter"));
    assert_eq!((lives.lives.len(), slain.slain.len()), (1, 1));
}

#[test]
fn bad_endings_are_refused() {
    let one = |extra: &str| row("x", 1, extra);
    let edited = |from: &str, to: &str| {
        let text = one("");
        assert!(text.contains(from), "{from}");
        text.replace(from, to)
    };
    refused_by(
        |text| read_at(PATH, text),
        &[
            // The place exists, once.
            (
                edited("\"quarry\"", "\"no_such_level\""),
                "no hand-made level of the campaign",
            ),
            (
                edited("the cart road", "the moon"),
                "has 0 places named `the moon`",
            ),
            // The conditions name uniques.
            (one("carries = \"unique:no_such\""), "names no unique item"),
            (one("carries = \"dagger\""), "names no unique item"),
            (
                one("slain = [\"rat\"]"),
                "`slain`: `rat` is no unique creature type",
            ),
            (
                one("lives = [\"no_such\"]"),
                "`lives`: `no_such` is no unique creature",
            ),
            // The lowest row at a place has no condition: leaving might strand the run.
            (
                one("") + &row("y", 0, "slain = [\"quarrel_maker\"]"),
                "ending `y`: the lowest-ranked row",
            ),
            (one("").repeat(2), "duplicate ending id `x`"),
            (row("Bad Id", 1, ""), "ending `Bad Id`"),
            (edited("\"A?\"", "\" \""), "`ask` is empty"),
            (one("coda = \"\""), "`coda` is empty"),
        ],
    );
    let loose = read_at("data/endings/loose.toml", &one("")).expect_err("refused");
    assert!(
        loose.message.contains("an ending is a campaign's"),
        "{loose}"
    );
}

/// The showcase's errand words its objective by no motive, so no row there may.
#[test]
fn an_endings_motives_are_its_errands() {
    let text = row("motived", 1, "[ending.motives]\nhired = \"H?\"");
    refused_files(&[(PATH, text, "`motives.hired`: the errand has no such motive")]);
}
