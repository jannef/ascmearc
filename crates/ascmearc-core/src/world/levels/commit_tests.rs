use crate::content::{Content, ContentFiles, LevelTemplate};
use crate::world::World;
use crate::world::levels::travel::level_template;
use std::sync::Arc;

const CHIEF: &str = r##"[[creature]]
id = "chief"
name = "kobold chief"
glyph = "k"
fg = "#c08040"
faction = "kobolds"
level = 3
xp = 25
unique = true
weight = 30000
stats = { strength = 12, dexterity = 12, toughness = 12, intelligence = 8, willpower = 10, presence = 10 }
"##;

/// Two floors whose population may each draw the chief.
const LAIR: &str = r#"
[[dungeon]]
id = "lair"
name = "Lair"
depth = 2
[dungeon.level]
generator = { kind = "caves" }
size = [100, 40]
danger = 3
population = ["chief", "kobold"]
population_count = 30
"#;

fn content() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_chief.toml", CHIEF);
    let dungeons = format!(
        "{}{LAIR}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    Arc::new(Content::load(&files).expect("content"))
}

fn chiefs(content: &Content, t: &LevelTemplate) -> usize {
    (t.creatures.iter())
        .filter(|s| content.creature(s.creature).unique)
        .count()
}

/// Two floors made in one action while the chief is still to meet: the first to be committed
/// places him, and the second, though its terrain was made before either was committed, does not.
#[test]
fn of_two_levels_committed_in_one_action_only_the_first_places_a_unique() {
    let content = content();
    let mut w = World::new(content.clone(), "arena", Some(1)).expect("world");
    let campaign = w.state.campaign.clone();
    let seed = |w: &World, id: &str| w.state.level_seed(&content, id);
    // Each floor alone places him.
    let alone = crate::mapgen::Visit::default();
    for id in ["lair:1", "lair:2"] {
        let t = level_template(&content, (&campaign, seed(&w, id)), id, (None, &alone));
        assert_eq!(chiefs(&content, &t.expect("made")), 1, "{id}");
    }
    // Both terrains made ahead, as a worker would, before either is committed.
    let shape = crate::mapgen::Shape::default();
    let made = ["lair:1", "lair:2"].map(|id| {
        crate::mapgen::terrain(&content, (&campaign, seed(&w, id)), id, None, shape).expect(id)
    });
    for terrain in made {
        w.commit(super::commit::Unmade::Terrain(Box::new(terrain)));
    }
    let placed = (w.state.actors.values())
        .filter(|a| content.creature(a.creature).unique)
        .count();
    assert_eq!(placed, 1);
}

/// The terrain call takes nothing of the run but a [`crate::mapgen::Shape`], and what it makes
/// may cross to another thread: a worker may make it ahead.
#[test]
fn a_level_s_terrain_may_be_made_on_another_thread() {
    fn sent<T: Send + 'static>(_: &T) {}
    let content = content();
    let made = crate::mapgen::terrain(
        &content,
        ("showcase", 1),
        "lair:1",
        None,
        crate::mapgen::Shape::default(),
    );
    sent(&made.expect("made"));
}
