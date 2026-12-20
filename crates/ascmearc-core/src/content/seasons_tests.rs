//! A plant's year in data (`[terrain.seasons]`, `content/load_world.rs`): a phase named by a
//! terrain's id, or given as the fields it changes on the plant (#3599).

use super::{Content, ContentFiles};
use crate::leaves::Phase;

/// A herb whose winter is written as its own fields over the herb's, and whose spring names
/// that winter's terrain by id.
const HERB: &str = r##"
[[terrain]]
id = "herb"
form = "ground"
plants = true
name = "herb"
glyph = "*"
snow_hides = 5
fg = "#20c020"
bg = "#103010"
step_noise = 70

[terrain.seasons]
bare = { id = "dead_herb", name = "dead herb", glyph = ",", fg = "#806040" }
buds = "dead_herb"
mouse_ear = "herb"
fresh = "herb"
summer = "herb"
ruska = "herb"
thinning = "dead_herb"

[terrain.burn]
burns = 24
catch = { clear = 12, overcast = 16, rain = 60, heavy_rain = 180 }
leaves = "scorched_earth"
burning = "burning_grass"
"##;

fn with_herb(text: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("data/terrain/991-herb.toml", text);
    files
}

#[test]
fn a_phase_given_as_fields_is_the_plant_with_those_changed() {
    let content = Content::load(&with_herb(HERB)).expect("valid");
    let herb = content.terrain_id("herb").expect("the herb");
    let dead = content
        .terrain_id("dead_herb")
        .expect("its winter, made from its fields");
    let (h, d) = (content.terrain(herb), content.terrain(dead));
    assert_eq!(
        (d.name.as_str(), d.glyph, d.fg),
        ("dead herb", ',', "#806040".parse().unwrap())
    );
    // The rest is the herb's.
    assert_eq!(
        (d.bg, d.plants, d.snow_hides, d.step_noise, d.walkable),
        (h.bg, h.plants, h.snow_hides, h.step_noise, h.walkable)
    );
    assert_eq!(d.burn.map(|b| b.burning), h.burn.map(|b| b.burning));
    let year = d.leaves.clone().expect("in the herb's year");
    assert_eq!(year.own, herb);
    assert_eq!(year.look(Phase::Bare), dead);
    assert_eq!(year.look(Phase::Buds), dead);
    assert_eq!(year.look(Phase::Summer), herb);
}

#[test]
fn a_phase_given_as_fields_needs_an_id_and_no_year_of_its_own() {
    let no_id = HERB.replace("{ id = \"dead_herb\", ", "{ ");
    let err = Content::load(&with_herb(&no_id))
        .expect_err("refused")
        .to_string();
    assert!(err.contains("`bare`") && err.contains("id"), "{err}");
    let nested = HERB.replace(
        "glyph = \",\", fg",
        "glyph = \",\", seasons = { bare = \"herb\" }, fg",
    );
    let err = Content::load(&with_herb(&nested))
        .expect_err("refused")
        .to_string();
    assert!(err.contains("`bare`") && err.contains("seasons"), "{err}");
}
