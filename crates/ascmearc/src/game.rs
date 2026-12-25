//! The running game: owns the simulation and applies player actions.

use crate::cli::Args;
use crate::client::watch::Tracked;
use crate::looks::Looks;
use crate::save::{Resume, SaveStore};
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::files::music::Pieces;
use ascmearc_simulation::character::CharacterSpec;
use ascmearc_simulation::content::{Content, ContentError, ContentFiles};
use ascmearc_simulation::hunger::Hunger;
use ascmearc_simulation::lang::{Entry, Msg};
use ascmearc_simulation::messages::MessageLog;
use ascmearc_simulation::replay::{Divergence, Replay};
use ascmearc_simulation::world::{ActorId, WorldError};
use ascmearc_simulation::{Action, Event, Outcome, World};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Loaded content, shared by the menu (scenario list) and every run, and beside it the sounds
/// and the pieces that answer what happens, and the looks it is drawn with.
#[derive(Debug, Clone)]
pub struct GameContent(
    pub Arc<Content>,
    pub Arc<Sounds>,
    pub Arc<Pieces>,
    pub Arc<Looks>,
);

impl GameContent {
    /// Loads the content of `files`, then its looks, sounds, and music; the error names the file,
    /// and the mod it is from.
    pub fn load(files: &ContentFiles) -> Result<Self, String> {
        let load = || {
            let content = Content::load(files)?;
            let (sounds, music) = crate::audio::load(files, &content)?;
            let looks = Looks::load(files, &content)?;
            Ok(Self(
                Arc::new(content),
                Arc::new(sounds),
                Arc::new(music),
                Arc::new(looks),
            ))
        };
        load().map_err(|e: ContentError| format!("invalid content: {e}"))
    }

    /// Every glyph the content and the looks may draw (for building the glyph atlas).
    pub fn glyphs(&self) -> BTreeSet<char> {
        let mut glyphs = self.0.glyphs();
        glyphs.extend(self.3.glyphs());
        glyphs
    }
}

/// The content files named by the command line, before any mod: the built-in copy unless
/// `--content-dir`.
pub fn base_files(args: &Args) -> Result<ContentFiles, String> {
    match &args.content_dir {
        Some(dir) => ascmearc_assets::from_dir(dir)
            .map_err(|e| format!("cannot read content from {}: {e}", dir.display())),
        None => Ok(ascmearc_assets::files()),
    }
}

/// Loads the content named by the command line, with the mods of `--mod`, or else those turned
/// on in `settings` (desktop, `mods.rs`). The second value is for the main menu's notice: why the
/// mods turned on could not be used, the game starting without them.
pub fn load_content(
    args: &Args,
    settings: &crate::settings::Settings,
) -> Result<(GameContent, Option<Msg>), String> {
    let mut files = base_files(args)?;
    // Held parsed from the load's check: shown at startup without a second parse.
    files.will_show(&settings.language);
    #[cfg(not(target_arch = "wasm32"))]
    return crate::mods::load_at_startup(args, &settings.mods, files);
    #[cfg(target_arch = "wasm32")]
    {
        GameContent::load(&files).map(|content| (content, None))
    }
}

/// The run in progress (`Client::run`): the simulation, and what the client keeps beside it.
/// It exists only while a run is in progress: the main menu runs without one.
pub struct Game {
    pub world: World,
    /// Events from the most recent turn, for presentation.
    pub last_outcome: Outcome,
    /// How many actions this session applied: presentation that must read each outcome once,
    /// even one that took no turn (a dev spell effect), watches it.
    pub applied: u64,
    /// Whom the player saw die this session, each with `applied` after the action: a frame that
    /// applies several shows only the last one's events ([`Game::fallen_since`]).
    pub fallen: Vec<(u64, ActorId)>,
    /// The character's save id (`save::SaveStore`): every way of saving writes its files.
    pub save_id: String,
    /// The run was made here and has not been shown yet: New run's Start, or a windowed start
    /// that makes a run (not resumed, replayed, or captured). The app opens the story screen
    /// over its first turn once (`ui::screens::on_run_start`); nothing of it is saved.
    pub story_due: bool,
    /// The last action left the player hungrier, in Hungry or worse: its
    /// message waits at `--more--` however short (`ui::more`), and input queued behind it is
    /// dropped ([`apply_queued`]). Presentation only; nothing of it is saved.
    pub hunger_stop: bool,
    /// The message log as it was when the player last acted: what was logged since is this
    /// turn's news, which the message line shows first ([`Game::unread`], `ui::more`).
    read: MessageLog,
    /// Present with `--record`: the run so far, saved after every action.
    recorder: Option<(Replay, PathBuf)>,
    /// The action under way ([`Game::begin`]): a run between its steps, the steps it took, and
    /// the player's hunger before it.
    running: Option<(Action, u32, Option<Hunger>)>,
}

impl Game {
    /// A fresh run of `scenario` as `character` (the scenario's if `None`) named `name` (the
    /// run's default if `None`), e.g. from the main menu, with a new save id from `store`: it
    /// never touches another character's save. The player chose this character, so it starts
    /// with its starting kit.
    pub fn new_run(
        content: Arc<Content>,
        store: &SaveStore,
        scenario: &str,
        seed: Option<u64>,
        character: Option<&CharacterSpec>,
        name: Option<&str>,
    ) -> Result<Self, String> {
        let world = World::start_run(content, scenario, seed, character, name, true)
            .map_err(|e| format!("cannot start scenario `{scenario}`: {e}"))?;
        // The run's first words (the welcome) are news, and its story is told.
        Ok(Self {
            read: MessageLog::default(),
            story_due: true,
            ..Self::new_character(world, store)
        })
    }

    /// A game around a world loaded elsewhere (a saved character's run), saved as `save_id`,
    /// its messages all read.
    pub fn from_world(world: World, save_id: String) -> Self {
        Self {
            read: world.log().clone(),
            world,
            last_outcome: Outcome::default(),
            applied: 0,
            fallen: Vec::new(),
            save_id,
            story_due: false,
            hunger_stop: false,
            recorder: None,
            running: None,
        }
    }

    /// A game around a fresh run, with a new save id from `store`.
    fn new_character(world: World, store: &SaveStore) -> Self {
        let name = world.character().map_or("", |c| c.name.as_str());
        let id = store.new_id(name);
        Self::from_world(world, id)
    }

    /// Character `id`'s saved run, if it is usable.
    pub fn resumed(store: &SaveStore, id: &str, content: &Arc<Content>) -> Resume {
        match store.resume(id, content) {
            Resume::Loaded(mut world) => {
                tracing::info!("resumed {id} at turn {}", world.turn());
                world.notice(crate::ui::text::save::WELCOME_BACK);
                Resume::Loaded(world)
            }
            other => other,
        }
    }

    /// Starts the game the command line asks for: the character played last, a replay, or the
    /// scenario (as `--character` named `--name`, else the scenario's). Only used when the main
    /// menu is skipped.
    pub fn start(args: &Args, content: Arc<Content>) -> Result<Self, String> {
        let mut failure = None;
        let store = SaveStore::from_args(args);
        if SaveStore::resumes(args)
            && let Some(last) = store.last_played()
        {
            match Self::resumed(&store, &last.id, &content) {
                Resume::Loaded(world) => return Ok(Self::from_world(*world, last.id)),
                Resume::Failed(message) => failure = Some(message),
                Resume::NoSave => {}
            }
        }
        let mut last_outcome = Outcome::default();
        let mut read = MessageLog::default();
        // A run made here, in a window, tells its story as it begins.
        let mut story_due = false;
        let (world, replay) = match &args.replay {
            Some(path) => {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                let replay =
                    Replay::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
                if let Some(note) = replay.build_note(&content) {
                    eprintln!("ascmearc: warning: {}: {note}", path.display());
                }
                (replay.check_mods(&content)).map_err(|e| format!("{}: {e}", path.display()))?;
                // The dead lie in its graves as in a run's, and the departed stand on its plinths
                // (`graveyard.rs`), out of the hashes.
                let graves = crate::graveyard::GraveyardStore::from_args(args);
                let dead = (graves.dead(&content), graves.departed(&content));
                let (world, divergence, outcome, before) = play_replay(&replay, content, dead)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                if let Some(divergence) = divergence {
                    eprintln!("ascmearc: warning: {}: {divergence}", path.display());
                }
                (last_outcome, read) = (outcome, before);
                (world, Some(replay))
            }
            None => {
                let scenario = &args.scenario_name(&content).to_owned();
                let name = args.name.as_deref();
                if let Some(spec) = &args.character {
                    spec.check_open(&content)?;
                }
                // `--talents` picks for `--character`, else for the scenario's own character.
                let talents = args
                    .talents
                    .as_deref()
                    .map(ascmearc_simulation::world::parse_talents);
                let character = match &talents {
                    Some(picks) => ascmearc_simulation::world::chosen_with_talents(
                        &content,
                        scenario,
                        args.character.as_ref(),
                        picks,
                    ),
                    None => args.character.clone(),
                };
                // A character chosen with `--character`, `--name`, or `--talents` starts with
                // its kit; the scenario's own (`--scenario` alone) with the scenario's pack.
                let kit = args.character.is_some() || name.is_some() || talents.is_some();
                let character = character.as_ref();
                let mut world =
                    World::start_run(content, scenario, args.seed, character, name, kit)
                        .map_err(|e| format!("cannot start scenario `{scenario}`: {e}"))?;
                // The dead name its statues and gravestones, and the departed stand on its
                // plinths (`graveyard.rs`).
                let graves = crate::graveyard::GraveyardStore::from_args(args);
                let dead = graves.dead(world.content());
                world.set_graveyard(dead, graves.departed(world.content()));
                if let Some(message) = failure {
                    world.notice(message);
                }
                let replay = args.record.is_some().then(|| Replay::new(&world));
                story_due = !args.headless();
                (world, replay)
            }
        };
        let recorder = args.record.clone().zip(replay).map(|(path, r)| (r, path));
        let game = Self {
            last_outcome,
            read,
            recorder,
            story_due,
            ..Self::new_character(world, &store)
        };
        game.save_recording();
        Ok(game)
    }

    /// Applies `action` whole, recording it if `--record` is on: a run is taken to its end
    /// (tests' way; input's is presented step by step, [`Game::begin`]).
    #[cfg(test)]
    pub fn apply(&mut self, action: &Action) {
        self.begin(action);
        while self.world.run_pending() {
            self.go_on();
        }
    }

    /// Applies `action`, recording it if `--record` is on once it is over. A run takes only its
    /// first step here: the client takes the others one a frame ([`Game::go_on`]), so each is
    /// shown, until it ends or a key stops it ([`Game::halt`]). A run still under way is
    /// taken to its end first.
    pub fn begin(&mut self, action: &Action) {
        while self.world.run_pending() {
            self.go_on();
        }
        self.read = self.world.log().clone();
        let hunger = self.world.perception().own_hunger();
        self.running = Some((action.clone(), 0, hunger));
        let outcome = self.world.start(action);
        self.stepped(outcome, false);
    }

    /// The world as a save holds it: with a run under way, a copy halted there
    /// ([`World::halt`]), its action over; the run itself goes on. The world itself otherwise.
    pub fn settled_world(&self) -> std::borrow::Cow<'_, World> {
        if !self.world.run_pending() {
            return std::borrow::Cow::Borrowed(&self.world);
        }
        let mut world = self.world.clone();
        world.halt();
        std::borrow::Cow::Owned(world)
    }

    /// Whether the run under way is an hour's wait.
    pub fn waits(&self) -> bool {
        matches!(self.running, Some((Action::Rest, ..)))
    }

    /// The next step of the run under way ([`Game::begin`]); nothing without one.
    pub fn go_on(&mut self) {
        if self.world.run_pending() {
            let outcome = self.world.go_on();
            self.stepped(outcome, false);
        }
    }

    /// Stops the run under way after the step it took last ([`World::halt`]); nothing without
    /// one.
    pub fn halt(&mut self) {
        if self.world.run_pending() {
            let outcome = self.world.halt();
            self.stepped(outcome, true);
        }
    }

    /// A step of the action under way was taken (all of it, for any but a run), or the run was
    /// `halted`: its outcome is presented, and once the action is over, it is judged (the
    /// hunger) and recorded.
    fn stepped(&mut self, outcome: Outcome, halted: bool) {
        for (level, seed) in &outcome.fallbacks {
            tracing::warn!("{level} of seed {seed} is a plain cave: its generator failed");
        }
        self.applied += 1;
        let died = outcome.events.iter().filter_map(|event| match event {
            Event::Died { actor, .. } => Some((self.applied, *actor)),
            _ => None,
        });
        self.fallen.extend(died);
        self.last_outcome = outcome;
        if let Some(running) = &mut self.running
            && !halted
        {
            running.1 += 1;
        }
        if self.world.run_pending() {
            return;
        }
        let Some((action, steps, before)) = self.running.take() else {
            return;
        };
        self.hunger_stop = match (before, self.world.perception().own_hunger()) {
            (Some(before), Some(now)) => Hunger::worsens(before, now),
            _ => false,
        };
        if let Some((replay, _)) = &mut self.recorder {
            replay.push_halted(&action, halted.then_some(steps), &self.world);
        }
        self.save_recording();
    }

    /// Whom the player saw die in the actions after the first `applied`, in order.
    pub fn fallen_since(&self, applied: u64) -> Vec<ActorId> {
        let from = self.fallen.partition_point(|&(at, _)| at <= applied);
        self.fallen[from..].iter().map(|&(_, id)| id).collect()
    }

    /// Counts every message logged so far as read: the world was replaced (a snapshot loaded).
    pub fn mark_read(&mut self) {
        self.read = self.world.log().clone();
    }

    /// This turn's news: the messages logged since the player last acted (since the run began,
    /// for a new run), oldest first. A message read before and logged again since (folded into
    /// the same entry, `(×2)`) is news again, with its count.
    pub fn unread(&self) -> Vec<&Entry> {
        let log: Vec<&Entry> = self.world.log().iter().collect();
        let from = unread_from(&self.read, &log);
        log[from..].to_vec()
    }

    /// Rewrites the `--record` file; a failure is reported but never stops the game.
    fn save_recording(&self) {
        if let Some((replay, path)) = &self.recorder
            && let Err(err) = std::fs::write(path, replay.to_json())
        {
            eprintln!("ascmearc: cannot write recording {}: {err}", path.display());
        }
    }
}

/// Where the messages logged since `read` begin in `log`. The log only grows at its end (a
/// message logged again in a row folds into the last entry) and drops its oldest entries beyond
/// its capacity, so what is left of `read` lines up with the start of `log`: all of it but its
/// last entry as it was, that one perhaps repeated since (then it is news again). With nothing
/// read, or nothing lining up (more news than the log keeps), everything is news.
fn unread_from(read: &MessageLog, log: &[&Entry]) -> usize {
    let read: Vec<&Entry> = read.iter().collect();
    let Some((last, before)) = read.split_last() else {
        return 0;
    };
    for dropped in 0..=before.len() {
        let kept = &before[dropped..];
        let n = kept.len();
        if log.len() > n && log[..n] == *kept && log[n].id == last.id && log[n].args == last.args {
            return if log[n] == *last { n + 1 } else { n };
        }
    }
    0
}

/// Plays `replay` like [`Replay::play`], also returning the outcome of its last step, so
/// presentation shows that turn's events (e.g. a splash in a `--capture`), and the message log
/// before it, so the message line shows that turn's messages as news.
fn play_replay(
    replay: &Replay,
    content: Arc<Content>,
    (dead, departed): (
        Vec<ascmearc_simulation::world::Fallen>,
        Vec<ascmearc_simulation::world::Departed>,
    ),
) -> Result<(World, Option<Divergence>, Outcome, MessageLog), WorldError> {
    let mut start = replay.start(content)?;
    start.set_graveyard(dead, departed);
    let mut head = replay.clone();
    let Some(last) = head.steps.pop() else {
        let (world, divergence) = replay.play_from(start);
        return Ok((world, divergence, Outcome::default(), MessageLog::default()));
    };
    let other_build = replay.build_note(start.content()).is_some();
    let (mut world, mut divergence) = head.play_from(start);
    // Another build's replay stops where it diverged (`Replay::play_from`).
    if other_build && divergence.is_some() {
        return Ok((world, divergence, Outcome::default(), MessageLog::default()));
    }
    let before = world.log().clone();
    let outcome = last.apply(&mut world);
    let actual = world.state_hash();
    if divergence.is_none() && actual != last.hash {
        divergence = Some(Divergence {
            step: head.steps.len(),
            action: last.action,
            expected: last.hash,
            actual,
        });
    }
    Ok((world, divergence, outcome, before))
}

/// A gameplay action requested by input (or a replay): the client's queue of them
/// (`Client::actions`) is what the frame's input asked for, applied by [`apply_queued`].
#[derive(Debug, Clone)]
pub struct PlayerAction(pub Action);

/// Applies the actions input asked for this frame (the game is changed only if there are any). A
/// worsening hunger state stops the player: the actions after it, a held key's
/// repeats, are dropped. So does a step behind another that would ask first from where the first
/// left the player (a known trap, deep water: `input::asks_first`): input asked about it from the
/// cell before, as the frame's presses are all read before any is applied. A run takes
/// its first step here ([`Game::begin`]) and the next ones in the frames after; a press behind it
/// stops it after that step, and is dropped.
pub fn apply_queued<'a>(actions: impl Iterator<Item = &'a PlayerAction>, game: &mut Tracked<Game>) {
    let mut stopped = false;
    for (i, PlayerAction(action)) in actions.enumerate() {
        if game.world.run_pending() {
            game.halt();
            stopped = true;
        }
        if stopped {
            continue;
        }
        if i > 0 && crate::input::asks_first(&game.world.perception(), action) {
            stopped = true;
            continue;
        }
        game.begin(action);
        stopped = game.hunger_stop;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::messages::CAPACITY;
    use ascmearc_simulation::{Dir, Pos};
    use clap::Parser;

    fn texts(messages: &[&Entry]) -> Vec<String> {
        use crate::test_support::CONTENT;
        let keys = ascmearc_simulation::lang::written_key;
        (messages.iter())
            .map(|m| ascmearc_simulation::messages::english(&CONTENT, m, &keys))
            .collect()
    }

    #[test]
    fn unread_is_what_was_logged_since_the_mark() {
        let mut read = MessageLog::default();
        let mut log = MessageLog::default();
        log.push(1, ascmearc_simulation::lang::literal("A"));
        let news = |read: &MessageLog, log: &MessageLog| {
            let all: Vec<&Entry> = log.iter().collect();
            texts(&all[unread_from(read, &all)..])
        };
        // Nothing read: everything is news.
        assert_eq!(news(&read, &log), ["A"]);
        read = log.clone();
        assert!(news(&read, &log).is_empty());
        log.push(2, ascmearc_simulation::lang::literal("B"));
        log.push(2, ascmearc_simulation::lang::literal("C"));
        assert_eq!(news(&read, &log), ["B", "C"]);
        // The last one read, logged again, is news again with its count.
        read = log.clone();
        log.push(3, ascmearc_simulation::lang::literal("C"));
        log.push(3, ascmearc_simulation::lang::literal("D"));
        assert_eq!(news(&read, &log), ["C (×2)", "D"]);
    }

    #[test]
    fn unread_lines_up_after_the_full_log_drops_its_oldest() {
        let mut log = MessageLog::default();
        for i in 0..CAPACITY {
            log.push(
                i as u64,
                ascmearc_simulation::lang::literal(format!("m{i}")),
            );
        }
        let read = log.clone();
        for i in 0..5 {
            log.push(1000, ascmearc_simulation::lang::literal(format!("n{i}")));
        }
        let all: Vec<&Entry> = log.iter().collect();
        assert_eq!(all.len(), CAPACITY);
        assert_eq!(
            texts(&all[unread_from(&read, &all)..]),
            ["n0", "n1", "n2", "n3", "n4"]
        );
        // More news than the log keeps: all of it is news.
        for i in 0..CAPACITY {
            log.push(2000, ascmearc_simulation::lang::literal(format!("o{i}")));
        }
        let all: Vec<&Entry> = log.iter().collect();
        assert_eq!(unread_from(&read, &all), 0);
    }

    #[test]
    fn a_new_run_starts_with_news_and_each_action_marks_what_was_read() {
        let content = crate::test_support::CONTENT.clone();
        let store = SaveStore::from_args(&Args::parse_from(["ascmearc", "--capture", "x.png"]));
        let mut game = Game::new_run(content, &store, "showcase", None, None, None).expect("run");
        assert!(texts(&game.unread())[0].starts_with("Welcome to Showcase."));
        for action in
            ascmearc_simulation::action::parse_actions("move:N*3 open:N").expect("actions")
        {
            game.apply(&action);
        }
        assert_eq!(texts(&game.unread()), ["You open the door."]);
        game.apply(&Action::Wait);
        assert!(game.unread().is_empty());
        // A resumed run has read everything so far.
        let resumed = Game::from_world(game.world, "tamsin-1".into());
        assert!(resumed.unread().is_empty());
    }

    #[test]
    fn whoever_fell_in_an_earlier_action_of_a_frame_is_told_with_the_last() {
        let world = World::new(crate::test_support::CONTENT.clone(), "showcase", None);
        let mut game = Game::from_world(world.expect("scenario starts"), "tamsin-1".into());
        for id in 1..4 {
            let died = Event::Died {
                actor: ActorId(id),
                at: Pos::new(0, 0),
                of: None,
            };
            let outcome = Outcome {
                events: vec![died],
                ..Outcome::default()
            };
            game.stepped(outcome, false);
        }
        assert_eq!(game.fallen_since(1), [ActorId(2), ActorId(3)]);
        assert_eq!(game.fallen_since(3), []);
    }

    #[test]
    fn replays_keep_the_last_steps_events() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content.clone(), "showcase", None).expect("scenario starts");
        let mut replay = Replay::new(&world);
        for action in [Action::Move(Dir::N), Action::Move(Dir::N)] {
            world.apply(&action);
            replay.push(&action, &world);
        }
        let (played, divergence, outcome, _) =
            play_replay(&replay, content.clone(), Default::default()).expect("replay plays");
        assert_eq!(divergence, None);
        assert_eq!(played.state_hash(), world.state_hash());
        assert!(matches!(
            outcome.events.as_slice(),
            [Event::ActorMoved { .. }, ..]
        ));

        replay.steps.last_mut().expect("two steps").hash ^= 1;
        let (_, divergence, ..) =
            play_replay(&replay, content.clone(), Default::default()).expect("replay plays");
        assert_eq!(divergence.map(|d| d.step), Some(1));
        replay.steps.clear();
        let (_, _, outcome, _) =
            play_replay(&replay, content, Default::default()).expect("empty replay plays");
        assert_eq!(outcome, Outcome::default());
    }

    /// Only a run made here, in a window, has its story due: New run's Start, or a windowed
    /// `--character` start; never a capture, a replay, or a resumed character.
    #[test]
    fn only_a_run_made_in_a_window_has_its_story_due() {
        let content = crate::test_support::CONTENT.clone();
        let dir = std::env::temp_dir().join(format!("ascmearc-story-{}", std::process::id()));
        let saves = dir.to_string_lossy().into_owned();
        let start = |extra: &[&str]| {
            let mut argv = vec!["ascmearc", "--save-dir", saves.as_str(), "--new"];
            argv.extend(extra);
            Game::start(&Args::parse_from(argv), content.clone()).expect("starts")
        };
        let windowed = start(&["--character", "dwarf,warrior"]);
        assert!(windowed.story_due);
        assert!(!windowed.world.perception().story().is_empty());
        let captured = start(&["--character", "dwarf,warrior", "--capture", "x.png"]);
        assert!(!captured.story_due);
        let replay = dir.join("run.json");
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(&replay, Replay::new(&windowed.world).to_json()).expect("replay");
        let replayed = start(&["--replay", &replay.to_string_lossy()]);
        assert!(!replayed.story_due);
        let resumed = Game::from_world(windowed.world, "dagny-1".into());
        assert!(!resumed.story_due);
        let store = SaveStore::from_args(&Args::parse_from(["ascmearc", "--save-dir", &saves]));
        let spec: CharacterSpec = "dwarf,warrior".parse().expect("a character");
        let new = Game::new_run(content, &store, "showcase", None, Some(&spec), None);
        assert!(new.expect("starts").story_due);
        std::fs::remove_dir_all(&dir).ok();
    }
}
