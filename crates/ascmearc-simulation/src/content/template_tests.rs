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
    ]);
}
