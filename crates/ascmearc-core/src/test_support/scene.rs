//! A test's own place and content (#3669): the built-in content with only what the test changes,
//! loaded once for each distinct set of changes, and a world on it.

use super::builtin;
use crate::character::CharacterSpec;
use crate::content::{Content, ContentFiles};
use crate::world::World;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[derive(Clone, Debug)]
enum Change {
    Edit(String, String, String),
    File(String, String),
    Without(String),
}

/// What a test changes of the built-in content and of a run on it ([`scene`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct Scene {
    map: String,
    legend: Vec<(char, String)>,
    changes: Vec<Change>,
    seed: Option<u64>,
    character: Option<String>,
    still: bool,
}

/// A lit level of `map` (`#` wall, `.` floor, `@` the player) as scenario `scene`, hp 1000, on
/// the built-in content. `scene("")` has no level: the content's changes alone, for
/// [`Scene::world_of`] and [`Scene::refusal`].
pub(crate) fn scene(map: &str) -> Scene {
    Scene {
        map: map.trim_matches('\n').into(),
        ..Scene::default()
    }
}

impl Scene {
    /// What stands or lies on the floor at `glyph`, a legend entry's fields: `creature = "rat"`,
    /// `objects = ["ration*2"]` (`docs/dev/content.md`). At `@` they join the player's.
    pub(crate) fn legend(mut self, glyph: char, fields: &str) -> Self {
        self.legend.push((glyph, fields.into()));
        self
    }

    /// `from` replaced by `to` in content table `table` (`ContentFiles::replace_in_table`).
    pub(crate) fn edit(mut self, table: &str, from: &str, to: &str) -> Self {
        (self.changes).push(Change::Edit(table.into(), from.into(), to.into()));
        self
    }

    /// The file at `path` is `text`.
    pub(crate) fn file(mut self, path: &str, text: &str) -> Self {
        self.changes.push(Change::File(path.into(), text.into()));
        self
    }

    /// The file or directory at `path` left out. A rule switched off this way in several files
    /// gets a named switch ([`Scene::without_hunger`]).
    pub(crate) fn without(mut self, path: &str) -> Self {
        self.changes.push(Change::Without(path.into()));
        self
    }

    /// Nobody hungers: no `data/hunger.toml`.
    pub(crate) fn without_hunger(self) -> Self {
        self.without("data/hunger.toml")
    }

    /// The run's seed, in place of the scenario's.
    pub(crate) fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// The player's character (`human,ranger`), in place of the scenario's.
    pub(crate) fn character(mut self, spec: &str) -> Self {
        self.character = Some(spec.into());
        self
    }

    /// Nobody but the player ever acts.
    pub(crate) fn still(mut self) -> Self {
        self.still = true;
        self
    }

    /// The content's files, before the load.
    pub(crate) fn files(&self) -> ContentFiles {
        let mut files = ContentFiles::builtin();
        for change in &self.changes {
            match change {
                Change::Edit(table, from, to) => files.replace_in_table(table, from, to),
                Change::File(path, text) => files.insert(path, text),
                Change::Without(path) => files.remove(path),
            }
        }
        if !self.map.is_empty() {
            let at = |glyph| (self.legend.iter()).filter(move |(g, _)| (*g == '@') == glyph);
            let own: String = at(true).map(|(_, f)| format!(", {f}")).collect();
            let mut level = format!(
                "name = \"Scene\"\nambient = [255, 255, 255, 0]\nmap = '''\n{}\n'''\n[legend]\n\
                 \"@\" = {{ terrain = \"floor\", spawn = \"player\"{own} }}\n",
                self.map
            );
            for (glyph, fields) in at(false) {
                level += &format!("\"{glyph}\" = {{ terrain = \"floor\", {fields} }}\n");
            }
            files.insert("levels/scene.toml", &level);
            let scenario = "name = \"Scene\"\nstart_level = \"scene\"\nhp = 1000\n";
            files.insert("scenarios/scene.toml", scenario);
        }
        files
    }

    /// The content, loaded once per test binary for each distinct level and set of changes.
    pub(crate) fn content(&self) -> Arc<Content> {
        type Loaded = BTreeMap<String, Arc<OnceLock<Arc<Content>>>>;
        static LOADED: Mutex<Loaded> = Mutex::new(BTreeMap::new());
        if self.map.is_empty() && self.changes.is_empty() {
            return builtin();
        }
        let key = format!("{:?}", (&self.map, &self.legend, &self.changes));
        let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
        let once = loaded.entry(key).or_default().clone();
        drop(loaded);
        let load = || Content::load(&self.files()).expect("the scene's content loads");
        once.get_or_init(|| Arc::new(load())).clone()
    }

    /// A run of the scene.
    pub(crate) fn world(&self) -> World {
        self.world_of("scene")
    }

    /// A run of `scenario`, a built-in one, on the scene's content.
    pub(crate) fn world_of(&self, scenario: &str) -> World {
        let spec =
            (self.character.as_deref()).map(|s| s.parse::<CharacterSpec>().expect("a character"));
        let mut world = World::with_character(self.content(), scenario, self.seed, spec.as_ref())
            .expect("world");
        if self.still {
            let state = world.state_mut();
            let player = state.player;
            for actor in state.actors.values_mut().filter(|a| a.id != player) {
                actor.energy = -1_000_000_000;
            }
        }
        world
    }

    /// What the loader says as it refuses the content.
    pub(crate) fn refusal(&self) -> String {
        (Content::load(&self.files()).expect_err("refused")).to_string()
    }
}
