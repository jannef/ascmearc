//! The mixed reference tied to `render` (design §15.4): the engine's mixer, driven on one thread
//! with the stated numbers (the mix file's, every gain at 1 before the first block, no fade), a
//! stream of a piece in a slot. From the limiter's look-ahead on, its output is `render`'s
//! samples as numbers (not as bits: the limiter delays by its look-ahead, and a sum into an
//! empty bus turns a −0 into +0); and the stream, which ends, leaves its slot as ended. The
//! seam's `Stream` is wrapped here as `crates/ascmearc`'s maker will wrap it (M5): this crate
//! does not know the seam.

use crate::Quality;
use std::sync::Arc;

use ascmearc_engine::audio::{Command, Garbage, Left, Mixer, Supply};
use ascmearc_engine::frontend::{
    BUS_ALERTS, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC, BUS_WORLD, BUSES, Mark, MixParams,
    Stream,
};

use crate::render::render;
use crate::stream::MusicStream;
use crate::test_support::{ONE, THREE, packed};
use crate::timed::Timed;

/// A piece of two seconds with no loop: it ends.
const ABC: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nC E|G c|\n";

struct Music(MusicStream<Vec<u8>>);

impl Stream for Music {
    fn rears(&self) -> bool {
        self.0.rears()
    }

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

/// A file of `assets/data/sounds/`, as a table.
fn sounds(file: &str) -> toml::Table {
    let path = format!(
        "{}/../../assets/data/sounds/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.parse().unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The number `[table].key` of `file`.
fn number(file: &toml::Table, table: &str, key: &str) -> f64 {
    let value = &file[table][key];
    (value.as_float())
        .or_else(|| value.as_integer().map(|n| n as f64))
        .unwrap_or_else(|| panic!("[{table}].{key} is a number"))
}

/// `assets/data/sounds/mix.toml`'s numbers (and `limits.toml`'s cache), read from the files and
/// made as the client makes them (`crates/ascmearc/src/audio/mod.rs`, `mix_params`).
fn params() -> MixParams {
    let mix = sounds("mix.toml");
    let limits = sounds("limits.toml");
    let buses = [
        ("interface", BUS_INTERFACE),
        ("world", BUS_WORLD),
        ("combat", BUS_COMBAT),
        ("magic", BUS_MAGIC),
        ("alerts", BUS_ALERTS),
        ("music", BUS_MUSIC),
    ];
    let mut spares = [false; BUSES];
    for spare in mix["duck"]["spares"].as_array().expect("[duck].spares") {
        let name = spare.as_str().expect("a bus's name");
        let (_, bus) = (buses.iter().find(|(n, _)| *n == name)).expect("a bus");
        spares[usize::from(*bus)] = true;
    }
    let n = |table, key| number(&mix, table, key) as f32;
    // A level for the test to compare with, not a sample: the platform's last bits do not matter.
    #[allow(clippy::disallowed_methods)]
    let ceiling = 10_f64.powf(number(&mix, "limiter", "ceiling") / 20.0) as f32;
    MixParams {
        voices: number(&mix, "voices", "count") as u32,
        steal_fade: n("voices", "steal_fade"),
        smooth: n("levels", "smooth"),
        duck_attack: n("duck", "attack"),
        duck_release: n("duck", "release"),
        spares,
        limiter_ceiling: ceiling,
        limiter_lookahead: n("limiter", "lookahead"),
        limiter_release: n("limiter", "release"),
        wake: n("setup", "wake"),
        cache_mb: number(&limits, "limits", "cache_mb") as f32,
        resume_fade: n("music", "resume_fade"),
        music_kib: 0,
        ahead: ascmearc_engine::frontend::RenderAhead::OFF,
    }
}

#[test]
fn the_mixed_reference_is_render_delayed_by_the_look_ahead() {
    let packed = packed(ABC, ONE);
    for rate in THREE {
        let reference = render(&packed, (rate, Quality::Auto), &[512], 10 * u64::from(rate))
            .expect("it renders");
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
        let timed = Timed::build(&packed, rate, Quality::Auto).expect("it builds");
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
