//! The music (docs/design/music.md §12.3): a small state machine read once a frame, which
//! **sends commands and holds nothing that sounds**: no stream, no cursor, no position. The
//! host's set-up thread builds and starts the streams (`makers.rs`'s [`MusicMaker`]), and its
//! audio thread plays them; after a device change the host resumes the piece at the same beat
//! by itself, and the client sends nothing.
//!
//! - **Load**: once a device has opened, each piece a cue names, once a content (the bytes core
//!   packed, with the Music quality setting: `ascmearc_music::request`). Another content (the
//!   Mods screen's Apply), or another Music quality, stops what plays and forgets the old pieces
//!   first.
//! - **Play**: the place's cue in slot 0 on the music bus, once the place has held for
//!   `[music].start_delay`, from bar 1, faded in over `fade_in`; then mono (the Speakers on Mono).
//! - **Places** ([`place`]): the title with no run, death while the death screen is open, none
//!   in a run.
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
//!   `mute_fade` when the row reaches 0. **Priority**: the title's cue never plays in a run;
//!   the placed piece and a place's cue play side by side in their two slots (a run has no
//!   place cue yet), and the death screen stops the placed piece as its own begins.
//!
//! In a capture and with frozen visual time nothing plays, as no effect does; `--no-audio` gives
//! no maker and sends nothing.
//!
//! [`MusicMaker`]: super::makers::MusicMaker

use super::makers::MUSIC;
use super::{linear, world};
use crate::frontend::{BUS_MUSIC, Mark, StreamCommand};
use crate::game::GameContent;
use crate::settings::AudioSettings;
use ascmearc_core::content::Content;
use ascmearc_core::content::music::Place;
use ascmearc_core::noise::Volume;
use ascmearc_music::{Part, Quality};
use ascmearc_sfx::music::{MONO, MUFFLE, PAN};
use std::sync::Arc;

/// The slot a place's piece plays in.
const SLOT: u8 = 0;

/// The slot a piece placed in the world plays in.
const PLACED: u8 = 1;

/// A performance the player hears this turn, as the client places it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The piece, by its index among the content's.
    pub piece: u32,
    /// The instrument, in cells right of and below where the player looks from.
    pub offset: (i32, i32),
    /// How loud it is to the player.
    pub volume: Volume,
    /// Whether the player sees the instrument.
    pub seen: bool,
    /// The schedule's clock when the client first showed the level: the performance's start.
    pub since: f64,
}

/// What slot 1 was told: its piece, and the gain, balance, muffle, and mono last sent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sent {
    piece: u32,
    gain: f32,
    pan: f32,
    muffle: f32,
    mono: bool,
}

/// What the client has told the host of the music.
#[derive(Debug, Default)]
pub struct Music {
    /// The content whose cued pieces were loaded, their numbers (each its index among the
    /// content's pieces), and the quality they were loaded at.
    loaded: Option<(Arc<Content>, Vec<u32>, Quality)>,
    /// The place the player is in, and the clock when it began.
    place: Option<(Option<Place>, f64)>,
    /// The piece slot 0 was told to play, and the mono it was last told.
    playing: Option<(u32, bool)>,
    /// What slot 1, the placed piece's, was told.
    placed: Option<Sent>,
}

/// One frame's view of the client, for the music.
pub struct Now<'a> {
    pub settings: &'a AudioSettings,
    pub content: &'a GameContent,
    /// Where the player is: a place with a cue, or none (a run, for now): [`place`].
    pub place: Option<Place>,
    /// The performance the player hears, in a run: [`Placed`].
    pub placed: Option<Placed>,
    /// Whether a device is open (the host said `AudioOpened`).
    pub open: bool,
    /// A capture's or frozen visual time's: nothing plays.
    pub quiet: bool,
    /// The schedule's clock, in seconds.
    pub clock: f64,
}

/// The performance `game`'s last shown turn let the player hear, the loudest a cue gives a piece
/// (a performer with no cue is silent), placed from where
/// the player looks from (`PerceptionView::played`: perception only); `since` is when the
/// client first showed the level.
pub fn heard(game: &crate::game::Game, since: f64) -> Option<Placed> {
    let view = game.world.perception();
    let content = game.world.content();
    let (played, piece) = view.played().iter().find_map(|played| {
        let performer = &content.creature(played.creature).id;
        Some((played, content.music().performed_by(performer)?))
    })?;
    let viewer = view.viewer();
    Some(Placed {
        piece: u32::try_from(piece).ok()?,
        offset: (played.at.x - viewer.x, played.at.y - viewer.y),
        volume: played.volume,
        seen: played.seen,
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

impl Music {
    /// This frame's commands.
    pub fn frame(&mut self, now: &Now) -> Vec<StreamCommand> {
        let mut out = Vec::new();
        let mix = now.content.1.mix().music;
        match self.place {
            Some((place, _)) if place == now.place => {}
            _ => self.place = Some((now.place, now.clock)),
        }
        let quality = now.settings.music_quality;
        let current = |loaded: &Option<(Arc<Content>, Vec<u32>, Quality)>| {
            (loaded.as_ref())
                .is_some_and(|(of, _, q)| Arc::ptr_eq(of, &now.content.0) && *q == quality)
        };
        if !current(&self.loaded) && now.open {
            if let Some((_, pieces, _)) = self.loaded.take() {
                if self.playing.take().is_some() {
                    out.push(stop(mix.fade_out));
                }
                if self.placed.take().is_some() {
                    out.push(stop_placed(mix.fade_out));
                }
                out.extend(
                    pieces
                        .into_iter()
                        .map(|piece| StreamCommand::Forget { piece }),
                );
            }
            let music = now.content.0.music();
            let mut numbers: Vec<u32> = Vec::new();
            let cued = (music.cues().iter().map(|cue| &cue.piece))
                .chain(music.performers().iter().map(|p| &p.piece));
            for id in cued {
                let Some(index) = music.all().iter().position(|p| &p.id == id) else {
                    continue;
                };
                let piece = index as u32;
                if !numbers.contains(&piece) {
                    numbers.push(piece);
                    let request = ascmearc_music::request(quality, &music.all()[index].packed);
                    out.push(StreamCommand::Load {
                        piece,
                        kind: MUSIC,
                        bytes: Arc::from(request),
                    });
                }
            }
            self.loaded = Some((Arc::clone(&now.content.0), numbers, quality));
        }
        // Nothing is said of a content whose pieces the host has not been given: before the
        // first device, and while none is open for a new content or quality.
        if !current(&self.loaded) {
            return out;
        }
        let settings = now.settings;
        let muted = !settings.sound || settings.music == 0;
        if muted || now.quiet {
            // Nothing may play: the place's hold begins again, so the piece waits `start_delay`.
            self.place = Some((now.place, now.clock));
        }
        let wanted = (now.place)
            .filter(|_| !muted && !now.quiet)
            .and_then(|place| now.content.0.music().cue(place))
            .map(|(index, _)| index as u32);
        match (self.playing, wanted) {
            (Some((piece, mono)), Some(wanted)) if piece == wanted => {
                if mono != settings.mono() {
                    out.push(set_mono(settings.mono()));
                    self.playing = Some((piece, settings.mono()));
                }
            }
            (playing, wanted) => {
                if playing.is_some() {
                    out.push(stop(if muted { mix.mute_fade } else { mix.fade_out }));
                    self.playing = None;
                }
                let held = self.place.map_or(0.0, |(_, since)| now.clock - since);
                if let Some(piece) = wanted.filter(|_| held >= mix.start_delay) {
                    out.push(StreamCommand::Play {
                        slot: SLOT,
                        piece,
                        bus: BUS_MUSIC,
                        gain: 1.0,
                        fade: mix.fade_in as f32,
                        at: None,
                    });
                    out.push(set_mono(settings.mono()));
                    self.playing = Some((piece, settings.mono()));
                }
            }
        }
        let placed = (now.placed).filter(|_| now.place.is_none() && !muted && !now.quiet);
        out.extend(self.placed_frame(now, placed, muted));
        out
    }

    /// Slot 1's commands: the placed piece started, moved, or stopped.
    fn placed_frame(
        &mut self,
        now: &Now,
        wanted: Option<Placed>,
        muted: bool,
    ) -> Vec<StreamCommand> {
        let mut out = Vec::new();
        let content = now.content.1;
        let mix = content.mix();
        let placed = mix.music.placed;
        let settings = now.settings;
        let Some(wanted) = wanted else {
            if self.placed.take().is_some() {
                out.push(stop_placed(if muted {
                    mix.music.mute_fade
                } else {
                    placed.fade
                }));
            }
            return out;
        };
        let heard = (!wanted.seen).then_some(wanted.volume);
        let (pan, db, lowpass) =
            world::placing(Some(wanted.offset), heard, mix, true, settings.mono());
        let next = Sent {
            piece: wanted.piece,
            gain: linear(db),
            pan,
            muffle: lowpass.unwrap_or(0.0) as f32,
            mono: settings.mono(),
        };
        let set = |control: u16, value: f32| StreamCommand::Set {
            slot: PLACED,
            control,
            value,
        };
        match self.placed {
            Some(sent) if sent.piece == next.piece => {
                if sent.gain != next.gain {
                    out.push(StreamCommand::Gain {
                        slot: PLACED,
                        gain: next.gain,
                        over: placed.glide as f32,
                    });
                }
                if sent.pan != next.pan {
                    out.push(set(PAN, next.pan));
                }
                if sent.muffle != next.muffle {
                    out.push(set(MUFFLE, next.muffle));
                }
                if sent.mono != next.mono {
                    out.push(set(MONO, f32::from(u8::from(next.mono))));
                }
            }
            sent => {
                if sent.is_some() {
                    out.push(stop_placed(placed.fade));
                }
                // Where the performance has got to on its own clock: the seconds since the
                // level's start, a mark the piece's maker folds into the pass they fall in.
                let micros = ((now.clock - wanted.since).max(0.0) * 1e6) as u64;
                let at = ascmearc_music::Mark {
                    part: Part::First,
                    frames: micros,
                    rate: 1_000_000,
                };
                out.push(StreamCommand::Play {
                    slot: PLACED,
                    piece: next.piece,
                    bus: BUS_MUSIC,
                    gain: next.gain,
                    fade: placed.fade as f32,
                    at: Some(Mark(ascmearc_sfx::music::words(at))),
                });
                out.push(set(MONO, f32::from(u8::from(next.mono))));
                out.push(set(PAN, next.pan));
                out.push(set(MUFFLE, next.muffle));
            }
        }
        self.placed = Some(next);
        out
    }
}

fn stop_placed(fade: f64) -> StreamCommand {
    StreamCommand::Stop {
        slot: PLACED,
        fade: fade as f32,
    }
}

fn stop(fade: f64) -> StreamCommand {
    StreamCommand::Stop {
        slot: SLOT,
        fade: fade as f32,
    }
}

fn set_mono(mono: bool) -> StreamCommand {
    StreamCommand::Set {
        slot: SLOT,
        control: MONO,
        value: if mono { 1.0 } else { 0.0 },
    }
}
