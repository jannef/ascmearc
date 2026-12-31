//! The music (docs/design/music.md §12.3): a small state machine read once a frame, which
//! **sends commands and holds nothing that sounds**: no stream, no cursor, no position. The
//! host's set-up thread builds and starts the streams (`makers.rs`'s [`MusicMaker`]), and its
//! audio thread plays them; after a device change the host resumes the piece at the same beat
//! by itself, and the client sends nothing.
//!
//! - **Load**: once a device has opened, each piece a cue names, and each the levels need when
//!   they first do, once a content (the bytes core packed, with the Music quality setting:
//!   `ascmearc_music::request`). Another content (the
//!   Mods screen's Apply), or another Music quality, stops what plays and forgets the old pieces
//!   first.
//! - **Play**: the place's cue in slot 0 on the music bus, once the place has held for
//!   `[music].start_delay`, from bar 1, faded in over `fade_in`; then mono (the Speakers on Mono).
//! - **Places** ([`place`]): the title with no run, death while the death screen is open; in a
//!   run, the levels' music (`levels.rs`), after the same `start_delay`, its clock standing still
//!   while no device is open.
//! - **Stop**: when the place is left (a run begins or is continued, the death screen leads to
//!   the title), over `fade_out`; when the Music row reaches 0 or the sound is switched off,
//!   over `mute_fade`. A place entered again plays its piece again from bar 1, after
//!   `start_delay`; so does the Music row raised from 0, or the sound switched on again.
//! - **Mono**: a `Set` whenever the Speakers go to or from Mono while a piece plays.
//! - **A piece placed in the world** (docs/dev/music.md "A piece placed in the world"):
//!   a performer's, in slot 1 on the music bus, while the player hears it ([`Placed`], from the
//!   shown turn's perception: `PerceptionView::played`), in a run and not on the death screen.
//!   It is started where the performance has got to on its own clock, the seconds since the
//!   client first showed the level (a mark in the first part past its end names the pass, in
//!   `ascmearc_music::MusicStream::at`), faded in over `[music.placed].fade`; placed by the
//!   effects' law (`world.rs`'s `placing`: the pan, the gain by distance when the instrument
//!   is seen, the heard volume's gain and muffle when it is not), its gain gliding over
//!   `[music.placed].glide` and its balance and muffle the stream's own controls
//!   (`ascmearc_sfx::music::{PAN, MUFFLE}`); and stopped over `fade` when the player no
//!   longer hears it (the performer gone or not playing, the player out of earshot), over
//!   `mute_fade` when the row reaches 0. **Priority**: the title's cue
//!   never plays in a run; a boss's music (`bosses.rs`) plays over a performance and the level's,
//!   a performance heard silences the level's for as long, and the death screen stops them all as
//!   its own begins.
//!   **A troupe's** (several performers of one piece) is one stream of a part each ([`Together`](crate::frontend::Together)), so that each is
//!   heard from where they stand, by the part's own controls ([`of_part`]) under the slot's full gain, its level gliding as the gain does; the part of one
//!   the player doesn't hear is silent. Heard anew, a troupe begins with a scene of its programme drawn by chance, and
//!   goes on from there; out of hearing for less than `[music.levels].remember`, it is met where it has got to.
//!
//! In a capture and with frozen visual time nothing plays, as no effect does; `--no-audio` gives
//! no maker and sends nothing.
//!
//! [`MusicMaker`]: super::makers::MusicMaker

use super::bosses::Bosses;
use super::levels::{AT_ONCE, Border, Levels};
use super::makers::MUSIC;
use super::{linear, world};
use crate::frontend::{BUS_MUSIC, GLIDE, LEVEL, Mark, StreamCommand, of_part};
use crate::game::GameContent;
use crate::render::rng::Rng;
use crate::settings::AudioSettings;
use ascmearc_music::{Part, Quality};
use ascmearc_sfx::files::music::{MusicPiece, Pieces, Place, SceneOf};
use ascmearc_sfx::music::{MONO, MUFFLE, PAN};
use ascmearc_simulation::noise::Volume;
use ascmearc_simulation::perception::Played;
use std::sync::Arc;

/// The slot a place's piece plays in.
const SLOT: u8 = 0;

/// The slot a piece placed in the world plays in.
const PLACED: u8 = 1;

/// A performance the player hears this turn, as the client places it.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The piece, by its index among the content's.
    pub piece: u32,
    /// Whether a troupe plays it.
    pub troupe: bool,
    /// Where it is heard from: the one performer, or each of the troupe in the order of its parts, `None` for one the
    /// player doesn't hear.
    pub spots: Vec<Option<Spot>>,
    /// The schedule's clock when the client first showed the level: the performance's start.
    pub since: f64,
}

/// Where a performer is to the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The instrument, or the singer, in cells right of and below where the player looks from.
    pub offset: (i32, i32),
    /// How loud it is to the player.
    pub volume: Volume,
    /// Whether the player sees it.
    pub seen: bool,
}

/// What slot 1 was told: its piece, the mono, and the gain, balance, and muffle last sent of each performer.
#[derive(Clone, Debug, PartialEq)]
struct Sent {
    piece: u32,
    mono: bool,
    spots: Vec<(f32, f32, f32)>,
}

/// A troupe's performance, whether the player hears it or not.
#[derive(Clone, Copy, Debug)]
struct Performance {
    /// Its piece, and the level's start: another run's or another level's is another performance.
    of: (u32, f64),
    /// The clock at the beginning of its programme's first scene, had it begun with that one.
    began: f64,
    /// The clock when the player last heard it.
    heard: f64,
}

/// What the client has told the host of the music.
#[derive(Debug, Default)]
pub struct Music {
    /// The pieces whose cued ones were loaded, their numbers (each its index among the
    /// pieces), and the quality they were loaded at.
    loaded: Option<(Arc<Pieces>, Vec<u32>, Quality)>,
    /// The place the player is in, and the clock when it began.
    place: Option<(Option<Place>, f64)>,
    /// The piece slot 0 was told to play, and the mono it was last told.
    playing: Option<(u32, bool)>,
    /// What slot 1, the placed piece's, was told.
    placed: Option<Sent>,
    /// The troupe's performance heard last.
    troupe: Option<Performance>,
    /// What the scenes a troupe begins with are drawn from, and how many were drawn. The client's alone: no state of
    /// the run and no replay knows of it.
    draws: (u64, u64),
    /// The levels' music, in slots 2 and 3, with its own clock: the seconds a device was open.
    levels: Levels,
    heard: f64,
    /// The clock at the last frame.
    last: f64,
}

/// One frame's view of the client, for the music.
pub struct Now<'a> {
    pub settings: &'a AudioSettings,
    pub content: &'a GameContent,
    /// Where the player is: a place with a cue, or none (a run, for now): [`place`].
    pub place: Option<Place>,
    /// The performance the player hears, in a run: [`Placed`].
    pub placed: Option<&'a Placed>,
    /// What the player's place names, in a run (`levels.rs`).
    pub border: &'a Border,
    /// The bosses met there, whose music plays over it.
    pub bosses: &'a Bosses,
    /// Whether a device is open (the host said `AudioOpened`).
    pub open: bool,
    /// A capture's or frozen visual time's: nothing plays.
    pub quiet: bool,
    /// The schedule's clock, in seconds.
    pub clock: f64,
}

/// The performance `game`'s last shown turn let the player hear, the loudest a cue of `music`
/// gives a piece (a performer with no cue is silent), placed from where the player looks from
/// (`PerceptionView::played`: perception only); `since` is when the client first showed the level.
pub fn heard(game: &crate::game::Game, music: &Pieces, since: f64) -> Option<Placed> {
    let view = game.world.perception();
    let content = game.world.content();
    let id = |played: &Played| &content.creature(played.creature).id;
    let (first, piece) = (view.played().iter())
        .find_map(|played| Some((played, music.performed_by(id(played))?)))?;
    let viewer = view.viewer();
    let spot = |played: &Played| Spot {
        offset: (played.at.x - viewer.x, played.at.y - viewer.y),
        volume: played.volume,
        seen: played.seen,
    };
    let troupe = music.troupe(&music.all()[piece]);
    let of = |creature: &String| view.played().iter().find(|played| id(played) == creature);
    Some(Placed {
        piece: u32::try_from(piece).ok()?,
        troupe: !troupe.is_empty(),
        spots: match troupe.is_empty() {
            true => vec![Some(spot(first))],
            false => (troupe.iter().map(|p| of(&p.creature).map(spot))).collect(),
        },
        since,
    })
}

/// The place the client shows: the title with no run, death while the death screen is open
/// (over the run that ended), and none in a run.
pub fn place(run: bool, death: bool) -> Option<Place> {
    match (run, death) {
        (false, _) => Some(Place::Title),
        (true, true) => Some(Place::Death),
        (true, false) => None,
    }
}

/// What the maker is asked for: the piece with its networks, if it has any, and on its patches alone only
/// where nothing else will do, or where the machine may turn out too slow. The web has no networks.
pub fn request(piece: &MusicPiece, quality: Quality, shares: &[Vec<u8>]) -> Vec<u8> {
    let sung = (piece.sung.as_deref()).filter(|_| cfg!(not(target_arch = "wasm32")));
    let packed = match sung {
        Some(_) if quality != Quality::Auto => &[][..],
        _ => &piece.packed,
    };
    ascmearc_music::request(quality, packed, sung, shares)
}

impl Music {
    /// Whether nothing more comes of the level's or the boss's list told last ([`Levels::over`]).
    pub fn over(&self) -> bool {
        self.levels.over()
    }

    /// The host began `piece` in `slot` so many seconds late.
    pub fn started(&mut self, slot: u8, piece: u32, late: f64) {
        self.levels.started(slot, piece, late);
    }

    /// This frame's commands.
    pub fn frame(&mut self, now: &Now) -> Vec<StreamCommand> {
        let mut out = Vec::new();
        let mix = now.content.1.mix().music;
        if now.open {
            self.heard += now.clock - self.last;
        }
        self.last = now.clock;
        match self.place {
            Some((place, _)) if place == now.place => {}
            _ => self.place = Some((now.place, now.clock)),
        }
        let quality = now.settings.music_quality;
        let current = |loaded: &Option<(Arc<Pieces>, Vec<u32>, Quality)>| {
            (loaded.as_ref())
                .is_some_and(|(of, _, q)| Arc::ptr_eq(of, &now.content.2) && *q == quality)
        };
        if !current(&self.loaded) && now.open {
            if let Some((_, pieces, _)) = self.loaded.take() {
                if self.playing.take().is_some() {
                    out.push(stop(SLOT, mix.fade_out));
                }
                if self.placed.take().is_some() {
                    out.push(stop(PLACED, mix.fade_out));
                }
                out.extend(self.levels.stop(self.heard, mix.fade_out));
                self.levels.forget();
                out.extend(
                    pieces
                        .into_iter()
                        .map(|piece| StreamCommand::Forget { piece }),
                );
            }
            self.loaded = Some((Arc::clone(&now.content.2), Vec::new(), quality));
        }
        // Nothing is said of a content whose pieces the host has not been given: before the
        // first device, and while none is open for a new content or quality.
        if !current(&self.loaded) {
            return out;
        }
        if let Some((music, loaded, _)) = &mut self.loaded {
            // The cues' pieces, those of the place's list and of the one across its border, and
            // the bosses' as soon as they are seen.
            let cued = (music.cues().iter().map(|cue| &cue.piece))
                .chain(music.performers().iter().map(|p| &p.piece));
            let index = |id: &String| music.all().iter().position(|p| p.id == *id);
            let needed = (cued.filter_map(index).map(|i| i as u32))
                .chain(now.border.pieces())
                .chain(now.bosses.pieces());
            for piece in needed {
                if !loaded.contains(&piece) {
                    loaded.push(piece);
                    let of = &music.all()[piece as usize];
                    let bytes = request(of, quality, &music.shares(of));
                    // A warning of the thread that renders it has its number alone.
                    #[cfg(feature = "showcase")]
                    tracing::info!("music piece {piece} is {}", of.id);
                    out.push(StreamCommand::Load {
                        piece,
                        kind: MUSIC,
                        bytes: Arc::from(bytes),
                    });
                }
            }
        }
        let settings = now.settings;
        let muted = !settings.sound || settings.music == 0;
        if muted || now.quiet {
            // Nothing may play: the place's hold begins again, so the piece waits `start_delay`.
            self.place = Some((now.place, now.clock));
        }
        let wanted = (now.place)
            .filter(|_| !muted && !now.quiet)
            .and_then(|place| now.content.2.cue(place))
            .map(|(index, _)| index as u32);
        let held = self.place.map_or(0.0, |(_, since)| now.clock - since);
        match (self.playing, wanted) {
            (Some((piece, mono)), Some(wanted)) if piece == wanted => {
                if mono != settings.mono() {
                    out.push(set_mono(SLOT, settings.mono()));
                    self.playing = Some((piece, settings.mono()));
                }
            }
            (playing, wanted) => {
                if playing.is_some() {
                    out.push(stop(SLOT, if muted { mix.mute_fade } else { mix.fade_out }));
                    self.playing = None;
                }
                if let Some(piece) = wanted.filter(|_| held >= mix.start_delay) {
                    out.push(StreamCommand::Play {
                        slot: SLOT,
                        piece,
                        bus: BUS_MUSIC,
                        gain: 1.0,
                        fade: mix.fade_in as f32,
                        at: None,
                    });
                    out.push(set_mono(SLOT, settings.mono()));
                    self.playing = Some((piece, settings.mono()));
                }
            }
        }
        let boss = now.bosses.list();
        let placed =
            (now.placed).filter(|_| now.place.is_none() && !muted && !now.quiet && boss.is_none());
        if now.place.is_some() {
            self.troupe = None;
        }
        out.extend(self.placed_frame(now, placed, muted));
        out.extend(match now.place {
            _ if muted || now.quiet => self.levels.stop(self.heard, mix.mute_fade),
            Some(_) => self.levels.stop(self.heard, mix.fade_out),
            // The title's piece is going.
            None if held < mix.start_delay => Vec::new(),
            None => {
                // A boss's list is over the level's, and so is a performance heard.
                let over = boss.map(Some).or(placed.map(|_| None));
                let (place, mono) = (now.border.list(), settings.mono());
                (self.levels).frame(self.heard, place, over, mono, AT_ONCE, &mix)
            }
        });
        if now.place == Some(Place::Title) {
            self.levels.forget();
        }
        out
    }

    /// Slot 1's commands: the placed piece started, moved, or stopped.
    fn placed_frame(
        &mut self,
        now: &Now,
        wanted: Option<&Placed>,
        muted: bool,
    ) -> Vec<StreamCommand> {
        let mut out = Vec::new();
        let mix = now.content.1.mix();
        let placed = mix.music.placed;
        let settings = now.settings;
        let Some(wanted) = wanted else {
            if self.placed.take().is_some() {
                let fade = if muted {
                    mix.music.mute_fade
                } else {
                    placed.fade
                };
                out.push(stop(PLACED, fade));
            }
            return out;
        };
        let sent = self.placed.take();
        let spot = |(k, spot): (usize, &Option<Spot>)| {
            let Some(spot) = spot else {
                // Silent where they were last heard.
                let last = sent.as_ref().filter(|sent| sent.piece == wanted.piece);
                let (_, pan, muffle) = last.map_or((0.0, 0.0, 0.0), |sent| sent.spots[k]);
                return (0.0, pan, muffle);
            };
            let heard = (!spot.seen).then_some(spot.volume);
            let (pan, db, lowpass) =
                world::placing(Some(spot.offset), heard, mix, true, settings.mono());
            (linear(db), pan, lowpass.unwrap_or(0.0) as f32)
        };
        let next = Sent {
            piece: wanted.piece,
            // One of a troupe is one place, not a stage: their voices' seats are left out.
            mono: settings.mono() || wanted.troupe,
            spots: wanted.spots.iter().enumerate().map(spot).collect(),
        };
        let set = |control: u16, value: f32| StreamCommand::Set {
            slot: PLACED,
            control,
            value,
        };
        // A lone performer is the whole stream's, on the mixer's gain; one of a troupe has a part of it.
        let control = |k: usize, control: u16| match wanted.troupe {
            true => of_part(k as u8, control),
            false => control,
        };
        let going = sent.as_ref().filter(|sent| sent.piece == next.piece);
        if going.is_none() {
            if sent.is_some() {
                out.push(stop(PLACED, placed.fade));
            }
            let at = match wanted.troupe {
                true => self.meet(now, wanted),
                // Where the performance has got to on its own clock: the seconds since the
                // level's start, a mark the piece's maker folds into the pass they fall in.
                false => mark(now.clock - wanted.since),
            };
            out.push(StreamCommand::Play {
                slot: PLACED,
                piece: next.piece,
                bus: BUS_MUSIC,
                gain: if wanted.troupe { 1.0 } else { next.spots[0].0 },
                fade: placed.fade as f32,
                at: Some(at),
            });
            out.push(set(MONO, f32::from(u8::from(next.mono))));
            let parts = (0..next.spots.len()).filter(|_| wanted.troupe);
            out.extend(parts.map(|k| set(control(k, GLIDE), placed.glide as f32)));
        }
        for (k, &(level, pan, muffle)) in next.spots.iter().enumerate() {
            let last = going.map(|sent| sent.spots[k]);
            if last.is_none_or(|last| last.0 != level) {
                match wanted.troupe {
                    true => out.push(set(control(k, LEVEL), level)),
                    false if last.is_some() => out.push(gain(PLACED, level, placed.glide)),
                    false => {}
                }
            }
            if last.is_none_or(|last| last.1 != pan) {
                out.push(set(control(k, PAN), pan));
            }
            if last.is_none_or(|last| last.2 != muffle) {
                out.push(set(control(k, MUFFLE), muffle));
            }
        }
        if going.is_some_and(|sent| sent.mono != next.mono) {
            out.push(set(MONO, f32::from(u8::from(next.mono))));
        }
        if let Some(troupe) = self.troupe.as_mut().filter(|_| wanted.troupe) {
            troupe.heard = now.clock;
        }
        self.placed = Some(next);
        out
    }
}

impl Music {
    /// One whose draws come from `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            draws: (seed, 0),
            ..Self::default()
        }
    }

    /// The mark at which the player meets a troupe: where its performance has got to, or the beginning of a scene
    /// drawn by chance, if there is none or it was long out of hearing.
    fn meet(&mut self, now: &Now, wanted: &Placed) -> Mark {
        let of = (wanted.piece, wanted.since);
        let remember = now.content.1.mix().music.levels.remember;
        let scenes = &now.content.2.all()[wanted.piece as usize].scenes;
        let long = |scene: &SceneOf| scene.length as f64 / 1000.0;
        let going = self
            .troupe
            .filter(|t| t.of == of && now.clock - t.heard <= remember);
        let going = going.unwrap_or_else(|| {
            let (seed, count) = self.draws;
            self.draws.1 += 1;
            let first = (f64::from(Rng::new(seed, count).unit()) * scenes.len() as f64) as usize;
            let before: f64 = scenes.iter().take(first).map(long).sum();
            Performance {
                of,
                began: now.clock - before,
                heard: now.clock,
            }
        });
        self.troupe = Some(going);
        let round: f64 = scenes.iter().map(long).sum();
        let mut into = (now.clock - going.began) % round;
        for (k, scene) in scenes.iter().enumerate() {
            // A thousandth of a second short of the next one's beginning is at it.
            if into + 1e-3 < long(scene) {
                return scene_mark(k, into);
            }
            into = (into - long(scene)).max(0.0);
        }
        scene_mark(0, 0.0)
    }
}

/// `seconds` into a scene of a programme.
fn scene_mark(scene: usize, seconds: f64) -> Mark {
    let mark = ascmearc_music::Mark {
        part: Part::First,
        frames: (seconds.max(0.0) * 1e6) as u64,
        rate: 1_000_000,
    };
    Mark(ascmearc_sfx::music::scene_words((scene, mark)))
}

/// `seconds` into a piece's playing, as a mark its maker folds into the pass they fall in.
pub(super) fn mark(seconds: f64) -> Mark {
    scene_mark(0, seconds)
}

pub(super) fn stop(slot: u8, fade: f64) -> StreamCommand {
    StreamCommand::Stop {
        slot,
        fade: fade as f32,
    }
}

pub(super) fn gain(slot: u8, gain: f32, over: f64) -> StreamCommand {
    StreamCommand::Gain {
        slot,
        gain,
        over: over as f32,
    }
}

pub(super) fn set_mono(slot: u8, mono: bool) -> StreamCommand {
    StreamCommand::Set {
        slot,
        control: MONO,
        value: if mono { 1.0 } else { 0.0 },
    }
}
