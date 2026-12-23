//! What the loader refuses of a quarrel's quest data (`quarrel.rs`), on the showcase's
//! test quarrel.

use super::quest;
use super::table::tests::{read_table, refused_edits};

const PATH: &str = "campaigns/showcase/data/quests/quarrel.toml";

#[test]
fn the_loader_refuses_a_quarrel_that_does_not_fit() {
    let giver = "[[quest.taker]]\nnpc = \"scholar\"";
    let taker = |npc: &str| format!("[[quest.taker]]\nnpc = \"{npc}\"");
    let feud = "feud = \"feuding_wizards\"";
    let rows = [
        // Takers pay: the quest pays nothing of its own.
        (
            "what = \"wizards\"",
            "what = \"wizards\"\nreward = { gold = 1 }",
            "no `reward` or `done`",
        ),
        (
            "type = \"kill\"\ntarget = \"trait:tower_wizard\"\ncount = 2\nwhat = \"wizards\"",
            "type = \"reach\"\ntarget = \"quarrel_star\"",
            "only a kill quest has takers",
        ),
        (giver, &taker("hermit"), "no unique character"),
        (giver, &taker("nobody"), "no one who talks"),
        (
            "[[quest.side]]\nnpc = \"maker\"",
            "[[quest.side]]\nnpc = \"scholar\"",
            "is the giver",
        ),
        ("feud = \"feuding_wizards\"\n", "", "need `feud`"),
        (feud, "feud = \"nobody\"", "unknown faction `nobody`"),
        (
            "giver = \"scholar\"",
            "giver = \"wulfrun\"",
            "the giver is one of the takers",
        ),
    ];
    refused_edits(
        PATH,
        |text| read_table(text, |files, content| quest::parse(files, content)),
        &rows,
    );
}
