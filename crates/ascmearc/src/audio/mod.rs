//! The client's sound (docs/design/audio.md §2, `docs/dev/audio.md` "In the game"): what the
//! game's thread does for a sound, which is to say what should be heard and nothing more. It
//! renders nothing, holds no buffer, and frees none (the owner's rule): the host's set-up
//! thread renders, with the maker this module gives it, and its audio thread mixes.
//!
//! - `files.rs`: the sound files loaded, and their event map's names given their numbers.
//! - `set.rs`: the sound set packed once, and a buffer's number.
//! - `makers.rs`: the makers given to the host; `playing.rs`: a piece as it sounds.
//! - `ui.rs`: the interface's sounds: what it did this frame, as plays by the event map.
//! - `turn.rs`: a shown turn's perceived happenings, each at the moment the presentation shows
//!   it.
//! - `world.rs`: the director: a shown turn's happenings as plays, by the event map and the
//!   burst rules.
//! - `music.rs`: the music: which piece the place cues, as stream commands (docs/design/music.md
//!   §12.3).
//! - `levels.rs`: the levels' music: which piece of the place's list plays, and the fades between.
//! - `bosses.rs`: whose music plays over it: the foes the player fights that name some.
//!
//! Each frame [`Sound::frame`] says the levels (from the `[audio]` settings), the mixer's
//! numbers when they changed (from the content's mix and limits files: the first of them is
//! what lets the host open a device), the sound set once a device is open, and the plays that
//! start within the frame, and the music's stream commands. With the sound off the mixer's
//! numbers are never sent, so no device opens and nothing is rendered; turned off later, the
//! master is 0 and the music stops. `--no-audio` gives the host no maker at all.
//!
//! **The schedule**: a play asked for with a delay waits here until the frame its moment falls
//! in, and is sent with the remainder as its delay, under one frame long, so the mixer starts it
//! to the sample (docs/design/audio.md §5.3). A sound that started less than its cooldown before
//! does not start again (§5.5). Before the set is sent, in a capture, and with frozen visual
//! time, nothing plays and nothing waits. **New input completes a running turn**: when the next
//! turn is shown, what the last one still had waiting is dropped, but an alert (§5.3). Only the
//! turn a frame ends on is heard: a frame that applies several actions sounds the last.

mod bosses;
mod files;
mod levels;
mod makers;
mod music;
mod playing;
mod set;
mod turn;
mod ui;
mod world;

use crate::client::watch::{Seen, Tracked};
use crate::frontend::{
    Audio, AudioParams, BUS_ALERTS, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC, BUS_WORLD,
    BUSES, BufferMaker, InputEvent, MixParams, Play, RenderAhead, StreamMaker,
};
use crate::game::{Game, GameContent};
use crate::render::rng::Rng;
use crate::settings::AudioSettings;
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::files::music::Place;
use ascmearc_sfx::{Category, Mix};
use ascmearc_simulation::content::LevelKind;
pub use files::load;
pub use makers::{MUSIC, MusicMaker, SetMaker, Stage};
pub use set::Packed;
use std::collections::BTreeMap;
use std::sync::Arc;
pub use ui::Ui;

/// The client's side of the sound.
#[derive(Debug)]
pub struct Sound {
    /// `--no-audio`: the host gets no maker.
    off: bool,
    /// Whether the host has said a device is open (`AudioOpened`), and not closed since.
    open: bool,
    /// The host said the sound has stopped for the run (`AudioStopped`), and the player has not
    /// been told yet.
    untold: bool,
    /// The sounds the numbers and the set are of; another (the Mods screen's Apply) sends
    /// them again.
    sounds: Option<Arc<Sounds>>,
    /// The mixer's numbers last sent: they are sent again only when they change.
    mix: Option<MixParams>,
    /// The content's set, packed when it is first sent.
    packed: Option<Packed>,
    /// Whether the content's set has been sent. The host keeps it across devices: a device
    /// that opens again needs nothing from the client.
    sent: bool,
    /// Seconds since the client started, by the frames' `dt`: the schedule's clock.
    clock: f64,
    /// Plays asked for that start in a later frame, with the moment each starts.
    waiting: Vec<(f64, ui::Request)>,
    /// When each sound (by its group) last started, for its cooldown, and the variation slot it
    /// played: its next start takes the next.
    started: BTreeMap<u32, (f64, u32)>,
    /// Plays asked for so far: the next play's loudness jitter.
    count: u32,
    /// The run whose turns are heard, and the last of its actions heard.
    run: Seen,
    applied: Option<u64>,
    /// The creature types the last shown turn's snapshot showed, by actor (`turn.rs`).
    known: turn::Known,
    /// The happenings of a turn shown since the last frame, for it to play.
    shown: Option<Vec<turn::Perceived>>,
    /// Where the player is, for the music: the title until the client says otherwise.
    place: Option<Place>,
    /// The performance the player heard in the last shown turn, placed (`music.rs`).
    placed: Option<music::Placed>,
    /// The music the player's place names (`levels.rs`).
    border: levels::Border,
    /// The foes met that name music (`bosses.rs`).
    bosses: bosses::Bosses,
    /// When the client first showed each level of the run, by its id, on the schedule's
    /// clock: where a performance there began (`music.rs`).
    levels: BTreeMap<String, f64>,
    /// What the music has been told.
    music: music::Music,
    /// Whose artists sing and play it.
    stage: Stage,
}

impl Sound {
    /// The client's sound; `no_audio` is `--no-audio`.
    pub fn new(no_audio: bool) -> Sound {
        Sound {
            off: no_audio,
            open: false,
            untold: false,
            sounds: None,
            mix: None,
            packed: None,
            sent: false,
            clock: 0.0,
            waiting: Vec::new(),
            started: BTreeMap::new(),
            count: 0,
            run: Seen::default(),
            applied: None,
            known: turn::Known::new(),
            shown: None,
            place: Some(Place::Title),
            placed: None,
            border: levels::Border::default(),
            bosses: bosses::Bosses::default(),
            levels: BTreeMap::new(),
            music: music::Music::new(crate::ui::new_run_screen::fresh_seed()),
            stage: Stage::default(),
        }
    }

    /// Where the player is, for the music: in a run or not, and whether the death screen is
    /// open ([`music::place`]).
    pub fn place(&mut self, run: bool, death: bool) {
        self.place = music::place(run, death);
    }

    /// Reads the run's last shown turn, once: what the player perceived happen in it, for the
    /// frame to play. `motion` is the effect's switch: without it every moment is the turn's
    /// start. Nothing of it reaches the simulation.
    pub fn turn(&mut self, run: Option<&Tracked<Game>>, content: &GameContent, motion: bool) {
        let Some(run) = run else {
            (self.applied, self.shown, self.placed) = (None, None, None);
            self.known.clear();
            self.levels.clear();
            self.border = levels::Border::default();
            self.bosses = bosses::Bosses::default();
            return;
        };
        if self.run.changed(run.made()) {
            // A new run: its actions count from the start, its actors are others, and its
            // levels begin when they are shown.
            self.applied = None;
            self.known.clear();
            self.levels.clear();
            self.border = levels::Border::default();
            self.bosses = bosses::Bosses::default();
        }
        if self.off {
            return;
        }
        let view = run.world.perception();
        let level = view.level_id();
        if !self.levels.contains_key(level) {
            self.levels.insert(level.to_owned(), self.clock);
        }
        let before = self.applied.replace(run.applied);
        if before == Some(run.applied) {
            return;
        }
        let far = match view.level_kind() {
            LevelKind::Overworld => 1,
            _ => 0,
        };
        self.border.cross(
            level,
            (view.music()).and_then(|music| levels::List::of(music, &content.2)),
            before.map_or(0, |before| run.applied.saturating_sub(before) as u32),
            content.1.mix().music.levels.border[far],
        );
        self.bosses.turn(
            run.world.turn(),
            bosses::seen(run, &content.2),
            &run.fallen_since(before.unwrap_or(0)),
            content.1.mix().music.levels.lost,
        );
        let since = self.levels.get(level).copied().unwrap_or(self.clock);
        self.placed = music::heard(run, &content.2, since);
        self.shown = Some(turn::happenings(
            run,
            (&content.3, &content.1),
            motion,
            &mut self.known,
        ));
    }

    /// The maker the host renders the set's buffers with, asked for once when it starts; none
    /// with `--no-audio`.
    pub fn maker(&self) -> Option<Box<dyn BufferMaker>> {
        (!self.off).then(|| Box::new(SetMaker::default()) as Box<dyn BufferMaker>)
    }

    /// The stream makers, each with the kind of piece it builds, asked for once when the host
    /// starts, after [`Sound::maker`]; none with `--no-audio`. `auto` is the
    /// Music quality's tier whose players Auto begins with ([`MusicMaker::new`]).
    pub fn streams(&self, auto: usize) -> Vec<(u16, Box<dyn StreamMaker>)> {
        if self.off {
            return Vec::new();
        }
        vec![(
            MUSIC,
            Box::new(MusicMaker::new(self.stage.clone(), auto)) as Box<dyn StreamMaker>,
        )]
    }

    /// The host's news: a device opened or closed, or the sound stopped for the run.
    pub fn event(&mut self, event: &InputEvent) {
        match event {
            InputEvent::AudioOpened { .. } => self.open = true,
            InputEvent::AudioClosed => self.open = false,
            &InputEvent::AudioStarted { slot, piece, late } => {
                self.music.started(slot, piece, late.into());
            }
            InputEvent::AudioStopped => (self.open, self.untold) = (false, true),
            _ => {}
        }
    }

    /// Whether the player is to be told now that the sound has stopped: `true` once, the first
    /// time it is asked after the host said so.
    pub fn tell_stopped(&mut self) -> bool {
        std::mem::take(&mut self.untold)
    }

    /// Whether a play asked for starts in a later frame: it is sent in the frame before it
    /// starts, so frames come at their usual pace until it is.
    pub fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// This frame's sound, for `content` under `settings`: `acts` are what the interface did,
    /// `dt` the seconds since the last frame, and `quiet` a capture's or frozen visual time's,
    /// in which nothing plays.
    pub fn frame(
        &mut self,
        settings: &AudioSettings,
        content: &GameContent,
        acts: &[Ui],
        dt: f32,
        quiet: bool,
    ) -> Audio {
        let mut audio = Audio {
            params: params(settings),
            ..Audio::default()
        };
        let dt = f64::from(dt.max(0.0));
        self.clock += dt;
        if !self.off {
            self.stage.set(&content.1);
            audio.streams = self.music.frame(&music::Now {
                settings,
                content,
                place: self.place,
                placed: self.placed.as_ref(),
                border: &self.border,
                bosses: &self.bosses,
                open: self.open,
                quiet,
                clock: self.clock,
            });
            if self.music.over() {
                self.bosses.over();
            }
        }
        if self.off || !settings.sound {
            self.waiting.clear();
            self.shown = None;
            return audio;
        }
        let sounds = &content.1;
        if !self
            .sounds
            .as_ref()
            .is_some_and(|of| Arc::ptr_eq(of, sounds))
        {
            self.sounds = Some(Arc::clone(sounds));
            (self.packed, self.sent) = (None, false);
            // A play waiting, and a cooldown, are numbered in the old set.
            self.waiting.clear();
            self.started.clear();
            let mix = mix_params(content);
            if self.mix != Some(mix) {
                self.mix = Some(mix);
                audio.mix = Some(mix);
            }
        }
        if self.open && !self.sent {
            self.sent = true;
            let packed = self.packed.get_or_insert_with(|| Packed::of(sounds));
            audio.sounds = Some(packed.set.clone());
        }
        match &self.packed {
            Some(packed) if self.sent && self.open && !quiet => {
                let mut asked = ui::requests(acts, sounds, packed, settings, &mut self.count);
                if let Some(seen) = self.shown.take() {
                    // The next turn completes the last: what of it waits is dropped, but an alert.
                    (self.waiting).retain(|(_, r)| !r.turn || r.play.bus == BUS_ALERTS);
                    asked.extend(world::requests(
                        &seen,
                        sounds,
                        packed,
                        settings,
                        &mut self.count,
                    ));
                }
                let now = self.clock;
                (self.waiting).extend(asked.into_iter().map(|r| (now + r.delay, r)));
                audio.plays = self.due(dt);
            }
            _ => {
                self.waiting.clear();
                self.shown = None;
            }
        }
        audio
    }

    /// The plays that start before the next frame, which is taken to be as far off as this one
    /// was from the last; a sound still in its cooldown is dropped. The slot is picked here, where
    /// a play is certain to be heard, so that a dropped one skips none.
    fn due(&mut self, dt: f64) -> Vec<Play> {
        let (now, horizon) = (self.clock, self.clock + dt);
        let mut plays = Vec::new();
        let started = &mut self.started;
        self.waiting.retain(|&(at, request)| {
            if at > horizon {
                return true;
            }
            let group = request.play.group;
            let slot = match started.get(&group) {
                Some(&(last, _)) if at - last < request.cooldown => return false,
                Some(&(_, slot)) => (slot + 1) % request.slots,
                None => 0,
            };
            started.insert(group, (at, slot));
            plays.push(Play {
                buffer: request.play.buffer + slot,
                delay: (at - now).max(0.0) as f32,
                ..request.play
            });
            false
        });
        plays
    }
}

/// A volume row's gain: `(percent / 100)²`, which the ear hears as an even slider; 0 is silence.
fn gain(percent: u8) -> f32 {
    let share = f32::from(percent) / 100.0;
    share * share
}

/// The bus a category of sound plays on.
pub fn bus(category: Category) -> u8 {
    match category {
        Category::Interface => BUS_INTERFACE,
        Category::World => BUS_WORLD,
        Category::Combat => BUS_COMBAT,
        Category::Magic => BUS_MAGIC,
        Category::Alerts => BUS_ALERTS,
        // A patch is never played as a sound (the set holds none): its notes are a stream's.
        Category::Music => BUS_MUSIC,
    }
}

/// The levels and the speakers: the master, and the four rows on the six buses (§6.2; the
/// Music row, docs/design/music.md §12.4). Ambience has no row yet and plays at the master.
fn params(settings: &AudioSettings) -> AudioParams {
    let mut buses = [1.0; BUSES];
    buses[usize::from(BUS_INTERFACE)] = gain(settings.interface);
    for bus in [BUS_WORLD, BUS_COMBAT, BUS_MAGIC] {
        buses[usize::from(bus)] = gain(settings.game);
    }
    buses[usize::from(BUS_ALERTS)] = gain(settings.alerts);
    buses[usize::from(BUS_MUSIC)] = gain(settings.music);
    AudioParams {
        master: if settings.sound {
            gain(settings.master)
        } else {
            0.0
        },
        buses,
        mute_unfocused: settings.mute_unfocused,
        speakers: settings.speakers,
    }
}

/// The gain a play of a sound of `mix` holds the other buses at (§6.3): none with reduced audio.
fn duck(mix: &Mix, settings: &AudioSettings) -> f32 {
    if settings.reduced {
        1.0
    } else {
        linear(-mix.duck)
    }
}

/// The key of the plays' loudness draws: another stream than any picture's.
const JITTER_KEY: u64 = 0x6a69_7474_6572_6761;

/// How much quieter, in dB (0 or below), the play numbered `count` of the sound of `group`
/// under `mix` is: up to its `jitter.gain` (docs/design/audio.md §3.4), drawn evenly from
/// `count` and `group`. Never core's random numbers, so sound cannot move the simulation.
fn jitter(mix: &Mix, group: u32, count: u32) -> f64 {
    if mix.jitter_gain <= 0.0 {
        return 0.0;
    }
    let draw = Rng::new(JITTER_KEY ^ u64::from(group), u64::from(count)).unit();
    -mix.jitter_gain * f64::from(draw)
}

/// Decibels as a linear gain.
fn linear(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

/// The mixer's numbers from the content's mix file, and the cache's size from its limits.
fn mix_params(content: &GameContent) -> MixParams {
    let sounds = &content.1;
    let mix = sounds.mix();
    let mut spares = [false; BUSES];
    for &category in &mix.duck.spares {
        spares[usize::from(bus(category))] = true;
    }
    MixParams {
        voices: mix.voices.count,
        steal_fade: mix.voices.steal_fade as f32,
        smooth: mix.levels.smooth as f32,
        duck_attack: mix.duck.attack as f32,
        duck_release: mix.duck.release as f32,
        spares,
        limiter_ceiling: linear(mix.limiter.ceiling),
        limiter_lookahead: mix.limiter.lookahead as f32,
        limiter_release: mix.limiter.release as f32,
        wake: mix.setup.wake as f32,
        cache_mb: sounds.limits().cache_mb as f32,
        resume_fade: mix.music.resume_fade as f32,
        ahead: RenderAhead {
            lead: mix.music.ahead.lead as f32,
            spare_cores: mix.music.ahead.spare_cores,
            most_threads: mix.music.ahead.most_threads,
        },
    }
}

#[cfg(test)]
mod bosses_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod levels_tests;
#[cfg(test)]
mod music_tests;
#[cfg(test)]
mod placed_tests;
#[cfg(test)]
mod playing_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod ui_tests;
