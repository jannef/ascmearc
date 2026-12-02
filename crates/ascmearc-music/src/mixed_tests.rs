//! The mixed reference tied to `render` (design §15.4): the engine's mixer, driven on one thread
//! with the stated numbers (the mix file's, every gain at 1 before the first block, no fade), a
//! stream of a piece in a slot. From the limiter's look-ahead on, its output is `render`'s
//! samples as numbers (not as bits: the limiter delays by its look-ahead, and a sum into an
//! empty bus turns a −0 into +0); and the stream, which ends, leaves its slot as ended. The
//! seam's `Stream` is wrapped here as `crates/ascmearc`'s maker will wrap it (M5): this crate
//! does not know the seam.

use std::sync::Arc;

use ascmearc_engine::audio::{Command, Garbage, Left, Mixer, Supply};
use ascmearc_engine::frontend::{BUS_ALERTS, BUS_MUSIC, BUSES, Mark, MixParams, Stream};

use crate::render::render;
use crate::stream::MusicStream;
use crate::test_support::{ONE, THREE, packed};
use crate::timed::Timed;

/// A piece of two seconds with no loop: it ends.
const ABC: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nC E|G c|\n";

struct Music(MusicStream<Vec<u8>>);

impl Stream for Music {
    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        self.0.set(control, value);
    }

    fn mark(&self) -> Mark {
        Mark(self.0.mark().words())
    }
}

/// `assets/data/sounds/mix.toml`'s numbers, as the client makes them.
fn params() -> MixParams {
    let mut spares = [false; BUSES];
    spares[usize::from(BUS_ALERTS)] = true;
    MixParams {
        voices: 24,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        spares,
        // −1 dBFS.
        limiter_ceiling: 0.891_250_9,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
    }
}

#[test]
fn the_mixed_reference_is_render_delayed_by_the_look_ahead() {
    let packed = packed(ABC, ONE);
    for rate in THREE {
        let reference = render(&packed, rate, &[512], 10 * u64::from(rate)).expect("it renders");
        let frames = reference.len() / 2;
        let peak = reference.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
        assert!(peak > 0.05 && peak < params().limiter_ceiling, "{peak}");

        let mut mixer: Mixer<Arc<[f32]>, Box<dyn Stream>> = Mixer::new(rate, 2).expect("a mixer");
        // The levels before the numbers: with no smoothing time yet they are there at once.
        mixer.command(Command::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        });
        mixer.command(Command::Mix(params()));
        let timed = Timed::build(&packed, rate).expect("it builds");
        let stream: Box<dyn Stream> = Box::new(Music(MusicStream::new(timed).expect("a stream")));
        let start = Supply::Start {
            slot: 0,
            serial: 1,
            stream,
            bus: BUS_MUSIC,
            gain: 1.0,
            fade: 0.0,
        };
        assert!(mixer.supply(start).is_ok());

        let late = mixer.latency() as usize;
        let mut out = vec![0.0_f32; 2 * (frames + late + 1000)];
        // Blocks of other sizes than `render`'s: the stream's own property says they do not
        // matter.
        for block in out.chunks_mut(2 * 333) {
            mixer.process(block);
        }
        let mixed = &out[2 * late..2 * (late + frames)];
        let unequal = (mixed.iter().zip(&reference)).position(|(a, b)| a != b);
        assert_eq!(unequal, None, "{rate} Hz: sample {unequal:?}");
        assert!(out[2 * (late + frames)..].iter().all(|&x| x == 0.0));

        let mut back = Vec::new();
        mixer.garbage(|item| {
            back.push(item);
            Ok(())
        });
        let [
            Garbage::Stream {
                slot: 0,
                serial: 1,
                left: Left::Ended,
                ..
            },
        ] = back.as_slice()
        else {
            panic!("{rate} Hz: {back:?}");
        };
        assert_eq!(mixer.streams(), 0);
    }
}
