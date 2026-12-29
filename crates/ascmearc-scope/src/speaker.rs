//! The speaker: the game's own output ([`Output`]) with nothing in it but the [`Head`]. The mixer passes it on as it
//! is: every level at 1, and a limiter that holds back only what no device could play.

use crate::head::{Desk, Head};
use ascmearc_audio::device::Cpal;
use ascmearc_audio::{Line, Output};
use ascmearc_engine::{
    Audio, AudioParams, BUS_MUSIC, BUSES, Buffer, BufferMaker, Mark, MixParams, RenderAhead, Step,
    Stream, StreamCommand, StreamMaker,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The mixer's numbers for sound that is finished already. The streams are read on the audio thread itself.
pub fn untouched() -> MixParams {
    MixParams {
        voices: 0,
        steal_fade: 0.0,
        smooth: 0.0,
        duck_attack: 0.0,
        duck_release: 0.0,
        spares: [false; BUSES],
        limiter_ceiling: 1.0,
        limiter_lookahead: 0.0,
        limiter_release: 0.0,
        wake: 0.25,
        cache_mb: 0.0,
        resume_fade: 0.0,
        ahead: RenderAhead::OFF,
    }
}

fn levels() -> AudioParams {
    AudioParams {
        master: 1.0,
        buses: [1.0; BUSES],
        ..AudioParams::default()
    }
}

/// No sound effects.
struct Nothing;

impl BufferMaker for Nothing {
    fn load(&mut self, _: &[u8]) -> Result<u32, String> {
        Ok(0)
    }

    fn begin(&mut self, _: u32, _: u32) -> bool {
        false
    }

    fn step(&mut self) -> Step<Buffer> {
        Step::Failed("there is none".into())
    }
}

/// Makes the head, for each device that opens.
struct Maker {
    desk: Arc<Desk>,
    rate: u32,
}

impl StreamMaker for Maker {
    fn load(&mut self, _: u32, _: &[u8]) -> Result<(), String> {
        Ok(())
    }

    fn open(&mut self, rate: u32) {
        self.rate = rate;
    }

    fn build(&mut self, _: u32) -> Step<()> {
        Step::Done(())
    }

    fn play(&mut self, _: u32, _: Option<Mark>) -> Option<Box<dyn Stream>> {
        Some(Box::new(Head::new(Arc::clone(&self.desk), self.rate)))
    }

    fn forget(&mut self, _: u32) {}
}

pub struct Speaker {
    output: Output,
    /// Nanoseconds from a block's making to its hearing, as the device last said.
    delay: Arc<AtomicU64>,
    /// The output's last line.
    pub line: String,
}

impl Speaker {
    pub fn new(desk: Arc<Desk>) -> Result<Speaker, String> {
        let delay = Arc::<AtomicU64>::default();
        let maker = Maker { desk, rate: 0 };
        let system = Cpal::telling(Arc::clone(&delay));
        let mut output = Output::start(system, Box::new(Nothing), vec![(0, Box::new(maker))])?;
        let (slot, piece) = (0, 0);
        let audio = Audio {
            params: levels(),
            mix: Some(untouched()),
            streams: vec![
                StreamCommand::Load {
                    piece,
                    kind: 0,
                    bytes: Arc::from([]),
                },
                StreamCommand::Play {
                    slot,
                    piece,
                    bus: BUS_MUSIC,
                    gain: 1.0,
                    fade: 0.0,
                    at: None,
                },
            ],
            ..Audio::default()
        };
        output.frame(&audio, true);
        Ok(Speaker {
            output,
            delay,
            line: "no sound device yet".into(),
        })
    }

    /// The output's news, and the levels for a device that has just opened.
    pub fn tick(&mut self) {
        let line = &mut self.line;
        self.output.news(&mut Vec::new(), |news| match news {
            Line::Info(news) | Line::Error(news) => *line = news,
        });
        let audio = Audio {
            params: levels(),
            ..Audio::default()
        };
        self.output.frame(&audio, true);
    }

    /// Seconds from a block's making to its hearing.
    pub fn delay(&self) -> f64 {
        self.delay.load(Relaxed) as f64 * 1e-9
    }
}
