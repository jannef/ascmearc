//! A piece ⇄ bytes (design §10, the step "pack"): the [`Score`], its patches, and the numbers
//! its timing needs, as the plain integers they are, for whoever holds no score type. Core
//! packs a piece once when the content loads; the set-up thread (on the web, the worker)
//! times the bytes for its device ([`crate::Timed::build`]).
//!
//! **One home for what a piece may hold.** [`Piece::read`] is the only reader, and it checks
//! everything the timing's arithmetic and the player rely on: the tempo map's five limits
//! (design §7.3), the tables' order and their indices, every patch against
//! [`validate_patch`], and the values' ranges, the gains among them ([`GAIN`]). [`pack`] writes
//! a piece and reads it back through it, so a piece that packs is one that times, and damaged
//! bytes are refused with a reason before a sample is made.
//!
//! **The format** ([`KIND`]): little-endian; the numbers ([`Music`]), the loader's voice count,
//! the tempo map, the loop, then the channels, the notes, the note ramps, and the lanes, each
//! a `u32` count and fixed-size records, then the patches as a sound set's bytes
//! (`ascmearc_synth::set`). Times are in the tempo map's `1/D` whole notes, values in 16.16
//! fixed point, as the score has them: nothing is rounded here.

use ascmearc_score::expand::GRID;
use ascmearc_score::perform::voices;
use ascmearc_score::score::{ChanParam, NoteParam, Score};
use ascmearc_score::time::tempo::{BASE_MAX, SECONDS_MAX, SEGMENTS_MAX};
use ascmearc_score::time::{Segment, TempoMap};
use ascmearc_synth::check::range;
use ascmearc_synth::loudness;
use ascmearc_synth::player::{STEAL_FADE, VOICES};
use ascmearc_synth::sound::PatchLimits;
use ascmearc_synth::{Loudness, Sound, set, slot, tail_seconds, validate_patch};

use crate::Error;
use crate::bytes::{In, Out};

/// The format's number.
pub const KIND: u16 = 1;

/// One, in 16.16 fixed point.
const ONE: i64 = 1 << 16;

/// dB, in 16.16: the range of a note's gain (its own, its channel's, and the piece's trim
/// together), of each end of a note's gain ramp, and of each value of a gain lane. Far wider
/// than a score's dynamics (`[[voice]].gain` and a lane are −60 to 12 dB), and narrow enough
/// that no product of the gains a voice multiplies can come near a subnormal number: the
/// three at the floor and a patch's level at its own (−96 dB) are −816 dB, 10⁻⁴¹, where an
/// `f64` is normal down to 10⁻³⁰⁸ (design §9.3: no number lingers near zero).
pub const GAIN: (i64, i64) = (-240 * ONE, 60 * ONE);

/// Semitones, in 16.16: a note's pitch, a key number (60 is middle C).
pub const PITCH: (i64, i64) = (0, 127 * ONE);

/// Semitones, in 16.16: each end of a note's pitch ramp, added to its pitch.
pub const BEND: (i64, i64) = (-48 * ONE, 48 * ONE);

/// −1 to 1, in 16.16: a channel's pan and each value of a pan lane (their sum is held to the
/// same range by the player).
pub const PAN: (i64, i64) = (-ONE, ONE);

/// The most channels a piece has: `limits.toml`'s `channels` ceiling (design §9.4).
pub const CHANNELS: usize = 64;

/// The most notes of one piece: `limits.toml`'s `notes` ceiling.
pub const NOTES: usize = 1_000_000;

/// The numbers a piece is timed and played with: `limits.toml`'s `voices` and the mix's
/// `[music]` and `steal_fade` (design §9.4, §10.5, §11.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Music {
    /// Note voices sounding at once: the player's pool, 1 to 128.
    pub voices: u32,
    /// Voice-samples a second one stream may cost: its peak times its rate.
    pub budget: u64,
    /// Hz: a piece is never timed under this rate to fit the budget.
    pub least_rate: u32,
    /// Seconds a voice that gives way takes to go.
    pub steal_fade: f64,
    /// LUFS: what a patch's level brings its root note to.
    pub reference: f64,
    /// Seconds: the window a patch's loudness is measured over.
    pub window: f64,
}

impl Music {
    /// The design's starting numbers.
    pub const DEFAULT: Music = Music {
        voices: 80,
        budget: 12_000_000,
        least_rate: 44_100,
        steal_fade: 0.008,
        reference: -23.0,
        window: 0.4,
    };
}

/// The loop: the lead before `from` once, then the body and `rest` seconds again and again
/// (design §7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looped {
    /// In `1/D`.
    pub from: u64,
    /// Seconds, `num / den`; `den` divides the tempo map's `B`.
    pub rest: (i64, i64),
}

/// A channel: its patch and its pan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    /// An index into [`Piece::patches`].
    pub patch: u16,
    /// 16.16.
    pub pan: i32,
}

/// A note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// In `1/D`.
    pub onset: u64,
    /// In `1/D`; after `onset`.
    pub end: u64,
    pub channel: u16,
    /// Semitones, 16.16.
    pub pitch: i32,
    /// dB, 16.16: the note's, its channel's, and the piece's together.
    pub gain: i32,
    /// Its noise's seed.
    pub seed: u64,
}

/// A note ramp or a lane's segment: a straight line against the position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// A note's index (a note ramp) or a channel's (a lane).
    pub owner: u32,
    /// A note ramp's: 0 gain, 1 pitch. A lane's: 0 gain, 1 pan.
    pub param: u8,
    /// In `1/D`.
    pub from: u64,
    pub to: u64,
    /// 16.16.
    pub start: i32,
    pub end: i32,
}

/// A piece unpacked: what [`crate::Timed::build`] times.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub music: Music,
    /// The loader's voice count (design §9.4): at most `music.voices`.
    pub peak: u32,
    pub tempo: TempoMap,
    pub looped: Option<Looped>,
    pub channels: Vec<Channel>,
    /// Sorted by onset.
    pub notes: Vec<Note>,
    /// Sorted by (note, from).
    pub ramps: Vec<Line>,
    /// Sorted by (channel, param, from).
    pub lanes: Vec<Line>,
    pub patches: Vec<Sound>,
}

const CHANNEL: usize = 2 + 4;
const NOTE: usize = 8 + 8 + 2 + 4 + 4 + 8;
const LINE: usize = 4 + 1 + 8 + 8 + 4 + 4;
const SEGMENT: usize = 8 + 8;

/// A patch's tail as the voice count takes it (design §9.4): its longest `decay` and the 5 ms,
/// in whole microseconds, rounded up (a longer tail only makes the count more generous). A
/// patch's tail is under a few seconds. The one home of the rounding: [`pack`] and the
/// loader's count (`perform::voices::check`) both take it from here.
pub fn tail_us(patch: &Sound) -> u32 {
    let us = tail_seconds(patch) * 1.0e6;
    let whole = us as u32;
    if f64::from(whole) < us {
        whole + 1
    } else {
        whole
    }
}

/// Packs `score` with its patches (each channel's `patch` is a sound's `id` among `patches`)
/// and the numbers it is played with. Refused, naming why: a patch that is missing or is not
/// one, a voice count past `music.voices`, a value out of its range, or a piece the timing's
/// arithmetic does not hold.
pub fn pack(score: &Score, patches: &[Sound], music: &Music) -> Result<Vec<u8>, Error> {
    // The patches the channels name, each once, in the order of first use.
    let mut used: Vec<&Sound> = Vec::new();
    let mut channels = Vec::with_capacity(score.channels.len());
    let mut tails = Vec::with_capacity(score.channels.len());
    for channel in &score.channels {
        let Some(sound) = patches.iter().find(|s| s.id == channel.patch) else {
            return Err(Error::new(format!(
                "voice {}: no sound named \"{}\"",
                channel.id, channel.patch
            )));
        };
        validate_patch(sound, &PatchLimits::CEILING).map_err(|e| {
            Error::new(format!(
                "voice {}: \"{}\" is not a patch: {e}",
                channel.id, sound.id
            ))
        })?;
        let index = match used.iter().position(|u| u.id == sound.id) {
            Some(index) => index,
            None => {
                used.push(sound);
                used.len() - 1
            }
        };
        channels.push(Channel {
            patch: u16::try_from(index).map_err(|_| Error::new("too many patches"))?,
            pan: channel.pan.0,
        });
        tails.push(tail_us(sound));
    }
    let count = voices::count(score, &tails).map_err(|e| Error::new(e.to_string()))?;
    let peak = count.piece.voices;
    if peak > music.voices {
        return Err(Error::new(format!(
            "{peak} notes sound at once, the limit is {}",
            music.voices
        )));
    }
    let tempo = &score.tempo;
    let ticks = |t| {
        tempo
            .ticks(t)
            .ok_or_else(|| Error::new(format!("{t} is off the tempo map's grid")))
    };
    let piece_gain = i64::from(score.gain.0);
    let mut notes = Vec::with_capacity(score.notes.len());
    for note in &score.notes {
        let channel = &score.channels[usize::from(note.channel)];
        let sound = used[usize::from(channels[usize::from(note.channel)].patch)];
        let gain = i64::from(note.gain.0) + i64::from(channel.gain.0) + piece_gain;
        notes.push(Note {
            onset: ticks(note.onset)?,
            end: ticks(note.end())?,
            channel: note.channel,
            pitch: note.pitch.0,
            gain: i32::try_from(gain)
                .map_err(|_| Error::new(format!("note {}: its gain does not fit", note.id)))?,
            seed: slot::seed(sound.seed.as_deref().unwrap_or(&sound.id), note.id),
        });
    }
    let mut ramps = Vec::with_capacity(score.note_ramps.len());
    for ramp in &score.note_ramps {
        ramps.push(Line {
            owner: ramp.note,
            param: match ramp.param {
                NoteParam::Gain => 0,
                NoteParam::Pitch => 1,
            },
            from: ticks(ramp.from)?,
            to: ticks(ramp.to)?,
            start: ramp.start.0,
            end: ramp.end.0,
        });
    }
    let mut lanes = Vec::with_capacity(score.channel_ramps.len());
    for ramp in &score.channel_ramps {
        lanes.push(Line {
            owner: u32::from(ramp.channel),
            param: match ramp.param {
                ChanParam::Gain => 0,
                ChanParam::Pan => 1,
            },
            from: ticks(ramp.from)?,
            to: ticks(ramp.to)?,
            start: ramp.start.0,
            end: ramp.end.0,
        });
    }
    let looped = match score.looped {
        Some(l) => Some(Looped {
            from: ticks(l.from)?,
            rest: (l.rest.num(), l.rest.den()),
        }),
        None => None,
    };
    let piece = Piece {
        music: *music,
        peak,
        tempo: tempo.clone(),
        looped,
        channels,
        notes,
        ramps,
        lanes,
        patches: used.into_iter().cloned().collect(),
    };
    let bytes = piece.write();
    // The one reader checks what was written.
    Piece::read(&bytes)?;
    Ok(bytes)
}

impl Piece {
    /// The piece's bytes. Unchecked: [`Piece::read`] checks.
    pub fn write(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u16(KIND);
        let m = &self.music;
        out.u32(m.voices);
        out.u64(m.budget);
        out.u32(m.least_rate);
        out.f64(m.steal_fade);
        out.f64(m.reference);
        out.f64(m.window);
        out.u32(self.peak);
        let t = &self.tempo;
        out.u64(t.grid);
        out.u64(t.base);
        out.u64(t.end);
        out.len(t.segments.len());
        for s in &t.segments {
            out.u64(s.from);
            out.u64(s.period);
        }
        match self.looped {
            Some(l) => {
                out.u8(1);
                out.u64(l.from);
                out.i64(l.rest.0);
                out.i64(l.rest.1);
            }
            None => out.u8(0),
        }
        out.len(self.channels.len());
        for c in &self.channels {
            out.u16(c.patch);
            out.i32(c.pan);
        }
        out.len(self.notes.len());
        for n in &self.notes {
            out.u64(n.onset);
            out.u64(n.end);
            out.u16(n.channel);
            out.i32(n.pitch);
            out.i32(n.gain);
            out.u64(n.seed);
        }
        for lines in [&self.ramps, &self.lanes] {
            out.len(lines.len());
            for l in lines {
                out.u32(l.owner);
                out.u8(l.param);
                out.u64(l.from);
                out.u64(l.to);
                out.i32(l.start);
                out.i32(l.end);
            }
        }
        let set = set::pack(&self.patches, &Loudness::DEFAULT, &[]);
        out.len(set.len());
        out.0.extend_from_slice(&set);
        out.0
    }

    /// A piece from its bytes, checked: see the module's documentation.
    pub fn read(bytes: &[u8]) -> Result<Piece, Error> {
        let mut input = In::new(bytes);
        let kind = input.u16()?;
        if kind != KIND {
            return Err(Error::new(format!(
                "a packed piece of kind {kind}, not {KIND}"
            )));
        }
        let music = Music {
            voices: input.u32()?,
            budget: input.u64()?,
            least_rate: input.u32()?,
            steal_fade: input.f64()?,
            reference: input.f64()?,
            window: input.f64()?,
        };
        check_music(&music)?;
        let peak = input.u32()?;
        if peak > music.voices {
            return Err(Error::new(format!(
                "a voice count of {peak} past the pool's {}",
                music.voices
            )));
        }
        let grid = input.u64()?;
        let base = input.u64()?;
        let end = input.u64()?;
        let count = input.count(SEGMENT)?;
        let mut segments = Vec::with_capacity(count);
        for _ in 0..count {
            segments.push(Segment {
                from: input.u64()?,
                period: input.u64()?,
            });
        }
        let tempo = TempoMap {
            grid,
            base,
            segments,
            end,
        };
        let looped = match input.u8()? {
            0 => None,
            1 => Some(Looped {
                from: input.u64()?,
                rest: (input.i64()?, input.i64()?),
            }),
            other => return Err(Error::new(format!("a loop flag of {other}"))),
        };
        check_tempo(&tempo, looped)?;
        let count = input.count(CHANNEL)?;
        let mut channels = Vec::with_capacity(count);
        for _ in 0..count {
            channels.push(Channel {
                patch: input.u16()?,
                pan: input.i32()?,
            });
        }
        let count = input.count(NOTE)?;
        let mut notes = Vec::with_capacity(count);
        for _ in 0..count {
            notes.push(Note {
                onset: input.u64()?,
                end: input.u64()?,
                channel: input.u16()?,
                pitch: input.i32()?,
                gain: input.i32()?,
                seed: input.u64()?,
            });
        }
        let mut lines = [Vec::new(), Vec::new()];
        for list in &mut lines {
            let count = input.count(LINE)?;
            list.reserve_exact(count);
            for _ in 0..count {
                list.push(Line {
                    owner: input.u32()?,
                    param: input.u8()?,
                    from: input.u64()?,
                    to: input.u64()?,
                    start: input.i32()?,
                    end: input.i32()?,
                });
            }
        }
        let [ramps, lanes] = lines;
        let size = input.u32()? as usize;
        let set = set::Set::read(input.slice(size)?)?;
        input.done()?;
        let piece = Piece {
            music,
            peak,
            tempo,
            looped,
            channels,
            notes,
            ramps,
            lanes,
            patches: set.sounds,
        };
        piece.check()?;
        Ok(piece)
    }

    /// The tables against each other and their ranges.
    fn check(&self) -> Result<(), Error> {
        let fail = |what: String| Err(Error::new(what));
        if self.channels.is_empty() || self.channels.len() > CHANNELS {
            return fail(format!("{} channels: 1 to {CHANNELS}", self.channels.len()));
        }
        if self.patches.is_empty() || self.patches.len() > self.channels.len() {
            return fail(format!(
                "{} patches for {} channels",
                self.patches.len(),
                self.channels.len()
            ));
        }
        for patch in &self.patches {
            validate_patch(patch, &PatchLimits::CEILING)
                .map_err(|e| Error::new(format!("\"{}\" is not a patch: {e}", patch.id)))?;
        }
        for (k, c) in self.channels.iter().enumerate() {
            if usize::from(c.patch) >= self.patches.len() {
                return fail(format!("channel {k}: patch {} of none", c.patch));
            }
            within(i64::from(c.pan), PAN, || format!("channel {k}: its pan"))?;
        }
        if self.notes.len() > NOTES {
            return fail(format!("{} notes, past {NOTES}", self.notes.len()));
        }
        let end = self.tempo.end;
        let mut last = 0;
        for (k, n) in self.notes.iter().enumerate() {
            if n.onset < last || n.onset >= n.end || n.end > end {
                return fail(format!(
                    "note {k}: from {} to {} is out of order or of the piece",
                    n.onset, n.end
                ));
            }
            last = n.onset;
            if usize::from(n.channel) >= self.channels.len() {
                return fail(format!("note {k}: channel {} of none", n.channel));
            }
            within(i64::from(n.pitch), PITCH, || format!("note {k}: its pitch"))?;
            within(i64::from(n.gain), GAIN, || format!("note {k}: its gain"))?;
        }
        let mut last = (0, 0);
        for (k, r) in self.ramps.iter().enumerate() {
            let Some(note) = self.notes.get(r.owner as usize) else {
                return fail(format!("note ramp {k}: note {} of none", r.owner));
            };
            if (r.owner, r.from) < last || r.from > r.to || r.from < note.onset || r.to > note.end {
                return fail(format!("note ramp {k}: out of order or out of its note"));
            }
            last = (r.owner, r.from);
            let range = match r.param {
                0 => GAIN,
                1 => BEND,
                other => return fail(format!("note ramp {k}: a param of {other}")),
            };
            for value in [r.start, r.end] {
                within(i64::from(value), range, || {
                    format!("note ramp {k}: a value")
                })?;
            }
        }
        let mut last = (0, 0, 0);
        for (k, l) in self.lanes.iter().enumerate() {
            if l.owner as usize >= self.channels.len() {
                return fail(format!("lane {k}: channel {} of none", l.owner));
            }
            if (l.owner, l.param, l.from) < last || l.from > l.to || l.to > end {
                return fail(format!("lane {k}: out of order or of the piece"));
            }
            last = (l.owner, l.param, l.from);
            let range = match l.param {
                0 => GAIN,
                1 => PAN,
                other => return fail(format!("lane {k}: a param of {other}")),
            };
            for value in [l.start, l.end] {
                within(i64::from(value), range, || format!("lane {k}: a value"))?;
            }
        }
        Ok(())
    }

    /// The first note of the body: the first whose onset is at `from` or after (all of them
    /// without a loop: there is no lead).
    pub(crate) fn body(&self) -> usize {
        match self.looped {
            Some(l) => self.notes.partition_point(|n| n.onset < l.from),
            None => 0,
        }
    }
}

/// `value` in `[range.0, range.1]`, or an error that says what.
fn within(value: i64, range: (i64, i64), what: impl Fn() -> String) -> Result<(), Error> {
    if value < range.0 || value > range.1 {
        return Err(Error::new(format!(
            "{}: {} is outside {} to {}",
            what(),
            value as f64 / ONE as f64,
            range.0 as f64 / ONE as f64,
            range.1 as f64 / ONE as f64
        )));
    }
    Ok(())
}

fn check_music(m: &Music) -> Result<(), Error> {
    let fail = |what: &str, value: f64| Err(Error::new(format!("{what}: {value} is out of range")));
    if m.voices == 0 || m.voices as usize > VOICES {
        return fail("voices", f64::from(m.voices));
    }
    if m.budget == 0 {
        return fail("budget", 0.0);
    }
    if !range::RATE.holds(f64::from(m.least_rate)) {
        return fail("least_rate", f64::from(m.least_rate));
    }
    if !STEAL_FADE.holds(m.steal_fade) {
        return fail("steal_fade", m.steal_fade);
    }
    if !loudness::range::REFERENCE.holds(m.reference) {
        return fail("reference", m.reference);
    }
    if !loudness::range::WINDOW.holds(m.window) {
        return fail("window", m.window);
    }
    Ok(())
}

/// The tempo map and the loop against design §7.3's limits, so that the timing's arithmetic
/// is bounded as the design proves it: `D` ≤ 2^32, `B` ≤ 2^48, every period from 2^-14 to
/// 2^15 s a whole note, the piece with its rest at most 2^17 s; and the rest's denominator
/// divides `B`, so a pass's seconds are over `D × B` too.
fn check_tempo(t: &TempoMap, looped: Option<Looped>) -> Result<(), Error> {
    let fail = |what: String| Err(Error::new(what));
    if t.grid == 0 || t.grid > GRID {
        return fail(format!("a grid of {}", t.grid));
    }
    if t.base == 0 || t.base > BASE_MAX {
        return fail(format!("a base of {}", t.base));
    }
    if t.end == 0 {
        return fail("a piece of no length".into());
    }
    if t.segments.is_empty() || t.segments.len() as u64 > SEGMENTS_MAX {
        return fail(format!("{} tempo segments", t.segments.len()));
    }
    let base = u128::from(t.base);
    // A period of `p / B` seconds is in [2^-14, 2^15]: `p × 2^14 ≥ B` and `p ≤ 2^15 × B`.
    let mut seconds: u128 = 0;
    for (k, s) in t.segments.iter().enumerate() {
        let first = k == 0;
        let previous = (!first).then(|| t.segments[k - 1].from);
        if (first && s.from != 0) || previous.is_some_and(|p| s.from <= p) || s.from >= t.end {
            return fail(format!("tempo segment {k} is out of order"));
        }
        let p = u128::from(s.period);
        if p << 14 < base || p > base << 15 {
            return fail(format!("tempo segment {k}: a period out of range"));
        }
        // The next segment's order is checked on its own turn; here only its distance.
        let next = t.segments.get(k + 1).map_or(t.end, |n| n.from);
        let Some(sum) = next
            .checked_sub(s.from)
            .and_then(|ticks| u128::from(ticks).checked_mul(p))
            .and_then(|n| seconds.checked_add(n))
        else {
            return fail(format!("tempo segment {k} is out of order or too long"));
        };
        seconds = sum;
    }
    // Seconds over D × B, then with the rest's.
    let db = u128::from(t.grid) * base;
    if let Some(l) = looped {
        let (num, den) = l.rest;
        if l.from >= t.end || num < 0 || den <= 0 || !t.base.is_multiple_of(den.unsigned_abs()) {
            return fail("the loop's place or its rest is out of range".into());
        }
        // `num / den` = `num × (B / den) / B`, over `D × B`: times `D` again.
        let rest = u128::from(num.unsigned_abs())
            .checked_mul(base / u128::from(den.unsigned_abs()))
            .and_then(|r| r.checked_mul(u128::from(t.grid)));
        seconds = match rest.and_then(|r| seconds.checked_add(r)) {
            Some(s) => s,
            None => return fail("the loop's rest is past the piece's limit".into()),
        };
    }
    if seconds > u128::from(SECONDS_MAX) * db {
        return fail(format!("a piece longer than {SECONDS_MAX} seconds"));
    }
    Ok(())
}
