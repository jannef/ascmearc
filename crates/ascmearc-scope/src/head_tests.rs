use super::*;
use crate::speaker::untouched;
use ascmearc_audio::{Command, Mixer, Supply};
use ascmearc_engine::{BUS_MUSIC, BUSES};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const RATE: u32 = 48_000;
const BLOCK: usize = 240;

/// Frames that are all different, within a tenth.
fn noise(frames: usize, seed: u32) -> Vec<Frame> {
    let mut x = seed;
    let mut next = || {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (f64::from(x) / f64::from(u32::MAX) - 0.5) as f32 / 5.0
    };
    (0..frames).map(|_| [next(), next()]).collect()
}

/// The game's mixer with the head in it, as the speaker has them.
fn played(desk: &Arc<Desk>) -> impl FnMut() -> Vec<Frame> + use<> {
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(RATE, 2).expect("a mixer");
    mixer.command(Command::Mix(untouched()));
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream: Box::new(Head::new(Arc::clone(desk), RATE)) as Box<dyn Stream>,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    mixer.supply(start).expect("room for a stream");
    move || {
        let mut out = vec![[0.0; 2]; BLOCK];
        assert_no_alloc(|| mixer.process(out.as_flattened_mut()));
        out
    }
}

/// A track that is all there.
fn whole(frames: &[Frame]) -> Arc<Track> {
    let (track, mut writer) = Track::new(RATE, frames.len());
    writer.write(frames);
    writer.finish();
    track
}

fn desk<const N: usize>(tracks: [&[Frame]; N]) -> Arc<Desk> {
    let desk = Desk::new(tracks.map(whole));
    desk.wanted.playing.store(true, Relaxed);
    Arc::new(desk)
}

#[test]
fn the_samples_played_are_those_of_the_track_and_of_its_picture() {
    let frames = noise(20_000, 1);
    let desk = desk([&frames]);
    let mut play = played(&desk);
    let _fades_in = play();
    for block in 1..80 {
        let (out, from) = (play(), block * BLOCK);
        assert_eq!(out, frames[from..from + BLOCK], "block {block}");
        let drawn = desk.tracks[0].span(from, from + BLOCK);
        assert_eq!(drawn, Some(extremes(&out)), "block {block}");
    }
}

fn extremes(frames: &[Frame]) -> [f32; 2] {
    let all = || frames.iter().flatten().copied();
    [
        all().fold(f32::MAX, f32::min),
        all().fold(f32::MIN, f32::max),
    ]
}

#[test]
fn another_track_goes_on_at_the_same_sample_without_a_click() {
    let (one, two) = (noise(9_600, 1), noise(9_600, 2));
    let desk = desk([&one, &two]);
    let mut play = played(&desk);
    for _ in 0..4 {
        play();
    }
    desk.wanted.track.store(1, Relaxed);
    let turn = play();
    let from = 4 * BLOCK;
    for (n, frame) in turn.iter().enumerate() {
        let part = (BLOCK - n) as f32 / BLOCK as f32;
        let (a, b) = (one[from + n][0], two[from + n][0]);
        assert_eq!(frame[0], b + (a - b) * part, "frame {n} of the fade");
    }
    assert_eq!(play(), two[from + BLOCK..from + 2 * BLOCK]);
}

#[test]
fn a_loop_turns_on_its_samples() {
    let frames = noise(9_600, 1);
    let desk = desk([&frames]);
    desk.wanted.turn[1].set(0.05);
    desk.wanted.turn[0].set(0.02);
    let mut play = played(&desk);
    for _ in 0..11 {
        play();
    }
    // 0.05 s is ten blocks: the eleventh began at 0.02 s, and after 2 ms nothing but that is heard.
    assert_eq!(play(), frames[5 * BLOCK..6 * BLOCK]);
    for _ in 0..4 {
        play();
    }
    let turn = play();
    assert_eq!(turn[96..], frames[4 * BLOCK + 96..5 * BLOCK]);
    // Its end drawn in over the head takes it back too.
    play();
    desk.wanted.turn[1].set(0.022);
    play();
    assert!(desk.shown.after.get() < 0.022);
    // From behind it goes on, and from before it until it comes there.
    desk.wanted.jump(0.1);
    for _ in 0..4 {
        play();
    }
    let at = (desk.shown.after.get() * f64::from(RATE)).round() as usize;
    assert!(at > 22 * BLOCK, "{at}");
    assert_eq!(play(), frames[at..at + BLOCK]);
    desk.wanted.jump(0.005);
    for _ in 0..20 {
        play();
    }
    let at = desk.shown.after.get();
    assert!((0.02..0.022).contains(&at), "{at}");
}

#[test]
fn a_loop_past_the_end_of_a_shorter_track_turns_there() {
    let (one, two) = (noise(9_600, 1), noise(7 * BLOCK + 100, 2));
    // Its end in the middle of a block, and at a block's.
    for shorter in [&two[..], &two[..7 * BLOCK]] {
        let desk = desk([&one, shorter]);
        desk.wanted.turn[1].set(0.05);
        desk.wanted.turn[0].set(0.02);
        desk.wanted.track.store(1, Relaxed);
        desk.wanted.jump(0.02);
        let mut play = played(&desk);
        for _ in 0..40 {
            play();
            assert!(desk.wanted.playing.load(Relaxed));
            assert!(desk.shown.after.get() >= 0.02);
        }
    }
}

#[test]
fn it_waits_where_a_track_is_not_made_yet_and_leaves_nothing_out() {
    let frames = noise(48_000, 1);
    let (track, mut writer) = Track::new(RATE, frames.len());
    writer.write(&frames[..16_384]);
    let desk = Arc::new(Desk::new([track]));
    desk.wanted.playing.store(true, Relaxed);
    let mut play = played(&desk);
    for _ in 0..100 {
        play();
    }
    let at = (desk.shown.after.get() * f64::from(RATE)).round() as usize;
    assert!(at < 16_384, "it stands at {at}");
    assert_eq!(play(), vec![[0.0; 2]; BLOCK]);
    writer.write(&frames[16_384..]);
    writer.finish();
    let _fades_in = play();
    assert_eq!(play(), frames[at + BLOCK..at + 2 * BLOCK]);
}

#[test]
fn slower_is_the_same_wave_drawn_out() {
    let wave = |at: f64| (at * 0.05).sin() as f32 / 2.0;
    let frames: Vec<_> = (0..9_600).map(|n| [wave(f64::from(n)); 2]).collect();
    let desk = desk([&frames]);
    desk.wanted.speed.set(0.5);
    let mut play = played(&desk);
    let _fades_in = play();
    for (n, frame) in play().iter().enumerate() {
        let right = wave((BLOCK + n) as f64 / 2.0);
        assert!(
            (frame[0] - right).abs() < 1e-3,
            "{n}: {} for {right}",
            frame[0]
        );
    }
}

#[test]
fn a_new_device_goes_on_where_the_last_one_was() {
    let frames = noise(9_600, 1);
    let desk = desk([&frames]);
    desk.wanted.jump(0.02);
    let mut play = played(&desk);
    play();
    play();
    drop(play);
    let mut play = played(&desk);
    let _fades_in = play();
    assert_eq!(play(), frames[7 * BLOCK..8 * BLOCK]);
}

#[test]
fn a_track_handed_over_is_heard_at_the_same_moment_and_the_old_one_comes_back() {
    let [own, one, other] = [1, 2, 3].map(|seed| noise(48_000, seed));
    let desk = desk([&own]);
    let mut play = played(&desk);
    let frames = |block: usize| block * BLOCK..(block + 1) * BLOCK;
    play();
    assert_eq!(play(), own[frames(1)]);
    let mut block = 2;
    for wanted in [&one, &other, &one] {
        desk.clear();
        desk.hand(&whole(wanted));
        desk.wanted.other.store(true, Relaxed);
        let _fades = play();
        assert_eq!(play(), wanted[frames(block + 1)]);
        block += 2;
    }
    desk.wanted.other.store(false, Relaxed);
    let _fades = play();
    assert_eq!(play(), own[frames(block + 1)]);
    block += 2;

    // One that begins later is waited for; the device that opens then has it too.
    let (late, mut writer) = Track::from(RATE, own.len(), 20_000);
    assert_eq!((late.begins(), late.ready()), (16_384, 16_384));
    assert_eq!(late.span(0, 48_000), None);
    writer.write(&one[16_384..]);
    writer.finish();
    assert_eq!(late.span(0, 16_500), Some(extremes(&one[16_384..16_500])));
    desk.clear();
    desk.hand(&late);
    desk.wanted.other.store(true, Relaxed);
    let _fades = play();
    assert_eq!(play(), vec![[0.0; 2]; BLOCK]);
    assert!(desk.shown.after.get() * f64::from(RATE) <= (block * BLOCK) as f64);
    desk.wanted.jump(0.4);
    let _fades = play();
    assert_eq!(play(), one[19_200 + BLOCK..19_200 + 2 * BLOCK]);
    let mut play = played(&desk);
    let _fades = play();
    assert_eq!(play(), one[19_200 + 3 * BLOCK..19_200 + 4 * BLOCK]);
}
