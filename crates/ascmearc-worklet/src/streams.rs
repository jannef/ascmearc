//! The worker's music (docs/dev/client.md "The web's output"): the web's part of the desktop's set-up
//! and render threads for streams. The page posts it each piece's packed bytes and the frame's other
//! stream commands, in order. It builds each piece's timed score for the context's rate, renders each
//! stream of it [`LEAD`](crate::tunes::LEAD) ahead of what the worklet says was heard, and hands its
//! script what to send the worklet, **in one order**: a stream's beginning, its batches, and the
//! commands that name it.
//!
//! - **Whose turn it is** among the streams is the desktop's rule (`ascmearc_audio::turns`).
//! - **A `Play` is sent once its stream's lead is made**, and the page then hears how late that was
//!   ([`Out::Started`]). What follows it in its slot waits behind it, but mono, which is the
//!   stream's own. A `Stop`, or another `Play`, takes what waits for its slot with it: it is never
//!   heard. A `Play` of a piece that is not loaded, or could not be built, is a line for the log.
//! - **Building is in steps** of under a millisecond: the piece a slot waits for first, then every
//!   other loaded one. When that is, among the music and the effects, the worker says.
//! - **There is no reopening on a page** (an `AudioContext` keeps its rate for its life), so there is
//!   no shadow and no resume.

use crate::tunes::{TOLD, depth};
use ascmearc_audio::turns::{Fill, READY_WAIT, Short, Sink, turn};
use ascmearc_audio::{STREAMS, wire};
use ascmearc_engine::{Mark, Stream, StreamCommand, Together};
use ascmearc_music::{MusicStream, Quality, Reel, Scenes};
use ascmearc_sfx::music::MONO;
use ascmearc_synth::InTurn;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

/// The kind of piece the module builds: the client's music (`MUSIC` in
/// `crates/ascmearc/src/audio/makers.rs`). A `Load` of another kind is refused.
pub const MUSIC: u16 = 1;

/// What the worker's script sends next, in order.
#[derive(Debug, PartialEq)]
pub enum Out {
    /// To the worklet: a stream begins, with rears or without.
    Tune { tune: u32, rears: bool },
    /// To the worklet: the stream's next batch, and whether there is more to come.
    Batch {
        tune: u32,
        samples: Vec<f32>,
        more: bool,
    },
    /// To the worklet: stream commands, as words (`wire::write_stream`). A `Play`'s and a `Forget`'s
    /// piece is the stream.
    Words(Vec<u32>),
    /// To the page: a slot's piece begins, so many seconds after it was asked for.
    Started { slot: u8, piece: u32, late: f32 },
}

/// A piece, sounding.
#[derive(Debug)]
struct Tune(Scenes<InTurn>);

impl Stream for Tune {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        self.0.ready(frames, hurry)
    }

    fn late_work(&mut self) -> bool {
        self.0.late_work()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        ascmearc_sfx::music::set_scenes(&mut self.0, control, value);
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::scene_words(self.0.mark()))
    }
}

/// The road to a stream's ring in the worklet.
#[derive(Debug)]
struct Road {
    tune: u32,
    piece: u32,
    width: usize,
    /// Frames sent and not heard yet.
    queued: usize,
    /// It ran dry, and does not have its lead again yet.
    dry: bool,
    /// The log has a line of that.
    told: bool,
    /// The batches made and not handed out yet.
    made: Vec<Out>,
}

impl Sink for Road {
    fn queued(&self) -> usize {
        self.queued
    }

    fn write(&mut self, samples: &[f32], more: bool) {
        self.queued += samples.len() / self.width;
        self.made.push(Out::Batch {
            tune: self.tune,
            samples: samples.to_vec(),
            more,
        });
    }
}

/// What `command` sets, and to what, if it is a control of what is rendered: mono, and a part's of a piece that
/// several share. A performer's place alone the worklet lays on.
fn rendered(command: &StreamCommand) -> Option<(u16, f32)> {
    match *command {
        StreamCommand::Set { control, value, .. } if control == MONO || control > 0xff => {
            Some((control, value))
        }
        _ => None,
    }
}

/// Whose each voice of each scene is, and how many share them (0: nobody does).
type Shares = (Vec<Vec<u8>>, u8);

/// How far a loaded piece is.
#[derive(Debug)]
enum Piece {
    /// Not built yet: its packed bytes, the quality asked for, and whose its voices are.
    Packed(Arc<[u8]>, Quality, Shares),
    /// Its first scene is; a piece that is no programme is one.
    Built(Reel, Shares),
    /// It could not be built at this rate.
    Failed,
}

/// A stream slot.
#[derive(Debug, Default)]
struct Slot {
    /// The commands that wait, in order, a `Play` first; and since when.
    waiting: VecDeque<StreamCommand>,
    since: Duration,
    /// The stream of that `Play`, once it is made.
    coming: Option<u32>,
    /// The stream that sounds.
    playing: Option<u32>,
}

/// The worker's pieces, slots, streams, and what waits to be sent.
#[derive(Debug)]
pub struct Streams {
    rate: u32,
    pieces: BTreeMap<u32, Piece>,
    slots: [Slot; STREAMS],
    building: Option<(u32, Reel, Shares)>,
    fills: Vec<Fill<Together<Tune>, Road>>,
    /// The last stream's number.
    tune: u32,
    short: Short,
    out: VecDeque<Out>,
    /// Lines for the log.
    lines: VecDeque<String>,
}

impl Streams {
    /// The music of a context at `rate`.
    pub fn new(rate: u32) -> Streams {
        Streams {
            rate,
            pieces: BTreeMap::new(),
            slots: Default::default(),
            building: None,
            fills: Vec::new(),
            tune: 0,
            short: Short::default(),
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
        match ascmearc_music::requested(bytes) {
            Ok(request) => {
                self.forget(piece);
                let parts = request.parts();
                let packed = Arc::from(request.packed);
                let packed = Piece::Packed(packed, request.quality, (request.shares, parts));
                self.pieces.insert(piece, packed);
            }
            Err(error) => self.lines.push_back(format!("piece {piece}: {error}")),
        }
    }

    fn forget(&mut self, piece: u32) {
        self.pieces.remove(&piece);
        if self.building.as_ref().is_some_and(|(p, ..)| *p == piece) {
            self.building = None;
        }
    }

    /// A batch of stream commands as words, in order, at `now`. How many were read.
    pub fn commands(&mut self, words: &[u32], now: Duration) -> usize {
        let count = wire::read_streams(words, |command| self.command(command, now));
        self.pump(now);
        count
    }

    fn command(&mut self, command: StreamCommand, now: Duration) {
        let slot = match command {
            StreamCommand::Load { .. } => return,
            StreamCommand::Forget { piece } => return self.forget(piece),
            StreamCommand::Play { slot, .. }
            | StreamCommand::Stop { slot, .. }
            | StreamCommand::Gain { slot, .. }
            | StreamCommand::Set { slot, .. } => usize::from(slot),
        };
        if slot >= STREAMS {
            return;
        }
        match command {
            StreamCommand::Play { .. } => {
                self.clear(slot);
                self.slots[slot].since = now;
                self.slots[slot].waiting.push_back(command);
            }
            StreamCommand::Stop { .. } => {
                self.clear(slot);
                self.send(&command);
            }
            _ if self.slots[slot].waiting.is_empty() => self.pass(slot, &command),
            _ => self.slots[slot].waiting.push_back(command),
        }
    }

    /// What waits for the slot is not wanted any more.
    fn clear(&mut self, slot: usize) {
        self.slots[slot].waiting.clear();
        if let Some(tune) = self.slots[slot].coming.take() {
            self.fills.retain(|fill| fill.sink.tune != tune);
            self.send(&StreamCommand::Forget { piece: tune });
        }
    }

    /// A command that waits for nothing: what is rendered is the stream's, the rest the worklet's.
    fn pass(&mut self, slot: usize, command: &StreamCommand) {
        let Some((control, value)) = rendered(command) else {
            return self.send(command);
        };
        let playing = self.slots[slot].playing;
        let mut fills = self.fills.iter_mut();
        if let Some(fill) = fills.find(|fill| Some(fill.sink.tune) == playing) {
            fill.stream.set(control, value);
        }
    }

    /// Does what may be done, slot by slot, in each slot's order.
    fn pump(&mut self, now: Duration) {
        for slot in 0..STREAMS {
            while let Some(command) = self.slots[slot].waiting.front().cloned() {
                if let StreamCommand::Play { piece, .. } = command {
                    if self.slots[slot].coming.is_none() {
                        match self.begin(slot, &command, now) {
                            Ok(coming) => self.slots[slot].coming = coming,
                            Err(line) => {
                                self.lines.push_back(line);
                                self.slots[slot].waiting.pop_front();
                                continue;
                            }
                        }
                    }
                    if !self.started(slot, piece, command, now) {
                        break;
                    }
                } else {
                    self.pass(slot, &command);
                }
                self.slots[slot].waiting.pop_front();
            }
        }
    }

    /// The stream of the slot's `play`, made, with the controls that came with it; `None` while its
    /// piece is not built.
    fn begin(
        &mut self,
        slot: usize,
        play: &StreamCommand,
        now: Duration,
    ) -> Result<Option<u32>, String> {
        let &StreamCommand::Play { piece, at, .. } = play else {
            return Ok(None);
        };
        let (reel, (shares, parts)) = match self.pieces.get(&piece) {
            Some(Piece::Packed(..)) => return Ok(None),
            Some(Piece::Built(reel, shares)) => (reel, shares),
            Some(Piece::Failed) | None => {
                return Err(format!("piece {piece} is not there to play: not played"));
            }
        };
        // Words no mark has are the start.
        let at = at.and_then(|mark| ascmearc_sfx::music::scene_mark(mark.0));
        let make = |timed, mark| MusicStream::with_crew(timed, mark, InTurn(1));
        let begin = |at: Option<(usize, _)>| {
            // The scene it begins with is timed once for all the parts.
            let mut reel = reel.clone();
            reel.take(at.map_or(0, |(scene, _)| scene))?;
            let part = |part| Scenes::new(reel.part(shares, part), at, Box::new(make)).map(Tune);
            (0..(*parts).max(1)).map(part).collect::<Result<_, _>>()
        };
        let stream = at.and_then(|mark| begin(Some(mark)).ok());
        let stream = stream.map_or_else(|| begin(None), Ok);
        let stream = stream.map_err(|e| format!("piece {piece}: {e}"))?;
        let stream = Together::new(stream, self.rate);
        let mut stream = stream.ok_or_else(|| format!("piece {piece} has no part"))?;
        for command in self.slots[slot].waiting.iter().skip(1) {
            if let Some((control, value)) = rendered(command) {
                stream.set(control, value);
            }
        }
        self.tune = self.tune.wrapping_add(1);
        let (tune, rears) = (self.tune, stream.rears());
        self.out.push_back(Out::Tune { tune, rears });
        let road = Road {
            tune,
            piece,
            width: if rears { 4 } else { 2 },
            queued: 0,
            dry: false,
            told: false,
            made: Vec::new(),
        };
        let fill = Fill::new(stream, road, depth(self.rate), now + READY_WAIT);
        self.fills.push(fill);
        Ok(Some(tune))
    }

    /// Sends the slot's `play` if its stream's lead is made. `false`: not yet.
    fn started(&mut self, slot: usize, piece: u32, mut play: StreamCommand, now: Duration) -> bool {
        let Some(tune) = self.slots[slot].coming else {
            return false;
        };
        let coming = self.fills.iter().find(|fill| fill.sink.tune == tune);
        if coming.is_some_and(|fill| !fill.primed()) {
            return false;
        }
        if let StreamCommand::Play { piece, .. } = &mut play {
            *piece = tune;
        }
        self.send(&play);
        self.out.push_back(Out::Started {
            slot: slot as u8,
            piece,
            late: (now.saturating_sub(self.slots[slot].since)).as_secs_f32(),
        });
        self.slots[slot].coming = None;
        self.slots[slot].playing = Some(tune);
        true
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

    /// The worklet heard [`TOLD`] batches more of the stream.
    pub fn heard(&mut self, tune: u32) {
        let batch = TOLD as usize * depth(self.rate).1;
        let mut fills = self.fills.iter_mut();
        if let Some(fill) = fills.find(|fill| fill.sink.tune == tune) {
            fill.sink.queued = fill.sink.queued.saturating_sub(batch);
        }
    }

    /// The stream left the worklet's mixer.
    pub fn left(&mut self, tune: u32) {
        self.fills.retain(|fill| fill.sink.tune != tune);
    }

    /// The worklet had no room for the stream.
    pub fn silent(&mut self, tune: u32) {
        self.lines
            .push_back("a piece is silent: the worklet has no room for its stream".into());
        self.left(tune);
    }

    /// The stream ran dry.
    pub fn dry(&mut self, tune: u32) {
        if let Some(fill) = self.fills.iter_mut().find(|fill| fill.sink.tune == tune) {
            fill.sink.dry = true;
            if !std::mem::replace(&mut fill.sink.told, true) {
                let piece = fill.sink.piece;
                self.lines
                    .push_back(format!("piece {piece} ran dry: the worker falls behind"));
            }
        }
    }

    /// One step of the streams' work at `now`. `false`: there is none.
    pub fn play(&mut self, now: Duration) -> bool {
        // One that ran dry is given up for the next in its slot, which would never get its turn: whoever
        // is least ahead goes first.
        for fill in &mut self.fills {
            fill.sink.dry &= !fill.primed();
        }
        for slot in self.slots.iter().filter(|slot| slot.coming.is_some()) {
            (self.fills).retain(|fill| !fill.sink.dry || Some(fill.sink.tune) != slot.playing);
        }
        let hurried = self.short.hurried;
        let worked = turn(&mut self.fills, now, &mut self.short);
        if self.short.hurried > hurried {
            self.lines
                .push_back("music began before all of its voices were ready".into());
        }
        self.lines.extend(self.short.news.drain(..));
        for fill in &mut self.fills {
            self.out.extend(fill.sink.made.drain(..));
        }
        if worked {
            self.pump(now);
        }
        worked
    }

    /// Whether a slot waits for a piece that is not built.
    pub fn waits(&self) -> bool {
        self.waited().is_some()
    }

    /// One step of building at `now`, if there is a piece to build.
    pub fn build(&mut self, now: Duration) -> bool {
        let worked = self.building();
        if worked {
            self.pump(now);
        }
        worked
    }

    fn building(&mut self) -> bool {
        let Some((piece, reel, _)) = &mut self.building else {
            let Some(piece) = self.to_build() else {
                return false;
            };
            if let Some(Piece::Packed(packed, quality, shares)) = self.pieces.get(&piece) {
                match Reel::new(packed, self.rate, *quality) {
                    Ok(reel) => self.building = Some((piece, reel, shares.clone())),
                    Err(error) => self.failed(piece, &error.to_string()),
                }
            }
            return true;
        };
        let piece = *piece;
        match reel.step(0) {
            Ok(false) => {}
            Ok(true) => {
                let built = self.building.take();
                let built = built.map(|(_, reel, shares)| Piece::Built(reel, shares));
                self.pieces.extend(built.map(|built| (piece, built)));
            }
            Err(error) => {
                self.failed(piece, &error.to_string());
                self.building = None;
            }
        }
        true
    }

    /// The piece to build next: the first a slot waits for, else any loaded one not built.
    fn to_build(&self) -> Option<u32> {
        let mut pieces = self.pieces.keys().copied();
        (self.waited()).or_else(|| pieces.find(|&piece| self.packed(piece)))
    }

    fn packed(&self, piece: u32) -> bool {
        matches!(self.pieces.get(&piece), Some(Piece::Packed(..)))
    }

    /// The first piece not built that a slot waits for.
    fn waited(&self) -> Option<u32> {
        let mut slots = self.slots.iter();
        slots.find_map(|slot| match slot.waiting.front() {
            Some(&StreamCommand::Play { piece, .. }) => Some(piece).filter(|&p| self.packed(p)),
            _ => None,
        })
    }

    fn failed(&mut self, piece: u32, error: &str) {
        self.lines
            .push_back(format!("piece {piece} was not built: {error}"));
        self.pieces.insert(piece, Piece::Failed);
    }
}
