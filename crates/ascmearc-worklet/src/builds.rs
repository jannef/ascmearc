//! The worker's music (docs/design/music.md §11.2, §11.4): the web's part of the desktop's
//! set-up thread for streams (`audio/streaming.rs` in the engine). The page posts it each
//! piece's packed bytes and the frame's other stream commands, in order; it builds each piece's
//! timed score for the context's rate in `ascmearc_music::TimedBuilder`'s steps, and hands its script
//! what to send the worklet, **in one order**: a piece's timed score, then the commands that
//! name it. Nothing is played here, and nothing built is kept once it is sent.
//!
//! - **The order kept is each slot's**, as on the desktop: a command is sent as soon as it
//!   comes, unless an earlier one for its slot still waits (a `Play` of a piece not yet built);
//!   then it waits behind that one. A `Stop` takes every command still waiting for its slot with
//!   it (a `Play` that never started is never heard) and is sent at once. A `Play` of a piece
//!   that is not loaded, or could not be built, is dropped with a line for the log.
//! - **Building is in steps**: the piece a slot waits for first, then every other loaded one,
//!   one piece at a time to its end, and all before the effects' buffers (the worker asks here
//!   first). A step is a few thousand records, under a millisecond.
//! - **What a stream of it takes** is measured when a piece is built: a stream is made of it
//!   here, as the worklet will make one, with the allocator's count beside it, and dropped
//!   ([`crate::counting::measure`]). The worklet counts that against its fixed room.
//! - **The quality is held to the room** (the owner, 2026-12-02: the music is never silent for
//!   want of room): a stream that needs more than a third of the worklet's stream room
//!   ([`STREAM_ROOM`]) is built again at the tier below, down to the lowest, which every
//!   shipped piece fits at every rate. So Max (or any tier) on a page plays the highest tier
//!   that fits; the desktop plays what was asked.
//! - **There is no reopening on a page** (an `AudioContext` keeps its rate for its life), so
//!   there is no shadow and no resume: what the desktop's set-up thread keeps for a new device
//!   is not needed here.

use crate::counting;
use crate::tunes::{SLACK, STREAM_ROOM};
use ascmearc_engine::audio::{STREAMS, wire};
use ascmearc_engine::frontend::StreamCommand;
use ascmearc_music::{MusicStream, Progress, Quality, TimedBuilder, TimedScore};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// The kind of piece the module builds: the client's music (`MUSIC` in
/// `crates/ascmearc/src/audio/makers.rs`). A `Load` of another kind is refused.
pub const MUSIC: u16 = 1;

/// What the worker's script sends the worklet next, in order.
#[derive(Debug, PartialEq)]
pub enum Out {
    /// A piece's timed score, and what a stream of it takes.
    Piece {
        piece: u32,
        bytes: Vec<u8>,
        need: usize,
    },
    /// Stream commands, as words (`audio::wire::write_stream`).
    Words(Vec<u32>),
}

/// How far a loaded piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Not built yet.
    Waiting,
    /// Built and handed to the script to send: plays of it may go.
    Sent,
    /// It could not be built at this rate: its plays are dropped.
    Failed,
}

#[derive(Debug)]
struct Piece {
    packed: Arc<[u8]>,
    quality: Quality,
    state: State,
}

/// The worker's pieces, slots, and what waits to be sent.
#[derive(Debug)]
pub struct Builds {
    rate: u32,
    pieces: BTreeMap<u32, Piece>,
    /// The commands that wait for each slot, in order.
    slots: [VecDeque<StreamCommand>; STREAMS],
    building: Option<(u32, TimedBuilder<Arc<[u8]>>)>,
    out: VecDeque<Out>,
    /// Lines for the log.
    lines: VecDeque<String>,
}

impl Builds {
    /// The music of a context at `rate`.
    pub fn new(rate: u32) -> Builds {
        Builds {
            rate,
            pieces: BTreeMap::new(),
            slots: Default::default(),
            building: None,
            out: VecDeque::new(),
            lines: VecDeque::new(),
        }
    }

    /// A piece's request (its quality and its packed bytes, `ascmearc_music::request`), of
    /// `kind`: kept, to be built, in place of one under its number.
    pub fn load(&mut self, piece: u32, kind: u16, bytes: &[u8]) {
        if kind != MUSIC {
            self.lines
                .push_back(format!("piece {piece}: no maker of kind {kind}"));
            return;
        }
        let (quality, packed) = match ascmearc_music::requested(bytes) {
            Ok(request) => request,
            Err(error) => {
                self.lines.push_back(format!("piece {piece}: {error}"));
                return;
            }
        };
        if self.building.as_ref().is_some_and(|(p, _)| *p == piece) {
            self.building = None;
        }
        let piece_state = Piece {
            packed: Arc::from(packed),
            quality,
            state: State::Waiting,
        };
        self.pieces.insert(piece, piece_state);
    }

    /// A batch of stream commands as words, in order. How many were read.
    pub fn commands(&mut self, words: &[u32]) -> usize {
        let count = wire::read_streams(words, |command| self.command(command));
        self.pump();
        count
    }

    fn command(&mut self, command: StreamCommand) {
        match command {
            StreamCommand::Load { .. } => {}
            StreamCommand::Forget { piece } => {
                self.pieces.remove(&piece);
                if self.building.as_ref().is_some_and(|(p, _)| *p == piece) {
                    self.building = None;
                }
                self.send(&command);
            }
            StreamCommand::Stop { slot, .. } => {
                if let Some(waiting) = self.slots.get_mut(usize::from(slot)) {
                    waiting.clear();
                }
                self.send(&command);
            }
            StreamCommand::Play { slot, .. }
            | StreamCommand::Gain { slot, .. }
            | StreamCommand::Set { slot, .. } => {
                let Some(waiting) = self.slots.get_mut(usize::from(slot)) else {
                    return;
                };
                if waiting.is_empty() && !matches!(command, StreamCommand::Play { .. }) {
                    self.send(&command);
                } else {
                    waiting.push_back(command);
                }
            }
        }
    }

    /// Sends what may go, slot by slot, in each slot's order.
    fn pump(&mut self) {
        for slot in 0..STREAMS {
            while let Some(command) = self.slots[slot].front() {
                if let StreamCommand::Play { piece, .. } = *command {
                    match self.pieces.get(&piece).map(|p| p.state) {
                        Some(State::Waiting) => break,
                        Some(State::Sent) => {}
                        Some(State::Failed) | None => {
                            self.lines.push_back(format!(
                                "piece {piece} is not there to play: not played"
                            ));
                            self.slots[slot].pop_front();
                            continue;
                        }
                    }
                }
                if let Some(command) = self.slots[slot].pop_front() {
                    self.send(&command);
                }
            }
        }
    }

    /// A command onto the words to send, after everything before it.
    fn send(&mut self, command: &StreamCommand) {
        if let Some(Out::Words(words)) = self.out.back_mut() {
            wire::write_stream(command, words);
            return;
        }
        let mut words = Vec::new();
        wire::write_stream(command, &mut words);
        self.out.push_back(Out::Words(words));
    }

    /// What the script sends next, if anything waits.
    pub fn next(&self) -> Option<&Out> {
        self.out.front()
    }

    /// The script sent it.
    pub fn sent(&mut self) {
        self.out.pop_front();
    }

    /// A line for the log, if one waits.
    pub fn line(&mut self) -> Option<String> {
        self.lines.pop_front()
    }

    /// The worklet said a piece is silent (no room for it or for a stream of it).
    pub fn silent(&mut self, piece: u32) {
        self.lines.push_back(format!(
            "piece {piece} is silent: the worklet had no room for it, or it was damaged"
        ));
    }

    /// One step of building, if there is a piece to build. `true`: a step was made.
    pub fn step(&mut self) -> bool {
        if self.building.is_none() {
            let Some(piece) = self.to_build() else {
                return false;
            };
            let held = &self.pieces[&piece];
            match TimedBuilder::new(Arc::clone(&held.packed), self.rate, held.quality) {
                Ok(build) => self.building = Some((piece, build)),
                Err(error) => self.failed(piece, &error.to_string()),
            }
            return true;
        }
        let Some((piece, build)) = &mut self.building else {
            return false;
        };
        let piece = *piece;
        match build.step() {
            Progress::More => return true,
            Progress::Done(timed) => {
                self.building = None;
                self.built(piece, timed);
            }
            Progress::Failed(error) => {
                self.building = None;
                self.failed(piece, &error.to_string());
            }
        }
        self.pump();
        true
    }

    /// The piece to build next: the first a slot waits for, else any loaded one not built.
    fn to_build(&self) -> Option<u32> {
        let waiting =
            |piece: &u32| (self.pieces.get(piece)).is_some_and(|p| p.state == State::Waiting);
        let waited = self.slots.iter().find_map(|slot| match slot.front() {
            Some(StreamCommand::Play { piece, .. }) => Some(*piece).filter(waiting),
            _ => None,
        });
        waited.or_else(|| {
            (self.pieces.iter())
                .find(|(_, p)| p.state == State::Waiting)
                .map(|(&piece, _)| piece)
        })
    }

    /// A piece built: what a stream of it takes measured, and its timed score to send.
    fn built(&mut self, piece: u32, timed: TimedScore<Vec<u8>>) {
        let (made, need) = counting::measure(|| {
            TimedScore::new(timed.bytes()).and_then(|timed| MusicStream::new(timed).map(drop))
        });
        if let Err(error) = made {
            self.failed(piece, &error.to_string());
            return;
        }
        let Some(known) = self.pieces.get_mut(&piece) else {
            return;
        };
        if need + SLACK > STREAM_ROOM / 3 && timed.tier() > 0 {
            // Too large for the room: the tier below, built again.
            known.quality = Quality::Tier(timed.tier() as u8 - 1);
            self.lines.push_back(format!(
                "piece {piece}: played at {} to fit the page's memory",
                known.quality.id()
            ));
            return;
        }
        known.state = State::Sent;
        self.out.push_back(Out::Piece {
            piece,
            bytes: timed.bytes().to_vec(),
            need,
        });
    }

    fn failed(&mut self, piece: u32, error: &str) {
        self.lines
            .push_back(format!("piece {piece} was not built: {error}"));
        if let Some(known) = self.pieces.get_mut(&piece) {
            known.state = State::Failed;
        }
    }

    /// Whether anything waits: a piece to build or to send, words, or a line.
    pub fn busy(&self) -> bool {
        !self.out.is_empty() || !self.lines.is_empty() || self.to_build().is_some()
    }
}
