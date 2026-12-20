//! Replays: a scenario, a seed, the character, and the actions taken, with the state hash after
//! every step. Replaying verifies the hashes and reports the first step that diverges.
//!
//! JSON shape (hashes are 16-digit hex strings, actions use the text syntax of [`Action`]):
//!
//! ```json
//! { "game_version": "0.1.0", "scenario": "showcase", "seed": 1,
//!   "character": { "race": "dwarf", "class": "warrior" },
//!   "name": "Brakka",
//!   "steps": [ { "action": "move:N", "hash": "0123456789abcdef" } ] }
//! ```
//!
//! `character` is left out for a run without one (a scenario that gives the player's eyes and
//! stats itself); a replay without it starts as the scenario's character, so replays recorded
//! before characters existed still load. `name` is the character's name, left out with the
//! character; a replay without it gives the character the run's default name
//! ([`default_name`](crate::character::default_name)), so replays recorded before names
//! existed still load. `mods` lists the content mods the run was played with (#1731; `{ "id":
//! "pride_month", "version": "1.0.0" }` each, in order), left out without any: a replay plays
//! only on content with the same mods ([`Replay::check_mods`]). Text mods are never listed and
//! never checked (#1892).
//!
//! `campaigns` (the campaigns the recording build's content held, the `showcase` test world among
//! them in a developer build) and `content` (its [`Content::fingerprint_for`] of the run's
//! campaign, 16 hex digits) name the build with `game_version`. Played in another build, a replay
//! is warned about ([`Replay::build_note`]) and plays only up to its first diverging step; in the
//! same build it plays on past one, so the state can be inspected. Every step carries its hash, so
//! the divergence can always be told: a step without one does not parse.

use crate::action::Action;
use crate::character::CharacterSpec;
use crate::content::{Content, ModStamp, describe_mods};
use crate::world::{World, WorldError};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::sync::Arc;

/// Why a replay could not be loaded or did not reproduce.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReplayError {
    #[error("invalid replay: {0}")]
    Parse(String),
    #[error(transparent)]
    World(#[from] WorldError),
    #[error("{0}")]
    Diverged(Divergence),
    /// Recorded with other mods than the content has (#1731), each set in words.
    #[error("the replay was recorded {recorded}, but the content was loaded {loaded}")]
    OtherMods { recorded: String, loaded: String },
}

/// The first step whose resulting state hash differs from the recorded one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
    /// Zero-based index into [`Replay::steps`].
    pub step: usize,
    pub action: Action,
    pub expected: u64,
    pub actual: u64,
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "replay diverged at step {} (`{}`): expected state hash {:016x}, got {:016x}",
            self.step, self.action, self.expected, self.actual
        )
    }
}

/// One applied action and the state hash after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    #[serde(with = "action_text")]
    pub action: Action,
    /// A run a key stopped (#3603): the steps it took, the first included
    /// ([`World::apply_halted`]). Left out for every other action, and a run taken to its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(with = "hash_hex")]
    pub hash: u64,
}

impl Step {
    /// Applies the step's action to `world`: a halted run as far as it went.
    pub fn apply(&self, world: &mut World) -> crate::action::Outcome {
        match self.steps {
            Some(steps) => world.apply_halted(&self.action, steps),
            None => world.apply(&self.action),
        }
    }
}

/// A recorded run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub game_version: String,
    pub scenario: String,
    pub seed: u64,
    /// The character the run started as; `None` for the scenario's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<CharacterSpec>,
    /// The character's name; `None` for the run's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether the run started with the character's starting kit (a character the player
    /// chose; [`World::start_run`]); left out when false, so replays from before kits load.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kit: bool,
    /// The content mods laid over the content, in order (#1731; text mods never, #1892); left
    /// out without any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<ModStamp>,
    /// The campaigns of the recording build's content, in order (module docs).
    pub campaigns: Vec<String>,
    /// The recording build's content fingerprint for the run's campaign (module docs).
    #[serde(with = "hash_hex")]
    pub content: u64,
    pub steps: Vec<Step>,
}

impl Replay {
    /// An empty replay starting from the scenario, seed, and character of `world` (which should
    /// be fresh).
    pub fn new(world: &World) -> Self {
        Self {
            game_version: crate::GAME_VERSION.to_string(),
            scenario: world.scenario().to_string(),
            seed: world.seed(),
            // As chosen: a half-elf's, not the human they are by the time the run starts.
            character: world.lineage_spec(),
            name: world.character().map(|c| c.name.clone()),
            kit: world.started_with_kit(),
            mods: world.content().content_mods().to_vec(),
            campaigns: campaigns(world.content()),
            content: world.content().fingerprint_for(&world.state().campaign),
            steps: Vec::new(),
        }
    }

    /// Records `action`, which has just been applied to `world`.
    pub fn push(&mut self, action: &Action, world: &World) {
        self.push_halted(action, None, world);
    }

    /// Records `action`, which has just been applied to `world`: a run a key stopped after
    /// `steps` of it ([`Step::steps`]).
    pub fn push_halted(&mut self, action: &Action, steps: Option<u32>, world: &World) {
        self.steps.push(Step {
            action: action.clone(),
            steps,
            hash: world.state_hash(),
        });
    }

    /// Parses a replay from JSON.
    pub fn from_json(text: &str) -> Result<Self, ReplayError> {
        serde_json::from_str(text).map_err(|e| ReplayError::Parse(e.to_string()))
    }

    /// Pretty-printed JSON with a trailing newline.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("replay serializes to JSON");
        text.push('\n');
        text
    }

    /// A warning when another build recorded it (another version, campaigns, or content),
    /// naming both builds. Replays are not pinned as saves are (docs/dev/saves.md): played in
    /// any build, their state hashes are the check, and another build's stops where they first
    /// diverge ([`Replay::play_from`]).
    pub fn build_note(&self, content: &Content) -> Option<String> {
        let campaign = (content.scenario(&self.scenario))
            .and_then(|s| s.campaign.as_deref())
            .unwrap_or_default();
        let recorded = build(&self.game_version, &self.campaigns, self.content);
        let playing = build(
            crate::GAME_VERSION,
            &campaigns(content),
            content.fingerprint_for(campaign),
        );
        (recorded != playing).then(|| {
            format!("recorded by {recorded}, played by {playing}: played until its hashes diverge")
        })
    }

    /// Whether `content` was loaded with the content mods this replay was recorded with.
    pub fn check_mods(&self, content: &Content) -> Result<(), ReplayError> {
        if self.mods == content.content_mods() {
            return Ok(());
        }
        Err(ReplayError::OtherMods {
            recorded: describe_mods(&self.mods),
            loaded: describe_mods(content.content_mods()),
        })
    }

    /// A fresh world at the start of this replay.
    pub fn start(&self, content: Arc<Content>) -> Result<World, WorldError> {
        World::start_run(
            content,
            &self.scenario,
            Some(self.seed),
            self.character.as_ref(),
            self.name.as_deref(),
            self.kit,
        )
    }

    /// Plays every step, returning the final world and the first divergence, if any. Playing
    /// continues past a divergence so the state can still be inspected.
    pub fn play(&self, content: Arc<Content>) -> Result<(World, Option<Divergence>), WorldError> {
        Ok(self.play_from(self.start(content)?))
    }

    /// Plays every step on `world`, a world [`Replay::start`] made (given the run's graveyard,
    /// say: `World::set_graveyard`, which the hashes leave out), as [`Replay::play`] does; a
    /// replay of another build ([`Replay::build_note`]) only up to its first diverging step.
    pub fn play_from(&self, mut world: World) -> (World, Option<Divergence>) {
        let other_build = self.build_note(world.content()).is_some();
        let mut divergence = None;
        for (step, recorded) in self.steps.iter().enumerate() {
            if other_build && divergence.is_some() {
                break;
            }
            recorded.apply(&mut world);
            let actual = world.state_hash();
            if actual != recorded.hash && divergence.is_none() {
                divergence = Some(Divergence {
                    step,
                    action: recorded.action.clone(),
                    expected: recorded.hash,
                    actual,
                });
            }
        }
        (world, divergence)
    }

    /// Plays every step on `world` and on a twin of it saved and loaded after every step: the
    /// first step after which the two differ, and the parts of the state that differ. Rules that
    /// read what a save drops, or iterate in an unstable order, show here.
    pub fn save_divergence(&self, mut world: World) -> Option<(usize, Vec<String>)> {
        let content = world.content().clone();
        let load = |w: &World| {
            let bytes = crate::save::try_encode(w).expect("the state saves");
            crate::save::decode(&bytes, content.clone()).expect("a save loads")
        };
        let mut twin = load(&world);
        for (step, recorded) in self.steps.iter().enumerate() {
            recorded.apply(&mut world);
            recorded.apply(&mut twin);
            twin = load(&twin);
            if twin.state_hash() != world.state_hash() {
                return Some((step, world.state().differing_parts(twin.state())));
            }
        }
        None
    }

    /// Plays the replay and verifies every hash.
    pub fn run(&self, content: Arc<Content>) -> Result<World, ReplayError> {
        self.check_mods(&content)?;
        match self.play(content)? {
            (world, None) => Ok(world),
            (_, Some(divergence)) => Err(ReplayError::Diverged(divergence)),
        }
    }
}

/// The campaigns `content` holds, in order.
fn campaigns(content: &Content) -> Vec<String> {
    (content.campaigns().iter()).map(|c| c.id.clone()).collect()
}

/// A build in words: its version, campaigns, and content fingerprint.
fn build(version: &str, campaigns: &[String], content: u64) -> String {
    format!(
        "version {version} with the campaigns {} (content {content:016x})",
        campaigns.join(", ")
    )
}

/// Serde adapter: actions as their text syntax.
mod action_text {
    use super::*;

    pub fn serialize<S: Serializer>(action: &Action, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(action)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Action, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Serde adapter: hashes as 16-digit hex (JSON numbers lose precision above 2^53 in many tools).
mod hash_hex {
    use super::*;

    pub fn serialize<S: Serializer>(hash: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&format_args!("{hash:016x}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        let text = String::deserialize(d)?;
        u64::from_str_radix(&text, 16).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::parse_actions;

    fn content() -> Arc<Content> {
        crate::test_support::builtin()
    }

    fn recorded(actions: &str) -> Replay {
        let mut world = World::new(content(), "showcase", None).expect("world");
        let mut replay = Replay::new(&world);
        for action in parse_actions(actions).expect("actions") {
            world.apply(&action);
            replay.push(&action, &world);
        }
        replay
    }

    #[test]
    fn replay_reproduces_and_round_trips_through_json() {
        let replay = recorded("move:N move:N wait move:E");
        let parsed = Replay::from_json(&replay.to_json()).expect("parse");
        assert_eq!(parsed, replay);
        let world = parsed.run(content()).expect("verifies");
        assert_eq!(world.state_hash(), replay.steps[3].hash);
    }

    /// A replay records its mods (#1731), plays with the same, and is refused with others.
    #[test]
    fn replays_record_their_mods() {
        let plain = recorded("wait");
        assert!(!plain.to_json().contains("\"mods\""));
        let stamp = ModStamp {
            id: "pride_month".into(),
            version: "1.0.0".into(),
        };
        let mod_files = crate::content::pride_month();
        let mut files = crate::content::ContentFiles::builtin();
        files.overlay(
            stamp,
            mod_files.iter().map(|(p, t)| (p.as_str(), t.as_str())),
        );
        let modded = Arc::new(Content::load(&files).expect("the mod loads"));
        let err = plain.run(modded.clone()).expect_err("other mods");
        assert_eq!(
            err.to_string(),
            "the replay was recorded without mods, but the content was loaded with the mod \
             pride_month 1.0.0"
        );
        let mut world = World::new(modded.clone(), "showcase", None).expect("world");
        let mut replay = Replay::new(&world);
        world.apply(&Action::Wait);
        replay.push(&Action::Wait, &world);
        let json: serde_json::Value = serde_json::from_str(&replay.to_json()).expect("json");
        assert_eq!(json["mods"][0]["id"], "pride_month");
        assert_eq!(json["mods"][0]["version"], "1.0.0");
        replay.run(modded).expect("the same mods");
        assert!(replay.run(content()).is_err());
    }

    /// A text mod (#1892) is never recorded nor required: a replay made without the example
    /// text mod plays with it, and one made with it plays without it.
    #[test]
    fn a_text_mod_never_refuses_a_replay() {
        let mod_files = crate::content::test_mod("creaky_doors");
        let mut files = crate::content::ContentFiles::builtin();
        let stamp = ModStamp {
            id: "creaky_doors".into(),
            version: "1.0.0".into(),
        };
        files.overlay(
            stamp,
            mod_files.iter().map(|(p, t)| (p.as_str(), t.as_str())),
        );
        let text = Arc::new(Content::load(&files).expect("the mod loads"));
        recorded("wait move:N")
            .run(text.clone())
            .expect("plays with it");
        let mut world = World::new(text, "showcase", None).expect("world");
        let mut replay = Replay::new(&world);
        world.apply(&Action::Wait);
        replay.push(&Action::Wait, &world);
        assert!(!replay.to_json().contains("\"mods\""));
        replay.run(content()).expect("plays without it");
    }

    #[test]
    fn json_shape_is_documented_shape() {
        let json: serde_json::Value =
            serde_json::from_str(&recorded("wait").to_json()).expect("json");
        assert_eq!(json["scenario"], "showcase");
        assert_eq!(json["character"]["race"], "human");
        assert_eq!(json["character"]["class"], "thief");
        assert_eq!(json["steps"][0]["action"], "wait");
        assert_eq!(json["steps"][0]["hash"].as_str().map(str::len), Some(16));
    }

    #[test]
    fn a_replay_of_a_half_elf_records_the_half_elf() {
        // A lineage's character is its race by the time the run starts (a human holding the
        // half-elf template): the replay must name the lineage chosen, or it replays a human.
        let half_elf: CharacterSpec = "half_elf,bard".parse().expect("a character");
        let world =
            World::with_character(content(), "showcase", Some(9), Some(&half_elf)).expect("world");
        assert_eq!(Replay::new(&world).character.as_ref(), Some(&half_elf));
    }

    #[test]
    fn replays_record_and_reproduce_the_character() {
        let dwarf: CharacterSpec = "dwarf,ascetic".parse().expect("a character");
        let mut world =
            World::with_character(content(), "showcase", Some(9), Some(&dwarf)).expect("world");
        let mut replay = Replay::new(&world);
        assert_eq!(replay.character.as_ref(), Some(&dwarf));
        for action in parse_actions("move:N wait").expect("actions") {
            world.apply(&action);
            replay.push(&action, &world);
        }
        let parsed = Replay::from_json(&replay.to_json()).expect("parse");
        let played = parsed.run(content()).expect("verifies");
        assert_eq!(played.character().map(|c| &c.spec), Some(&dwarf));
        assert_eq!(played.character(), world.character());
        assert_eq!(played.state_hash(), world.state_hash());
        // Without the character, the run is the scenario's human thief: another state.
        let mut theirs = parsed.clone();
        theirs.character = None;
        assert!(matches!(
            theirs.run(content()),
            Err(ReplayError::Diverged(_))
        ));
        // An unknown race is an error, not a silent fallback.
        let mut unknown = parsed;
        unknown.character = Some("orc,ascetic".parse().expect("a character"));
        assert!(matches!(
            unknown.run(content()),
            Err(ReplayError::World(WorldError::Character(_)))
        ));
    }

    #[test]
    fn replays_without_a_character_start_as_the_scenarios() {
        let old = r#"{"game_version":"0.3.0","scenario":"showcase","seed":1,
            "campaigns":[],"content":"0000000000000000","steps":[]}"#;
        let replay = Replay::from_json(old).expect("loads");
        assert_eq!(replay.character, None);
        // Another build's replay plays (replays are not pinned), with a warning to say.
        let note = replay.build_note(&content()).expect("another build");
        assert!(note.starts_with("recorded by version 0.3.0 "), "{note}");
        let world = replay.run(content()).expect("starts");
        assert_eq!(
            world.character().map(|c| c.spec.to_string()).as_deref(),
            Some("human,thief")
        );
        // And it is written back without one.
        assert!(!replay.to_json().contains("character"));
        // Recorded before names: the scenario's own name for its own character.
        assert_eq!(replay.name, None);
        assert_eq!(world.character().map(|c| c.name.as_str()), Some("Tamsin"));
    }

    #[test]
    fn replays_record_and_reproduce_the_name() {
        let dwarf: CharacterSpec = "dwarf,warrior".parse().expect("a character");
        let mut world = World::with_character_named(
            content(),
            "showcase",
            Some(4),
            Some(&dwarf),
            Some("Brakka"),
        )
        .expect("world");
        let mut replay = Replay::new(&world);
        assert_eq!(replay.name.as_deref(), Some("Brakka"));
        for action in parse_actions("move:N wait").expect("actions") {
            world.apply(&action);
            replay.push(&action, &world);
        }
        let json: serde_json::Value = serde_json::from_str(&replay.to_json()).expect("json");
        assert_eq!(json["name"], "Brakka");
        let played = Replay::from_json(&replay.to_json())
            .expect("parse")
            .run(content())
            .expect("verifies");
        assert_eq!(played.character().map(|c| c.name.as_str()), Some("Brakka"));
        // The name is saved and hashed: another name is another state.
        let mut renamed = replay.clone();
        renamed.name = Some("Hilde".into());
        assert!(matches!(
            renamed.run(content()),
            Err(ReplayError::Diverged(_))
        ));
        // Without one, a character other than the scenario's gets one of their race's names.
        let mut unnamed = replay;
        unnamed.name = None;
        let (world, _) = unnamed.play(content()).expect("starts");
        let name = world.character().map(|c| c.name.clone()).expect("a name");
        assert!(
            content().names().offered("dwarf").contains(&name.as_str()),
            "{name}"
        );
        // A name that is not one is an error.
        let mut bad = Replay::new(&played);
        bad.name = Some(" ".into());
        assert!(matches!(
            bad.run(content()),
            Err(ReplayError::World(WorldError::Character(_)))
        ));
    }

    #[test]
    fn reports_the_first_diverging_step() {
        let mut replay = recorded("wait wait wait");
        replay.steps[1].hash ^= 1;
        replay.steps[2].hash ^= 1;
        match replay.run(content()) {
            Err(ReplayError::Diverged(d)) => {
                assert_eq!(d.step, 1);
                assert_eq!(d.action, Action::Wait);
            }
            other => panic!("expected divergence, got {other:?}"),
        }
    }

    #[test]
    fn unknown_scenario_and_bad_json_are_errors() {
        let mut replay = recorded("wait");
        replay.scenario = "nope".into();
        assert!(matches!(replay.run(content()), Err(ReplayError::World(_))));
        assert!(matches!(
            Replay::from_json("{ \"scenario\": 1 }"),
            Err(ReplayError::Parse(_))
        ));
        let bad_action = r#"{"game_version":"x","scenario":"showcase","seed":1,
            "steps":[{"action":"dance","hash":"00"}]}"#;
        assert!(Replay::from_json(bad_action).is_err());
    }

    /// A replay names the build that made it; played in another build it is warned about,
    /// naming both, and plays only up to its first diverging step.
    #[test]
    fn another_builds_replay_warns_and_stops_where_it_diverges() {
        let mut replay = recorded("wait wait wait");
        assert_eq!(replay.build_note(&content()), None, "the same build");
        replay.campaigns.push("elsewhere".into());
        let note = replay.build_note(&content()).expect("another build");
        assert!(note.contains("elsewhere"), "{note}");
        assert!(note.contains("played by"), "{note}");
        replay.steps[1].hash ^= 1;
        let (world, divergence) = replay.play(content()).expect("plays");
        assert_eq!(divergence.map(|d| d.step), Some(1));
        assert_eq!(
            world.state_hash(),
            replay.steps[1].hash ^ 1,
            "stopped after step 1"
        );
    }

    /// Long runs (a tour with a rest, a fight, a cast) reach the same state at every step when
    /// saved and loaded after each action.
    #[test]
    fn long_runs_play_alike_saved_and_loaded_after_every_action() {
        for (scenario, character, actions) in [
            (
                "showcase",
                None,
                "move:NE move:E*2 pickup move:W*3 move:N*2 open:N move:N*2 run:E run:W rest:8h",
            ),
            ("arena", None, "move:NE*6 wait*40"),
            (
                "arena",
                Some("human,wizard"),
                "levelup:auto move:NE*4 use:magic_missile:27,8 use:magic_missile:27,8 wait*5 rest:1h",
            ),
        ] {
            let spec: Option<CharacterSpec> = character.map(|c| c.parse().expect("a character"));
            let world =
                World::with_character(content(), scenario, None, spec.as_ref()).expect("world");
            crate::test_support::replays_and_saves(world, actions);
        }
    }

    /// A step without its state hash, whose divergence could not be told, is refused.
    #[test]
    fn a_step_without_a_hash_is_refused() {
        let text = recorded("wait").to_json();
        let unhashed = text.replace(
            &format!("\"hash\": \"{:016x}\"", recorded("wait").steps[0].hash),
            "\"x\": 0",
        );
        assert_ne!(text, unhashed);
        let err = Replay::from_json(&unhashed).expect_err("refused");
        assert!(err.to_string().contains("missing field `hash`"), "{err}");
    }
}
