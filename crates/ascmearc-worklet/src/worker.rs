//! The worker's side (docs/design/audio.md §2.6, §6.6): the web's set-up thread. It renders
//! the sound set's buffers at the context's rate with `ascmearc-sfx`'s [`set::Maker`], the
//! code the desktop's set-up thread runs through the game's maker, one bounded step at a time,
//! and hands each to its script to send to the worklet, **keeping nothing**: the worklet holds
//! the buffers in its region, and the worker keeps only their numbers and sizes.
//!
//! The cache's rules are the desktop's (`docs/dev/client.md`, "The desktop's output"): the set
//! is rendered in its order until the cap (`cache_mb`, counted at 48 000 Hz and scaled with
//! the rate) is reached; a buffer a play missed is rendered on the worklet's report, forgetting
//! from the end of the order to make room; one larger than the whole cap is never kept. A
//! buffer is sent under a number only when the one sent before under it has come back
//! ([`Heard::Freed`]), and what the worklet holds is counted until it says it let it go, so
//! that the worklet's region, the cap's size, always has the bytes the worker counts.
//!
//! Those bytes may lie in stretches too short for a buffer (the region's places are first
//! fit): a missed buffer the worklet has no place for ([`Heard::NoRoom`]) forgets the next
//! buffer from the end of the order and is rendered and sent again once that one is freed,
//! until it is placed or nothing is left to forget.
//!
//! **The music comes first** ([`Streams`]), but not alone, for a worker slower than the music would
//! never be done with it: after each step of it comes one step of the rest, or as many as [`SHARE`]
//! has time for while somebody waits. The rest is a missed effect, then a piece to build, then the
//! set in its order.

use crate::streams::Streams;
use crate::worklet::Heard;
use ascmearc_audio::{TABLE, cache_bytes};
use ascmearc_sfx::set;
use std::collections::VecDeque;
use std::time::Duration;

/// The most time between two steps of the music for what somebody waits for, a missed effect or a piece
/// to build: a batch sounds for twice as long, so music rendered in half the time that it sounds
/// still keeps up.
const SHARE: Duration = Duration::from_millis(10);

/// What one call of [`Worker::step`] did, for the script.
#[derive(Debug, PartialEq)]
pub enum Action {
    /// Nothing to do until the next message.
    Idle,
    /// A step of work; call again.
    Worked,
    /// A buffer to send: [`Worker::ready`] holds it until [`Worker::sent`].
    Send,
    /// Send the worklet a forget of this number.
    Forget(u32),
    /// The buffer could not be made, and why: a line for the log.
    Failed(u32, String),
    /// The music's next message: [`Streams::next`] holds it until
    /// [`Worker::music_sent`].
    Music,
    /// A line for the log, of the music's.
    Line(String),
}

/// A buffer, made, for the script to send.
#[derive(Debug)]
pub struct Ready {
    pub number: u32,
    pub channels: u8,
    pub lfe: bool,
    pub samples: Vec<f32>,
    /// Made for a miss.
    pub missed: bool,
}

/// One number of the set.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    /// The worklet holds a buffer under it, or one is on its way there or back: nothing is sent
    /// under it until it has come back.
    out: bool,
    /// The buffer the worklet holds is this set's, and counted: its bytes.
    held: Option<usize>,
    /// It was forgotten, and its bytes are counted until the worklet frees it.
    returning: Option<usize>,
    /// The maker has no such buffer, or the worklet refused it: not tried again for this set.
    absent: bool,
    /// The buffer under it was sent for a miss: if the worklet has no place for it, room is
    /// made and it is sent again.
    missed: bool,
}

/// The rendering in progress.
#[derive(Clone, Copy, Debug)]
struct Work {
    number: u32,
    missed: bool,
}

/// The worker's state.
#[derive(Debug)]
pub struct Worker {
    maker: set::Maker,
    rate: u32,
    /// The cap at the rate, in bytes: the worklet's region.
    cap: usize,
    /// Bytes the worklet holds or is sent, and forgotten ones not yet freed.
    bytes: usize,
    count: u32,
    /// The next number of the in-order pass.
    next: u32,
    /// The in-order pass reached the cap.
    full: bool,
    slots: Vec<Slot>,
    missed: VecDeque<u32>,
    work: Option<Work>,
    ready: Option<Ready>,
    forgets: VecDeque<u32>,
    /// A missed buffer the worklet had no place for, and the number forgotten to make it one:
    /// it is sent again only once that one is freed.
    after: Option<(u32, u32)>,
    /// Where the script puts a set's bytes, or a piece's.
    inbox: Vec<u8>,
    /// The music's pieces, streams, and commands.
    music: Streams,
    /// The music has had its step, and until when the rest goes first.
    stepped: bool,
    share: Duration,
    /// Where the script puts a batch of stream commands.
    words: Vec<u32>,
}

impl Worker {
    /// A worker for a context at `rate` and the limits' `cache_mb`.
    pub fn new(rate: u32, cache_mb: f32) -> Worker {
        Worker {
            maker: set::Maker::default(),
            rate,
            cap: cache_bytes(cache_mb, rate),
            bytes: 0,
            count: 0,
            next: 0,
            full: false,
            slots: vec![Slot::default(); TABLE],
            missed: VecDeque::new(),
            work: None,
            ready: None,
            forgets: VecDeque::new(),
            after: None,
            inbox: Vec::new(),
            music: Streams::new(rate),
            stepped: false,
            share: Duration::ZERO,
            words: Vec::new(),
        }
    }

    /// The music's pieces, streams, and commands.
    pub fn music(&self) -> &Streams {
        &self.music
    }

    /// The music's next message has been sent.
    pub fn music_sent(&mut self) {
        self.music.sent();
    }

    /// The inbox's bytes, a piece of `kind`, packed: kept, to be built (in place of the set's
    /// bytes: the inbox is for one or the other at a time).
    pub fn piece(&mut self, piece: u32, kind: u16) {
        let packed = std::mem::take(&mut self.inbox);
        self.music.load(piece, kind, &packed);
    }

    /// Room for `len` words of stream commands, for the script to write into.
    pub fn words(&mut self, len: usize) -> &mut [u32] {
        self.words.resize(len, 0);
        &mut self.words
    }

    /// The stream commands in the words' inbox, done in order, at `now`. How many.
    pub fn streams(&mut self, now: Duration) -> usize {
        let words = std::mem::take(&mut self.words);
        self.music.commands(&words, now)
    }

    /// Room for a set of `len` bytes, for the script to write into.
    pub fn inbox(&mut self, len: usize) -> &mut [u8] {
        self.inbox.resize(len, 0);
        &mut self.inbox
    }

    /// The set in the inbox, in place of the one before: everything the worklet holds is
    /// forgotten, and the new set rendered in order. How many buffers, or why not.
    pub fn load(&mut self) -> Result<u32, String> {
        let loaded = self.maker.load(&self.inbox);
        self.inbox = Vec::new();
        let count = loaded.as_ref().map_or(0, |&count| count.min(TABLE as u32));
        for number in 0..TABLE as u32 {
            self.forget(number);
            self.slots[number as usize].absent = false;
        }
        (self.count, self.next, self.full) = (count, 0, false);
        self.missed.clear();
        (self.work, self.ready, self.after) = (None, None, None);
        loaded.map(|_| count).map_err(|error| error.to_string())
    }

    /// What the worklet said ([`Heard`]) of a number.
    pub fn heard(&mut self, heard: Heard, number: u32) {
        match heard {
            Heard::Silent => return self.music.silent(number),
            Heard::Played => return self.music.heard(number),
            Heard::Left => return self.music.left(number),
            Heard::Dry => return self.music.dry(number),
            _ => {}
        }
        let Some(slot) = self.slots.get_mut(number as usize) else {
            return;
        };
        match heard {
            Heard::Freed | Heard::Refused | Heard::NoRoom => {
                let counted = slot.held.take().or(slot.returning.take());
                self.bytes -= counted.unwrap_or(0);
                slot.out = false;
                slot.absent |= heard == Heard::Refused;
                if heard == Heard::NoRoom && std::mem::take(&mut slot.missed) {
                    self.no_room(number);
                }
            }
            Heard::Silent | Heard::Played | Heard::Left | Heard::Dry => {}
            Heard::Missed => {
                let rendering = self.work.is_some_and(|work| work.number == number)
                    || self
                        .ready
                        .as_ref()
                        .is_some_and(|ready| ready.number == number);
                if number < self.count
                    && slot.held.is_none()
                    && !slot.absent
                    && !rendering
                    && !self.missed.contains(&number)
                {
                    self.missed.push_back(number);
                }
            }
        }
    }

    /// The next thing to do at `now`, on a clock that only goes forward: a forget to send, a buffer made
    /// to send, or a step of rendering.
    pub fn step(&mut self, now: Duration) -> Action {
        if let Some(number) = self.forgets.pop_front() {
            return Action::Forget(number);
        }
        if let Some(line) = self.music.line() {
            return Action::Line(line);
        }
        if self.music.next().is_some() {
            return Action::Music;
        }
        let first = std::mem::take(&mut self.stepped);
        if first {
            self.share = now + SHARE;
        }
        if first || (now < self.share && (self.misses() || self.music.waits())) {
            let action = self.rest(now);
            if action != Action::Idle {
                return action;
            }
        }
        if self.music.play(now) {
            self.stepped = true;
            return Action::Worked;
        }
        self.rest(now)
    }

    /// Whether a play waits for a buffer to be made.
    fn misses(&self) -> bool {
        !self.missed.is_empty() || self.work.is_some_and(|work| work.missed)
    }

    /// A step of what is not the music's rendering.
    fn rest(&mut self, now: Duration) -> Action {
        if self.misses() {
            let action = self.effect();
            if action != Action::Idle {
                return action;
            }
        }
        if self.music.build(now) {
            return Action::Worked;
        }
        self.effect()
    }

    /// A step of the effects' buffers.
    fn effect(&mut self) -> Action {
        if let Some(ready) = &self.ready {
            let slot = &self.slots[ready.number as usize];
            let size = ready.samples.len() * size_of::<f32>();
            // It waits for its number to come back, and for the room the forgets will free.
            let freeing = self.after.is_some_and(|(number, last)| {
                number == ready.number && self.slots[last as usize].returning.is_some()
            });
            return if slot.out || freeing || self.bytes + size > self.cap {
                Action::Idle
            } else {
                Action::Send
            };
        }
        let Some(work) = self.work.or_else(|| self.pick()) else {
            return Action::Idle;
        };
        if self.work.is_none() {
            self.work = Some(work);
            if !self.maker.begin(work.number, self.rate) {
                self.slots[work.number as usize].absent = true;
                self.work = None;
            }
            return Action::Worked;
        }
        match self.maker.step() {
            set::Step::More => Action::Worked,
            set::Step::Failed(why) => {
                self.slots[work.number as usize].absent = true;
                self.work = None;
                Action::Failed(work.number, why.to_string())
            }
            set::Step::Done(rendering) => {
                self.work = None;
                self.keep(work, rendering)
            }
        }
    }

    /// The buffer [`Action::Send`] said to send.
    pub fn ready(&self) -> Option<&Ready> {
        self.ready.as_ref()
    }

    /// The script has sent the ready buffer: it is counted as the worklet's, and dropped here.
    pub fn sent(&mut self) {
        let Some(ready) = self.ready.take() else {
            return;
        };
        let size = ready.samples.len() * size_of::<f32>();
        let slot = &mut self.slots[ready.number as usize];
        (slot.out, slot.held, slot.missed) = (true, Some(size), ready.missed);
        if self.after.is_some_and(|(number, _)| number == ready.number) {
            self.after = None;
        }
        self.bytes += size;
    }

    /// Bytes the worklet holds, has been sent, or has yet to free.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The next to render: a missed one first, then the set's order until the cap.
    fn pick(&mut self) -> Option<Work> {
        while let Some(number) = self.missed.pop_front() {
            let slot = &self.slots[number as usize];
            if slot.held.is_none() && !slot.absent {
                return Some(Work {
                    number,
                    missed: true,
                });
            }
        }
        while !self.full && self.next < self.count {
            let number = self.next;
            self.next += 1;
            let slot = &self.slots[number as usize];
            if slot.held.is_none() && !slot.absent {
                return Some(Work {
                    number,
                    missed: false,
                });
            }
        }
        None
    }

    /// A finished rendering, to send if it fits: a missed one makes room by forgetting from
    /// the end of the order; one of the in-order pass that does not fit ends the pass. One
    /// larger than the whole cap is never kept, and forgets nothing.
    fn keep(&mut self, work: Work, rendering: ascmearc_synth::Rendering) -> Action {
        let size = rendering.samples.len() * size_of::<f32>();
        if size > self.cap {
            self.slots[work.number as usize].absent = true;
            return Action::Failed(
                work.number,
                "larger than the sound cache: not kept".to_string(),
            );
        }
        if work.missed {
            for number in (0..self.count).rev() {
                if self.bytes - self.returning() + size <= self.cap {
                    break;
                }
                if number != work.number {
                    self.forget(number);
                }
            }
        } else if self.bytes + size > self.cap {
            self.full = true;
            return Action::Worked;
        }
        self.ready = Some(Ready {
            number: work.number,
            channels: rendering.channels as u8,
            lfe: rendering.feed,
            samples: rendering.samples,
            missed: work.missed,
        });
        Action::Worked
    }

    /// The worklet had no place for a missed buffer though the bytes were there: its free
    /// stretches are too short. The next buffer from the end of the order is forgotten, and the
    /// missed one rendered again, to be sent once that one is freed; with nothing left to
    /// forget it waits for the next miss.
    fn no_room(&mut self, number: u32) {
        let Some(last) = (0..self.count)
            .rev()
            .find(|&last| last != number && self.slots[last as usize].held.is_some())
        else {
            return;
        };
        self.forget(last);
        self.after = Some((number, last));
        if !self.missed.contains(&number) {
            self.missed.push_front(number);
        }
    }

    /// Bytes forgotten and not yet freed.
    fn returning(&self) -> usize {
        self.slots.iter().filter_map(|slot| slot.returning).sum()
    }

    /// The number's buffer is forgotten: the worklet is told, and its bytes counted until it
    /// is freed.
    fn forget(&mut self, number: u32) {
        let slot = &mut self.slots[number as usize];
        if let Some(size) = slot.held.take() {
            slot.returning = Some(size);
            self.forgets.push_back(number);
        }
    }
}
