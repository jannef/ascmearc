// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The web's audio module (docs/design/audio.md §6.6; `docs/dev/client.md`, "The web's
//! output"): the engine's mixer and the synthesiser as one wasm module, `audio.wasm`, which the
//! page's sound loads twice: once in a dedicated **worker**, the web's set-up thread, which
//! renders the sound set's buffers ([`worker`]), and once in an **`AudioWorklet`**, the web's
//! audio thread, which mixes them with the very mixer the desktop's callback runs
//! ([`worklet`]). No sample is made or mixed on the page's thread.
//!
//! **The music** is in both: the worker builds each piece and renders its streams ahead
//! ([`streams`]), and the worklet reads them out of rings in the mixer's stream slots ([`tunes`]).
//!
//! **Plain exports, and one import.** The module is not run through wasm-bindgen: it exports
//! the C functions below (`worker_*`, `worklet_*`, [`layout`], and [`allocations`]) and
//! **imports only its
//! memory** (`build.rs`: `--import-memory`, with a fixed first size, [`BASE_PAGES`]), which
//! `cargo xtask web` checks in the built file. So it needs nothing a worklet's scope may lack.
//! Pointers cross as numbers: where the scripts read and write, made once (the worklet's) or
//! looked up again after a call that may grow the memory (the worker's).
//!
//! **The worklet's memory is fixed.** Its script makes the memory with the module's first
//! size and a maximum of [`layout`] pages, calls `worklet_init`, which makes everything the
//! worklet will use (the music's room made in the allocator and given back to it), and then
//! grows the memory to its maximum: from there no allocation can grow it, and an allocation the
//! module's allocator cannot serve is a trap, not a pause of the audio thread, so the music
//! counts what it holds against its room ([`tunes`]). The worker's memory grows as it renders.
//! The allocator is counted ([`counting`]).
//!
//! Each instance has its own state: a worker's instance only ever makes a [`worker::Worker`],
//! a worklet's a [`worklet::Worklet`].

pub mod counting;
pub mod region;
pub mod streams;
pub mod tunes;
pub mod worker;
pub mod worklet;

use std::cell::RefCell;
use std::time::Duration;
use streams::Out;
use worker::{Action, Worker};
use worklet::{Heard, Worklet};

/// The module's first size, in 64 KiB pages: its stack (1 MiB) and its data, with room to
/// spare (`build.rs` sets it; the scripts make each memory with it, and `cargo xtask web`
/// checks the three agree).
pub const BASE_PAGES: u32 = 32;

/// Room for the allocator's own books and the worklet's tables, besides the region: more than
/// [`Worklet::new`] asks for at any rate and channel count (a test measures it).
pub const SPARE_BYTES: usize = 4 << 20;

/// The pages the worklet's memory needs at `rate`, with `channels` channels, for the limits'
/// `cache_mb`: the module's first size, the region (the cap at the rate), the music's rings
/// ([`tunes::room`]), and the spare.
pub fn pages(rate: u32, channels: u32, cache_mb: f32) -> u32 {
    let region = ascmearc_audio::cache_bytes(cache_mb, rate);
    let tables = worklet::QUANTUM * channels as usize * 2 * size_of::<f32>();
    let bytes = region + tables + tunes::room(rate) + SPARE_BYTES;
    BASE_PAGES + bytes.div_ceil(65536) as u32
}

thread_local! {
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
    static WORKLET: RefCell<Option<Worklet>> = const { RefCell::new(None) };
    /// The worker's last action's record, for its script: `[number, channels, lfe, pointer,
    /// length]` of a buffer to send, or `[number]` of a forget or a failure.
    static RECORD: RefCell<[u32; 5]> = const { RefCell::new([0; 5]) };
    /// Why the last buffer could not be made.
    static WHY: RefCell<String> = const { RefCell::new(String::new()) };
}

fn with_worker<T>(none: T, f: impl FnOnce(&mut Worker) -> T) -> T {
    WORKER.with_borrow_mut(|worker| worker.as_mut().map_or(none, f))
}

fn with_worklet<T>(none: T, f: impl FnOnce(&mut Worklet) -> T) -> T {
    WORKLET.with_borrow_mut(|worklet| worklet.as_mut().map_or(none, f))
}

fn address<T>(pointer: *const T) -> usize {
    pointer as usize
}

/// The script's clock, in milliseconds.
fn clock(now: f64) -> Duration {
    Duration::try_from_secs_f64(now / 1000.0).unwrap_or_default()
}

/// The pages of the worklet's memory: [`pages`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn layout(rate: u32, channels: u32, cache_mb: f32) -> u32 {
    pages(rate, channels, cache_mb)
}

/// How many times the module's allocator has been called ([`counting::allocations`]).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn allocations() -> u32 {
    counting::allocations() as u32
}

// The worker's exports.

/// Makes the worker for a context at `rate`. 1: made.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_start(rate: u32, cache_mb: f32) -> u32 {
    WORKER.set(Some(Worker::new(rate, cache_mb)));
    1
}

/// Where to write a set of `len` bytes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_inbox(len: usize) -> usize {
    with_worker(0, |worker| address(worker.inbox(len).as_ptr()))
}

/// The set in the inbox, loaded: its count of buffers, or -1.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_load() -> i32 {
    with_worker(-1, |worker| worker.load().map_or(-1, |count| count as i32))
}

/// What the worklet said of a number (a [`Heard`] as its word).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_heard(heard: u32, number: u32) {
    if let Some(heard) = Heard::of(heard) {
        with_worker((), |worker| worker.heard(heard, number));
    }
}

/// The next thing to do: 0 nothing until the next message, 1 a step was worked (call again),
/// 2 a buffer to send (the record), 3 a forget to send (the record's number), 4 a buffer that
/// could not be made (the record's number; [`worker_why`] says why), 5 a stream that begins (the
/// record: its number, and 1 with rears), 6 stream commands to send (the record: where, and how many
/// words), 7 a line of the music's for the log ([`worker_why`]), 8 a stream's batch to send (the
/// record: its number, 1 if there is more to come, where, and how many samples), 9 a piece that begins,
/// for the page (the record: its slot, its number, and the seconds it is late, as a float's bits).
/// After 5, 6, 8, and 9, [`worker_music_sent`]. `now` is a clock's milliseconds.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_step(now: f64) -> u32 {
    with_worker(0, |worker| {
        let (code, record) = match worker.step(clock(now)) {
            Action::Idle => (0, None),
            Action::Worked => (1, None),
            Action::Send => {
                let ready = worker.ready().map(|ready| {
                    [
                        ready.number,
                        u32::from(ready.channels),
                        u32::from(ready.lfe),
                        address(ready.samples.as_ptr()) as u32,
                        ready.samples.len() as u32,
                    ]
                });
                (2, ready)
            }
            Action::Forget(number) => (3, Some([number, 0, 0, 0, 0])),
            Action::Failed(number, why) => {
                WHY.with_borrow_mut(|line| *line = why);
                (4, Some([number, 0, 0, 0, 0]))
            }
            Action::Line(line) => {
                WHY.with_borrow_mut(|why| *why = line);
                (7, None)
            }
            Action::Music => match worker.music().next() {
                Some(&Out::Tune { tune, rears }) => (5, Some([tune, u32::from(rears), 0, 0, 0])),
                Some(Out::Batch {
                    tune,
                    samples,
                    more,
                }) => {
                    let (at, len) = (address(samples.as_ptr()), samples.len());
                    (8, Some([*tune, u32::from(*more), at as u32, len as u32, 0]))
                }
                Some(&Out::Started { slot, piece, late }) => {
                    (9, Some([u32::from(slot), piece, late.to_bits(), 0, 0]))
                }
                Some(Out::Words(words)) => (
                    6,
                    Some([address(words.as_ptr()) as u32, words.len() as u32, 0, 0, 0]),
                ),
                None => (1, None),
            },
        };
        if let Some(record) = record {
            RECORD.set(record);
        }
        code
    })
}

/// The record of the last action.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_record() -> usize {
    RECORD.with_borrow(|record| address(record.as_ptr()))
}

/// Why the last buffer could not be made, as UTF-8 at the returned address, its length in
/// [`worker_why_len`].
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_why() -> usize {
    WHY.with_borrow(|why| address(why.as_ptr()))
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_why_len() -> usize {
    WHY.with_borrow(String::len)
}

/// The buffer to send has been sent: it is dropped here.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_sent() {
    with_worker((), Worker::sent);
}

/// The music's message has been sent: it is dropped here.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_music_sent() {
    with_worker((), Worker::music_sent);
}

/// The inbox's bytes ([`worker_inbox`]) are piece `piece` of `kind`, packed: kept, to be built.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_piece(piece: u32, kind: u32) {
    let Ok(kind) = u16::try_from(kind) else {
        return;
    };
    with_worker((), |worker| worker.piece(piece, kind));
}

/// Where to write `len` words of stream commands.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_words(len: usize) -> usize {
    with_worker(0, |worker| address(worker.words(len).as_ptr()))
}

/// The stream commands written there, done in order: how many. `now` as [`worker_step`]'s.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worker_streams(now: f64) -> u32 {
    with_worker(0, |worker| worker.streams(clock(now)) as u32)
}

// The worklet's exports.

/// Makes the worklet for a context at `rate` with `channels` output channels. 1: made; 0: a rate or a count the mixer does not take.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_init(rate: u32, channels: u32, cache_mb: f32) -> u32 {
    let worklet = Worklet::new(rate, channels as usize, cache_mb);
    let made = worklet.is_some();
    WORKLET.set(worklet);
    u32::from(made)
}

/// Where the script writes a batch of commands.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_commands_at() -> usize {
    with_worklet(0, |worklet| address(worklet.command_inbox().as_ptr()))
}

/// How many words fit there.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_commands_room() -> usize {
    worklet::COMMAND_WORDS
}

/// The first `len` words written there, done. How many commands.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_commands(len: usize) -> u32 {
    with_worklet(0, |worklet| worklet.commands(len) as u32)
}

/// Where the script writes a piece of a buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_piece_at() -> usize {
    with_worklet(0, |worklet| address(worklet.piece_inbox().as_ptr()))
}

/// How many samples a piece holds.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_piece_room() -> usize {
    worklet::PIECE
}

/// A buffer of `len` samples begins under `number`. 1: it has a place.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_place(number: u32, len: usize) -> u32 {
    with_worklet(0, |worklet| u32::from(worklet.place(number, len)))
}

/// The next `count` samples of it, written in the piece inbox. 1: taken.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_piece(count: usize) -> u32 {
    with_worklet(0, |worklet| u32::from(worklet.piece(count)))
}

/// The buffer is whole: `channels` planes, and the feed's if `lfe` is 1. 1: the mixer has it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_adopt(channels: u32, lfe: u32) -> u32 {
    let channels = u8::try_from(channels).unwrap_or(0);
    with_worklet(0, |worklet| u32::from(worklet.adopt(channels, lfe == 1)))
}

/// The worker forgets a buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_forget(number: u32) {
    with_worklet((), |worklet| worklet.forget(number));
}

/// Where the script writes a batch of a stream.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_batch_at() -> usize {
    with_worklet(0, |worklet| address(worklet.batch_inbox().as_ptr()))
}

/// How many samples fit there.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_batch_room() -> usize {
    with_worklet(0, |worklet| worklet.batch_inbox().len())
}

/// The stream `tune` begins, with rears if `rears` is 1. 1: it has room.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_tune(tune: u32, rears: u32) -> u32 {
    with_worklet(0, |worklet| u32::from(worklet.tune(tune, rears == 1)))
}

/// The stream's next `count` samples, written at [`worklet_batch_at`]; `more` is 1 if others will
/// come. 1: taken.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_batch(tune: u32, count: usize, more: u32) -> u32 {
    with_worklet(0, |worklet| {
        u32::from(worklet.batch(tune, count, more == 1))
    })
}

/// The frames of silence played so far for streams whose batches came too late.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_dry() -> f64 {
    with_worklet(0.0, |worklet| worklet.tunes().dry().1 as f64)
}

/// The first `len` words at [`worklet_commands_at`] are stream commands from the worker: done
/// in order. How many.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_streams(len: usize) -> u32 {
    with_worklet(0, |worklet| worklet.streams(len) as u32)
}

/// Makes the next `frames` (a quantum) at [`worklet_out`]. The words of news for the worker.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_process(frames: usize) -> usize {
    with_worklet(0, |worklet| worklet.process(frames))
}

/// Where the quantum is, planar: each channel's [`worklet::QUANTUM`] samples in turn.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_out() -> usize {
    with_worklet(0, |worklet| address(worklet.out().as_ptr()))
}

/// Where the news are: pairs of a [`Heard`] and a number.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_news() -> usize {
    with_worklet(0, |worklet| address(worklet.news().as_ptr()))
}

/// How many words of news wait (a buffer refused a place makes news outside a quantum).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_news_count() -> usize {
    with_worklet(0, |worklet| worklet.news().len())
}

/// The news have been read.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn worklet_news_taken() {
    with_worklet((), Worklet::news_taken);
}

#[cfg(test)]
mod maths_tests;
#[cfg(test)]
mod mixed_tests;
#[cfg(test)]
mod music_tests;
#[cfg(test)]
mod tests;
