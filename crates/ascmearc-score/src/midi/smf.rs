//! The Standard MIDI File, format 1 (*Standard MIDI Files 1.0*, the MIDI Association, RP-001).
//!
//! The file is a header chunk (`MThd`: format 1, the tracks, ticks a quarter note) and one
//! track chunk (`MTrk`) a track, each a list of events with a variable-length delta time
//! before it ("MIDI File Formats": "Chunks", "Header Chunks", "Track Chunks"). Track 0 is the
//! conductor's: Set Tempo (`FF 51 03`, microseconds a quarter note) and Time Signature
//! (`FF 58 04`) meta events ("Meta-Events"). Each voice of the score is a track after it, with
//! its name (`FF 03`) and its MIDI channel, channel 10 (General MIDI's drums) skipped.
//!
//! A channel of MIDI 1.0 holds one pitch once at a time and one set of controls, so a voice
//! takes more than one channel where it needs them (its **lanes**): a unison (two of its notes
//! of one pitch sounding at once), and a note with ramps of its own (its gain as the channel's
//! volume, its pitch as the channel's pitch bend) while any other note of its voice sounds.
//! Each extra lane is a spare channel, with the voice's program and controls, and each note
//! moved to one says so in a text event (`FF 01`).
//!
//! A port is 16 channels, so a piece of more than 15 channels in all spreads its voices over
//! **ports**: each voice's track, with all its lanes, on one port, named by a MIDI Port meta
//! event (`FF 21 01 pp`, RP-019) at its start; the voices fill port 0's 15 channels in order,
//! then port 1's, and so on, a voice that does not fit in what is left of a port starting the
//! next. A file of one port has no MIDI Port event. A voice of more than 15 lanes, or more than
//! 128 ports, is refused.

use crate::expand::Bar;
use crate::fixed::Fixed;
use crate::score::{NoteId, NoteParam, Score};
use crate::time::Time;

use super::level::{pan7, velocity7, volume7};
use super::{
    Clock, Error, Meter, below_peak, channel_gain, channel_pan, conductor_times, lane_steps,
    meters, note_offset, note_ramps, note_steps, onset_gain, per_quarter, place, tempos,
};
use crate::score::ChanParam;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The most ticks a quarter note a header holds: 15 bits (the top bit chooses SMPTE time).
const DIVISION_MAX: u64 = 0x7FFF;
/// The most a variable-length quantity holds: four bytes of seven bits. A tick of the file is
/// kept under it, so every delta fits.
const TICK_MAX: u64 = 0x0FFF_FFFF;
/// Channels a port has to give: 16, less General MIDI's drums.
const CHANNELS: usize = 15;
/// Ports a file names: a MIDI Port event's byte, kept to MIDI's 7-bit numbers.
const PORTS: usize = 128;
/// Channel 10, counted from 0.
const DRUMS: u8 = 9;

/// The `.mid` of a score: a Standard MIDI File, format 1, with a conductor's track (the tempos
/// and time signatures) and a track a voice. `bars` is its bar map, for the time signatures and
/// the errors' places (the [module](super)'s note).
///
/// Each voice gets its own MIDI channel (channel 10, General MIDI's drums, is skipped), with
/// its name, its General MIDI program ([`Channel::gm`](crate::score::Channel::gm)), its pan,
/// and its gain as channel volume; a note's gain is its velocity. A voice that sounds one
/// pitch twice at once, or bends one note while others sound, takes spare channels for those
/// notes, and a piece of more than 15 channels spreads its voices over ports (RP-019's MIDI
/// Port event). A pitch off the twelve-tone grid is refused ([`Error::Pitch`]): the
/// [`clip`](super::clip) holds it, to 1/512 of a semitone.
///
/// ```
/// use ascmearc_score::expand::Limits;
/// use ascmearc_score::perform::file::{Defaults, Performance};
/// use ascmearc_score::perform::{Sources, compile_piece};
///
/// let abc = "X:1\nM:2/4\nL:1/8\nQ:1/4=90\nK:D\nd2 fa|d'4|]\n";
/// let compiled = compile_piece(
///     &Sources::code(abc),
///     &Performance::default().voice("1"),
///     &Defaults::standard(),
///     &Limits::DEFAULT,
/// )?;
/// let mid = ascmearc_score::midi::smf(&compiled.score, &compiled.report.bars)?;
///
/// // A header chunk: its length 6, format 1, two tracks (the conductor's and the voice's),
/// // then the ticks a quarter note.
/// assert_eq!(&mid[..12], b"MThd\0\0\0\x06\0\x01\0\x02");
/// assert_eq!(&mid[14..18], b"MTrk");
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
pub fn smf(score: &Score, bars: &[Bar]) -> Result<Vec<u8>, Error> {
    let plan = Plan::new(score, bars)?;
    let mut times = conductor_times(score, bars);
    for v in &plan.voices {
        for lane in &v.lanes {
            times.extend(lane.times(score).into_iter().map(|t| (t, None)));
        }
    }
    for n in &score.notes {
        times.push((n.onset, Some(n.id)));
        times.push((n.end(), Some(n.id)));
    }
    let clock = Clock::new(score, bars, times, DIVISION_MAX)?;
    let mut tracks = vec![conductor(score, &clock)?];
    for (k, v) in plan.voices.iter().enumerate() {
        tracks.push(voice(score, &clock, k, v, plan.ports > 1)?);
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6_u32.to_be_bytes());
    out.extend_from_slice(&1_u16.to_be_bytes());
    let count = u16::try_from(tracks.len()).map_err(|_| Error::Channels {
        needed: tracks.len(),
        limit: CHANNELS,
    })?;
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(
        &u16::try_from(clock.per_quarter)
            .expect("at most 0x7FFF")
            .to_be_bytes(),
    );
    for t in tracks {
        out.extend_from_slice(b"MTrk");
        let len = u32::try_from(t.len()).map_err(|_| Error::Length {
            place: "the end".to_string(),
            limit: u64::from(u32::MAX),
        })?;
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&t);
    }
    Ok(out)
}

/// Where each voice's notes go.
#[derive(Debug)]
struct Plan {
    voices: Vec<VoicePlan>,
    /// How many ports the voices take: 1 if they fit in one.
    ports: usize,
}

#[derive(Debug)]
struct VoicePlan {
    /// The port of the voice's track, and so of all its lanes.
    port: u8,
    lanes: Vec<Lane>,
}

/// One MIDI channel of a voice.
#[derive(Debug)]
struct Lane {
    /// The score's channel.
    voice: u16,
    channel: u8,
    notes: Vec<NoteId>,
    /// The notes with ramps of their own: alone on the lane while they sound.
    ramped: Vec<NoteId>,
    /// Why each note on a spare lane is there: a unison, or ramps of its own.
    moved: Vec<(NoteId, &'static str)>,
    /// Semitones of pitch bend each way: set when a note on the lane has a pitch ramp.
    bend_range: Option<u8>,
}

/// A note sounding on a lane: its end, its pitch, whether it has ramps.
type Sounding = (Time, Fixed, bool);

impl Plan {
    fn new(score: &Score, bars: &[Bar]) -> Result<Plan, Error> {
        for n in &score.notes {
            key(score, bars, n.id)?;
        }
        let mut voices = Vec::new();
        for (c, _) in score.channels.iter().enumerate() {
            let c16 = u16::try_from(c).expect("a score's channels fit u16");
            let mut lanes: Vec<(Lane, Vec<Sounding>)> = Vec::new();
            for n in score.notes.iter().filter(|n| n.channel == c16) {
                let ramped = score
                    .note_ramps
                    .binary_search_by_key(&n.id, |r| r.note)
                    .is_ok();
                let free = |sounding: &Vec<Sounding>| {
                    sounding.iter().all(|&(end, pitch, other_ramped)| {
                        end <= n.onset || (!ramped && !other_ramped && pitch != n.pitch)
                    })
                };
                let unison = lanes
                    .iter()
                    .any(|(_, s)| s.iter().any(|&(end, p, _)| end > n.onset && p == n.pitch));
                let why = if unison { "a unison" } else { "its own ramps" };
                let k = match lanes.iter().position(|(_, s)| free(s)) {
                    Some(k) => k,
                    None => {
                        lanes.push((
                            Lane {
                                voice: c16,
                                channel: 0,
                                notes: Vec::new(),
                                ramped: Vec::new(),
                                moved: Vec::new(),
                                bend_range: None,
                            },
                            Vec::new(),
                        ));
                        lanes.len() - 1
                    }
                };
                let (lane, sounding) = &mut lanes[k];
                sounding.retain(|&(end, _, _)| end > n.onset);
                sounding.push((n.end(), n.pitch, ramped));
                lane.notes.push(n.id);
                if ramped {
                    lane.ramped.push(n.id);
                }
                if k > 0 {
                    lane.moved.push((n.id, why));
                }
            }
            if lanes.is_empty() {
                lanes.push((
                    Lane {
                        voice: c16,
                        channel: 0,
                        notes: Vec::new(),
                        ramped: Vec::new(),
                        moved: Vec::new(),
                        bend_range: None,
                    },
                    Vec::new(),
                ));
            }
            voices.push(VoicePlan {
                port: 0,
                lanes: lanes.into_iter().map(|(l, _)| l).collect(),
            });
        }
        // The voices fill the ports in order, each whole on one.
        let total: usize = voices.iter().map(|v| v.lanes.len()).sum();
        let (mut port, mut used) = (0, 0);
        for v in &mut voices {
            let n = v.lanes.len();
            if n > CHANNELS {
                return Err(Error::Channels {
                    needed: n,
                    limit: CHANNELS,
                });
            }
            if used + n > CHANNELS {
                port += 1;
                used = 0;
            }
            if port >= PORTS {
                return Err(Error::Channels {
                    needed: total,
                    limit: CHANNELS * PORTS,
                });
            }
            v.port = u8::try_from(port).expect("under 128");
            used += n;
        }
        let ports = port + 1;
        // On each port, the first lane of each voice takes the channels in order; the spare
        // lanes the rest.
        for p in 0..ports {
            let mut free = (0..16_u8).filter(|&c| c != DRUMS);
            let on_port = |v: &&mut VoicePlan| usize::from(v.port) == p;
            for v in voices.iter_mut().filter(on_port) {
                v.lanes[0].channel = free.next().expect("counted");
            }
            for v in voices.iter_mut().filter(on_port) {
                for lane in v.lanes.iter_mut().skip(1) {
                    lane.channel = free.next().expect("counted");
                }
            }
        }
        for v in &mut voices {
            for lane in &mut v.lanes {
                lane.bend_range = bend_range(score, &lane.ramped);
            }
        }
        Ok(Plan { voices, ports })
    }
}

/// The semitones of bend a lane's pitch ramps need: the most any reaches, rounded up; at
/// least the default 2.
fn bend_range(score: &Score, ramped: &[NoteId]) -> Option<u8> {
    let most = ramped
        .iter()
        .flat_map(|&n| note_ramps(score, n, NoteParam::Pitch))
        .flat_map(|r| [r.start.0.unsigned_abs(), r.end.0.unsigned_abs()])
        .max()?;
    let semitones = most.div_ceil(1 << 16).max(2);
    Some(u8::try_from(semitones.min(127)).expect("at most 127"))
}

impl Lane {
    /// The positions of the lane's control changes: its voice's lanes, and its ramped notes'
    /// onsets, steps, and ends.
    fn times(&self, score: &Score) -> Vec<Time> {
        let mut out = lane_steps(score, self.voice, ChanParam::Gain);
        out.extend(lane_steps(score, self.voice, ChanParam::Pan));
        for &n in &self.ramped {
            let note = &score.notes[n as usize];
            out.push(note.onset);
            out.push(note.end());
            out.extend(note_steps(&note_ramps(score, n, NoteParam::Gain)));
            out.extend(note_steps(&note_ramps(score, n, NoteParam::Pitch)));
        }
        out.sort();
        out.dedup();
        out
    }

    /// The ramped note sounding on the lane at `t`, if any.
    fn ramped_at(&self, score: &Score, t: Time) -> Option<NoteId> {
        self.ramped.iter().copied().find(|&n| {
            let note = &score.notes[n as usize];
            note.onset <= t && t < note.end()
        })
    }

    fn volume(&self, score: &Score, t: Time) -> u8 {
        let mut db = channel_gain(score, self.voice, t);
        if let Some(n) = self.ramped_at(score, t) {
            let off = below_peak(score, n, t);
            db = db.checked_add(off).unwrap_or(db);
        }
        volume7(db)
    }

    /// The 14-bit pitch bend: 8192 is none.
    fn bend(&self, score: &Score, t: Time, range: u8) -> u16 {
        let off = self.ramped_at(score, t).map_or(Fixed::ZERO, |n| {
            note_offset(&note_ramps(score, n, NoteParam::Pitch), t)
        });
        // off / range × 8192, rounded, from the centre.
        let v = 8192
            + (i64::from(off.0) * 8192 * 2 + i64::from(range) * 65536)
                .div_euclid(i64::from(range) * 65536 * 2);
        u16::try_from(v.clamp(0, 16383)).expect("clamped")
    }
}

/// A note's key: its pitch, which must be a whole semitone inside MIDI's 128.
fn key(score: &Score, bars: &[Bar], note: NoteId) -> Result<u8, Error> {
    let n = &score.notes[note as usize];
    let err = || Error::Pitch {
        note,
        place: place(score, bars, n.onset),
    };
    if n.pitch.0 & 0xFFFF != 0 {
        return Err(err());
    }
    u8::try_from(n.pitch.0 >> 16)
        .ok()
        .filter(|&k| k < 128)
        .ok_or_else(err)
}

/// An event at its tick, ranked within the tick as the wire view ranks them:
/// meta and set-up, then offs, then controls, then text, then ons.
type Event = (u64, u8, Vec<u8>);

const SETUP: u8 = 0;
const OFF: u8 = 1;
const CONTROL: u8 = 2;
const TEXT: u8 = 3;
const ON: u8 = 4;

fn conductor(score: &Score, clock: &Clock) -> Result<Vec<u8>, Error> {
    let mut events: Vec<Event> = Vec::new();
    for (
        t,
        Meter {
            numerator,
            exponent,
        },
    ) in meters(score, clock.bars)
    {
        let tick = clock.at(t, TICK_MAX)?;
        // nn dd cc bb: the numerator, the denominator as a power of two, MIDI clocks a
        // metronome click (one a quarter note: 24), and 32nd notes a quarter note (8).
        events.push((tick, SETUP, vec![0xFF, 0x58, 4, numerator, exponent, 24, 8]));
    }
    for (t, period) in tempos(score) {
        let tick = clock.at(t, TICK_MAX)?;
        let us = per_quarter(period, 1_000_000)
            .filter(|&us| (1..=0xFF_FFFF).contains(&us))
            .ok_or_else(|| Error::Tempo {
                place: clock.place(t),
            })?;
        let b = u32::try_from(us).expect("24 bits").to_be_bytes();
        events.push((tick, SETUP, vec![0xFF, 0x51, 3, b[1], b[2], b[3]]));
    }
    let end = clock.at(score.length, TICK_MAX)?;
    Ok(track(events, end))
}

fn voice(
    score: &Score,
    clock: &Clock,
    k: usize,
    v: &VoicePlan,
    ports: bool,
) -> Result<Vec<u8>, Error> {
    let c = &score.channels[k];
    let mut events: Vec<Event> = Vec::new();
    events.push((0, SETUP, meta(0x03, c.name.as_bytes())));
    if ports {
        // MIDI Port (RP-019): the track's channels are this port's.
        events.push((0, SETUP, meta(0x21, &[v.port])));
    }
    let mut end = clock.at(score.length, TICK_MAX)?;
    for lane in &v.lanes {
        let ch = lane.channel;
        if let Some(program) = c.gm {
            events.push((0, SETUP, vec![0xC0 | ch, program & 0x7F]));
        }
        if let Some(range) = lane.bend_range {
            // Registered parameter 0, pitch bend sensitivity: its semitones, 0 cents; then
            // the null parameter, so no later Data Entry reaches it.
            for (cc, value) in [
                (101, 0),
                (100, 0),
                (6, range),
                (38, 0),
                (101, 127),
                (100, 127),
            ] {
                events.push((0, SETUP, vec![0xB0 | ch, cc, value]));
            }
        }
        let (mut volume, mut pan, mut bend) = (None, None, None);
        for t in lane.times(score) {
            let tick = clock.at(t, TICK_MAX)?;
            let v7 = lane.volume(score, t);
            if volume != Some(v7) {
                events.push((tick, CONTROL, vec![0xB0 | ch, 7, v7]));
                volume = Some(v7);
            }
            let p7 = pan7(channel_pan(score, lane.voice, t));
            if pan != Some(p7) {
                events.push((tick, CONTROL, vec![0xB0 | ch, 10, p7]));
                pan = Some(p7);
            }
            if let Some(range) = lane.bend_range {
                let b = lane.bend(score, t, range);
                if bend != Some(b) {
                    let lsb = u8::try_from(b & 0x7F).expect("7 bits");
                    let msb = u8::try_from(b >> 7).expect("7 bits");
                    events.push((tick, CONTROL, vec![0xE0 | ch, lsb, msb]));
                    bend = Some(b);
                }
            }
        }
        for &id in &lane.notes {
            let n = &score.notes[id as usize];
            let on = clock.at(n.onset, TICK_MAX)?;
            let off = clock.at(n.end(), TICK_MAX)?;
            end = end.max(off);
            let k = key(score, clock.bars, id)?;
            events.push((on, ON, vec![0x90 | ch, k, velocity7(onset_gain(score, id))]));
            events.push((off, OFF, vec![0x80 | ch, k, 64]));
        }
        for &(id, why) in &lane.moved {
            let n = &score.notes[id as usize];
            let on = clock.at(n.onset, TICK_MAX)?;
            // lang: dev (a dev tool's file, read in a sequencer beside the score)
            let text = format!("note #{id} on channel {}: {why}", ch + 1);
            events.push((on, TEXT, meta(0x01, text.as_bytes())));
        }
    }
    Ok(track(events, end))
}

fn meta(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, kind];
    vlq(
        &mut out,
        u32::try_from(data.len())
            .unwrap_or(u32::MAX)
            .min(0x0FFF_FFFF),
    );
    out.extend_from_slice(&data[..data.len().min(0x0FFF_FFFF)]);
    out
}

/// A track's bytes: its events in order (stable within a rank), each after its delta, and
/// End of Track (`FF 2F 00`) at `end`.
fn track(mut events: Vec<Event>, end: u64) -> Vec<u8> {
    events.sort_by_key(|(tick, rank, _)| (*tick, *rank));
    let mut out = Vec::new();
    let mut last = 0;
    for (tick, _, bytes) in events {
        vlq(
            &mut out,
            u32::try_from(tick - last).expect("ticks are under 2^28"),
        );
        out.extend_from_slice(&bytes);
        last = tick;
    }
    vlq(
        &mut out,
        u32::try_from(end.max(last) - last).expect("ticks are under 2^28"),
    );
    out.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    out
}

/// A variable-length quantity: seven bits a byte, most significant first, the top bit set on
/// all but the last. At most `0x0FFF_FFFF`.
fn vlq(out: &mut Vec<u8>, x: u32) {
    debug_assert!(x <= 0x0FFF_FFFF);
    let mut bytes = [0_u8; 4];
    let mut n = 0;
    let mut v = x;
    loop {
        bytes[n] = u8::try_from(v & 0x7F).expect("7 bits");
        n += 1;
        v >>= 7;
        if v == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        out.push(bytes[i] | if i > 0 { 0x80 } else { 0 });
    }
}
