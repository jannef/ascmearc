//! The templates' loader (`content/template.rs`).

#[test]
fn the_loader_refuses_templates_that_leave_a_rule_unsaid() {
    let head = "[[template]]\nid = \"gilded\"\nname = \"Gilded\"\ndescription = \"Bright.\"\n\
                needs = []\n";
    let file = "data/templates/zz_extra.toml";
    crate::test_support::refused_files(&[
        (
            file,
            format!("{head}layer = \"blood\"\nreplaces = [\"half_elf\"]\n"),
            "which has no `undone` line",
        ),
        (
            file,
            format!(
                "{head}layer = \"undeath\"\n[template.creature]\nname = \"{{}}\"\n\
                 raised_from = \"bones\"\n"
            ),
            "`skeleton` rises from the same remains",
        ),
        (
            file,
            format!("{head}layer = \"calling\"\n[template.creature]\nname = \"{{}}\"\nlevels = 1\n"),
            "a `calling` has a `class` and `levels`",
        ),
        (
            file,
            format!(
                "{head}layer = \"calling\"\n[template.creature]\nname = \"{{}}\"\nlevels = 1\n\
                 class = \"warrior\"\n"
            ),
            "no calling `warrior`",
        ),
        (
            "data/callings/zz_extra.toml",
            "[[class]]\nid = \"idler\"\nname = \"Idler\"\ndescription = \"Idles.\"\nkit = [\"dagger\"]\n"
                .to_string(),
            "`kit` is a player's class's",
        ),
        (
            "data/callings/zz_extra.toml",
            "[[class]]\nid = \"idler\"\nname = \"Idler\"\ndescription = \"Idles.\"\npractises = [\"naps\"]\n"
                .to_string(),
            "practises: no skill `naps`",
        ),
    ]);
}
