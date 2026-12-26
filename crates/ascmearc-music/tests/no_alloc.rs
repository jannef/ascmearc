//! The stream allocates nothing and frees nothing once it is made (design §10.3, §15.4): its
//! `render` (notes starting and ending inside a block, the turn inside a block, a hold of 3,
//! every ramp and lane; a hall's rears), `set`, and `reset`, under `assert_no_alloc`,
//! whose allocator aborts the test on an allocation or a free inside it.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_music::Quality;
use ascmearc_music::packed::{PackedPiece, PlaybackLimits, pack};
use ascmearc_music::{Mark, Part};
use ascmearc_music::{MusicStream, Playback, Program, Seam, TimedScore};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance, Spanned};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_synth::sound::{Layer, Move, Sound, Wave};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Two voices with a pickup, a hairpin held to the end, a gain lane, a pan lane, a tempo ramp
/// that cuts both lanes, a fermata, and a loop whose last note rings over the turn.
const ABC: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/8\nQ:1/4=120\nK:C\n\
                   V:A\nG2|!p!C !<(!D E F|!fermata!G2 c2!<)!|\nV:B\nz2|C,2 E,2|G,4|\n";
const PERF: &str = "[[voice]]\nid = \"A\"\n[[voice]]\nid = \"B\"\n\
     [[lane]]\nvoices = [\"B\"]\nparam = \"gain\"\npoints = [{ at = \"1\", value = 0.0 }, { at = \"end\", value = -20.0 }]\n\
     [[lane]]\nvoices = [\"A\"]\nparam = \"pan\"\npoints = [{ at = \"1\", value = -0.5 }, { at = \"end\", value = 0.5 }]\n\
     [[tempo.ramp]]\nfrom = \"2\"\nto = \"end\"\nbpm = 90\nstep = \"1/8\"\n\
     [loop]\nfrom = \"1\"\nrest = 0\n";

fn sine(id: &str, decay: f64) -> Sound {
    let mut layer = Layer::new(Wave::Saw);
    layer.freq = Some(Move::new(440.0, 330.0));
    layer.attack = 0.002;
    layer.decay = decay;
    layer.lowpass = Some(Move::new(3000.0, 800.0));
    let mut sound = Sound::new(id, vec![layer]);
    sound.root = Some(69);
    sound
}

fn packed(music: &PlaybackLimits) -> Vec<u8> {
    let p: Performance = toml::from_str(PERF).expect("toml");
    let d = Defaults::standard();
    let score = compile_piece(&Sources::new(ABC, PERF, ""), &p, &d, &Limits::DEFAULT)
        .expect("it compiles")
        .score;
    // A on `sine`, B on `long`; with the hall when there is one to give.
    let mut playback = Playback::default().voice("A", "sine").voice("B", "long");
    if music.hall.is_some() {
        playback.hall = Some(Spanned::new(0..0, true));
    }
    let patches = [sine("sine", 0.02), sine("long", 0.6)];
    pack(&score, &playback, &patches, music).expect("it packs")
}

/// Renders `seconds` of `stream` in blocks of awkward sizes, then mono, placed (a balance and a
/// muffle), then a reset, a start at a mark, and more: every call under `assert_no_alloc`.
fn play(stream: &mut MusicStream<Vec<u8>>, rate: u32, seconds: u32) -> usize {
    let width = if stream.rears() { 4 } else { 2 };
    let mut out = vec![0.0_f32; width * 4096];
    let sizes = [1_usize, 63, 64, 65, 256, 1000, 4096, 17];
    let total = (rate * seconds) as usize;
    assert_no_alloc(|| {
        let mut done = 0;
        let mut k = 0;
        while done < total {
            let n = sizes[k % sizes.len()].min(total - done);
            stream.render(&mut out[..width * n]);
            done += n;
            k += 1;
            if k == 40 {
                stream.set_mono(true);
            }
            if k == 80 {
                stream.set_mono(false);
                stream.set_pan(-0.6);
                stream.set_muffle(1200.0);
            }
            if k == 120 {
                stream.set_pan(0.0);
                stream.set_muffle(0.0);
            }
        }
        stream.reset();
        stream.render(&mut out);
        let joined = Mark {
            part: Part::First,
            frames: 9_000_000,
            rate: 1_000_000,
        };
        stream.reset_at(joined).expect("it joins");
        stream.render(&mut out);
        done
    })
}

#[test]
fn render_set_and_reset_allocate_nothing() {
    let packed = packed(&PlaybackLimits::DEFAULT);
    for rate in [8_000, 48_000, 192_000] {
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        // The pass is about 3.6 s: two passes, and the turn in the middle of a block.
        assert!(timed.looped());
        let mut stream = MusicStream::new(timed).expect("it plays");
        assert_eq!(play(&mut stream, rate, 8), (rate * 8) as usize);
    }
}

#[test]
fn a_held_stream_allocates_nothing() {
    let cost = PackedPiece::read(&packed(&PlaybackLimits::DEFAULT))
        .expect("it reads")
        .costs[0];
    let music = PlaybackLimits {
        budget: cost * 48,
        ..PlaybackLimits::DEFAULT
    };
    let timed = TimedScore::build(&packed(&music), 144_000, Quality::Auto).expect("it times");
    assert_eq!(timed.rate_divisor(), 3);
    let mut stream = MusicStream::new(timed).expect("it plays");
    play(&mut stream, 144_000, 8);
}

#[test]
fn a_stream_with_a_hall_allocates_nothing() {
    let hall = ascmearc_synth::Reverb {
        size: 2.5,
        decay: 2.2,
        damp: 5000.0,
        mix: 0.5,
        width: 1.0,
    };
    let music = PlaybackLimits {
        hall: Some(hall),
        ..PlaybackLimits::DEFAULT
    };
    for rate in [8_000, 48_000, 192_000] {
        let timed = TimedScore::build(&packed(&music), rate, Quality::Auto).expect("it times");
        let mut stream = MusicStream::new(timed).expect("it plays");
        assert!(stream.rears());
        assert_eq!(play(&mut stream, rate, 8), (rate * 8) as usize);
    }
    // And under a hold of 3.
    let cost = PackedPiece::read(&packed(&music)).expect("it reads").costs[0];
    let held = PlaybackLimits {
        budget: cost * 48,
        ..music
    };
    let timed = TimedScore::build(&packed(&held), 144_000, Quality::Auto).expect("it times");
    assert_eq!(timed.rate_divisor(), 3);
    let mut stream = MusicStream::new(timed).expect("it plays");
    play(&mut stream, 144_000, 8);
}

#[test]
fn a_stream_over_seams_allocates_nothing() {
    let packed = packed(&PlaybackLimits::DEFAULT);
    let end = PackedPiece::read(&packed).expect("it reads").tempo.end();
    // Out of the first into the second and round in it, a held voice tied where it can be.
    let seam = |from, into| Seam {
        from,
        leave: end,
        into,
        enter: end / 2,
        voices: vec![(0, 0), (1, 1)],
        tied: vec![0, 1],
        ease: 0.1,
        always: true,
    };
    let seams = [seam(0, 1), seam(1, 1)];
    let program = Program::join(&[&packed, &packed], &seams, 48_000, Quality::Auto).expect("joins");
    let mut stream =
        MusicStream::of(program, None, 72_000, ascmearc_synth::InTurn(1)).expect("it plays");
    let mut out = vec![0.0_f32; 2 * 4800];
    assert_no_alloc(|| {
        for k in 0..200 {
            stream.follow((k % 3 == 0).then_some(1));
            stream.render(&mut out);
        }
    });
    let now = stream.now().0;
    assert!(now.piece == 1 && now.pass > 5, "{now:?}");
}
