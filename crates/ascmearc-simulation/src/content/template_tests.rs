//! The templates' loader (`content/template.rs`).

use crate::content::{Content, ContentFiles};

/// The built-in content with `text` as one more template file, or the loader's error.
fn load_template(text: &str) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    files.insert("data/templates/extra.toml", text);
    Content::load(&files).map_err(|e| e.to_string())
}

#[test]
fn excludes_are_made_symmetric() {
    let content = load_template(
        "[[template]]\nid = \"gilded\"\nname = \"Gilded\"\ndescription = \"Bright.\"\n\
         needs = []\nexcludes = [\"half_elf\"]\n",
    )
    .expect("loads");
    let book = content.talents();
    let (half_elf, gilded) = (book.id("half_elf").unwrap(), book.id("gilded").unwrap());
    let excludes = &content
        .templates()
        .template(half_elf)
        .expect("a template")
        .excludes;
    assert_eq!(excludes, &[gilded]);
}

#[test]
fn the_loader_refuses_a_replaced_template_without_undone() {
    let err = load_template(
        "[[template]]\nid = \"gilded\"\nname = \"Gilded\"\ndescription = \"Bright.\"\n\
         needs = []\nreplaces = [\"half_elf\"]\n",
    )
    .expect_err("refused");
    assert!(err.contains("which has no `undone` line"), "{err}");
}
