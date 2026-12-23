//! The web's music is the desktop's (docs/design/music.md §11.4, M6): a shipped piece, packed
//! as the game packs it, loaded into the worker, built there in steps, its timed score sent in
//! pieces to the worklet and its `Play` behind it, mixes the desktop mixer's samples to the bit.
//! The worker keeps each slot's order; the worklet allocates nothing in `process()` while
//! streams start, are replaced, wait for a place, fade, stop, and come back; a stream played
//! again is started in place; a piece or a stream with no room is silence and a line, not a
//! trap; and the shipped pieces' streams fit the room at every rate.

use crate::builds::{MUSIC, Out};
use crate::counting;
use crate::tests::params;
use crate::tunes::{BYTES, STREAM_ROOM, room};
use crate::worker::{Action, Worker};
use crate::worklet::{Heard, QUANTUM, Worklet};
use ascmearc_audio::{Command, Mixer, Supply, wire};
use ascmearc_engine::{BUS_MUSIC, BUSES, Mark, Stream, StreamCommand};
use ascmearc_music::Quality;
use ascmearc_music::{MusicStream, TimedScore};
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::files::music::Pieces;
use std::sync::{Arc, LazyLock};

/// The built-in content's pieces, packed: by id.
fn packed(id: &str) -> Arc<[u8]> {
    static PIECES: LazyLock<Vec<(String, Arc<[u8]>)>> = LazyLock::new(|| {
        let files = ascmearc_assets::files();
        let sounds = Sounds::load(files.table("sounds")).expect("the sounds load");
        let music = Pieces::load(files.under("music/"), &sounds, &[]).expect("the pieces load");
        (music.all().iter())
            .map(|piece| (piece.id.clone(), Arc::clone(&piece.packed)))
            .collect()
    });
    let (_, packed) = (PIECES.iter())
        .find(|(name, _)| name == id)
        .unwrap_or_else(|| panic!("no piece {id}"));
    Arc::clone(packed)
}

/// The worker's music message, sent to the worklet as the scripts send it: a timed score in
/// pieces of 64 KiB, or words.
pub(crate) fn music(worker: &mut Worker, worklet: &mut Worklet) {
    match worker.music().next().expect("a message") {
        Out::Piece { piece, bytes, need } => {
            if worklet.tune_begin(*piece, bytes.len(), *need) {
                for chunk in bytes.chunks(BYTES) {
                    worklet.tune_inbox()[..chunk.len()].copy_from_slice(chunk);
                    assert!(worklet.tune_bytes(chunk.len()));
                }
                worklet.tune_end();
            }
        }
        Out::Words(words) => {
            worklet.command_inbox()[..words.len()].copy_from_slice(words);
            worklet.streams(words.len());
        }
    }
    worker.music_sent();
}

/// The worker's work until it is idle, sent; and its lines.
fn deliver(worker: &mut Worker, worklet: &mut Worklet) -> Vec<String> {
    let mut lines = Vec::new();
    loop {
        match worker.step() {
            Action::Idle => return lines,
            Action::Music => music(worker, worklet),
            Action::Line(line) => lines.push(line),
            Action::Worked => {}
            other => panic!("no buffers here: {other:?}"),
        }
    }
}

/// The worklet's news, to the worker.
fn news(worker: &mut Worker, worklet: &mut Worklet) {
    let news = worklet.news().to_vec();
    worklet.news_taken();
    for &[heard, number] in news.as_chunks::<2>().0 {
        worker.heard(Heard::of(heard).expect("a kind"), number);
    }
}

fn words(commands: &[StreamCommand]) -> Vec<u32> {
    let mut words = Vec::new();
    for command in commands {
        assert!(wire::write_stream(command, &mut words));
    }
    words
}

/// Stream commands into the worker, as its script puts them.
fn streams(worker: &mut Worker, commands: &[StreamCommand]) {
    let words = words(commands);
    worker.words(words.len()).copy_from_slice(&words);
    worker.streams();
}

/// A piece's packed bytes into the worker, as its script puts them.
fn load(worker: &mut Worker, piece: u32, packed: &[u8]) {
    load_at(worker, piece, packed, Quality::Auto);
}

/// [`load`] at `quality`.
fn load_at(worker: &mut Worker, piece: u32, packed: &[u8], quality: Quality) {
    let request = ascmearc_music::request(quality, packed);
    worker.inbox(request.len()).copy_from_slice(&request);
    worker.piece(piece, MUSIC);
}

fn play(slot: u8, piece: u32, fade: f32) -> StreamCommand {
    StreamCommand::Play {
        slot,
        piece,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade,
        at: None,
    }
}

/// The mixer's numbers and every level at 1, as words, done in the worklet.
fn levels(worklet: &mut Worklet) {
    let mut words = Vec::new();
    for command in [
        Command::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        },
        Command::Mix(params()),
    ] {
        wire::write(command, &mut words);
    }
    worklet.command_inbox()[..words.len()].copy_from_slice(&words);
    worklet.commands(words.len());
}

/// `quanta` quanta of the worklet, interleaved; the news to the worker after each.
fn quanta(worker: &mut Worker, worklet: &mut Worklet, quanta: usize) -> Vec<f32> {
    let channels = worklet.mixer().channels();
    let mut out = Vec::with_capacity(quanta * QUANTUM * channels);
    for _ in 0..quanta {
        worklet.process(QUANTUM);
        for frame in 0..QUANTUM {
            for channel in 0..channels {
                out.push(worklet.out()[channel * QUANTUM + frame]);
            }
        }
        news(worker, worklet);
    }
    out
}

/// The desktop's stream of a piece, as the client's maker wraps it.
struct Desk(MusicStream<Arc<[u8]>>);

impl Stream for Desk {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        ascmearc_sfx::music::set(&mut self.0, control, value);
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::words(self.0.mark()))
    }
}

/// The desktop's mixer with a stream of `packed` started in slot 0: `quanta` quanta.
fn desktop(packed: &[u8], rate: u32, channels: usize, quanta: usize) -> Vec<f32> {
    let mut mixer: Mixer<Arc<[f32]>, Box<dyn Stream>> =
        Mixer::new(rate, channels).expect("a mixer");
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(params()));
    let timed = TimedScore::build(packed, rate, Quality::Auto)
        .expect("it builds")
        .shared();
    let stream: Box<dyn Stream> = Box::new(Desk(MusicStream::new(timed).expect("a stream")));
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    assert!(mixer.supply(start).is_ok());
    let mut out = vec![0.0; quanta * QUANTUM * channels];
    for block in out.chunks_mut(QUANTUM * channels) {
        mixer.process(block);
    }
    out
}

/// The web's path: the piece loaded and played through the worker, then `quanta` quanta.
fn web(packed: &[u8], rate: u32, channels: usize, quanta_: usize) -> Vec<f32> {
    let mut worker = Worker::new(rate, 32.0);
    let mut worklet = Worklet::new(rate, channels, 32.0, room(16384)).expect("a worklet");
    levels(&mut worklet);
    load(&mut worker, 7, packed);
    streams(&mut worker, &[play(0, 7, 0.0)]);
    assert_eq!(deliver(&mut worker, &mut worklet), Vec::<String>::new());
    assert_eq!(worklet.tunes().pieces(), 1);
    quanta(&mut worker, &mut worklet, quanta_)
}

fn hash(samples: &[f32]) -> u64 {
    samples.iter().fold(0xcbf2_9ce4_8422_2325, |hash, sample| {
        (hash ^ u64::from(sample.to_bits())).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn the_web_plays_a_piece_as_the_desktop_mixes_it_to_the_bit() {
    // The fixture past its loop's turn (it is ten seconds), and the Vorspiel's first second.
    for (id, rate, channels, seconds) in [
        ("fixture", 48000, 2, 12),
        ("fixture", 44100, 6, 2),
        ("rheingold_vorspiel", 96000, 2, 1),
    ] {
        let packed = packed(id);
        let count = (seconds * rate as usize).div_ceil(QUANTUM);
        let desktop = desktop(&packed, rate, channels, count);
        let web = web(&packed, rate, channels, count);
        assert!(desktop.iter().any(|&x| x != 0.0), "{id}: silent");
        let unequal = desktop
            .iter()
            .zip(&web)
            .position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(unequal, None, "{id} at {rate} Hz, {channels} channels");
        assert_eq!(hash(&desktop), hash(&web));
    }
}

#[test]
fn a_play_waits_for_its_piece_and_a_stop_takes_what_waits_with_it() {
    let packed = packed("fixture");
    let mut worker = Worker::new(48000, 32.0);
    load(&mut worker, 3, &packed);
    let gain = StreamCommand::Gain {
        slot: 0,
        gain: 0.5,
        over: 1.0,
    };
    let mono = StreamCommand::Set {
        slot: 1,
        control: 0,
        value: 1.0,
    };
    // Slot 0's play waits for the build, and its gain behind it; slot 1's set goes at once.
    streams(&mut worker, &[play(0, 3, 0.0), gain.clone(), mono.clone()]);
    assert_eq!(worker.music().next(), Some(&Out::Words(words(&[mono]))));
    worker.music_sent();
    let mut sent = Vec::new();
    loop {
        match worker.step() {
            Action::Idle => break,
            Action::Music => {
                sent.push(match worker.music().next().expect("a message") {
                    Out::Piece { piece, .. } => format!("piece {piece}"),
                    Out::Words(w) => format!("{} words", w.len()),
                });
                worker.music_sent();
            }
            Action::Worked => {}
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        sent,
        [
            "piece 3",
            &format!("{} words", words(&[play(0, 3, 0.0), gain]).len())
        ]
    );

    // Loaded again (another content), played, and stopped before it is built: the play is
    // never heard; only the stop goes, ahead of the piece.
    load(&mut worker, 3, &packed);
    let stop = StreamCommand::Stop { slot: 0, fade: 2.0 };
    streams(&mut worker, &[play(0, 3, 0.0), stop.clone()]);
    assert_eq!(worker.music().next(), Some(&Out::Words(words(&[stop]))));
    worker.music_sent();
    // A play of a piece never loaded is dropped with a line.
    streams(&mut worker, &[play(2, 99, 0.0)]);
    let mut lines = Vec::new();
    loop {
        match worker.step() {
            Action::Idle => break,
            Action::Line(line) => lines.push(line),
            Action::Music => {
                assert!(matches!(
                    worker.music().next(),
                    Some(Out::Piece { piece: 3, .. })
                ));
                worker.music_sent();
            }
            _ => {}
        }
    }
    assert_eq!(lines, ["piece 99 is not there to play: not played"]);
}

#[test]
fn the_worklet_allocates_nothing_in_process_while_streams_come_and_go() {
    let packed = packed("fixture");
    let mut worker = Worker::new(48000, 32.0);
    let mut worklet = Worklet::new(48000, 2, 32.0, room(16384)).expect("a worklet");
    levels(&mut worklet);
    load(&mut worker, 1, &packed);
    let (mut in_process, mut freed_in_process) = (0, 0);
    let mut run = |worker: &mut Worker, worklet: &mut Worklet, count: usize| {
        for _ in 0..count {
            let (before, frees) = (counting::allocations(), counting::frees());
            worklet.process(QUANTUM);
            in_process += counting::allocations() - before;
            freed_in_process += counting::frees() - frees;
            news(worker, worklet);
        }
    };
    // Started; replaced over a fade; a third while both places are taken (it waits); its gain
    // ramped; stopped; started again (from the idle ones); stopped at once.
    for commands in [
        vec![play(0, 1, 0.0)],
        vec![play(0, 1, 1.0)],
        vec![play(0, 1, 0.5)],
        vec![StreamCommand::Gain {
            slot: 0,
            gain: 0.25,
            over: 0.5,
        }],
        vec![StreamCommand::Stop { slot: 0, fade: 0.2 }],
        vec![play(0, 1, 0.0)],
        vec![StreamCommand::Stop { slot: 0, fade: 0.0 }],
    ] {
        streams(&mut worker, &commands);
        deliver(&mut worker, &mut worklet);
        run(&mut worker, &mut worklet, 200);
    }
    assert_eq!(in_process, 0, "allocations in process()");
    assert_eq!(freed_in_process, 0, "frees in process()");
    assert_eq!(worklet.mixer().streams(), 0);
    // Three were made; the fourth play took one of them back.
    assert_eq!(worklet.tunes().streams(), 3);
}

#[test]
fn a_piece_played_again_is_started_in_place_and_a_forgotten_one_is_freed_with_its_stream() {
    let packed = packed("fixture");
    let mut worker = Worker::new(48000, 32.0);
    let mut worklet = Worklet::new(48000, 2, 32.0, room(16384)).expect("a worklet");
    levels(&mut worklet);
    load(&mut worker, 1, &packed);
    streams(&mut worker, &[play(0, 1, 0.0)]);
    deliver(&mut worker, &mut worklet);
    let first = quanta(&mut worker, &mut worklet, 100);
    streams(&mut worker, &[StreamCommand::Stop { slot: 0, fade: 0.0 }]);
    deliver(&mut worker, &mut worklet);
    quanta(&mut worker, &mut worklet, 10);
    let used = worklet.tunes().used();

    // Played again: the same stream, from its start, with no allocation.
    streams(&mut worker, &[play(0, 1, 0.0)]);
    assert_eq!(worker.step(), Action::Music);
    let before = counting::allocations();
    music(&mut worker, &mut worklet);
    assert_eq!(
        counting::allocations(),
        before,
        "allocations in the worklet's handler"
    );
    assert_eq!(worklet.tunes().streams(), 1);
    assert_eq!(worklet.tunes().used(), used);
    let again = quanta(&mut worker, &mut worklet, 100);
    assert_eq!(hash(&first), hash(&again), "from its start, as it was");

    // Forgotten while it sounds: its bytes stay counted while the stream holds them.
    streams(&mut worker, &[StreamCommand::Forget { piece: 1 }]);
    deliver(&mut worker, &mut worklet);
    assert_eq!(worklet.tunes().pieces(), 0);
    assert_eq!(worklet.tunes().used(), used);
    assert!(
        quanta(&mut worker, &mut worklet, 10)
            .iter()
            .any(|&x| x != 0.0)
    );
    // A play of it now is never sent, and a line in the worker's log.
    streams(&mut worker, &[play(1, 1, 0.0)]);
    let lines = deliver(&mut worker, &mut worklet);
    assert_eq!(lines, ["piece 1 is not there to play: not played"]);
    streams(&mut worker, &[StreamCommand::Stop { slot: 0, fade: 0.0 }]);
    deliver(&mut worker, &mut worklet);
    quanta(&mut worker, &mut worklet, 10);
    // Loaded again under another number: a stream of the new one is not the idle one of the
    // old one, which holds the old bytes until it is dropped for room.
    load(&mut worker, 2, &packed);
    streams(&mut worker, &[play(0, 2, 0.0)]);
    assert_eq!(deliver(&mut worker, &mut worklet), Vec::<String>::new());
    assert_eq!(worklet.tunes().pieces(), 1);
    assert_eq!(worklet.tunes().streams(), 2);
    assert_eq!(worklet.tunes().used(), 2 * used);
}

#[test]
fn idle_streams_and_pieces_let_go_of_are_dropped_when_their_room_is_wanted() {
    let packed = packed("fixture");
    let mut worker = Worker::new(48000, 32.0);
    // Room for two pieces and one stream.
    let len = TimedScore::build(&packed, 48000, Quality::Auto)
        .expect("it builds")
        .bytes()
        .len();
    let mut probe = Worker::new(48000, 32.0);
    load(&mut probe, 0, &packed);
    while probe.music().next().is_none() {
        probe.step();
    }
    let Some(Out::Piece { need, .. }) = probe.music().next() else {
        panic!("a piece");
    };
    let one = need + (64 << 10);
    let mut worklet = Worklet::new(48000, 2, 32.0, 2 * len + one).expect("a worklet");
    levels(&mut worklet);
    load(&mut worker, 1, &packed);
    streams(&mut worker, &[play(0, 1, 0.0)]);
    deliver(&mut worker, &mut worklet);
    quanta(&mut worker, &mut worklet, 4);
    streams(&mut worker, &[StreamCommand::Stop { slot: 0, fade: 0.0 }]);
    deliver(&mut worker, &mut worklet);
    quanta(&mut worker, &mut worklet, 4);
    assert_eq!(worklet.tunes().used(), len + one);
    // Another piece, and a stream of it: the idle stream of the first is dropped for it.
    load(&mut worker, 2, &packed);
    streams(&mut worker, &[play(0, 2, 0.0)]);
    assert_eq!(deliver(&mut worker, &mut worklet), Vec::<String>::new());
    assert_eq!(worklet.tunes().streams(), 1);
    assert_eq!(worklet.tunes().used(), 2 * len + one);
    assert!(
        quanta(&mut worker, &mut worklet, 10)
            .iter()
            .any(|&x| x != 0.0)
    );
}

#[test]
fn a_piece_or_a_stream_with_no_room_is_silence_and_a_line_not_a_trap() {
    let packed = packed("fixture");
    let timed = TimedScore::build(&packed, 48000, Quality::Auto).expect("it builds");
    let len = timed.bytes().len();
    // Room for the piece and not for a stream of it.
    let mut worker = Worker::new(48000, 32.0);
    let mut worklet = Worklet::new(48000, 2, 32.0, len + 1000).expect("a worklet");
    levels(&mut worklet);
    load(&mut worker, 4, &packed);
    streams(&mut worker, &[play(0, 4, 0.0)]);
    deliver(&mut worker, &mut worklet);
    assert_eq!(worklet.tunes().pieces(), 1);
    assert_eq!(worklet.tunes().streams(), 0);
    assert!(
        quanta(&mut worker, &mut worklet, 10)
            .iter()
            .all(|&x| x == 0.0)
    );
    let lines = deliver(&mut worker, &mut worklet);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("piece 4 is silent"), "{lines:?}");
    // No room for the piece itself.
    let mut worklet = Worklet::new(48000, 2, 32.0, len - 1).expect("a worklet");
    load(&mut worker, 5, &packed);
    deliver(&mut worker, &mut worklet);
    assert_eq!(worklet.tunes().pieces(), 0);
    assert_eq!(worklet.news(), [Heard::Silent as u32, 5]);
}

#[test]
fn the_shipped_pieces_streams_fit_the_room_at_every_rate() {
    for id in [
        "fixture",
        "rheingold_vorspiel",
        "siegfried_horn_call",
        "tavern_set",
        "wagner_death",
    ] {
        let packed = packed(id);
        // Auto at every rate; Max, the largest pool (every section's players, #2451), up to
        // 96 kHz (`STREAM_ROOM`).
        let auto =
            [8000, 44100, 48000, 96000, 192_000, 384_000, 768_000].map(|r| (r, Quality::Auto));
        let max = [8000, 44100, 48000, 96000].map(|r| (r, Quality::MAX));
        for (rate, quality) in auto.into_iter().chain(max) {
            let timed = TimedScore::build(&packed, rate, quality).expect("it builds");
            let (stream, need) = counting::measure(|| MusicStream::new(timed).expect("a stream"));
            drop(stream);
            // Natively (pointers of 8 bytes) a stream is at least as large as in wasm.
            assert!(
                need + (64 << 10) <= STREAM_ROOM / 3,
                "{id} at {rate} Hz, {quality:?}: {need} bytes"
            );
        }
    }
}

/// The owner, 2026-12-02: on a page the music is never silent for want of room. Every tier
/// asked for (Max too) plays the highest tier whose stream fits a third of the room, at the
/// usual rates, for the shipped pieces; one that had to come down says so in a line.
#[test]
fn every_quality_asked_for_plays_on_the_web() {
    let qualities = [
        Quality::Auto,
        Quality::Tier(0),
        Quality::Tier(1),
        Quality::Tier(2),
        Quality::MAX,
    ];
    for id in [
        "rheingold_vorspiel",
        "wagner_death",
        "tavern_set",
        "siegfried_horn_call",
    ] {
        let packed = packed(id);
        for rate in [44100, 48000, 96000, 192_000] {
            for quality in qualities {
                let mut worker = Worker::new(rate, 32.0);
                let mut worklet = Worklet::new(rate, 2, 32.0, room(16384)).expect("a worklet");
                levels(&mut worklet);
                load_at(&mut worker, 7, &packed, quality);
                streams(&mut worker, &[play(0, 7, 0.0)]);
                let lines = deliver(&mut worker, &mut worklet);
                assert!(
                    lines
                        .iter()
                        .all(|line| line.contains("to fit the page's memory")),
                    "{id} at {rate} Hz, {quality:?}: {lines:?}"
                );
                quanta(&mut worker, &mut worklet, 4);
                let what = format!("{id} at {rate} Hz, {quality:?}");
                assert_eq!(worklet.tunes().streams(), 1, "{what}: silent");
            }
        }
    }
    // Max at the highest rate is more than the room holds: it comes down a tier or more, and
    // plays.
    let packed = packed("wagner_death");
    let mut worker = Worker::new(768_000, 32.0);
    let mut worklet = Worklet::new(768_000, 2, 32.0, room(16384)).expect("a worklet");
    levels(&mut worklet);
    load_at(&mut worker, 7, &packed, Quality::MAX);
    streams(&mut worker, &[play(0, 7, 0.0)]);
    let lines = deliver(&mut worker, &mut worklet);
    assert!(!lines.is_empty(), "it came down");
    quanta(&mut worker, &mut worklet, 4);
    assert_eq!(worklet.tunes().streams(), 1);
}
