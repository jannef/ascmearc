//! The one reader of a packed piece ([`PackedPiece::read`]), a bounded step at a time, so that
//! the thread that times a piece (a step well under a millisecond) never reads a million notes
//! in one go. A step reads or checks at most [`STEP`] records; the order of the work, and so
//! which error a damaged piece is refused with, is the plain reading's: every table parsed in
//! the bytes' order, then the checks in [`PackedPiece::check_head`]'s order.

use ascmearc_score::time::{Segment, TempoMap};
use ascmearc_synth::{Phone, bank};

use crate::Error;
use crate::bytes::In;
use crate::networks::Networks;
use crate::packed::{
    By, CHANNEL, Channel, KIND, LINE, Looped, NOTE, Note, PHONE, PackedPiece, PlaybackLimits, Ramp,
    RampParam, SEGMENT, TIERS, check_limits, check_segment, check_tempo_end, check_tempo_head,
    hall_of,
};
use crate::timed::STEP;
use alloc::vec::Vec;
use ascmearc_synth::section::Players;

/// A table of records the reader takes a chunk at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    Segments,
    Channels,
    Notes,
    Ramps,
    Lanes,
    Phones,
}

/// Where the reading has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The numbers, the voice count, and the tempo map's own.
    Head,
    /// A table: its count (`None` until read), then its records.
    Table(Table, Option<usize>),
    /// The loop's flag and its numbers.
    Loop,
    /// The tempo map's checks, from segment `k`.
    Tempo(usize),
    /// The patches, the networks, and the end of the bytes.
    Set,
    /// The counts and the patches checked.
    Check,
    CheckNotes(usize),
    CheckRamps(usize),
    CheckLanes(usize),
    Done,
}

/// A piece being read. [`Reading::step`] is given the same bytes each time.
#[derive(Debug)]
pub(crate) struct Reading {
    phase: Phase,
    /// The next byte to read.
    at: usize,
    piece: PackedPiece,
    /// The tempo map's seconds so far, over `D × B`.
    seconds: u128,
    last_note: u64,
    last_ramp: (u32, u64),
    last_lane: (u32, RampParam, u64),
    /// The tempo map's segments while they are read; the map is made of them and the head's
    /// numbers once the last is.
    segments: Vec<Segment>,
}

impl Reading {
    pub(crate) fn new() -> Reading {
        Reading {
            phase: Phase::Head,
            at: 0,
            piece: PackedPiece {
                limits: PlaybackLimits::DEFAULT,
                peak: 0,
                costs: [0; TIERS],
                tempo: TempoMap::from_parts(0, 0, Vec::new(), 0),
                looped: None,
                channels: Vec::new(),
                notes: Vec::new(),
                ramps: Vec::new(),
                lanes: Vec::new(),
                phones: Vec::new(),
                patches: Vec::new(),
                played: 0,
                networks: Networks::default(),
            },
            seconds: 0,
            last_note: 0,
            last_ramp: (0, 0),
            last_lane: (0, RampParam::Gain, 0),
            segments: Vec::new(),
        }
    }

    /// What the head of `packed` says: its limits, its peak, and its costs. The rest is empty, and unread.
    pub(crate) fn head(packed: &[u8]) -> Result<PackedPiece, Error> {
        let mut reading = Reading::new();
        reading.advance(packed)?;
        Ok(reading.piece)
    }

    /// One bounded step over `bytes`: the piece once it is read and checked.
    pub(crate) fn step(&mut self, bytes: &[u8]) -> Result<Option<PackedPiece>, Error> {
        let result = self.advance(bytes);
        if result.is_err() {
            self.phase = Phase::Done;
        }
        result
    }

    fn advance(&mut self, bytes: &[u8]) -> Result<Option<PackedPiece>, Error> {
        let mut input = In::at(bytes, self.at);
        let p = &mut self.piece;
        self.phase = match self.phase {
            Phase::Head => {
                let kind = input.u16()?;
                if kind != KIND {
                    return Err(Error::damaged(format!(
                        "a packed piece of kind {kind}, not {KIND}"
                    )));
                }
                p.limits = PlaybackLimits {
                    voices: input.u32()?,
                    budget: input.u64()?,
                    least_rate: input.u32()?,
                    steal_fade: input.f64()?,
                    reference: input.f64()?,
                    window: input.f64()?,
                    quality: [input.u16()?, input.u16()?, input.u16()?, input.u16()?],
                    players: Players {
                        tuning: input.f64()?,
                        drift: input.f64()?,
                        period: input.f64()?,
                        vibrato_rate: input.f64()?,
                        vibrato_depth: input.f64()?,
                        onset: input.f64()?,
                        level: input.f64()?,
                        bright: input.f64()?,
                    },
                    hall: hall_of(
                        input.u8()?,
                        [
                            input.f64()?,
                            input.f64()?,
                            input.f64()?,
                            input.f64()?,
                            input.f64()?,
                        ],
                    )?,
                };
                check_limits(&p.limits)?;
                p.peak = input.u32()?;
                if p.peak > p.limits.voices {
                    return Err(Error::damaged(format!(
                        "a voice count of {} past the pool's {}",
                        p.peak, p.limits.voices
                    )));
                }
                for cost in &mut p.costs {
                    *cost = input.u64()?;
                }
                let (grid, base, end) = (input.u64()?, input.u64()?, input.u64()?);
                p.tempo = TempoMap::from_parts(grid, base, Vec::new(), end);
                Phase::Table(Table::Segments, None)
            }
            Phase::Table(table, None) => {
                let count = input.count(match table {
                    Table::Segments => SEGMENT,
                    Table::Channels => CHANNEL,
                    Table::Notes => NOTE,
                    Table::Ramps | Table::Lanes => LINE,
                    Table::Phones => PHONE,
                })?;
                match table {
                    Table::Segments => self.segments.reserve_exact(count),
                    Table::Channels => p.channels.reserve_exact(count),
                    Table::Notes => p.notes.reserve_exact(count),
                    Table::Ramps => p.ramps.reserve_exact(count),
                    Table::Lanes => p.lanes.reserve_exact(count),
                    Table::Phones => p.phones.reserve_exact(count),
                }
                Phase::Table(table, Some(count))
            }
            Phase::Table(table, Some(left)) => {
                let n = left.min(STEP);
                for _ in 0..n {
                    read(&mut input, p, &mut self.segments, table)?;
                }
                match (left - n, table) {
                    (0, Table::Segments) => {
                        let t = &p.tempo;
                        let segments = core::mem::take(&mut self.segments);
                        p.tempo = TempoMap::from_parts(t.grid(), t.base(), segments, t.end());
                        Phase::Loop
                    }
                    (0, Table::Channels) => Phase::Table(Table::Notes, None),
                    (0, Table::Notes) => Phase::Table(Table::Ramps, None),
                    (0, Table::Ramps) => Phase::Table(Table::Lanes, None),
                    (0, Table::Lanes) => Phase::Table(Table::Phones, None),
                    (0, Table::Phones) => Phase::Set,
                    (left, _) => Phase::Table(table, Some(left)),
                }
            }
            Phase::Loop => {
                p.looped = match input.u8()? {
                    0 => None,
                    kind @ (1 | 2) => Some(Looped {
                        from: input.u64()?,
                        rest: (input.i64()?, input.i64()?),
                        to: if kind == 2 { Some(input.u64()?) } else { None },
                    }),
                    other => return Err(Error::damaged(format!("a loop flag of {other}"))),
                };
                check_tempo_head(&p.tempo)?;
                Phase::Tempo(0)
            }
            Phase::Tempo(first) => {
                let last = (first + STEP).min(p.tempo.segments().len());
                for k in first..last {
                    check_segment(&p.tempo, k, &mut self.seconds)?;
                }
                if last == p.tempo.segments().len() {
                    check_tempo_end(&p.tempo, p.looped, self.seconds)?;
                    Phase::Table(Table::Channels, None)
                } else {
                    Phase::Tempo(last)
                }
            }
            Phase::Set => {
                let size = input.u32()? as usize;
                p.patches = bank::read(input.slice(size)?)?;
                p.played = input.u32()? as usize;
                p.networks = Networks::read(&mut input)?;
                input.done()?;
                Phase::Check
            }
            Phase::Check => {
                p.check_head()?;
                Phase::CheckNotes(0)
            }
            Phase::CheckNotes(first) => {
                let last = (first + STEP).min(p.notes.len());
                for k in first..last {
                    p.check_note(k, &mut self.last_note)?;
                }
                if last == p.notes.len() {
                    Phase::CheckRamps(0)
                } else {
                    Phase::CheckNotes(last)
                }
            }
            Phase::CheckRamps(first) => {
                let last = (first + STEP).min(p.ramps.len());
                for k in first..last {
                    p.check_ramp(k, &mut self.last_ramp)?;
                }
                if last == p.ramps.len() {
                    Phase::CheckLanes(0)
                } else {
                    Phase::CheckRamps(last)
                }
            }
            Phase::CheckLanes(first) => {
                let last = (first + STEP).min(p.lanes.len());
                for k in first..last {
                    p.check_lane(k, &mut self.last_lane)?;
                }
                if last == p.lanes.len() {
                    self.phase = Phase::Done;
                    return Ok(Some(core::mem::replace(
                        &mut self.piece,
                        Reading::new().piece,
                    )));
                }
                Phase::CheckLanes(last)
            }
            Phase::Done => return Err(Error::damaged("the reading is over")),
        };
        self.at = input.at;
        Ok(None)
    }
}

/// One record of `table` onto the piece's.
fn read(
    input: &mut In<'_>,
    p: &mut PackedPiece,
    segments: &mut Vec<Segment>,
    table: Table,
) -> Result<(), Error> {
    match table {
        Table::Segments => segments.push(Segment::new(input.u64()?, input.u64()?)),
        Table::Channels => p.channels.push(Channel {
            by: match (input.u8()?, input.u16()?) {
                (0, patch) => By::Patch(patch),
                (1, network) => By::Network(network),
                (kind, _) => return Err(Error::damaged(format!("a channel of kind {kind}"))),
            },
            pan: input.i32()?,
            players: input.u16()?,
        }),
        Table::Notes => p.notes.push(Note {
            onset: input.u64()?,
            end: input.u64()?,
            channel: input.u16()?,
            pitch: input.i32()?,
            gain: input.i32()?,
            seed: input.u64()?,
            by: input.u16()?,
        }),
        Table::Phones => {
            let mut phone = Phone::default();
            for x in phone.numbers() {
                *x = input.f64()?;
            }
            p.phones.push(phone);
        }
        Table::Ramps | Table::Lanes => {
            let lane = table == Table::Lanes;
            let owner = input.u32()?;
            let byte = input.u8()?;
            let Some(param) = RampParam::of_byte(byte) else {
                let what = if lane { "a lane" } else { "a note ramp" };
                return Err(Error::damaged(format!("{what} of a param of {byte}")));
            };
            let line = Ramp {
                owner,
                param,
                from: input.u64()?,
                to: input.u64()?,
                start: input.i32()?,
                end: input.i32()?,
            };
            if lane {
                p.lanes.push(line);
            } else {
                p.ramps.push(line);
            }
        }
    }
    Ok(())
}
