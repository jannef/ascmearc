//! The graveyard:
//! `graveyard.toml` beside `settings.toml` in the config folder (portable mode's `ascmearc-data`
//! too; the web build's `localStorage` key `ascmearc/graveyard.toml`), one `[[fallen]]` table a
//! character who has died, and one `[[departed]]` table a character whose run ended by an ending
//! (a victory or a loss): the departed are never buried.
//!
//! - **Written** once a run's end, in `ui::screens::on_end`, where the character's save is deleted
//!   ([`GraveyardStore::remember`], [`GraveyardStore::remember_departed`]): an entry
//!   **appended**, the file never rewritten. Never by the core, never read into the rules.
//! - **Its format outlives every version** (the one deliberate exception to
//!   the saves' pinning, `docs/dev/saves.md`): a reader ignores the fields it does not know and
//!   defaults those it misses, and an entry it cannot read is skipped, not the file; a field once
//!   written is never renamed or given another meaning. No format number, no migration. The
//!   test `a_fixture_written_by_0_11_reads` pins it.
//! - **Read** for the main menu's Graveyard row and screen ([`by_score`], and the departed
//!   whose ending was a loss, [`losses`]; winners are not listed there), the Characters
//!   screen's count, and, as a run begins, for the run's dead ([`GraveyardStore::dead`], the
//!   most recent first, the petrified, `cause = "stone"`, marked), which the core keeps with
//!   the run and names statues (the petrified) and Līctūn's graves (the rest) from
//!   (`ascmearc_simulation::world::Fallen`), and every departed ([`GraveyardStore::departed`]),
//!   whom the core stands on Līctūn's plinths (a loss) or Cēaptūn's pedestals (a victory).

use crate::cli::Args;
use crate::storage::{self, Backend, Folder};
use ascmearc_simulation::World;
use ascmearc_simulation::content::{Content, EndingOutcome};
use serde::{Deserialize, Serialize};

/// The file's name, beside `settings.toml`.
pub const FILE_NAME: &str = "graveyard.toml";

/// The `cause` of a character turned to stone.
pub const STONE: &str = "stone";

/// The `cause` of a character the Profane took: their thirteenth profane gift.
pub const PROFANE: &str = "profane";

/// One character who has died. Every field defaults, so an entry another version wrote, with
/// fields this one lacks or misses, reads (module docs). Never rename a field or change what it
/// means; add new ones with a default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fallen {
    /// The character's name.
    pub name: String,
    /// The race, by id (`dwarf`).
    pub race: String,
    /// The class, by id (`warrior`).
    pub class: String,
    /// The experience level reached.
    pub level: u32,
    /// The experience total at the moment of death; 0 in entries written before it.
    pub xp: u32,
    /// What killed them, the death line's id: `stone` (turned to stone), a status's id
    /// (`bleeding`), `starved`, `fell`, `burned`, `choked`, `drowning`, `altar`, `oath`,
    /// `own_spell`, `miscast`, `teleport`, `profane` (taken by the Profane), a trap's id, a
    /// scroll's object id, a creature's id (`kobold`), or `unseen`.
    pub cause: String,
    /// The creature that killed them, in words (`kobold`); empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub killer: String,
    /// Where: the level's name, then the campaign's (`Fyrdelf 3, The Ascmearc`).
    pub place: String,
    /// The turn they died in.
    pub turn: u64,
    /// Their age in years.
    pub age: u32,
    /// When, in wall-clock seconds since 1970 (UTC).
    pub when: u64,
    /// The game version that wrote the entry, for curiosity only.
    pub version: String,
    /// The profane gifts they held as they died, by talent id (`hill_thewed`), in the Talents
    /// page's order (what a later feature may raise them with); empty for none, and in
    /// entries written before it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gifts: Vec<String>,
    /// The run's score (`PerceptionView::own_score`); `None` in entries written before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
}

impl Fallen {
    /// The entry for the run in `world`, which has ended in death, at wall-clock `when`; `None`
    /// for a run still going or one without a character.
    pub fn of_death(world: &World, when: u64) -> Option<Self> {
        let death = world.death()?;
        let character = world.character()?;
        let content = world.content();
        let (cause, killer) = match (death.of, death.cause, death.by) {
            (Some(status), _, _) => {
                let def = content.status(status);
                let id = if def.statue { STONE } else { def.id.as_str() };
                (id.to_string(), String::new())
            }
            (None, Some(cause), _) => (cause_id(world, cause), String::new()),
            (None, None, Some(creature)) => {
                let def = content.creature(creature);
                (def.id.clone(), def.name.clone())
            }
            (None, None, None) => ("unseen".to_string(), String::new()),
        };
        let view = world.perception();
        let progress = view.own_experience();
        let gifts = (view.own_talents().into_iter())
            .filter(|t| t.profane.is_some())
            .map(|t| content.talents().get(t.id).id.clone())
            .collect();
        let campaign = (content.campaign(world.campaign())).map(|c| c.name.clone());
        // The level's name as the game shows it now: the record keeps it as text.
        let level = crate::ui::text::label_in(content, death.place.clone());
        let place = match campaign {
            Some(campaign) => format!("{level}, {campaign}"),
            None => level,
        };
        Some(Self {
            name: character.name.clone(),
            // A creature type's id for one changed into it for good, else the lineage: a
            // half-elf is recorded as one, not as the human they are.
            race: match character.species {
                Some(_) => character.species_id(content),
                None => {
                    (world.lineage()).map_or_else(|| character.spec.race.clone(), str::to_string)
                }
            },
            class: character.spec.class.clone(),
            level: u32::from(progress.level),
            xp: progress.xp,
            cause,
            killer,
            place,
            turn: death.turn,
            age: character.age_on(death.time),
            when,
            version: ascmearc_simulation::GAME_VERSION.to_string(),
            gifts,
            score: view.own_score(),
        })
    }

    /// Whether they were turned to stone.
    pub fn petrified(&self) -> bool {
        self.cause == STONE
    }

    /// The entry as the file's text: one `[[fallen]]` table.
    pub fn to_text(&self) -> String {
        #[derive(Serialize)]
        struct One<'a> {
            fallen: [&'a Fallen; 1],
        }
        // Plain strings and numbers: serializing cannot fail.
        toml::to_string(&One { fallen: [self] }).unwrap_or_default()
    }
}

/// One character who left the campaign by an ending (`World::ending`): the `[[fallen]]` fields
/// that apply, and the ending row's id. Every field defaults, as [`Fallen`]'s do, and the same
/// rules keep it readable by every later version.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Departed {
    /// The character's name.
    pub name: String,
    /// The race, by id (`dwarf`).
    pub race: String,
    /// The class, by id (`warrior`).
    pub class: String,
    /// The experience level reached.
    pub level: u32,
    /// The experience total as they left.
    pub xp: u32,
    /// Where: the level's name, then the campaign's (`The Ascmearc, The Ascmearc`).
    pub place: String,
    /// The turn they left in.
    pub turn: u64,
    /// Their age in years.
    pub age: u32,
    /// When, in wall-clock seconds since 1970 (UTC).
    pub when: u64,
    /// The game version that wrote the entry, for curiosity only.
    pub version: String,
    /// The ending row taken, by id (`Content::ending`; its words are the lines of data
    /// `ending:<id>.<field>`).
    pub ending: String,
    /// The run's score (`PerceptionView::own_score`); `None` in entries written before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
}

impl Departed {
    /// The entry for the run in `world`, which has ended by an ending, at wall-clock `when`;
    /// `None` for a run still going (or ended in death) or one without a character.
    pub fn of_ending(world: &World, when: u64) -> Option<Self> {
        let ending = world.ending()?;
        let character = world.character()?;
        let content = world.content();
        let view = world.perception();
        let progress = view.own_experience();
        let campaign = (content.campaign(world.campaign())).map(|c| c.name.clone());
        let level = crate::ui::text::label_in(content, ending.place.clone());
        let place = match campaign {
            Some(campaign) => format!("{level}, {campaign}"),
            None => level,
        };
        Some(Self {
            name: character.name.clone(),
            // A creature type's id for one changed into it for good, else the lineage: a
            // half-elf is recorded as one, not as the human they are.
            race: match character.species {
                Some(_) => character.species_id(content),
                None => {
                    (world.lineage()).map_or_else(|| character.spec.race.clone(), str::to_string)
                }
            },
            class: character.spec.class.clone(),
            level: u32::from(progress.level),
            xp: progress.xp,
            place,
            turn: ending.turn,
            age: character.age_on(ending.time),
            when,
            version: ascmearc_simulation::GAME_VERSION.to_string(),
            ending: ending.id.clone(),
            score: view.own_score(),
        })
    }

    /// Whether its ending is a loss in `content`; a row this content lacks is none (its outcome
    /// is unknown).
    pub fn loss(&self, content: &Content) -> bool {
        (content.ending(&self.ending)).is_some_and(|e| e.outcome == EndingOutcome::Loss)
    }

    /// The entry as the file's text: one `[[departed]]` table.
    pub fn to_text(&self) -> String {
        #[derive(Serialize)]
        struct One<'a> {
            departed: [&'a Departed; 1],
        }
        // Plain strings and numbers: serializing cannot fail.
        toml::to_string(&One { departed: [self] }).unwrap_or_default()
    }
}

/// A non-creature, non-status death's id (the `cause` field).
fn cause_id(world: &World, cause: ascmearc_simulation::world::Cause) -> String {
    use ascmearc_simulation::world::Cause;
    let content = world.content();
    match cause {
        Cause::Starvation => "starved".into(),
        Cause::Fire => "burned".into(),
        Cause::Choked(_) => "choked".into(),
        Cause::Drowned => "drowning".into(),
        Cause::Trap(t) => content.trap(t).id.clone(),
        Cause::Scroll(o) | Cause::Flask(o) => content.object(o).id.clone(),
        Cause::Spell(_) => "own_spell".into(),
        Cause::Miscast(_) => "miscast".into(),
        Cause::Altar => "altar".into(),
        Cause::Healing => "healing".into(),
        Cause::Teleport => "teleport".into(),
        Cause::Oath => "oath".into(),
        Cause::Profane => PROFANE.into(),
    }
}

/// Reads the file's text: every `[[fallen]]` entry it can, in the order written (the oldest
/// first). Each table is read alone, so an entry that cannot be read, even one an interrupted
/// append left half written, is skipped, not the file; text with no entry reads as none.
/// The `[[departed]]` tables are not the fallen ([`parse_departed`]).
pub fn parse(text: &str) -> Vec<Fallen> {
    entries(text, "fallen")
}

/// Reads the file's `[[departed]]` entries as [`parse`] reads the fallen.
pub fn parse_departed(text: &str) -> Vec<Departed> {
    entries(text, "departed")
}

/// The entries of the file's `[[<kind>]]` tables (`fallen`, `departed`), the oldest first: the
/// text is cut at every table's header, of either kind, and each piece read alone.
fn entries<T: serde::de::DeserializeOwned>(text: &str, kind: &str) -> Vec<T> {
    let mut chunks: Vec<String> = Vec::new();
    for line in text.lines() {
        let line_start = line.trim_start();
        if line_start.starts_with("[[fallen]]") || line_start.starts_with("[[departed]]") {
            chunks.push(String::new());
        }
        // Text before the first entry (none is written) is no entry.
        if let Some(chunk) = chunks.last_mut() {
            chunk.push_str(line);
            chunk.push('\n');
        }
    }
    (chunks.iter())
        .filter_map(|chunk| chunk.parse::<toml::Table>().ok())
        .filter_map(|mut table| match table.remove(kind) {
            Some(toml::Value::Array(entries)) => Some(entries),
            _ => None,
        })
        .flatten()
        .filter_map(|entry| entry.try_into::<T>().ok())
        .collect()
}

/// The departed of `all` (as [`parse_departed`] reads them, the oldest first) the Graveyard
/// screen lists among the fallen: those whose ending was a loss, the most recent first (the
/// screen sorts them in with the fallen). Winners are not listed there.
pub fn losses(all: Vec<Departed>, content: &Content) -> Vec<Departed> {
    let mut lost: Vec<Departed> = all.into_iter().filter(|d| d.loss(content)).collect();
    lost.reverse();
    lost
}

/// `all` (as [`parse`] reads them, the oldest first) as the Graveyard screen lists them: the
/// highest score first, then the most recent; the entries without a score (written before it)
/// after every scored one, among themselves the most experience first, then (entries written
/// before `xp` was, which read 0) the highest level, then the most recent. Ties keep the most
/// recently written first.
pub fn by_score(mut all: Vec<Fallen>) -> Vec<Fallen> {
    all.reverse();
    all.sort_by_key(|f| rank(f.score, f.xp, f.level, f.when));
    all
}

/// The Graveyard screen's order as a key to sort by, ascending ([`by_score`]): a known score
/// before an unknown one; then the highest score, or (unknown) the most experience and the
/// highest level; then the most recent.
pub fn rank(score: Option<u32>, xp: u32, level: u32, when: u64) -> impl Ord {
    match score {
        Some(score) => (false, std::cmp::Reverse((score, 0, 0, when))),
        None => (true, std::cmp::Reverse((0, xp, level, when))),
    }
}

/// Where the graveyard lives; `None` keeps none (captures and replays, no config folder).
#[derive(Debug, Clone, Default)]
pub struct GraveyardStore {
    backend: Option<Backend>,
    /// Read but never written: captures and replays with `--config-dir`.
    read_only: bool,
}

impl GraveyardStore {
    /// The store for this run's command line: beside the settings (`settings::SettingsStore`).
    /// Captures and replays are dev tools, which never write the player's graveyard and read it
    /// only from `--config-dir`.
    pub fn from_args(args: &Args) -> Self {
        let dev_tool = args.headless() || args.replay.is_some();
        let backend = match &args.config_dir {
            Some(dir) => Some(Backend::Dir(dir.clone())),
            None if dev_tool => None,
            None => storage::default_backend(Folder::Config, "no graveyard will be kept"),
        };
        Self {
            backend,
            read_only: dev_tool,
        }
    }

    #[cfg(test)]
    pub fn at(dir: std::path::PathBuf) -> Self {
        Self {
            backend: Some(Backend::Dir(dir)),
            read_only: false,
        }
    }

    /// Every entry, the oldest first; none where there is no graveyard or it cannot be read.
    pub fn read(&self) -> Vec<Fallen> {
        self.text().map_or_else(Vec::new, |t| parse(&t))
    }

    /// The file's text; none where there is no graveyard or it cannot be read.
    fn text(&self) -> Option<String> {
        let backend = self.backend.as_ref()?;
        match backend.read(FILE_NAME) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                tracing::warn!("cannot read {}: {e}", backend.describe(FILE_NAME));
                None
            }
        }
    }

    /// Every `[[departed]]` entry, the oldest first; none where there is no graveyard or it
    /// cannot be read.
    pub fn read_departed(&self) -> Vec<Departed> {
        self.text().map_or_else(Vec::new, |t| parse_departed(&t))
    }

    /// The dead, the most recent first, as the core names statues from (the petrified) and
    /// lays the rest in Līctūn's graves (`World::set_graveyard`), each with how they died in
    /// the Graveyard screen's words.
    pub fn dead(&self, content: &Content) -> Vec<ascmearc_simulation::world::Fallen> {
        let mut all = self.read();
        // The file is in the order written; an entry's own time breaks no tie it makes.
        all.reverse();
        all.sort_by_key(|f| std::cmp::Reverse(f.when));
        (all.into_iter())
            .map(|f| ascmearc_simulation::world::Fallen {
                petrified: f.petrified(),
                death: crate::ui::graveyard_screen::death_words(&f, content),
                name: f.name,
                race: f.race,
                class: f.class,
            })
            .collect()
    }

    /// Every departed, the most recent first, as the core stands them on a burial ground's
    /// plinths and pedestals by their ending's outcome (`World::set_graveyard`), each with the
    /// row's `record` in the language shown.
    pub fn departed(&self, content: &Content) -> Vec<ascmearc_simulation::world::Departed> {
        (self.read_departed().into_iter().rev())
            .map(|d| ascmearc_simulation::world::Departed {
                record: (content.ending(&d.ending))
                    .map(|row| crate::ui::text::data_line(row.line("record")))
                    .unwrap_or_default(),
                name: d.name,
                race: d.race,
                class: d.class,
                ending: d.ending,
                score: d.score,
            })
            .collect()
    }

    /// Appends `fallen` to the file (module docs). `Ok(false)` where there is no graveyard.
    pub fn remember(&self, fallen: &Fallen) -> Result<bool, String> {
        self.append(&fallen.to_text())
    }

    /// Appends `departed` to the file (module docs). `Ok(false)` where there is no graveyard.
    pub fn remember_departed(&self, departed: &Departed) -> Result<bool, String> {
        self.append(&departed.to_text())
    }

    /// Appends one entry's text. `Ok(false)` where there is no graveyard to write.
    fn append(&self, entry: &str) -> Result<bool, String> {
        let Some(backend) = self.backend.as_ref().filter(|_| !self.read_only) else {
            return Ok(false);
        };
        // Each entry starts on a line of its own, after a blank one.
        let text = format!("\n{entry}");
        backend
            .append(FILE_NAME, text.as_bytes())
            .map(|()| true)
            .map_err(|e| format!("cannot write {}: {e}", backend.describe(FILE_NAME)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::Action;

    /// An entry as version 0.11 wrote it, with a field from a later version and one of
    /// its own missing: it must read under every version after.
    const FIXTURE_0_11: &str = r#"
[[fallen]]
name = "Brakka"
race = "dwarf"
gender = "female"
class = "warrior"
level = 7
cause = "stone"
place = "Fyrdelf 3, The Ascmearc"
turn = 4120
age = 31
when = 1793318400
version = "0.11.0"

[[fallen]]
name = "Tamsin"
race = "elf"
gender = "female"
class = "bard"
prestige = "hunter"
level = 31
cause = "kobold"
killer = "kobold"
place = "the Hub, The Showcase"
turn = 99
age = 140
when = 1793404800
version = "0.11.0"
epitaph = "a field a later version added"

[[fallen]]
name = "Wynn"
cause = "starved"

[[fallen]]
name = 12
"#;

    #[test]
    fn a_fixture_written_by_0_11_reads() {
        let all = parse(FIXTURE_0_11);
        // The broken fourth entry is skipped, not the file.
        let names: Vec<&str> = all.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Brakka", "Tamsin", "Wynn"]);
        assert_eq!(all[0].level, 7);
        assert!(all[0].petrified());
        // Fields this version no longer has (the prestige class; the gender) are
        // passed over.
        assert_eq!(all[1].killer, "kobold");
        // Missing fields default.
        assert_eq!(
            (all[2].level, all[2].when, all[2].race.as_str()),
            (0, 0, "")
        );
        assert!(parse("this is [not toml").is_empty());
    }

    #[test]
    fn every_cause_has_words() {
        use ascmearc_simulation::content::{ObjectId, SpellId, TrapId};
        use ascmearc_simulation::world::Cause;
        // Exhaustive: a new cause does not compile until it is in the chain.
        let next = |cause: &Cause| {
            Some(match cause {
                Cause::Starvation => Cause::Fire,
                Cause::Fire => Cause::Choked(ObjectId(0)),
                Cause::Choked(o) => Cause::Scroll(*o),
                Cause::Scroll(o) => Cause::Flask(*o),
                Cause::Flask(_) => Cause::Drowned,
                Cause::Drowned => Cause::Trap(TrapId(0)),
                Cause::Trap(_) => Cause::Spell(SpellId(0)),
                Cause::Spell(id) => Cause::Miscast(*id),
                Cause::Miscast(_) => Cause::Altar,
                Cause::Altar => Cause::Healing,
                Cause::Healing => Cause::Teleport,
                Cause::Teleport => Cause::Oath,
                Cause::Oath => Cause::Profane,
                Cause::Profane => return None,
            })
        };
        let content = crate::test_support::CONTENT.clone();
        let world = World::new(content.clone(), "arena", None).expect("run");
        let of = |cause: String| {
            let fallen = Fallen {
                cause,
                ..Fallen::default()
            };
            crate::ui::graveyard_screen::death_words(&fallen, &content)
        };
        let unknown = of("no_such".into());
        let wordless: Vec<Cause> = std::iter::successors(Some(Cause::Starvation), next)
            .filter(|cause| of(cause_id(&world, *cause)) == unknown)
            .collect();
        assert_eq!(wordless, []);
    }

    /// A capture or a replay reads the graveyard of `--config-dir` and never adds to it.
    #[test]
    fn a_dev_tool_reads_the_graveyard_but_never_writes_it() {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("ascmearc-graves-ro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder");
        std::fs::write(dir.join(FILE_NAME), FIXTURE_0_14).expect("the graveyard");
        let config = dir.to_str().expect("UTF-8");
        for tool in ["--capture", "--replay"] {
            let args = Args::parse_from(["ascmearc", tool, "x", "--config-dir", config]);
            let store = GraveyardStore::from_args(&args);
            assert_eq!(store.remember(&Fallen::default()), Ok(false), "{tool}");
            assert_eq!(store.read().len(), 1, "{tool}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An append cut short (a crash, a full disk) leaves half a table; the entries before it
    /// and those appended after it still read.
    #[test]
    fn a_torn_append_skips_only_its_own_entry() {
        let torn = "\n[[fallen]]\nname = \"Brakka\"\nlevel = 7\n\n[[fallen]]\nname = \"Ta";
        let later = Fallen {
            name: "Hild".into(),
            level: 3,
            ..Fallen::default()
        };
        let text = format!("{torn}\n{}", later.to_text());
        let names: Vec<String> = parse(&text).into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["Brakka", "Hild"]);
    }

    /// An entry as version 0.14 writes it, with its experience, after the 0.11 ones.
    const FIXTURE_0_14: &str = r#"
[[fallen]]
name = "Hild"
race = "human"
gender = "female"
class = "priest"
level = 5
xp = 1450
cause = "bleeding"
place = "Cēaptūn, The Ascmearc"
turn = 2048
age = 22
when = 1794000000
version = "0.14.0"
"#;

    #[test]
    fn the_experience_field_reads_and_defaults() {
        let all = parse(&format!("{FIXTURE_0_11}{FIXTURE_0_14}"));
        let xp: Vec<(&str, u32)> = all.iter().map(|f| (f.name.as_str(), f.xp)).collect();
        // The broken entry between them is skipped; entries from before the field read 0.
        assert_eq!(
            xp,
            [("Brakka", 0), ("Tamsin", 0), ("Wynn", 0), ("Hild", 1450)]
        );
    }

    /// An entry as this version writes it, with its score.
    const FIXTURE_SCORED: &str = r#"
[[fallen]]
name = "Ead"
level = 2
xp = 200
when = 1795000000
score = 970
"#;

    #[test]
    fn the_score_field_reads_and_an_older_entry_has_none() {
        let all = parse(&format!("{FIXTURE_0_14}{FIXTURE_SCORED}"));
        let scores: Vec<(&str, Option<u32>)> =
            all.iter().map(|f| (f.name.as_str(), f.score)).collect();
        assert_eq!(scores, [("Hild", None), ("Ead", Some(970))]);
    }

    /// The names of `all` in the Graveyard screen's order.
    fn ranked(all: Vec<Fallen>) -> Vec<String> {
        by_score(all).into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn the_highest_score_comes_first_then_the_most_recent() {
        let at = |name: &str, score, when| Fallen {
            name: name.into(),
            score: Some(score),
            when,
            ..Fallen::default()
        };
        let all = vec![at("Low", 10, 30), at("High", 50, 10), at("Old", 10, 5)];
        assert_eq!(ranked(all), ["High", "Low", "Old"]);
    }

    #[test]
    fn a_scored_entry_comes_before_every_unscored_one() {
        let all = parse(&format!("{FIXTURE_0_14}{FIXTURE_SCORED}"));
        // Hild has far more experience, but no score.
        assert_eq!(ranked(all), ["Ead", "Hild"]);
    }

    #[test]
    fn unscored_entries_go_by_experience_then_level_then_the_most_recent() {
        let all = parse(&format!("{FIXTURE_0_11}{FIXTURE_0_14}"));
        // Hild has experience; the rest read 0 and go by level: Tamsin 31, Brakka 7, Wynn 0.
        assert_eq!(ranked(all.clone()), ["Hild", "Tamsin", "Brakka", "Wynn"]);
        // Equal level: the most recent first; equal in all, the last written first.
        let at = |name: &str, when| Fallen {
            name: name.into(),
            level: 3,
            when,
            ..Fallen::default()
        };
        let all = vec![at("Old", 10), at("New", 20), at("Twin", 10)];
        assert_eq!(ranked(all), ["New", "Twin", "Old"]);
    }

    #[test]
    fn deaths_are_appended_and_the_dead_come_most_recent_first_the_petrified_marked() {
        let dir = std::env::temp_dir().join(format!("ascmearc-graveyard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = GraveyardStore::at(dir.clone());
        assert_eq!(store.read().len(), 0);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join(FILE_NAME), FIXTURE_0_11).expect("fixture");
        let stone = |name: &str, when| Fallen {
            name: name.into(),
            race: "human".into(),
            cause: STONE.into(),
            when,
            ..Fallen::default()
        };
        assert_eq!(store.remember(&stone("Osric", 1_800_000_000)), Ok(true));
        assert_eq!(store.remember(&stone("Eadgyth", 1_700_000_000)), Ok(true));
        // Append-only: what was there is there still, byte for byte.
        let text = std::fs::read_to_string(dir.join(FILE_NAME)).expect("read");
        assert!(text.starts_with(FIXTURE_0_11), "{text}");
        assert_eq!(store.read().len(), 5);
        // All the dead go to the run, the petrified marked, each with how they died in words.
        let content = crate::test_support::CONTENT.clone();
        let dead = store.dead(&content);
        assert_eq!(dead.len(), 5);
        let petrified: Vec<&str> = (dead.iter())
            .filter(|f| f.petrified)
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(petrified, ["Osric", "Brakka", "Eadgyth"]);
        assert_eq!(dead[0].death, "Turned to stone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The file as it is once runs have ended both ways: the fallen, then one who left by the
    /// showcase's cart road (a loss), one who left with Stonebiter (a victory), and another death.
    const MIXED: &str = r#"
[[fallen]]
name = "Brakka"
cause = "stone"
level = 7

[[departed]]
name = "Bram"
race = "human"
class = "warrior"
level = 2
xp = 40
place = "The Quarry, The Showcase"
age = 30
when = 1793318400
version = "0.27.0"
ending = "the_cart_road"

[[departed]]
name = "Hild"
ending = "stonebiters_road"
a_field = "a later version added"

[[fallen]]
name = "Wynn"
cause = "starved"
"#;

    #[test]
    fn a_mixed_file_reads_the_fallen_and_the_departed_apart() {
        let fallen: Vec<String> = parse(MIXED).into_iter().map(|f| f.name).collect();
        assert_eq!(
            fallen,
            ["Brakka", "Wynn"],
            "the departed are never the fallen"
        );
        let departed = parse_departed(MIXED);
        let names: Vec<&str> = departed.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Bram", "Hild"]);
        assert_eq!((departed[0].xp, departed[0].age), (40, 30));
        // Only the loss is listed in the Graveyard, the most recent first.
        let content = crate::test_support::CONTENT.clone();
        let lost: Vec<String> = (losses(departed, &content).into_iter())
            .map(|d| d.name)
            .collect();
        assert_eq!(lost, ["Bram"]);
        // A row this content lacks has no known outcome: not listed.
        let unknown = Departed {
            ending: "no_such_road".into(),
            ..Departed::default()
        };
        assert!(!unknown.loss(&content));
    }

    /// The run is given the winners too, to stand on Cēaptūn's pedestals: every
    /// departed, the most recent first, each with the row's record.
    #[test]
    fn the_run_is_given_every_departed_winners_too() {
        let dir = std::env::temp_dir().join(format!(
            "ascmearc-graveyard-departed-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join(FILE_NAME), MIXED).expect("the file");
        let content = crate::test_support::CONTENT.clone();
        let departed = GraveyardStore::at(dir.clone()).departed(&content);
        let _ = std::fs::remove_dir_all(&dir);
        let names: Vec<&str> = departed.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Hild", "Bram"]);
        assert!(departed.iter().all(|d| !d.record.is_empty()));
    }

    #[test]
    fn a_file_an_older_version_wrote_has_no_departed() {
        assert!(parse_departed(FIXTURE_0_11).is_empty());
        assert_eq!(parse(FIXTURE_0_11).len(), 3);
    }

    /// A reader from before `[[departed]]` cut the file only at `[[fallen]]`: a departed table
    /// falls into the fallen entry before it, which still reads, and is ignored (the design
    /// review's check).
    #[test]
    fn an_older_reader_ignores_the_departed() {
        let mut chunks: Vec<String> = Vec::new();
        for line in MIXED.lines() {
            if line.trim_start().starts_with("[[fallen]]") {
                chunks.push(String::new());
            }
            if let Some(chunk) = chunks.last_mut() {
                chunk.push_str(line);
                chunk.push('\n');
            }
        }
        let names: Vec<String> = (chunks.iter())
            .filter_map(|c| c.parse::<toml::Table>().ok())
            .filter_map(|mut t| match t.remove("fallen") {
                Some(toml::Value::Array(entries)) => Some(entries),
                _ => None,
            })
            .flatten()
            .filter_map(|e| e.try_into::<Fallen>().ok())
            .map(|f| f.name)
            .collect();
        assert_eq!(names, ["Brakka", "Wynn"]);
    }

    #[test]
    fn a_departure_is_written_with_its_ending_and_reads_back() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "quarry", None).expect("world");
        assert!(Departed::of_ending(&w, 0).is_none(), "not ended yet");
        for action in
            ascmearc_simulation::action::parse_actions("move:W move:W*4 depart").expect("text")
        {
            w.apply(&action);
        }
        let departed = Departed::of_ending(&w, 1_793_318_400).expect("ended");
        assert_eq!(departed.ending, "the_cart_road");
        assert_eq!(departed.place, "The Quarry, The Showcase");
        assert!(Fallen::of_death(&w, 0).is_none(), "leaving is no death");
        assert_eq!(
            parse_departed(&departed.to_text()),
            std::slice::from_ref(&departed)
        );
        assert!(parse(&departed.to_text()).is_empty());
    }

    #[test]
    fn a_death_is_written_with_its_cause() {
        let content = crate::test_support::CONTENT.clone();
        let spec = "dwarf,warrior".parse().expect("spec");
        let mut w = World::start_run(content, "showcase", None, Some(&spec), Some("Brakka"), true)
            .expect("world");
        assert!(Fallen::of_death(&w, 0).is_none(), "not dead yet");
        w.apply(&Action::GrantXp(50));
        for _ in 0..4 {
            w.apply(&Action::Afflict("stiffening".into()));
        }
        let fallen = Fallen::of_death(&w, 1_793_318_400).expect("dead");
        assert_eq!(fallen.name, "Brakka");
        assert_eq!(fallen.xp, 50);
        assert_eq!(
            (fallen.race.as_str(), fallen.class.as_str()),
            ("dwarf", "warrior")
        );
        assert_eq!(fallen.cause, STONE, "{fallen:?}");
        assert_eq!(parse(&fallen.to_text()), [fallen]);
    }

    #[test]
    fn a_character_the_profane_took_is_written_with_the_gifts_they_held() {
        let content = crate::test_support::CONTENT.clone();
        let spec = "human,warrior".parse().expect("spec");
        let mut w = World::start_run(content.clone(), "showcase", None, Some(&spec), None, true)
            .expect("world");
        let gifts: Vec<String> = (content.profane().iter())
            .filter(|g| g.drawn())
            .map(|g| content.talents().get(g.talent).id.clone())
            .collect();
        for id in gifts {
            w.apply(&Action::Profane(id));
        }
        // The thirteenth's doom comes with the first moment lived after its day.
        for action in ascmearc_simulation::action::parse_actions("skip:13d wait").expect("actions")
        {
            w.apply(&action);
        }
        let fallen = Fallen::of_death(&w, 1_793_318_400).expect("taken");
        assert_eq!(fallen.cause, PROFANE, "{fallen:?}");
        assert!(!fallen.gifts.is_empty());
        for id in &fallen.gifts {
            let talent = content.talents().id(id).expect("a talent");
            assert!(content.profane().gift(talent).is_some(), "{id}");
        }
        assert_eq!(parse(&fallen.to_text()), [fallen]);
    }
}
