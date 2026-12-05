//! A shield's `bulk` (#2834, `docs/design/attack-speed.md` §8): every shield has one, 0 to 50,
//! and nothing else does.

use super::{Content, ContentFiles};

#[test]
fn a_shield_without_bulk_is_refused() {
    let mut files = ContentFiles::builtin();
    files.replace_in_table("objects", "bulk = 10\n", "");
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(
        err.contains("object `tower_shield`: a shield (`kind`) needs its `bulk`"),
        "{err}"
    );
}

#[test]
fn bulk_on_what_is_no_shield_is_refused() {
    let mut files = ContentFiles::builtin();
    files.replace_in_table(
        "objects",
        "attack_cost = 700\n",
        "attack_cost = 700\nbulk = 1\n",
    );
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(
        err.contains("object `dagger`: `bulk` is for shields"),
        "{err}"
    );
}

#[test]
fn a_bulk_over_50_is_refused() {
    let mut files = ContentFiles::builtin();
    files.replace_in_table("objects", "bulk = 10\n", "bulk = 51\n");
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(
        err.contains("object `tower_shield`: `bulk = 51` must be 0 to 50"),
        "{err}"
    );
}
