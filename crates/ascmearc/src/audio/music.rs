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
//!
//! In a capture and with frozen visual time nothing plays, as no effect does; `--no-audio` gives
//! no maker and sends nothing.
//!
//! [`MusicMaker`]: super::makers::MusicMaker

use super::makers::MUSIC;
use crate::frontend::{BUS_MUSIC, StreamCommand};
use crate::settings::AudioSettings;
use ascmearc_core::content::Content;
use ascmearc_core::content::music::Place;
use ascmearc_music::Quality;
use ascmearc_music::stream::MONO;
use std::sync::Arc;

/// The one slot music plays in.
const SLOT: u8 = 0;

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
}

/// One frame's view of the client, for the music.
pub struct Now<'a> {
    pub settings: &'a AudioSettings,
    pub content: &'a Arc<Content>,
    /// Where the player is: a place with a cue, or none (a run, for now): [`place`].
    pub place: Option<Place>,
    /// Whether a device is open (the host said `AudioOpened`).
    pub open: bool,
    /// A capture's or frozen visual time's: nothing plays.
    pub quiet: bool,
    /// The schedule's clock, in seconds.
    pub clock: f64,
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
        let mix = now.content.sounds().mix().music;
        match self.place {
            Some((place, _)) if place == now.place => {}
            _ => self.place = Some((now.place, now.clock)),
        }
        let quality = now.settings.music_quality;
        let current = |loaded: &Option<(Arc<Content>, Vec<u32>, Quality)>| {
            (loaded.as_ref())
                .is_some_and(|(of, _, q)| Arc::ptr_eq(of, now.content) && *q == quality)
        };
        if !current(&self.loaded) && now.open {
            if let Some((_, pieces, _)) = self.loaded.take() {
                if self.playing.take().is_some() {
                    out.push(stop(mix.fade_out));
                }
                out.extend(
                    pieces
                        .into_iter()
                        .map(|piece| StreamCommand::Forget { piece }),
                );
            }
            let music = now.content.music();
            let mut numbers: Vec<u32> = Vec::new();
            for cue in music.cues() {
                let Some(index) = music.all().iter().position(|p| p.id == cue.piece) else {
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
            self.loaded = Some((Arc::clone(now.content), numbers, quality));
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
            .and_then(|place| now.content.music().cue(place))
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
                    });
                    out.push(set_mono(settings.mono()));
                    self.playing = Some((piece, settings.mono()));
                }
            }
        }
        out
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
