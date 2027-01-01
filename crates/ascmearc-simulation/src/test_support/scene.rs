//! A test's own place and content: the built-in content with only what the test changes,
//! loaded once for each distinct set of changes, and a world on it.

use super::builtin;
use super::peace::make_peace;
use crate::character::CharacterSpec;
use crate::content::{Content, ContentError, ContentFiles};
use crate::world::World;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Debug)]
enum Change {
    Edit(String, String, String),
    File(String, String),
    Without(String),
    Peace,
    NoSharedVaults,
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
    campaign: Option<&'static str>,
    still: bool,
}

/// A lit level of `map` (`#` wall, `.` floor, `@` the player) as scenario `scene`, hp 1000 unless
/// a `character` line brings its own, on the built-in content. `scene("")` has no level: the
/// content's changes alone, for [`Scene::world_of`] and [`Scene::refusal`].
pub(crate) fn scene(map: &str) -> Scene {
    Scene {
        map: map.trim_matches('\n').into(),
        ..Scene::default()
    }
}

/// A shop with its door open to the west: the player stands inside the door, the keeper Orvald at
/// their post north of them, and a dagger for sale lies a step east.
pub(crate) fn shop() -> Scene {
    scene("#######\n###...#\n..'@..#\n#######")
        .level("[[pile]]\nat = [4, 2]\nobjects = [\"dagger\"]")
        .level("[[shop]]\nkind = \"general_store\"\nkeeper = \"Orvald\"")
        .level("area = [3, 1, 5, 2]\npost = [3, 1]")
        .legend('\'', "terrain = \"door_open\"")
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
    /// `@` they join the player's spawn. A later entry of a glyph replaces the earlier.
    pub(crate) fn legend(mut self, glyph: char, fields: &str) -> Self {
        self.legend.retain(|(g, _)| *g != glyph);
        self.legend.push((glyph, fields.into()));
        self
    }

    /// `from` replaced by `to` in content table `table` (`ContentFiles::replace_in_table`), or in
    /// one file, the scene's own `levels/scene.toml` too.
    pub(crate) fn edit(mut self, table: &str, from: &str, to: &str) -> Self {
        (self.changes).push(Change::Edit(table.into(), from.into(), to.into()));
        self
    }

    /// Every built-in file of content table `table` that `edit` changes, as it makes it.
    pub(crate) fn rewrite(mut self, table: &str, mut edit: impl FnMut(&str) -> String) -> Self {
        for (path, text) in ContentFiles::builtin().table(table) {
            let edited = edit(text);
            if edited != text {
                self = self.file(path, &edited);
            }
        }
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

    /// No shared vault in a generated floor's way ([`ContentFiles::remove_shared_vaults`]).
    pub(crate) fn without_shared_vaults(mut self) -> Self {
        self.changes.push(Change::NoSharedVaults);
        self
    }

    /// The shipped factions at peace: a fixture's creatures stand by ([`make_peace`]).
    pub(crate) fn at_peace(mut self) -> Self {
        self.changes.push(Change::Peace);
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

    /// Every use of a stat, and every deed against one, marks it for certain: each `chance` of
    /// `data/stats.toml` 100, so a mark comes without a draw.
    pub(crate) fn sure_stat_marks(self) -> Self {
        self.rewrite("stats", |text| {
            (text.lines())
                .map(|l| {
                    if l.starts_with("chance = ") {
                        "chance = 100"
                    } else {
                        l
                    }
                })
                .map(|l| format!("{l}\n"))
                .collect()
        })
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

    /// Wulfeshol without its entrance on the land: a location hidden in its square that is a stair,
    /// which the campaign no longer has.
    pub(crate) fn with_a_hidden_stair(self) -> Self {
        let map = include_str!("../../../../assets/campaigns/ascmearc/levels/ascmearc.toml");
        let lair =
            include_str!("../../../../assets/campaigns/ascmearc/data/dungeons/wulfeshol.toml");
        let (to, first) = ("to = \"wulfeshol:0\"", "to = \"wulfeshol:1\"");
        assert!(map.contains(to));
        let (above, entrance) = lair.split_once("[dungeon.entrance]").expect("one");
        let (_, below) = entrance.split_once("\n\n").expect("more under it");
        let lair = format!("{above}\n{below}");
        self.file(
            "campaigns/ascmearc/levels/ascmearc.toml",
            &map.replace(to, first),
        )
        .file("campaigns/ascmearc/data/dungeons/wulfeshol.toml", &lair)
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
        self.rewrite("weapon_skills", super::whole_worth_text)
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

    /// The level and its scenario are `campaign`'s: its creatures may stand there, and what its
    /// quests ask for is a quest's.
    pub(crate) fn in_campaign(mut self, campaign: &'static str) -> Self {
        self.campaign = Some(campaign);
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
        if !self.map.is_empty() {
            // A scenario's `character` brings its own hit points, and the loader refuses both.
            let own = unless(&self.start, "character", "hp = 1000\n");
            let hp = unless(&self.start, "hp", own);
            let scenario = format!(
                "name = \"Scene\"\nstart_level = \"scene\"\n{hp}{}",
                self.start
            );
            let home = (self.campaign).map_or(String::new(), |c| format!("campaigns/{c}/"));
            files.insert(&format!("{home}levels/scene.toml"), &self.level_text());
            files.insert(&format!("{home}scenarios/scene.toml"), &scenario);
        }
        for change in &self.changes {
            match change {
                Change::Edit(table, from, to) => files.replace_in_table(table, from, to),
                Change::File(path, text) => files.insert(path, text),
                Change::Without(path) => files.remove(path),
                Change::Peace => make_peace(&mut files),
                Change::NoSharedVaults => files.remove_shared_vaults(),
            }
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
        let own = (self.legend.iter()).find(|(g, _)| *g == '@');
        let player = own.map_or("spawn = \"player\"".into(), |(_, f)| {
            format!("spawn = \"player\", {f}")
        });
        let others = (self.legend.iter()).filter(|(g, _)| *g != '@');
        for (glyph, fields) in std::iter::once(('@', &player)).chain(others.map(|(g, f)| (*g, f))) {
            let floor = unless(fields, "terrain", "terrain = \"floor\", ");
            let entry = format!("{floor}{fields}");
            let glyph = glyph.to_string();
            level += &format!("{glyph:?} = {{ {} }}\n", entry.trim_end_matches(", "));
        }
        level
    }

    /// The content, loaded once for the scenes of one level and the same changes while it is among
    /// the last 16 used (a file's tests run together, beside the other threads' files): a thread
    /// that asks for one being loaded waits for it. The number bounds the memory, about 14 MB each.
    pub(crate) fn content(&self) -> Arc<Content> {
        type Slot = Arc<OnceLock<Arc<Content>>>;
        static RECENT: Mutex<VecDeque<(String, Slot)>> = Mutex::new(VecDeque::new());
        if self.map.is_empty() && self.changes.is_empty() {
            return builtin();
        }
        let key = format!("{:?}", (&self.map, &self.header, &self.start, &self.legend));
        let key = format!("{key}{:?}", (&self.changes, self.campaign));
        let slot = {
            let mut recent = RECENT.lock().expect("no load under the lock");
            let known = recent.iter().position(|(k, _)| *k == key);
            let used = (known.and_then(|i| recent.remove(i))).unwrap_or_default();
            recent.truncate(15);
            recent.push_front((key, used.1.clone()));
            used.1
        };
        let load = || Arc::new(self.load().expect("the scene's content loads"));
        slot.get_or_init(load).clone()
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

    /// The content loaded anew, or refused.
    pub(crate) fn load(&self) -> Result<Content, ContentError> {
        Content::load(&self.files())
    }

    /// What the loader says as it refuses the content.
    pub(crate) fn refusal(&self) -> String {
        self.load().expect_err("refused").to_string()
    }
}

/// `line`, unless a line of `text`, or a field of an entry's, starts with `key`.
fn unless<'a>(text: &str, key: &str, line: &'a str) -> &'a str {
    let mut fields = text.split(['\n', ',']);
    if fields.any(|f| f.trim_start().starts_with(key)) {
        ""
    } else {
        line
    }
}
