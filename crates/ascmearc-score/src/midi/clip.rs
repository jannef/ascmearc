//! The MIDI 2.0 Clip File: *MIDI Clip File Specification*, M2-116-U v1.0
//! (the MIDI Association, 2023), of Universal MIDI Packets as *UMP Format and MIDI 2.0
//! Protocol*, M2-104-UM v1.1.2 (2023) defines them. Big-endian throughout (M2-116-U §3).
//!
//! The file (M2-116-U §5 to §7):
//!
//! - the File Header, the eight bytes `SMF2CLIP` (§5);
//! - the Clip Configuration Header: a Delta Clockstamp of 0 and the Delta Clockstamp Ticks Per
//!   Quarter Note (§6, §3.2.1; M2-104-UM §7.2.3.1: 1 to 65 535);
//! - the Clip Sequence Data (§7): Start of Clip, the Set Tempo and the Set Time Signature
//!   "immediately following" it (§7.1.1, §7.1.2) and at each change, every event, and End of
//!   Clip, nothing after it (§7.3). Every message has a Delta Clockstamp before it, of 0 for
//!   simultaneous ones (§3.2.2 allows them to share one; one each is plainer to read). A gap
//!   past the Delta Clockstamp's 20 bits is a Delta Clockstamp and a NOOP, repeated (§3.2.2;
//!   M2-104-UM §7.2.3.2).
//!
//! The messages (M2-104-UM): Utility messages, 32 bits, of no group (§7.2: NOOP `0x0000_0000`,
//! DCTPQ `0x0030_0000 | ticks`, Delta Clockstamp `0x0040_0000 | ticks`); UMP Stream messages,
//! 128 bits (§7.1: Start of Clip status 0x20, End of Clip 0x21); Flex Data, 128 bits, to the
//! group (§7.5: Set Tempo, bank 0 status 0, in 10 ns a quarter note, §7.5.3; Set Time Signature,
//! bank 0 status 1, the denominator as a power of two, §7.5.4); and MIDI 2.0 Channel Voice
//! messages, 64 bits (§7.4).
//!
//! What MIDI 2.0 gives the score: a channel of ours is a group and a channel (256 in all).
//! A note's velocity is 16 bits. A pitch off the twelve-tone grid, and the second note of a
//! unison, are Note Ons with the attribute Pitch 7.9 (§7.4.15.3), whose note number is then an
//! index only: a unison takes the lowest number free on its channel. A note's own ramps are
//! Registered Per-Note Controllers (Appendix A): Volume (#7), its dB on the volume curve, and
//! Pitch 7.25 (#3, §7.4.15.2), the absolute pitch, exact (16.16 fixed point is 7.25 shifted);
//! each is set back when its note ends, as both persist on the note number. A channel's gain
//! and pan are controllers 7 and 10 at 32 bits; a voice's General MIDI program is a Program
//! Change with no bank (§7.4.9).

use crate::expand::Bar;
use crate::fixed::Fixed;
use crate::score::{ChanParam, NoteParam, Score};
use crate::time::Time;

use super::level::{pan32, velocity16, volume32};
use super::{
    Clock, Error, below_peak, channel_gain, channel_pan, conductor_times, lane_steps, meters,
    note_offset, note_ramps, note_steps, onset_gain, per_quarter, tempos,
};
use alloc::vec::Vec;

/// The most ticks a quarter note the DCTPQ holds: 16 bits.
const DIVISION_MAX: u64 = 0xFFFF;
/// Ticks are counted in a `u64`; the file has no total, only deltas, so this is the clock's
/// own bound.
const TICK_MAX: u64 = 1 << 52;
/// A Delta Clockstamp's most: 20 bits.
const DELTA_MAX: u64 = 0xF_FFFF;
/// Groups × channels.
const CHANNELS: usize = 256;

/// Registered Per-Note Controllers (M2-104-UM Appendix A).
const PITCH_7_25: u8 = 3;
const VOLUME: u8 = 7;

/// The `.midi2` of a score: a MIDI 2.0 Clip File (*MIDI Clip File Specification*, M2-116-U),
/// of Universal MIDI Packets. `bars` is its bar map, for the time signatures and the errors'
/// places (the [module](super)'s note).
///
/// A note off the twelve-tone grid carries its absolute pitch to 1/512 of a semitone (the
/// Note On's Pitch 7.9 attribute), and a note's own ramps are per-note controllers, its pitch
/// exact (Pitch 7.25). Velocity,
/// volume, and pan are MIDI 2.0's wider numbers ([`level`](super::level)). Each channel of
/// the score is a group and a channel of MIDI 2.0's, up to 256.
pub fn clip(score: &Score, bars: &[Bar]) -> Result<Vec<u8>, Error> {
    if score.channels.len() > CHANNELS {
        return Err(Error::Channels {
            needed: score.channels.len(),
            limit: CHANNELS,
        });
    }
    let mut times = conductor_times(score, bars);
    for c in 0..score.channels.len() {
        let c = u16::try_from(c).expect("at most 256");
        times.extend(
            lane_steps(score, c, ChanParam::Gain)
                .into_iter()
                .map(|t| (t, None)),
        );
        times.extend(
            lane_steps(score, c, ChanParam::Pan)
                .into_iter()
                .map(|t| (t, None)),
        );
    }
    for n in &score.notes {
        times.push((n.onset, Some(n.id)));
        times.push((n.end(), Some(n.id)));
        for p in [NoteParam::Gain, NoteParam::Pitch] {
            let ramps = note_ramps(score, n.id, p);
            times.extend(note_steps(&ramps).into_iter().map(|t| (t, Some(n.id))));
        }
    }
    let clock = Clock::new(score, bars, times, DIVISION_MAX)?;
    let mut events: Vec<Event> = Vec::new();
    conductor(score, &clock, &mut events)?;
    channels(score, &clock, &mut events)?;
    notes(score, &clock, &mut events)?;
    let end = clock.at(score.length, TICK_MAX)?;
    let end = events.iter().map(|e| e.0).max().unwrap_or(0).max(end);

    let mut out = Vec::new();
    out.extend_from_slice(b"SMF2CLIP");
    words(
        &mut out,
        &[
            delta(0),
            DCTPQ | u32::try_from(clock.per_quarter).expect("16 bits"),
        ],
    );
    words(&mut out, &[delta(0)]);
    words(&mut out, &START_OF_CLIP);
    events.sort_by_key(|(tick, rank, _)| (*tick, *rank));
    let mut last = 0;
    for (tick, _, message) in events {
        gap(&mut out, tick - last);
        words(&mut out, &message);
        last = tick;
    }
    gap(&mut out, end - last);
    words(&mut out, &END_OF_CLIP);
    Ok(out)
}

/// A message at its tick, ranked within the tick: the conductor's, offs, controls, ons.
type Event = (u64, u8, Vec<u32>);

const SETUP: u8 = 0;
const OFF: u8 = 1;
const CONTROL: u8 = 2;
const ON: u8 = 3;
const AFTER_ON: u8 = 4;

const DCTPQ: u32 = 0x0030_0000;
const START_OF_CLIP: [u32; 4] = [0xF020_0000, 0, 0, 0];
const END_OF_CLIP: [u32; 4] = [0xF021_0000, 0, 0, 0];

fn delta(ticks: u64) -> u32 {
    debug_assert!(ticks <= DELTA_MAX);
    0x0040_0000 | u32::try_from(ticks).expect("20 bits")
}

/// The Delta Clockstamp before a message, `ticks` after the last: past 20 bits, a full one and
/// a NOOP, until what is left fits.
fn gap(out: &mut Vec<u8>, mut ticks: u64) {
    while ticks > DELTA_MAX {
        words(out, &[delta(DELTA_MAX), 0]);
        ticks -= DELTA_MAX;
    }
    words(out, &[delta(ticks)]);
}

fn words(out: &mut Vec<u8>, w: &[u32]) {
    for x in w {
        out.extend_from_slice(&x.to_be_bytes());
    }
}

fn conductor(score: &Score, clock: &Clock, events: &mut Vec<Event>) -> Result<(), Error> {
    for (t, period) in tempos(score) {
        let tick = clock.at(t, TICK_MAX)?;
        let ten_ns = per_quarter(period, 100_000_000)
            .and_then(|x| u32::try_from(x).ok())
            .filter(|&x| x > 0)
            .ok_or_else(|| Error::Tempo {
                place: clock.place(t),
            })?;
        // Flex Data, group 0, form 0, address 1 (the group), bank 0, status 0.
        events.push((tick, SETUP, vec![0xD010_0000, ten_ns, 0, 0]));
    }
    for (t, m) in meters(score, clock.bars) {
        let tick = clock.at(t, TICK_MAX)?;
        let w1 = (u32::from(m.numerator) << 24) | (u32::from(m.exponent) << 16) | (8 << 8);
        events.push((tick, SETUP, vec![0xD010_0001, w1, 0, 0]));
    }
    Ok(())
}

/// The first word of a MIDI 2.0 Channel Voice message: type 4, the group, the status and
/// channel, the index (or note), and the low byte.
fn voice_word(channel: u16, status: u8, index: u8, low: u8) -> u32 {
    let group = u32::from(channel / 16);
    let ch = u32::from(channel % 16);
    (0x4 << 28)
        | (group << 24)
        | (u32::from(status) << 20)
        | (ch << 16)
        | (u32::from(index) << 8)
        | u32::from(low)
}

fn channels(score: &Score, clock: &Clock, events: &mut Vec<Event>) -> Result<(), Error> {
    for (k, c) in score.channels.iter().enumerate() {
        let ch = u16::try_from(k).expect("at most 256");
        if let Some(program) = c.gm {
            // Program Change, the bank not valid: the program in the top byte.
            events.push((
                0,
                SETUP,
                vec![voice_word(ch, 0xC, 0, 0), u32::from(program & 0x7F) << 24],
            ));
        }
        let mut times = lane_steps(score, ch, ChanParam::Gain);
        times.extend(lane_steps(score, ch, ChanParam::Pan));
        times.sort();
        times.dedup();
        let (mut volume, mut pan) = (None, None);
        for t in times {
            let tick = clock.at(t, TICK_MAX)?;
            let v = volume32(channel_gain(score, ch, t));
            if volume != Some(v) {
                events.push((tick, CONTROL, vec![voice_word(ch, 0xB, 7, 0), v]));
                volume = Some(v);
            }
            let p = pan32(channel_pan(score, ch, t));
            if pan != Some(p) {
                events.push((tick, CONTROL, vec![voice_word(ch, 0xB, 10, 0), p]));
                pan = Some(p);
            }
        }
    }
    Ok(())
}

fn notes(score: &Score, clock: &Clock, events: &mut Vec<Event>) -> Result<(), Error> {
    // Per channel, each note number's end while it sounds.
    let mut busy: Vec<[Option<Time>; 128]> = vec![[None; 128]; score.channels.len()];
    for n in &score.notes {
        let place_of = || Error::Pitch {
            note: n.id,
            place: clock.place(n.onset),
        };
        let semitone = n.pitch.0 >> 16;
        if !(0..128).contains(&semitone) {
            return Err(place_of());
        }
        let numbers = &mut busy[usize::from(n.channel)];
        let free =
            |k: usize, numbers: &[Option<Time>; 128]| numbers[k].is_none_or(|end| end <= n.onset);
        let own = usize::try_from(semitone).expect("0 to 127");
        let on_grid = n.pitch.0 & 0xFFFF == 0;
        let number = if free(own, numbers) {
            own
        } else {
            (0..128).find(|&k| free(k, numbers)).ok_or_else(place_of)?
        };
        numbers[number] = Some(n.end());
        let index = u8::try_from(number).expect("0 to 127");
        // Pitch 7.9: the pitch in 1/512 semitones, rounded to the nearest.
        let (attribute, data) = if on_grid && number == own {
            (0, 0)
        } else {
            let v = (i64::from(n.pitch.0) + (1 << 6)) >> 7;
            (3, u32::try_from(v.clamp(0, 0xFFFF)).expect("16 bits"))
        };
        let on = clock.at(n.onset, TICK_MAX)?;
        let off = clock.at(n.end(), TICK_MAX)?;
        let ch = n.channel;
        events.push((
            on,
            ON,
            vec![
                voice_word(ch, 0x9, index, attribute),
                (u32::from(velocity16(onset_gain(score, n.id))) << 16) | data,
            ],
        ));
        events.push((off, OFF, vec![voice_word(ch, 0x8, index, 0), 0x8000 << 16]));
        // The note's own ramps, as Registered Per-Note Controllers, each set back at its end.
        let gains = note_ramps(score, n.id, NoteParam::Gain);
        if !gains.is_empty() {
            let mut last = None;
            for t in note_steps(&gains) {
                let v = volume32(below_peak(score, n.id, t));
                if last != Some(v) {
                    let tick = clock.at(t, TICK_MAX)?;
                    let rank = if tick == on { AFTER_ON } else { CONTROL };
                    events.push((tick, rank, vec![voice_word(ch, 0x0, index, VOLUME), v]));
                    last = Some(v);
                }
            }
            events.push((
                off,
                OFF,
                vec![voice_word(ch, 0x0, index, VOLUME), volume32(Fixed::ZERO)],
            ));
        }
        let pitches = note_ramps(score, n.id, NoteParam::Pitch);
        if !pitches.is_empty() {
            let mut last = None;
            for t in note_steps(&pitches) {
                let p = n
                    .pitch
                    .checked_add(note_offset(&pitches, t))
                    .unwrap_or(n.pitch);
                let v = pitch_7_25(p);
                if last != Some(v) {
                    let tick = clock.at(t, TICK_MAX)?;
                    let rank = if tick == on { AFTER_ON } else { CONTROL };
                    events.push((tick, rank, vec![voice_word(ch, 0x0, index, PITCH_7_25), v]));
                    last = Some(v);
                }
            }
            let own_pitch = Fixed(i32::from(index) << 16);
            events.push((
                off,
                OFF,
                vec![
                    voice_word(ch, 0x0, index, PITCH_7_25),
                    pitch_7_25(own_pitch),
                ],
            ));
        }
    }
    Ok(())
}

/// A pitch in semitones as Pitch 7.25: 16.16 shifted left by 9, exact; outside 0 to 128 it
/// is held at the ends.
fn pitch_7_25(p: Fixed) -> u32 {
    let v = i64::from(p.0) << 9;
    u32::try_from(v.clamp(0, i64::from(u32::MAX))).expect("clamped")
}
