//! The web's music is the desktop's: a shipped piece, packed as the game packs it, loaded into the
//! worker, built and rendered ahead there, its batches sent to the worklet and its `Play` behind them,
//! mixes the desktop mixer's samples to the bit. The worker keeps each slot's order; the worklet
//! allocates nothing in `process()` while streams start, are replaced, wait for a place, fade, and
//! stop; a stop is heard at once, whatever is rendered ahead; a worker that falls behind is silence,
//! and the music goes on from where it was; and a stream with no room is silence and a line, not a trap.

use crate::counting;
use crate::streams::{MUSIC, Out};
use crate::tests::params;
use crate::tunes::{RINGS, depth};
use crate::worker::{Action, Worker};
use crate::worklet::{Heard, QUANTUM, Worklet};
use ascmearc_audio::{Command, Mixer, Supply, wire};
use ascmearc_engine::{BUS_MUSIC, BUSES, Mark, Stream, StreamCommand};
use ascmearc_music::Quality;
use ascmearc_music::{MusicStream, TimedScore};
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::files::music::Pieces;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// The built-in content's pieces, packed, with their ids.
fn pieces() -> &'static [(String, Arc<[u8]>)] {
    static PIECES: LazyLock<Vec<(String, Arc<[u8]>)>> = LazyLock::new(|| {
        let files = ascmearc_assets::files();
        let sounds = Sounds::load(files.table("sounds")).expect("the sounds load");
        let music = Pieces::load(files.under("music/"), &sounds, &[]).expect("the pieces load");
        (music.all().iter())
            .map(|piece| (piece.id.clone(), Arc::clone(&piece.packed)))
            .collect()
    });
    &PIECES
}

/// The built-in piece `id`, packed.
fn packed(id: &str) -> Arc<[u8]> {
    let (_, packed) = (pieces().iter())
        .find(|(name, _)| name == id)
        .unwrap_or_else(|| panic!("no piece {id}"));
    Arc::clone(packed)
}

/// The worker's music message, sent to the worklet as the scripts send it.
pub(crate) fn music(worker: &mut Worker, worklet: &mut Worklet) {
    match worker.music().next().expect("a message") {
        &Out::Tune { tune, rears } => {
            worklet.tune(tune, rears);
        }
        Out::Batch {
            tune,
            samples,
            more,
        } => {
            worklet.batch_inbox()[..samples.len()].copy_from_slice(samples);
            worklet.batch(*tune, samples.len(), *more);
        }
        Out::Words(words) => {
            worklet.command_inbox()[..words.len()].copy_from_slice(words);
            worklet.streams(words.len());
        }
        Out::Started { .. } => {}
    }
    worker.music_sent();
}

/// No time at all.
const NOW: Duration = Duration::ZERO;

/// The worker's work until it is idle, sent; and its lines.
fn deliver(worker: &mut Worker, worklet: &mut Worklet) -> Vec<String> {
    let mut lines = Vec::new();
    loop {
        match worker.step(NOW) {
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
    worker.streams(NOW);
}

/// A piece's packed bytes into the worker, as its script puts them.
fn load(worker: &mut Worker, piece: u32, packed: &[u8]) {
    let request = ascmearc_music::request(Quality::Auto, packed, None, &[]);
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

/// `quanta` quanta of the worklet, interleaved; after each, the news to the worker and its work.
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
        assert_eq!(deliver(worker, worklet), Vec::<String>::new());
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

/// The desktop's mixer with a stream of `packed` started in slot 0: `quanta` quanta, each of `sets` (a
/// control and its value) done before the quantum it names.
fn desktop(
    packed: &[u8],
    sets: &[(usize, u16, f32)],
    (rate, channels): (u32, usize),
    quanta: usize,
) -> Vec<f32> {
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
    for (k, block) in out.chunks_mut(QUANTUM * channels).enumerate() {
        for &(_, control, value) in sets.iter().filter(|(at, ..)| *at == k) {
            let set = Supply::Set {
                slot: 0,
                control,
                value,
            };
            assert!(mixer.supply(set).is_ok());
        }
        mixer.process(block);
    }
    out
}

/// A worker with the piece `id` loaded as piece 7, and a worklet with every level at 1.
fn web(id: &str, rate: u32, channels: usize) -> (Worker, Worklet) {
    let mut worker = Worker::new(rate, 32.0);
    let mut worklet = Worklet::new(rate, channels, 32.0).expect("a worklet");
    levels(&mut worklet);
    load(&mut worker, 7, &packed(id));
    (worker, worklet)
}

/// Commands into the worker, and all that it does of them sent.
fn ask(worker: &mut Worker, worklet: &mut Worklet, commands: &[StreamCommand]) {
    streams(worker, commands);
    assert_eq!(deliver(worker, worklet), Vec::<String>::new());
}

const STOP: StreamCommand = StreamCommand::Stop { slot: 0, fade: 0.0 };
const MONO: StreamCommand = StreamCommand::Set {
    slot: 0,
    control: 0,
    value: 1.0,
};

/// The worker's steps until it is idle: each message it has, in a word or two.
fn told(worker: &mut Worker) -> Vec<String> {
    let mut told = Vec::new();
    loop {
        match worker.step(NOW) {
            Action::Idle => return told,
            Action::Worked => {}
            Action::Line(line) => told.push(line),
            Action::Music => {
                match worker.music().next().expect("a message") {
                    Out::Tune { tune, .. } => told.push(format!("tune {tune}")),
                    Out::Batch { tune, .. } => {
                        let batch = format!("batches of {tune}");
                        if told.last() != Some(&batch) {
                            told.push(batch);
                        }
                    }
                    Out::Words(words) => {
                        wire::read_streams(words, |command| told.push(format!("{command:?}")));
                    }
                    Out::Started { slot, piece, .. } => {
                        told.push(format!("piece {piece} began in slot {slot}"));
                    }
                }
                worker.music_sent();
            }
            other => panic!("{other:?}"),
        }
    }
}

fn hash(samples: &[f32]) -> u64 {
    samples.iter().fold(0xcbf2_9ce4_8422_2325, |hash, sample| {
        (hash ^ u64::from(sample.to_bits())).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn the_web_plays_a_piece_as_the_desktop_mixes_it_to_the_bit() {
    // The fixture past its loop's turn (it is ten seconds), and the Vorspiel's first second, in mono.
    for (id, mono, rate, channels, seconds) in [
        ("fixture", false, 48000, 2, 12),
        ("fixture", false, 44100, 6, 2),
        ("rheingold_vorspiel", true, 96000, 2, 1),
    ] {
        let count = (seconds * rate as usize).div_ceil(QUANTUM);
        let sets: &[_] = if mono { &[(0, 0, 1.0)] } else { &[] };
        let desktop = desktop(&packed(id), sets, (rate, channels), count);
        let (mut worker, mut worklet) = web(id, rate, channels);
        let play = play(0, 7, 0.0);
        let commands = if mono { vec![play, MONO] } else { vec![play] };
        ask(&mut worker, &mut worklet, &commands);
        let web = quanta(&mut worker, &mut worklet, count);
        assert!(desktop.iter().any(|&x| x != 0.0), "{id}: silent");
        let unequal = desktop
            .iter()
            .zip(&web)
            .position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(unequal, None, "{id} at {rate} Hz, {channels} channels");
        assert_eq!(hash(&desktop), hash(&web));
        assert_eq!(worklet.tunes().dry(), (0, 0));
    }
}

#[test]
fn a_play_goes_once_its_lead_is_made_and_what_follows_it_behind_it() {
    let (mut worker, _) = web("fixture", 48000, 2);
    let gain = StreamCommand::Gain {
        slot: 0,
        gain: 0.5,
        over: 1.0,
    };
    // Slot 1 is stopped at once; a control is the stream's own.
    let stop = StreamCommand::Stop { slot: 1, fade: 0.0 };
    streams(
        &mut worker,
        &[play(0, 7, 0.0), MONO, gain.clone(), stop.clone()],
    );
    assert_eq!(
        told(&mut worker),
        [
            format!("{stop:?}"),
            "tune 1".into(),
            "batches of 1".into(),
            format!("{:?}", play(0, 1, 0.0)),
            "piece 7 began in slot 0".into(),
            format!("{gain:?}"),
        ]
    );
    streams(&mut worker, &[play(2, 99, 0.0)]);
    assert_eq!(
        told(&mut worker),
        ["piece 99 is not there to play: not played"]
    );
}

#[test]
fn a_play_that_never_began_is_not_heard_when_its_slot_is_stopped_or_plays_another() {
    // Stopped before its piece is built: only the stop goes.
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    streams(&mut worker, &[play(0, 7, 0.0), STOP]);
    assert_eq!(told(&mut worker), [format!("{STOP:?}")]);
    // Replaced, or stopped, while its lead is made: the worklet lets go of its ring.
    for (then, rings) in [(play(0, 7, 0.0), 1), (STOP, 0)] {
        streams(&mut worker, &[play(0, 7, 0.0)]);
        for _ in 0..10 {
            match worker.step(NOW) {
                Action::Music => music(&mut worker, &mut worklet),
                other => assert_eq!(other, Action::Worked),
            }
        }
        ask(&mut worker, &mut worklet, &[then]);
        assert_eq!(worklet.tunes().rings(), rings);
        worklet.process(QUANTUM);
        assert_eq!(worklet.mixer().streams(), rings);
        ask(&mut worker, &mut worklet, &[STOP]);
        quanta(&mut worker, &mut worklet, 2);
    }
}

#[test]
fn the_page_hears_how_late_a_piece_began() {
    let (mut worker, _) = web("fixture", 48000, 2);
    streams(&mut worker, &[play(0, 7, 0.0)]);
    let mut late = None;
    // Every step takes 10 ms: its build, and a batch each for the lead.
    for step in 1.. {
        match worker.step(Duration::from_millis(10 * step)) {
            Action::Idle => break,
            Action::Music => {
                if let Some(&Out::Started { late: l, .. }) = worker.music().next() {
                    late = Some((l, step));
                }
                worker.music_sent();
            }
            _ => {}
        }
    }
    let (late, step) = late.expect("it began");
    // It is told two steps after the last batch: the batch, then the play, go first.
    assert!(
        (late - 0.01 * (step - 3) as f32).abs() < 0.011,
        "{late} {step}"
    );
    let (lead, batch) = depth(48000);
    assert!(late > 0.02 * (lead / batch - 1) as f32, "{late}");
}

#[test]
fn a_stop_is_heard_at_once_whatever_is_rendered_ahead() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0)]);
    let before = quanta(&mut worker, &mut worklet, 40);
    assert!(before[before.len() - 256..].iter().any(|&x| x != 0.0));
    ask(&mut worker, &mut worklet, &[STOP]);
    // What the limiter looks ahead, and the mixer's shortest fade.
    let after = quanta(&mut worker, &mut worklet, 20);
    assert!(after[after.len() / 2..].iter().all(|&x| x == 0.0));
}

#[test]
fn a_performers_place_is_heard_at_once_and_is_the_desktops() {
    use ascmearc_sfx::music::{MUFFLE, PAN};
    let sets = [(0, PAN, 0.5), (40, PAN, -1.0), (60, MUFFLE, 900.0)];
    let desktop = desktop(&packed("fixture"), &sets, (48000, 2), 100);
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    let set = |control, value| StreamCommand::Set {
        slot: 0,
        control,
        value,
    };
    let mut web = Vec::new();
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0), set(PAN, 0.5)]);
    web.extend(quanta(&mut worker, &mut worklet, 40));
    ask(&mut worker, &mut worklet, &[set(PAN, -1.0)]);
    web.extend(quanta(&mut worker, &mut worklet, 20));
    ask(&mut worker, &mut worklet, &[set(MUFFLE, 900.0)]);
    web.extend(quanta(&mut worker, &mut worklet, 40));
    assert!(web == desktop);
    // It did something: the right ear falls silent.
    let right = |from: usize| web[2 * from * QUANTUM..].iter().skip(1).step_by(2);
    assert!(right(0).any(|&x| x != 0.0) && right(80).all(|&x| x == 0.0));
}

/// A troupe's parts are streams of the worker's, one in the worklet; each part's controls are the worker's to do.
#[test]
fn a_troupes_parts_are_the_piece_and_one_is_silenced_alone() {
    use ascmearc_sfx::music::LEVEL;
    let heard = |silent: &[u8]| {
        let (mut worker, mut worklet) = web("fixture", 48000, 2);
        let request =
            ascmearc_music::request(Quality::Auto, &packed("fixture"), None, &[vec![0, 1]]);
        worker.inbox(request.len()).copy_from_slice(&request);
        worker.piece(7, MUSIC);
        let level = |&part: &u8| StreamCommand::Set {
            slot: 0,
            control: ascmearc_engine::of_part(part, LEVEL),
            value: 0.0,
        };
        let commands = std::iter::once(play(0, 7, 0.0)).chain(silent.iter().map(level));
        ask(&mut worker, &mut worklet, &commands.collect::<Vec<_>>());
        // Past the moment in which the level falls.
        quanta(&mut worker, &mut worklet, 400).split_off(2 * 40 * QUANTUM)
    };
    let whole = desktop(&packed("fixture"), &[], (48000, 2), 400).split_off(2 * 40 * QUANTUM);
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(near(&heard(&[]), &whole));
    let (first, second) = (heard(&[1]), heard(&[0]));
    assert!(!near(&first, &whole) && !near(&second, &whole) && !near(&first, &second));
    assert!(heard(&[0, 1]).iter().all(|&x| x == 0.0));
}

#[test]
fn a_worker_slower_than_the_music_still_makes_effects_and_builds_pieces() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0)]);
    // Now the effects' set, the last of which a play misses, and another piece for the slot.
    let set = crate::tests::set();
    worker.inbox(set.len()).copy_from_slice(&set);
    let last = worker.load().expect("the set loads") - 1;
    worker.heard(Heard::Missed, last);
    load(&mut worker, 8, &packed("tavern_set"));
    streams(&mut worker, &[play(0, 8, 0.0)]);
    // A batch of 20 ms takes 40, any other step 1.
    let (mut now, mut heard) = (Duration::ZERO, 0);
    let (mut made, mut coming, mut began) = (None, None, None);
    while began.is_none() && now < Duration::from_secs(20) {
        while heard * QUANTUM < now.as_millis() as usize * 48 {
            worklet.process(QUANTUM);
            heard += 1;
        }
        news(&mut worker, &mut worklet);
        let mut took = 1;
        match worker.step(now) {
            Action::Music => {
                match worker.music().next() {
                    Some(Out::Batch { .. }) => took = 40,
                    Some(Out::Tune { .. }) => coming = Some(now),
                    Some(Out::Started { piece: 8, .. }) => began = Some(now),
                    _ => {}
                }
                music(&mut worker, &mut worklet);
            }
            Action::Send => {
                if worker.ready().is_some_and(|ready| ready.missed) {
                    made = made.or(Some(now));
                }
                worker.sent();
            }
            _ => {}
        }
        now += Duration::from_millis(took);
    }

    assert!(made.expect("the effect") < Duration::from_secs(1));
    assert!(coming.expect("the piece is built") < Duration::from_secs(5));
    assert!(began.expect("it begins") < Duration::from_secs(10));
    assert!(worklet.tunes().dry().0 > 0, "the worker was slow");
}

#[test]
fn a_worker_that_falls_behind_is_silence_and_the_music_goes_on_from_there() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0)]);
    let reference = desktop(&packed("fixture"), &[], (48000, 2), 800);
    // The worker does nothing for a second and a half.
    let mut heard = Vec::new();
    for _ in 0..48000 * 3 / 2 / QUANTUM {
        worklet.process(QUANTUM);
        let out = worklet.out();
        heard.extend((0..QUANTUM).flat_map(|f| [out[f], out[QUANTUM + f]]));
    }
    let (blocks, frames) = worklet.tunes().dry();
    assert_eq!(frames, blocks * QUANTUM as u64);
    // The lead was heard (its last part of a quantum waits), then nothing.
    let (lead, batch) = depth(48000);
    let whole = (lead / batch * batch) / QUANTUM;
    assert_eq!(blocks as usize, 48000 * 3 / 2 / QUANTUM - whole);
    let late = worklet.mixer().latency() as usize;
    let first = 2 * whole * QUANTUM;
    assert_eq!(heard[..first], reference[..first]);
    // The worker comes back: the music goes on where it was, and the log has a line, once.
    news(&mut worker, &mut worklet);
    assert_eq!(
        deliver(&mut worker, &mut worklet),
        ["piece 7 ran dry: the worker falls behind"]
    );
    let on = quanta(&mut worker, &mut worklet, 100);
    let same = on.len() - 2 * late;
    assert_eq!(on[2 * late..], reference[first + 2 * late..][..same]);
}

#[test]
fn a_stream_that_ran_dry_and_has_its_lead_again_plays_on_until_the_next_begins() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0)]);
    // Two stalls of a second and a half, each made good: each is told, the log has one line.
    for lines in [1, 0] {
        (0..48000 * 3 / 2 / QUANTUM).for_each(|_| _ = worklet.process(QUANTUM));
        let dry = |pair: &[u32; 2]| pair[0] == Heard::Dry as u32;
        assert_eq!(
            worklet
                .news()
                .as_chunks()
                .0
                .iter()
                .filter(|p| dry(p))
                .count(),
            1
        );
        news(&mut worker, &mut worklet);
        assert_eq!(deliver(&mut worker, &mut worklet).len(), lines);
        quanta(&mut worker, &mut worklet, 100);
    }
    // While the next is made ready it is still rendered.
    (0..200).for_each(|_| _ = worklet.process(QUANTUM));
    streams(&mut worker, &[play(0, 7, 0.0)]);
    news(&mut worker, &mut worklet);
    let told = told(&mut worker);
    assert!(told.contains(&"batches of 1".into()), "{told:?}");
    assert!(told.contains(&"piece 7 began in slot 0".into()), "{told:?}");
}

#[test]
fn the_worklet_allocates_nothing_in_process_while_streams_come_and_go() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    let (mut in_process, mut freed_in_process) = (0, 0);
    // Started; replaced over a fade; a third while both places are taken (it waits); its gain
    // ramped; stopped; started again; stopped at once.
    for command in [
        play(0, 7, 0.0),
        play(0, 7, 1.0),
        play(0, 7, 0.5),
        StreamCommand::Gain {
            slot: 0,
            gain: 0.25,
            over: 0.5,
        },
        StreamCommand::Stop { slot: 0, fade: 0.2 },
        play(0, 7, 0.0),
        STOP,
    ] {
        ask(&mut worker, &mut worklet, &[command]);
        for _ in 0..200 {
            let (before, frees) = (counting::allocations(), counting::frees());
            worklet.process(QUANTUM);
            in_process += counting::allocations() - before;
            freed_in_process += counting::frees() - frees;
            news(&mut worker, &mut worklet);
            deliver(&mut worker, &mut worklet);
        }
    }
    assert_eq!(in_process, 0, "allocations in process()");
    assert_eq!(freed_in_process, 0, "frees in process()");
    assert_eq!(worklet.mixer().streams(), 0);
    assert_eq!(worklet.tunes().dry(), (0, 0));
    // The rings of those that left go with the next message.
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0)]);
    assert_eq!(worklet.tunes().rings(), 1);
}

#[test]
fn a_piece_forgotten_while_it_sounds_sounds_on() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    ask(&mut worker, &mut worklet, &[play(0, 7, 0.0)]);
    ask(
        &mut worker,
        &mut worklet,
        &[StreamCommand::Forget { piece: 7 }],
    );
    let sound = quanta(&mut worker, &mut worklet, 800);
    let reference = desktop(&packed("fixture"), &[], (48000, 2), 800);
    assert_eq!(hash(&sound), hash(&reference));
    streams(&mut worker, &[play(1, 7, 0.0)]);
    let lines = deliver(&mut worker, &mut worklet);
    assert_eq!(lines, ["piece 7 is not there to play: not played"]);
}

#[test]
fn a_stream_with_no_room_is_silence_and_a_line_not_a_trap() {
    let (mut worker, mut worklet) = web("fixture", 48000, 2);
    for tune in 0..RINGS as u32 {
        assert!(worklet.tune(1000 + tune, true));
    }
    streams(&mut worker, &[play(0, 7, 0.0)]);
    deliver(&mut worker, &mut worklet);
    assert_eq!(worklet.news(), [Heard::Silent as u32, 1]);
    news(&mut worker, &mut worklet);
    let lines = deliver(&mut worker, &mut worklet);
    assert_eq!(
        lines,
        ["a piece is silent: the worklet has no room for its stream"]
    );
    worklet.process(QUANTUM);
    assert_eq!(worklet.mixer().streams(), 0);
}
