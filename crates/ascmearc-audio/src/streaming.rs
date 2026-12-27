//! The set-up thread's part for streams (docs/design/music.md §11.2, §11.6): the game's
//! [`StreamMaker`]s, the pieces they were given, and **a shadow of each slot**. Every
//! [`StreamCommand`] goes by here, in order: a `Play` is made into a [`Supply::Start`] (the
//! maker asked for the box, which is numbered), and `Gain`, `Set`, and `Stop` are passed on as
//! they are, all onto the supply ring to the mixer, of which the set-up thread is the only
//! producer. Nothing here runs on the game's thread or on the audio thread.
//!
//! - **The order kept is each slot's.** A command is passed on as soon as it comes, unless an
//!   earlier one for the same slot still waits (a `Play` for a piece not yet built for the
//!   open rate, or a slot to be resumed); then it waits behind that one. A `Stop` takes every
//!   command still waiting for its slot with it (a `Play` that never started is never heard)
//!   and is passed on, for whatever the slot sounds.
//! - **Building is in steps**, between two looks at the set-up thread's channel: the piece a
//!   slot waits for first, then every other loaded piece, and only then the effects' buffers
//!   (the set-up thread makes a [`Streaming::step`] before it renders one). One piece is built
//!   at a time, to its end.
//! - **The shadow** of a slot is its piece, the serial of its current stream, its bus, the gain
//!   last asked for, its controls, and whether it plays (a stopped, ended, or refused stream's
//!   slot does not). It is updated when a command is made into a supply, so it already holds
//!   what the audio thread has not taken.
//! - **What comes back**: each stream the garbage ring brings, with its slot, serial, and how it
//!   left. A slot's current stream that *ended* (or was refused) leaves the shadow silent; one
//!   that comes back *current* (its device closed under it) gives its [`Mark`]. Every stream is
//!   dropped here, on the set-up thread.
//! - **A device that closes** (§11.6): the supplies not yet on its ring are dropped, here, and
//!   every slot whose shadow plays is to be resumed. **Once a device is open again**, and the
//!   closed one's garbage is all back, each such slot is started again from its mark (or from
//!   the piece's start, if its stream never reached the mixer) with the shadow's bus, gain, and
//!   controls, faded in over the mix file's `[music].resume_fade` ([`Streaming::mix`]), before
//!   anything else is built or rendered. At the same rate the makers keep what they built, so
//!   nothing is built again. **A `Play` for a slot still waiting to be resumed** takes the
//!   resume's place: the old piece is not started again, nor built first for it.
//! - **Streams out and not back are capped** at [`OUT`], so that the garbage ring can always
//!   take everything the audio side may hand back: a start past the cap waits here.
//! - **Rendered ahead** (`ahead.rs`): with the mix file's `[music.ahead].lead` above 0, every
//!   stream a maker gives is wrapped in a reader of a ring that a render thread keeps that far
//!   ahead, and the makers are told how many threads their streams may use
//!   ([`StreamMaker::threads`]). A ring that ran dry is a line in the log, at most one a second.
//! - **A start waits until its ring is primed, the set-up thread does not**: the outbox is held as it
//!   is, so that the fade sent with a start still begins with it, and buffers are made meanwhile. Only
//!   a `Stop` told after it goes past it, and takes what is held of its slot with it: of a slot that
//!   was to fade it takes that fade's time. How late a start went over is told to the client
//!   ([`Streaming::sent`]).

use super::ahead::{Ahead, LEAD_MAX, Primed};
use super::callback::{Samples, Streamed};
use super::mix::{Garbage, REFUSALS, Supply};
use super::priority;
use super::slots::{Left, STREAMS};
use super::turns::Short;
use ascmearc_engine::{BUSES, Mark, MixParams, RenderAhead, Step, StreamCommand, StreamMaker};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// The most streams on the supply ring, in the mixer, and on the garbage ring at once: what
/// the garbage ring has room for besides one buffer a number of the table (all a mixer can
/// refuse, two a slot, and the start a callback keeps).
pub const OUT: usize = REFUSALS + 2 * STREAMS + 1;

/// The most controls a slot's shadow remembers; a further control is passed on, not kept.
const CONTROLS: usize = 64;

/// A loaded piece.
#[derive(Debug)]
struct Piece {
    /// Its maker, by index.
    maker: usize,
    built: Built,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Built {
    /// Not for the open rate (yet).
    No,
    Yes,
    /// Its maker could not build it at this rate: its plays are dropped.
    Failed,
}

/// What a slot's shadow says it plays.
#[derive(Debug)]
struct Current {
    piece: u32,
    serial: u32,
    bus: u8,
    gain: f32,
    controls: Vec<(u16, f32)>,
    /// Where its stream had got to, when it came back from a closed device.
    mark: Option<Mark>,
    /// When it was to begin; and whether it may, if it is rendered ahead.
    since: Instant,
    primed: Option<Primed>,
}

/// A command that waits for its slot.
#[derive(Clone, Copy, Debug)]
enum Waiting {
    Play {
        piece: u32,
        bus: u8,
        gain: f32,
        fade: f32,
        at: Option<Mark>,
        since: Instant,
    },
    Gain {
        gain: f32,
        over: f32,
    },
    Set {
        control: u16,
        value: f32,
    },
}

/// A slot as the set-up thread sees it.
#[derive(Debug, Default)]
struct Shadow {
    current: Option<Current>,
    /// The current is to be started again on the next device, from its mark.
    resume: bool,
    waiting: VecDeque<Waiting>,
}

impl Shadow {
    /// Whether a command for the slot must wait behind an earlier one.
    fn blocked(&self) -> bool {
        self.resume || !self.waiting.is_empty()
    }
}

/// The set-up thread's streams.
pub struct Streaming {
    makers: Vec<(u16, Box<dyn StreamMaker>)>,
    pieces: BTreeMap<u32, Piece>,
    slots: [Shadow; STREAMS],
    /// The last serial given.
    serial: u32,
    /// The rate the makers are open at.
    rate: Option<u32>,
    /// Whether a device is open, and the closed ones' garbage all back: supplies may be made.
    ready: bool,
    /// The piece being built, to its end.
    building: Option<u32>,
    /// Supplies made and not yet on the ring, in order.
    outbox: VecDeque<Supply<Samples, Streamed>>,
    /// The stops that go before it.
    stops: VecDeque<Supply<Samples, Streamed>>,
    /// When the device was opened: nothing is late for the time before.
    opened: Instant,
    /// Streams on the open device's rings or in its mixer.
    out: usize,
    /// Lines for the log.
    log: Vec<String>,
    /// Seconds a resumed stream fades in over (the mix file's `[music].resume_fade`): none
    /// before the first numbers, which come before any device is opened.
    resume_fade: f32,
    /// How streams are rendered ahead: nothing before the first numbers.
    render: RenderAhead,
    /// The threads the makers were last told their streams may use.
    threads: usize,
    /// The render thread, started with the first stream rendered ahead.
    ahead: Option<Ahead>,
    /// What had run dry at the last line about it, and when that line was.
    dry: ((u64, u64), Option<Instant>),
    /// What time had been too short for at the last lines about it, and when the one about voices was.
    short: (Short, Option<Instant>),
}

impl Streaming {
    pub fn new(makers: Vec<(u16, Box<dyn StreamMaker>)>) -> Streaming {
        Streaming {
            makers,
            pieces: BTreeMap::new(),
            slots: Default::default(),
            serial: 0,
            rate: None,
            ready: false,
            building: None,
            outbox: VecDeque::new(),
            stops: VecDeque::new(),
            opened: Instant::now(),
            out: 0,
            log: Vec::new(),
            resume_fade: 0.0,
            render: RenderAhead::OFF,
            threads: 1,
            ahead: None,
            dry: ((0, 0), None),
            short: (Short::default(), None),
        }
    }

    /// The mixer's numbers came: the resumes' fade, and how streams are rendered ahead (a lead
    /// held within 0 and [`LEAD_MAX`]). A time that is not finite, or below 0, is ignored.
    pub fn mix(&mut self, mix: &MixParams) {
        if time(mix.resume_fade) {
            self.resume_fade = mix.resume_fade;
        }
        let mut render = mix.ahead;
        if !time(render.lead) {
            render.lead = self.render.lead;
        }
        render.lead = render.lead.min(LEAD_MAX);
        self.render = render;
        let threads = threads(&render);
        if threads != self.threads {
            self.threads = threads;
            for (_, maker) in &mut self.makers {
                maker.threads(threads, priority::raise);
            }
        }
    }

    /// Lines for the log since the last call.
    pub fn lines(&mut self) -> impl Iterator<Item = String> + '_ {
        if let Some(ahead) = &self.ahead {
            let ((before, last), now) = (self.dry, ahead.dry());
            let quiet = last.is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
            if now.0 > before.0 && quiet {
                self.log.push(format!(
                    "music rendered ahead ran dry: {} block(s), {} frame(s) of silence so far",
                    now.0, now.1
                ));
                self.dry = (now, Some(Instant::now()));
            }
        }
        let short = (self.ahead.as_ref()).map_or(Short::default(), Ahead::short);
        let Short { hurried, lost } = short;
        let (before, last) = &mut self.short;
        if hurried > before.hurried {
            self.log.push(format!(
                "music began before all of its voices were ready: {hurried} time(s) so far"
            ));
        }
        before.hurried = hurried;
        if lost > before.lost && last.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            self.log.push(format!(
                "voices of the music fell silent for want of time: {lost} so far"
            ));
            (before.lost, *last) = (lost, Some(Instant::now()));
        }
        self.log.drain(..)
    }

    /// The streams' threads, as the makers were last told.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// A frame's commands, in order.
    pub fn commands(&mut self, commands: Vec<StreamCommand>) {
        for command in commands {
            self.command(command);
        }
        self.pump();
    }

    fn command(&mut self, command: StreamCommand) {
        match command {
            StreamCommand::Load { piece, kind, bytes } => {
                let Some(maker) = self.makers.iter().position(|(k, _)| *k == kind) else {
                    self.log
                        .push(format!("piece {piece}: no maker of kind {kind}"));
                    return;
                };
                if let Err(error) = self.makers[maker].1.load(piece, &bytes) {
                    self.log.push(format!("piece {piece} was refused: {error}"));
                    self.forget(piece);
                    return;
                }
                if self.building == Some(piece) {
                    self.building = None;
                }
                self.pieces.insert(
                    piece,
                    Piece {
                        maker,
                        built: Built::No,
                    },
                );
            }
            StreamCommand::Forget { piece } => self.forget(piece),
            StreamCommand::Play {
                slot,
                piece,
                bus,
                gain,
                fade,
                at,
            } => {
                let fits = usize::from(bus) < BUSES && level(gain) && time(fade);
                if let Some(shadow) = self.slot(slot).filter(|_| fits) {
                    // A slot waiting to be resumed plays this instead: what it played is gone
                    // with its device, and is not started again, nor built for it first.
                    if shadow.resume {
                        shadow.resume = false;
                        shadow.current = None;
                    }
                    shadow.waiting.push_back(Waiting::Play {
                        piece,
                        bus,
                        gain,
                        fade,
                        at,
                        since: Instant::now(),
                    });
                }
            }
            StreamCommand::Gain { slot, gain, over } => {
                if level(gain) && time(over) {
                    self.or_wait(slot, Waiting::Gain { gain, over });
                }
            }
            StreamCommand::Set {
                slot,
                control,
                value,
            } => {
                if value.is_finite() {
                    self.or_wait(slot, Waiting::Set { control, value });
                }
            }
            StreamCommand::Stop { slot, fade } => {
                if !time(fade) {
                    return;
                }
                let (ready, held) = (self.ready, self.held());
                let Some(shadow) = self.slot(slot) else {
                    return;
                };
                shadow.waiting.clear();
                shadow.resume = false;
                shadow.current = None;
                if !ready {
                    return;
                }
                if held {
                    // The client counts a held fade from when it told it, but it has not begun.
                    let gains = self.outbox.iter().rev().find_map(|supply| match *supply {
                        Supply::Gain {
                            slot: s,
                            gain,
                            over,
                        } if s == slot => Some((gain, over)),
                        _ => None,
                    });
                    let fade = match gains {
                        Some((0.0, over)) => fade.max(over),
                        _ => fade,
                    };
                    self.outbox.retain(|supply| supply.slot() != Some(slot));
                    self.stops.push_back(Supply::Stop { slot, fade });
                } else {
                    self.outbox.push_back(Supply::Stop { slot, fade });
                }
            }
        }
    }

    /// The slot's shadow, if the slot exists.
    fn slot(&mut self, slot: u8) -> Option<&mut Shadow> {
        self.slots.get_mut(usize::from(slot))
    }

    /// A gain or a control: passed on now, or behind what waits for its slot.
    fn or_wait(&mut self, slot: u8, waiting: Waiting) {
        let Some(shadow) = self.slot(slot) else {
            return;
        };
        if shadow.blocked() {
            shadow.waiting.push_back(waiting);
        } else {
            self.pass(slot, waiting);
        }
    }

    /// A gain or a control into the shadow, and onto the ring if a device is open.
    fn pass(&mut self, slot: u8, waiting: Waiting) {
        let ready = self.ready;
        let shadow = &mut self.slots[usize::from(slot)];
        let supply = match waiting {
            Waiting::Gain { gain, over } => {
                if let Some(current) = &mut shadow.current {
                    current.gain = gain;
                }
                Supply::Gain { slot, gain, over }
            }
            Waiting::Set { control, value } => {
                if let Some(current) = &mut shadow.current {
                    let controls = &mut current.controls;
                    match controls.iter().position(|&(c, _)| c == control) {
                        Some(k) => controls[k].1 = value,
                        None if controls.len() < CONTROLS => controls.push((control, value)),
                        None => {}
                    }
                }
                Supply::Set {
                    slot,
                    control,
                    value,
                }
            }
            Waiting::Play { .. } => return,
        };
        if ready {
            self.outbox.push_back(supply);
        }
    }

    /// The piece is let go of: its maker forgets it, and nothing waits for it.
    fn forget(&mut self, piece: u32) {
        if let Some(known) = self.pieces.remove(&piece) {
            self.makers[known.maker].1.forget(piece);
        }
        if self.building == Some(piece) {
            self.building = None;
        }
    }

    /// Passes on what can go, slot by slot, in each slot's order.
    fn pump(&mut self) {
        for slot in 0..STREAMS as u8 {
            self.pump_slot(slot);
        }
    }

    fn pump_slot(&mut self, slot: u8) {
        let index = usize::from(slot);
        if self.slots[index].resume {
            if !self.ready {
                return;
            }
            let piece = self.slots[index].current.as_ref().map(|c| c.piece);
            match piece
                .and_then(|piece| self.pieces.get(&piece))
                .map(|p| p.built)
            {
                Some(Built::No) => return,
                Some(Built::Yes) => self.resume(slot),
                Some(Built::Failed) | None => {
                    let shadow = &mut self.slots[index];
                    shadow.current = None;
                    shadow.resume = false;
                }
            }
        }
        while let Some(&waiting) = self.slots[index].waiting.front() {
            if let Waiting::Play {
                piece,
                bus,
                gain,
                fade,
                at,
                since,
            } = waiting
            {
                if !self.ready {
                    return;
                }
                match self.pieces.get(&piece).map(|p| p.built) {
                    Some(Built::No) => return,
                    Some(Built::Yes) => {
                        // The controls sent with it, given to the stream before it is rendered
                        // ahead (and passed on behind its start as ever).
                        let sets: Vec<(u16, f32)> = (self.slots[index].waiting.iter().skip(1))
                            .map_while(|waiting| match *waiting {
                                Waiting::Set { control, value } => Some((control, value)),
                                _ => None,
                            })
                            .collect();
                        self.play(slot, (piece, at, since), (bus, gain, fade), &sets);
                    }
                    Some(Built::Failed) | None => {
                        self.log
                            .push(format!("piece {piece} is not there to play: not played"));
                    }
                }
            } else {
                self.pass(slot, waiting);
            }
            self.slots[index].waiting.pop_front();
        }
    }

    /// A play made into a start, from the piece's start or from `at`.
    fn play(
        &mut self,
        slot: u8,
        (piece, at, since): (u32, Option<Mark>, Instant),
        (bus, gain, fade): (u8, f32, f32),
        sets: &[(u16, f32)],
    ) {
        let Some((stream, primed)) = self.stream(piece, at, sets) else {
            return;
        };
        // A start of the slot that still waits is not wanted any more, nor what follows it.
        let of_slot = |supply: &Supply<_, _>| supply.slot() == Some(slot);
        let old = (self.outbox.iter()).position(|supply| of_slot(supply) && self.waits(supply));
        if let Some(old) = old {
            let mut kept = self.outbox.split_off(old);
            kept.retain(|supply| !of_slot(supply));
            self.outbox.append(&mut kept);
        }
        self.serial = self.serial.wrapping_add(1);
        let serial = self.serial;
        self.outbox.push_back(Supply::Start {
            slot,
            serial,
            stream,
            bus,
            gain,
            fade,
        });
        self.slots[usize::from(slot)].current = Some(Current {
            piece,
            serial,
            bus,
            gain,
            controls: Vec::new(),
            // A stream that never reaches the mixer is started again where it was to begin.
            mark: at,
            since: since.max(self.opened),
            primed,
        });
    }

    /// The slot's current started again from its mark, with its bus, gain, and controls.
    fn resume(&mut self, slot: u8) {
        let shadow = &mut self.slots[usize::from(slot)];
        shadow.resume = false;
        let Some(current) = shadow.current.take() else {
            return;
        };
        let started = self.stream(current.piece, current.mark, &current.controls);
        let Some((stream, primed)) = started else {
            return;
        };
        self.serial = self.serial.wrapping_add(1);
        let serial = self.serial;
        self.outbox.push_back(Supply::Start {
            slot,
            serial,
            stream,
            bus: current.bus,
            gain: current.gain,
            fade: self.resume_fade,
        });
        for &(control, value) in &current.controls {
            self.outbox.push_back(Supply::Set {
                slot,
                control,
                value,
            });
        }
        self.slots[usize::from(slot)].current = Some(Current {
            serial,
            since: self.opened,
            primed,
            ..current
        });
    }

    /// A stream of `piece` from its maker, or a line for the log; with a lead, given `sets`
    /// and wrapped in a reader of a ring kept ahead (`ahead.rs`).
    fn stream(
        &mut self,
        piece: u32,
        resume: Option<Mark>,
        sets: &[(u16, f32)],
    ) -> Option<(Streamed, Option<Primed>)> {
        let maker = self.pieces.get(&piece)?.maker;
        if self.render.lead > 0.0 && self.rate.is_some() && self.ahead.is_none() {
            self.ahead = Ahead::start();
            if self.ahead.is_none() {
                self.on_audio_thread("no thread to render music ahead");
            }
        }
        let stream = self.makers[maker].1.play(piece, resume);
        let Some(mut stream) = stream else {
            self.log.push(format!("piece {piece} gave no stream"));
            return None;
        };
        let (Some(rate), lead) = (self.rate, self.render.lead) else {
            return Some((stream, None));
        };
        let Some(ahead) = self.ahead.as_mut().filter(|_| lead > 0.0) else {
            return Some((stream, None));
        };
        // Rendered ahead, a control reaches the stream a lead after it is set: the controls
        // that come with its start are its own from its first frame.
        for &(control, value) in sets {
            stream.set(control, value);
        }
        match ahead.begin(stream, rate, lead) {
            Ok((reader, primed)) => Some((Box::new(reader), Some(primed))),
            Err(banded) => {
                // Its render thread is gone: the stream, made for a band of threads, is made
                // again for the audio thread, which never waits for one.
                drop(banded);
                self.ahead = None;
                self.on_audio_thread("the thread rendering music ahead is gone");
                Some((self.makers[maker].1.play(piece, resume)?, None))
            }
        }
    }

    /// Nothing more rendered ahead (until the mixer's numbers come again): the makers' streams
    /// are made for the audio thread, on one thread.
    fn on_audio_thread(&mut self, why: &str) {
        self.log
            .push(format!("{why}: music renders on the audio thread"));
        self.render.lead = 0.0;
        if self.threads != 1 {
            self.threads = 1;
            for (_, maker) in &mut self.makers {
                maker.threads(1, priority::raise);
            }
        }
    }

    /// A device is open at `rate`: the makers are told, and what is to be resumed may go once
    /// the closed devices' garbage is back (`settled`).
    pub fn opened(&mut self, rate: u32, settled: bool) {
        if self.rate != Some(rate) {
            for piece in self.pieces.values_mut() {
                piece.built = Built::No;
            }
            self.building = None;
            self.rate = Some(rate);
        }
        for (_, maker) in &mut self.makers {
            maker.open(rate);
        }
        self.out = 0;
        self.opened = Instant::now();
        self.ready = settled;
        self.pump();
    }

    /// The closed devices' garbage is all back: the slots to be resumed may start, if a device
    /// is `open`.
    pub fn settled(&mut self, open: bool) {
        if open && !self.ready && self.rate.is_some() {
            self.ready = true;
            self.pump();
        }
    }

    /// The device closed: what was not yet on its ring is dropped, here, and every slot that
    /// plays is to be resumed on the next.
    pub fn closed(&mut self) {
        self.outbox.clear();
        self.stops.clear();
        self.ready = false;
        self.out = 0;
        for shadow in &mut self.slots {
            if shadow.current.is_some() {
                shadow.resume = true;
            }
        }
    }

    /// A stream back from the garbage ring of the open device (`open`) or of a closed one: its
    /// name read, and the stream dropped here.
    pub fn returned(&mut self, item: Garbage<Samples, Streamed>, open: bool) {
        let Garbage::Stream {
            slot,
            serial,
            left,
            stream,
        } = item
        else {
            return;
        };
        if open {
            self.out = self.out.saturating_sub(1);
        }
        let Some(shadow) = self.slots.get_mut(usize::from(slot)) else {
            return;
        };
        let Some(current) = shadow.current.as_mut().filter(|c| c.serial == serial) else {
            return;
        };
        match left {
            Left::Current => current.mark = Some(stream.mark()),
            Left::Ended | Left::Refused => {
                shadow.current = None;
                shadow.resume = false;
            }
            Left::Leaving => {}
        }
        drop(stream);
        self.pump();
    }

    /// Whether there is a build to step.
    pub fn builds(&self) -> bool {
        self.building().is_some()
    }

    /// Whether a start waits until its stream is primed: from the first that does on, nothing but
    /// a stop is handed over.
    pub fn held(&self) -> bool {
        self.outbox.iter().any(|supply| self.waits(supply))
    }

    /// Whether the supply is a start whose stream is not primed.
    fn waits(&self, supply: &Supply<Samples, Streamed>) -> bool {
        let Supply::Start { slot, serial, .. } = supply else {
            return false;
        };
        self.current(*slot, *serial)
            .and_then(|current| current.primed.as_ref())
            .is_some_and(|primed| !primed.there())
    }

    /// What the shadow of `slot` holds, if it is the start `serial`.
    fn current(&self, slot: u8, serial: u32) -> Option<&Current> {
        let current = self.slots.get(usize::from(slot))?.current.as_ref();
        current.filter(|current| current.serial == serial)
    }

    /// Whether a supply is ready for the ring (a start past the cap is not).
    pub fn hands(&self) -> bool {
        if !self.stops.is_empty() {
            return true;
        }
        // What stands before a start goes with it; one behind it holds neither.
        let mut starts = (self.outbox.iter()).filter(|s| matches!(s, Supply::Start { .. }));
        if starts.next().is_some_and(|start| self.waits(start)) {
            return false;
        }
        match self.outbox.front() {
            Some(Supply::Start { .. }) => self.out < OUT,
            Some(_) => true,
            None => false,
        }
    }

    /// The piece to build next: the one begun, else the first a slot waits for, else any loaded
    /// one not built for the open rate.
    fn building(&self) -> Option<u32> {
        self.rate?;
        if self.building.is_some() {
            return self.building;
        }
        let unbuilt = |piece: u32| (self.pieces.get(&piece)).is_some_and(|p| p.built == Built::No);
        let waited = self.slots.iter().find_map(|shadow| {
            let wanted = if shadow.resume {
                shadow.current.as_ref().map(|c| c.piece)
            } else {
                match shadow.waiting.front() {
                    Some(Waiting::Play { piece, .. }) => Some(*piece),
                    _ => None,
                }
            };
            wanted.filter(|&piece| unbuilt(piece))
        });
        waited.or_else(|| {
            (self.pieces.iter())
                .find(|(_, p)| p.built == Built::No)
                .map(|(&piece, _)| piece)
        })
    }

    /// One step of building, if there is one to make (with a device open). `true`: a step was
    /// made, so the effects' buffers wait.
    pub fn step(&mut self, open: bool) -> bool {
        if !open {
            return false;
        }
        let Some(piece) = self.building() else {
            return false;
        };
        self.building = Some(piece);
        let Some(maker) = self.pieces.get(&piece).map(|p| p.maker) else {
            self.building = None;
            return true;
        };
        let built = match self.makers[maker].1.build(piece) {
            Step::More => return true,
            Step::Done(()) => Built::Yes,
            Step::Failed(error) => {
                self.log
                    .push(format!("piece {piece} was not built: {error}"));
                Built::Failed
            }
        };
        self.building = None;
        if let Some(known) = self.pieces.get_mut(&piece) {
            known.built = built;
        }
        self.pump();
        true
    }

    /// The next supply for the ring, while the cap allows: a start only while fewer than
    /// [`OUT`] streams are out.
    pub fn take(&mut self) -> Option<Supply<Samples, Streamed>> {
        if !self.hands() {
            return None;
        }
        self.stops.pop_front().or_else(|| self.outbox.pop_front())
    }

    /// A supply [`Streaming::take`] gave that the ring could not take: first again.
    pub fn back(&mut self, supply: Supply<Samples, Streamed>) {
        match supply {
            Supply::Stop { .. } => self.stops.push_front(supply),
            supply => self.outbox.push_front(supply),
        }
    }

    /// A supply went onto the ring, the start of this slot and serial if it was one: its piece, and how
    /// many seconds late it is.
    pub fn sent(&mut self, start: Option<(u8, u32)>) -> Option<(u32, f32)> {
        let (slot, serial) = start?;
        self.out += 1;
        let current = self.current(slot, serial)?;
        Some((current.piece, current.since.elapsed().as_secs_f32()))
    }
}

impl std::fmt::Debug for Streaming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Streaming")
            .field("makers", &self.makers.len())
            .field("pieces", &self.pieces)
            .field("slots", &self.slots)
            .field("rate", &self.rate)
            .field("ready", &self.ready)
            .field("building", &self.building)
            .field("outbox", &self.outbox.len())
            .field("out", &self.out)
            .finish_non_exhaustive()
    }
}

/// The threads a stream may render on: the cores less `spare_cores`, at most `most_threads`, at
/// least 1; 1 when nothing is rendered ahead.
fn threads(render: &RenderAhead) -> usize {
    if render.lead <= 0.0 {
        return 1;
    }
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let most = usize::try_from(render.most_threads)
        .unwrap_or(usize::MAX)
        .max(1);
    let spare = usize::try_from(render.spare_cores).unwrap_or(usize::MAX);
    cores.saturating_sub(spare).clamp(1, most)
}

/// A linear gain: finite and not negative.
fn level(gain: f32) -> bool {
    gain.is_finite() && gain >= 0.0
}

/// Seconds of a fade or a ramp: finite and not negative.
fn time(seconds: f32) -> bool {
    seconds.is_finite() && seconds >= 0.0
}
