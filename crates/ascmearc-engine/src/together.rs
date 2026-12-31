//! Several streams played as one: [`Together`]. A piece whose parts come from different places (a troupe's, each
//! sung where they stand) is a stream a part, all begun at the same beat; rendered in one slot they stay on it, to the
//! sample, as streams in slots of their own would not.

use crate::audio::{Mark, Stream};

/// Samples of the parts made at a time: whole frames, of two samples or four.
const BLOCK: usize = 1024;

/// A part's control ([`of_part`]) that is its place in the mix, a gain from 0 to 1: `Together`'s own, which the part's
/// stream never hears of, whatever that makes of itself. Before the first frame it is there at once.
pub const LEVEL: u16 = 0xff;

/// A part's control: the seconds in which its later levels are gone to; 0, at once.
pub const GLIDE: u16 = 0xfe;

/// A part, and whether it has more to come.
#[derive(Debug)]
struct Part<S> {
    stream: S,
    more: bool,
    /// Its level now, the one it goes to, the frames until it is there, and the seconds a change takes.
    level: f32,
    to: f32,
    left: usize,
    glide: f32,
}

impl<S> Part<S> {
    /// The level a frame on.
    fn step(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.level = match self.left {
                0 => self.to,
                left => self.level + (self.to - self.level) / (left + 1) as f32,
            };
        }
        self.level
    }
}

/// The parts. They are one length and one width; the first one's place is theirs.
#[derive(Debug)]
pub struct Together<S> {
    parts: Vec<Part<S>>,
    /// Frames a second, and whether some were made.
    rate: u32,
    begun: bool,
}

/// The control `control` of one part alone ([`Stream::set`]). A plain one, below 256, is every part's.
pub const fn of_part(part: u8, control: u16) -> u16 {
    (part as u16 + 1) << 8 | control
}

impl<S: Stream> Together<S> {
    /// The parts, in their order, at `rate` frames a second; `None` of none.
    pub fn new(parts: Vec<S>, rate: u32) -> Option<Self> {
        let part = |stream| Part {
            stream,
            more: true,
            level: 1.0,
            to: 1.0,
            left: 0,
            glide: 0.0,
        };
        let parts: Vec<_> = parts.into_iter().map(part).collect();
        (!parts.is_empty()).then_some(Self {
            parts,
            rate,
            begun: false,
        })
    }

    fn streams(&mut self) -> impl Iterator<Item = &mut S> {
        self.parts.iter_mut().map(|part| &mut part.stream)
    }
}

impl<S: Stream> Stream for Together<S> {
    fn rears(&self) -> bool {
        self.parts[0].stream.rears()
    }

    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        self.streams().all(|part| part.ready(frames, hurry))
    }

    fn late_work(&mut self) -> bool {
        self.streams().any(Stream::late_work)
    }

    fn news(&mut self) -> Option<String> {
        self.streams().find_map(Stream::news)
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.begun = true;
        let wide = if self.rears() { 4 } else { 2 };
        for out in out.chunks_mut(BLOCK) {
            let mut block = [0.0; BLOCK];
            let block = &mut block[..out.len()];
            out.fill(0.0);
            for part in self.parts.iter_mut().filter(|part| part.more) {
                part.more = part.stream.render(block);
                for (out, block) in out.chunks_mut(wide).zip(block.chunks(wide)) {
                    let level = part.step();
                    (out.iter_mut().zip(block)).for_each(|(out, part)| *out += part * level);
                }
            }
        }
        self.parts.iter().any(|part| part.more)
    }

    fn set(&mut self, control: u16, value: f32) {
        let Some(part) = usize::from(control >> 8).checked_sub(1) else {
            return self.streams().for_each(|part| part.set(control, value));
        };
        let Some(part) = self.parts.get_mut(part) else {
            return;
        };
        match control & 0xff {
            GLIDE => part.glide = value,
            LEVEL => {
                part.to = value;
                part.left = ((part.glide * self.rate as f32) as usize).max(1);
                if !self.begun {
                    (part.level, part.left) = (value, 0);
                }
            }
            control => part.stream.set(control, value),
        }
    }

    fn mark(&self) -> Mark {
        self.parts[0].stream.mark()
    }
}

#[cfg(test)]
mod tests {
    use super::{GLIDE, LEVEL, Together, of_part};
    use crate::audio::{Mark, Stream};

    /// Sounds its loudness for so many samples.
    struct Hum(f32, usize);

    impl Stream for Hum {
        fn render(&mut self, out: &mut [f32]) -> bool {
            for sample in out {
                *sample = if self.1 > 0 { self.0 } else { 0.0 };
                self.1 = self.1.saturating_sub(1);
            }
            self.1 > 0
        }

        fn set(&mut self, control: u16, value: f32) {
            assert_eq!(control, 1);
            self.0 = value;
        }

        fn mark(&self) -> Mark {
            Mark([self.1 as u64, 0])
        }
    }

    fn two(first: usize, second: usize) -> Together<Hum> {
        Together::new(vec![Hum(1.0, first), Hum(0.25, second)], 1000).expect("two")
    }

    #[test]
    fn the_parts_sound_at_once_each_under_its_own_controls_until_the_last_ends() {
        let render = |two: &mut Together<Hum>| {
            let mut out = vec![9.0; 2500];
            let more = two.render(&mut out);
            (out[0], out[2499], more)
        };
        let mut some = two(3000, 5000);
        assert_eq!(render(&mut some), (1.25, 1.25, true));
        some.set(of_part(1, 1), 0.5);
        assert_eq!(
            render(&mut some),
            (1.5, 0.5, false),
            "the first ended in it"
        );
        let mut some = two(9000, 9000);
        some.set(1, 2.0);
        assert_eq!(
            render(&mut some),
            (4.0, 4.0, true),
            "a plain control is everyone's"
        );
        some.set(of_part(7, 1), 1.0);
        some.set(of_part(7, LEVEL), 0.0);
        assert_eq!(render(&mut some), (4.0, 4.0, true), "there is no part 7");
        assert!(Together::<Hum>::new(Vec::new(), 1000).is_none());
    }

    #[test]
    fn a_parts_level_is_there_at_once_before_the_first_frame_and_later_takes_its_glide() {
        let mut two = two(9000, 9000);
        two.set(of_part(0, GLIDE), 0.25);
        two.set(of_part(0, LEVEL), 0.0);
        let left = |two: &mut Together<Hum>, frames: usize| {
            let mut out = vec![9.0; 2 * frames];
            two.render(&mut out);
            assert!(out.chunks(2).all(|frame| frame[0] == frame[1]));
            out[2 * frames - 1]
        };
        assert_eq!(left(&mut two, 10), 0.25, "silent from the beginning");
        two.set(of_part(0, LEVEL), 1.0);
        let half = left(&mut two, 125);
        assert!((half - 0.75).abs() < 1e-3, "{half}");
        assert_eq!(left(&mut two, 125), 1.25);
        two.set(of_part(1, LEVEL), 0.0);
        assert_eq!(left(&mut two, 1), 1.0, "with no glide, at once");
    }
}
