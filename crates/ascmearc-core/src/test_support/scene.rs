//! A test's own place and content: the built-in content with only what the test changes,
//! loaded once for each distinct set of changes, and a world on it.

use super::builtin;
use crate::character::CharacterSpec;
use crate::content::{Content, ContentFiles};
use crate::world::World;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError, Weak};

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
    header: String,
    start: String,
    legend: Vec<(char, String)>,
    changes: Vec<Change>,
    seed: Option<u64>,
    character: Option<String>,
    kit: bool,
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
    /// Lines of the level after its map (`ambient = [0, 0, 0, 0]` for a dark one, a `[[room]]`,
    /// `[[pile]]`): a `name` or an `ambient` here replaces `Scene` or the lit default.
    pub(crate) fn level(mut self, line: &str) -> Self {
        self.header += &format!("{line}\n");
        self
    }

    /// A line of the scenario (`stats = { toughness = 40 }`): an `hp` here replaces 1000.
    pub(crate) fn start(mut self, line: &str) -> Self {
        self.start += &format!("{line}\n");
        self
    }

    /// What stands or lies on the floor at `glyph`, a legend entry's fields: `creature = "rat"`,
    /// `objects = ["ration*2"]` (`docs/dev/content.md`), on floor unless they name a `terrain`. At
    /// `@` they join the player's spawn.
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

    /// Nobody hungers: a point of nutrition burns in no less than a century.
    pub(crate) fn without_hunger(self) -> Self {
        self.edit("hunger", "burn_seconds = 60", "burn_seconds = 4294967295")
    }

    /// Nobody trains a stat by use: no `[[training.use]]` row.
    pub(crate) fn without_stat_training(self) -> Self {
        let stats = ContentFiles::builtin().table_text("stats");
        let (uses, deeds) = stats.split_once("\n[[training.deed]]").expect("deeds");
        let head = uses.split_once("\n[[training.use]]").expect("uses").0;
        self.file(
            "data/stats.toml",
            &format!("{head}\n[[training.deed]]{deeds}"),
        )
    }

    /// Nobody hides from anyone (`[notice] enabled = false`): sight alone decides who sees whom,
    /// and whoever a noise reaches hears it where it was made.
    pub(crate) fn without_noticing(self) -> Self {
        self.edit("surprise", "enabled = true", "enabled = false")
    }

    /// A punch costs what any melee attack does: the unarmed skill's quicker blow, its
    /// `attack_cost`, left out.
    pub(crate) fn without_quick_fists(self) -> Self {
        self.edit("weapon_skills", "attack_cost = 700\n", "")
    }

    /// No spell miscasts: no Spellcraft check after a cast (`data/miscasts/` left out).
    pub(crate) fn without_miscasts(self) -> Self {
        self.without("data/miscasts/")
    }

    /// Every scroll reads: its check's difficulty out of reach below any modifier.
    pub(crate) fn without_decipher(self) -> Self {
        self.edit("rules/decipher", "base = 9", "base = -1000")
    }

    /// The sky always clear: every month's weather all `clear`.
    pub(crate) fn without_weather(self) -> Self {
        let weather = ContentFiles::builtin().table_text("weather");
        let clear: Vec<String> = (weather.lines())
            .map(|line| match line.split_once(" = ") {
                Some(("clear", _)) => "clear = 100".into(),
                Some((sky @ ("overcast" | "rain" | "heavy_rain"), _)) => format!("{sky} = 0"),
                _ => line.into(),
            })
            .collect();
        self.file("data/weather.toml", &clear.join("\n"))
    }

    /// Nobody is met on the overworld: every campaign's encounter tables left out (the rules
    /// stay).
    pub(crate) fn without_encounters(self) -> Self {
        self.without_rows("encounters", "data/encounters.toml")
    }

    /// No star sign does anything: the horoscope's animals and elements, and its lucky days,
    /// move no stat, grant no gift, and nudge no alignment.
    pub(crate) fn without_star_signs(self) -> Self {
        let horoscope = ContentFiles::builtin().table_text("horoscope");
        let lines = (horoscope.lines()).filter_map(|line| match line.split_once(" = ") {
            Some(("stats" | "alignment", _)) => None,
            Some(("grants", _)) => Some("grants = []"),
            _ => Some(line),
        });
        self.file("data/horoscope.toml", &lines.collect::<Vec<_>>().join("\n"))
    }

    /// Nobody has a background story: no chapter and no epilogue (the settings stay).
    pub(crate) fn without_stories(self) -> Self {
        self.without_rows("background", "data/background.toml")
            .without_rows("epilogue", "")
    }

    /// Every file of table `name` but `rules` left out.
    fn without_rows(mut self, name: &str, rules: &str) -> Self {
        for (path, _) in ContentFiles::builtin()
            .table(name)
            .filter(|(p, _)| *p != rules)
        {
            self = self.without(path);
        }
        self
    }

    /// Every weapon skill's marks worth whole (`whole_worth_text`), so a use's marks are its
    /// earned marks.
    pub(crate) fn whole_weapon_marks(self) -> Self {
        let skills = ContentFiles::builtin().table_text("weapon_skills");
        self.file("data/weapon_skills.toml", &super::whole_worth_text(&skills))
    }

    /// Every noise that reaches a listener is heard, loud: no `[heard]` hearing check, and no
    /// draw for one.
    pub(crate) fn without_hearing_checks(self) -> Self {
        let surprise = ContentFiles::builtin().table_text("surprise");
        let mut inside = false;
        let heard: String = (surprise.lines())
            .filter(|line| {
                if line.starts_with('[') {
                    inside = *line == "[heard]";
                }
                inside
            })
            .map(|line| format!("{line}\n"))
            .collect();
        self.edit("surprise", &heard, "")
    }

    /// Another level, `id`, made as `other`'s map, header, and legend: where stairs lead
    /// (`to = "scene"` back).
    pub(crate) fn also(self, id: &str, other: Scene) -> Self {
        self.file(&format!("levels/{id}.toml"), &other.level_text())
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

    /// The character starts with their kit and creation picks, as a chosen one does
    /// ([`World::start_run`]'s `kit`).
    pub(crate) fn kit(mut self) -> Self {
        self.kit = true;
        self
    }

    /// Nobody but the player ever acts.
    pub(crate) fn still(mut self) -> Self {
        self.still = true;
        self
    }

    /// The content's files, before the load (for a test that builds more on them).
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
            files.insert("levels/scene.toml", &self.level_text());
            let hp = unless(&self.start, "hp", "hp = 1000\n");
            let scenario = format!(
                "name = \"Scene\"\nstart_level = \"scene\"\n{hp}{}",
                self.start
            );
            files.insert("scenarios/scene.toml", &scenario);
        }
        files
    }

    /// The level's file: the map, the header, and the legend (`@` the player's spawn).
    fn level_text(&self) -> String {
        let lit = unless(&self.header, "ambient", "ambient = [255, 255, 255, 0]\n");
        let named = unless(&self.header, "name =", "name = \"Scene\"\n");
        let mut level = format!(
            "{named}{lit}map = '''\n{}\n'''\n{}[legend]\n",
            self.map, self.header
        );
        let own = (self.legend.iter()).filter(|(g, _)| *g == '@');
        let player = own.fold("spawn = \"player\"".to_string(), |p, (_, f)| p + ", " + f);
        let others = (self.legend.iter()).filter(|(g, _)| *g != '@');
        for (glyph, fields) in std::iter::once(('@', &player)).chain(others.map(|(g, f)| (*g, f))) {
            let floor = unless(fields, "terrain", "terrain = \"floor\", ");
            level += &format!("\"{glyph}\" = {{ {floor}{fields} }}\n");
        }
        level
    }

    /// The content, shared by every world of the same level and changes while one is alive or
    /// among the last few loaded (a file's tests run together): held weakly otherwise, so the
    /// memory is bounded by the test threads, and a later test loads it again.
    pub(crate) fn content(&self) -> Arc<Content> {
        static LOADED: Mutex<BTreeMap<String, Weak<Content>>> = Mutex::new(BTreeMap::new());
        static RECENT: Mutex<VecDeque<Arc<Content>>> = Mutex::new(VecDeque::new());
        if self.map.is_empty() && self.changes.is_empty() {
            return builtin();
        }
        let key = format!("{:?}", (&self.map, &self.header, &self.start, &self.legend));
        let key = format!("{key}{:?}", self.changes);
        let loaded = || LOADED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(content) = loaded().get(&key).and_then(Weak::upgrade) {
            return content;
        }
        let content = Arc::new(Content::load(&self.files()).expect("the scene's content loads"));
        loaded().insert(key, Arc::downgrade(&content));
        let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
        if recent.len() == 4 {
            recent.pop_front();
        }
        recent.push_back(content.clone());
        content
    }

    /// A run of the scene.
    pub(crate) fn world(&self) -> World {
        self.world_of("scene")
    }

    /// A run of `scenario`, a built-in one, on the scene's content.
    pub(crate) fn world_of(&self, scenario: &str) -> World {
        let spec =
            (self.character.as_deref()).map(|s| s.parse::<CharacterSpec>().expect("a character"));
        let (content, seed) = (self.content(), self.seed);
        let mut world = World::start_run(content, scenario, seed, spec.as_ref(), None, self.kit)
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

/// `line`, unless `text` says `key`.
fn unless<'a>(text: &str, key: &str, line: &'a str) -> &'a str {
    if text.contains(key) { "" } else { line }
}
