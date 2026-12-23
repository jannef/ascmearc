//! Forms as the loader reads them (`content/form.rs`).

use super::{Content, ContentFiles};

#[test]
fn loader_refuses_stairs_in_form_blocks() {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/status/990-bear_form.toml",
        "[[status]]\nid = \"bear_form\"\nname = \"Bear-shaped\"\nmax = 1\neases = 60\n\
         form = \"bear\"\nblocks = [\"stairs\"]\n",
    );
    let err = Content::load(&files).expect_err("a form that blocks the stairs");
    assert!(
        err.message.contains("never blocks `stairs`"),
        "{}",
        err.message
    );
}
