//! The ending rows' load checks (`ending.rs`).

use super::{Content, ContentFiles};

/// A row on the showcase quarry's cart road, with `extra` lines.
fn row(id: &str, rank: u32, extra: &str) -> String {
    format!(
        "[[ending]]\nid = \"{id}\"\nrank = {rank}\noutcome = \"loss\"\nlevel = \"quarry\"\n\
         at = \"the cart road\"\ntitle = \"T\"\nask = \"A?\"\nrecord = \"R.\"\n{extra}\n"
    )
}

/// The built-in content with `text` as another file of the showcase's endings, at `path`
/// under the campaign (or the whole path when it starts with `data/`).
fn load_at(path: &str, text: &str) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    let path = match path.starts_with("data/") {
        true => path.to_string(),
        false => format!("campaigns/showcase/data/endings/{path}"),
    };
    files.insert(&path, text);
    Content::load(&files).map_err(|e| e.to_string())
}

fn load(text: &str) -> Result<Content, String> {
    load_at("zz_test.toml", text)
}

fn fails(text: &str, says: &str) {
    let err = load(text).expect_err("refused");
    assert!(err.contains(says), "{err}");
}

#[test]
fn the_showcase_rows_load() {
    let content = load("").expect("valid");
    let ids: Vec<&str> = content.endings().iter().map(|e| e.id.as_str()).collect();
    // The Ascmearc's three over Beorggeat (#2715), then the showcase's two.
    assert_eq!(
        ids,
        [
            "the_road_home",
            "the_ring_in_exile",
            "over_beorggeat",
            "the_cart_road",
            "stonebiters_road"
        ]
    );
    let road = content.ending("stonebiters_road").expect("a row");
    assert_eq!(road.carries.as_deref(), Some("stonebiter"));
    assert_eq!(
        (road.level.as_str(), road.pos),
        ("quarry", crate::geom::Pos::new(3, 8))
    );
}

#[test]
fn a_row_on_more_rows_loads() {
    let text = row(
        "lives",
        5,
        "carries = \"unique:stonebiter\"\nlives = [\"quarrel_maker\"]",
    ) + &row("slain", 6, "slain = [\"quarrel_maker\"]");
    let content = load(&text).expect("valid");
    assert_eq!(content.ending("slain").map(|e| e.slain.len()), Some(1));
}

#[test]
fn the_place_must_exist_once() {
    fails(
        &row("x", 1, "").replace("\"quarry\"", "\"no_such_level\""),
        "no hand-made level of the campaign",
    );
    fails(
        &row("x", 1, "").replace("the cart road", "the moon"),
        "has 0 places named `the moon`",
    );
}

#[test]
fn conditions_name_uniques() {
    fails(
        &row("x", 1, "carries = \"unique:no_such\""),
        "names no unique item",
    );
    fails(&row("x", 1, "carries = \"dagger\""), "names no unique item");
    fails(
        &row("x", 1, "slain = [\"rat\"]"),
        "`slain`: `rat` is no unique creature type",
    );
    fails(
        &row("x", 1, "lives = [\"no_such\"]"),
        "`lives`: `no_such` is no unique creature",
    );
}

#[test]
fn the_lowest_row_at_a_place_has_no_condition() {
    // A row below the showcase's sure one, with a condition: leaving might strand the run.
    let text = row("x", 0, "") + &row("y", 0, "slain = [\"quarrel_maker\"]");
    fails(&text, "ending `y`: the lowest-ranked row");
}

#[test]
fn ids_shapes_texts_and_campaigns_are_checked() {
    fails(
        &row("the_cart_road", 1, ""),
        "duplicate ending id `the_cart_road`",
    );
    fails(&row("Bad Id", 1, ""), "ending `Bad Id`");
    fails(
        &row("x", 1, "").replace("\"A?\"", "\" \""),
        "`ask` is empty",
    );
    fails(&row("x", 1, "coda = \"\""), "`coda` is empty");
    fails(
        &row("x", 1, "").replace("outcome = \"loss\"", ""),
        "outcome",
    );
    let err = load_at("data/endings/loose.toml", &row("x", 1, "")).expect_err("refused");
    assert!(err.contains("an ending is a campaign's"), "{err}");
}

#[test]
fn an_endings_motives_are_its_errands() {
    // The showcase's errand words its objective by no motive, so no row there may.
    let text = row("motived", 1, "[ending.motives]\nhired = \"H?\"");
    fails(&text, "`motives.hired`: the errand has no such motive");
}
