//! The loader's whole-set checks: every file read, the ids the engine names, and
//! `gear_condition.toml`'s keys, on the built-in set with one file changed.

use super::{Content, ContentFiles, is_content_file};
use crate::test_support::{builtin, refused};

fn load_err(files: &ContentFiles) -> String {
    Content::load(files).expect_err("refused").to_string()
}

#[test]
fn a_file_no_loader_reads_is_refused() {
    let mut files = ContentFiles::builtin();
    files.insert("data/feints.toml", "difficulty = 12\n");
    let err = load_err(&files);
    assert!(
        err.starts_with("data/feints.toml: no loader reads"),
        "{err}"
    );

    let mut files = ContentFiles::builtin();
    files.insert("data/town/cheapside.toml", "");
    assert!(load_err(&files).starts_with("data/town/cheapside.toml"));

    // Comments for the authors are never read, anywhere.
    let mut files = ContentFiles::builtin();
    files.insert("data/town/README.toml", "# notes\n");
    Content::load(&files).expect("a README is no content");
}

#[test]
fn the_sounds_the_music_and_the_looks_are_the_clients() {
    // Broken ones load here, and saves stay valid: the client reads and refuses them.
    let mut files = ContentFiles::builtin();
    files.insert("data/sounds/map.toml", "no map");
    files.insert("music/cues.toml", "no cues");
    files.insert("data/looks/title.toml", "no scene");
    files.insert("data/looks/more.toml", "no look");
    files.insert("music/more/t.toml", "no piece");
    let content = Content::load(&files).expect("the simulation reads none");
    let fingerprint = |content: &Content| content.fingerprint_for("showcase");
    assert_eq!(fingerprint(&content), fingerprint(&builtin()));
}

#[test]
fn only_toml_and_the_scores_are_content() {
    assert!(is_content_file("data/creatures/rat.toml"));
    assert!(is_content_file("music/t.toml"));
    assert!(is_content_file("music/t.abc"));
    assert!(!is_content_file("music/README.md"));
    assert!(!is_content_file("music/more/t.abc"));
    assert!(!is_content_file("music/sung/t.toml"));
    assert!(!is_content_file("data/t.abc"));
    assert!(!is_content_file("campaigns/showcase/music/t.abc"));
}

#[test]
fn a_missing_rules_file_or_section_is_refused_by_name() {
    for path in ["data/rules/steal.toml", "data/lands.toml", "data/sky.toml"] {
        let mut files = ContentFiles::builtin();
        files.remove(path);
        assert_eq!(load_err(&files), format!("{path}: file is missing"));
    }
    // A section, or a key on a line of its own.
    for (name, field) in [
        ("traps", "avoid"),
        ("traps", "disarm"),
        ("traps", "harm"),
        ("actions", "attack_speed"),
        ("actions", "shields"),
        ("actions", "weapon_tiers"),
        ("weapon_skills", "worth"),
        ("weapon_skills", "two_weapons"),
        ("weapon_skills", "two_shields"),
        ("weapon_skills", "spell_attacks"),
        ("prayer", "place"),
        ("races", "bulk"),
        ("status", "healing"),
        ("hunger", "activity"),
        ("experience", "scale"),
    ] {
        let mut files = ContentFiles::builtin();
        let text = files.table_text(name);
        let (head, tail) = match text.split_once(&format!("\n[{field}]\n")) {
            Some((head, rest)) => (head, rest.find("\n[").map_or("", |end| &rest[end..])),
            None => {
                let (head, rest) = text.split_once(&format!("\n{field} = ")).expect(field);
                (head, rest.find('\n').map_or("", |end| &rest[end..]))
            }
        };
        files.replace_table(name, &format!("{head}{tail}"));
        let err = load_err(&files);
        assert!(
            err.starts_with(&format!("data/{name}.toml: "))
                && err.contains(&format!("missing field `{field}`")),
            "{err}"
        );
    }
}

#[test]
fn a_required_id_missing_from_its_table_is_refused() {
    let mut files = ContentFiles::builtin();
    // Renamed where it is defined and in the spell that shows it too.
    for table in ["effects", "spells"] {
        let text = files.table_text(table);
        let renamed = text.replace("\"frost_burst\"", "\"ice_burst\"");
        assert_ne!(renamed, text);
        files.replace_table(table, &renamed);
    }
    let err = load_err(&files);
    assert!(err.contains("the effect `frost_burst` is missing"), "{err}");

    let content = builtin();
    let ids = content.ids();
    assert_eq!(ids.staggered, content.status_id("staggered"));
    assert_eq!(ids.player, content.creature_id("player"));
    assert!(ids.stairs_down.is_some() && ids.neck.is_some() && ids.bones.is_some());
}

/// The terrain the generators build with is checked with the dungeon branches that use it
/// (`mapgen::Palette::resolve`).
#[test]
fn the_dungeons_refuse_terrain_the_generators_cannot_build_with() {
    let mut files = ContentFiles::builtin();
    let terrain = files.table_text("terrain");
    let solid = terrain.replace("id = \"fungus\"\n", "id = \"fungus\"\nwalkable = false\n");
    assert_ne!(solid, terrain);
    files.replace_table("terrain", &solid);
    let err = load_err(&files);
    let wants = "data/terrain.toml: terrain `fungus`: the generators need it to be walkable";
    assert_eq!(err, wants);
}

#[test]
fn gear_condition_keys_must_name_content() {
    let edited = |from: &str, to: &str| {
        let mut files = ContentFiles::builtin();
        let path = "data/gear_condition.toml";
        let text = (files.get_optional(path).expect("the file")).to_string();
        assert!(text.contains(from), "{from}");
        files.insert(path, &text.replacen(from, to, 1));
        load_err(&files)
    };
    let err = edited("metal = [", "mettal = [");
    assert!(
        err.contains("no material is of the group `mettal`"),
        "{err}"
    );
    let err = edited("tag = \"undead\"", "tag = \"undeed\"");
    assert!(err.contains("unknown trait `undeed`"), "{err}");
}

/// `clamp` panics on a range the wrong way round.
#[test]
fn a_range_with_its_least_over_its_most_is_refused() {
    refused(&[
        ("surprise", "least = -4", "least = 7", "[notice]: least"),
        ("races", "least = 850", "least = 1500", "[bulk]: least"),
        (
            "talents",
            "at_least = 180",
            "at_least = 500",
            "`at_least` is at most `at_most`",
        ),
    ]);
}
