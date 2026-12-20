//! What the loader refuses of a quarrel's quest data (#1785, `quarrel.rs`), on the showcase's
//! test quarrel (`campaigns/showcase/data/quests/quarrel.toml`), and what it reads.

#[test]
fn the_test_quarrel_loads_with_its_takers_sides_parting_and_hoard() {
    let content = crate::test_support::builtin();
    let def = content.quest(content.quest_id("quarrel").expect("it"));
    let q = &def.quarrel;
    let takers: Vec<&str> = q.takers.iter().map(|t| t.npc.as_str()).collect();
    let wizards: Vec<&str> = q.wizards().collect();
    assert_eq!(wizards, takers);
    assert!(q.parting.is_some() && q.hoard.is_some());
    assert_eq!(q.feud, content.factions().id("feuding_wizards"));
    assert_eq!(def.texts.done, "", "each taker says their own");
}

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
        // The giver among the takers, a side among the takers.
        (
            "[[quest.taker]]\nnpc = \"scholar\"\ndone = \"Two of us, and I am still talking. The grammar, as promised.\"\nreward = { gold = 10, xp = 100, skills = { spellcraft = { start = \"1d4\", marks = 100 }, decipher_script = { start = \"1d4\", marks = 100 } } }\n",
            "",
            "the giver is one of the takers",
        ),
    ];
    crate::test_support::refused(&rows.map(|(from, to, said)| ("quests", from, to, said)));
}
