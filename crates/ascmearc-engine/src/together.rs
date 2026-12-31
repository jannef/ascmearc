//! Several streams played as one: [`Together`]. A piece whose parts come from different places (a troupe's, each
//! sung where they stand) is a stream a part, all begun at the same beat; rendered in one slot they stay on it, to the
//! sample, as streams in slots of their own would not.

use crate::audio::{Mark, Stream};

/// Samples of the other parts made at a time: whole frames, of two samples or four.
const BLOCK: usize = 1024;

/// The parts, and whether each has more to come. They are one length and one width; the first one's place is theirs.
#[derive(Debug)]
pub struct Together<S>(Vec<(S, bool)>);

/// The control `control` of one part alone ([`Stream::set`]). A plain one, below 256, is every part's.
pub const fn of_part(part: u8, control: u16) -> u16 {
    (part as u16 + 1) << 8 | control
}

impl<S: Stream> Together<S> {
    /// The parts, in their order; `None` of none.
    pub fn new(parts: Vec<S>) -> Option<Self> {
        let parts: Vec<_> = parts.into_iter().map(|part| (part, true)).collect();
        (!parts.is_empty()).then_some(Self(parts))
    }

    fn parts(&mut self) -> impl Iterator<Item = &mut S> {
        self.0.iter_mut().map(|(part, _)| part)
    }
}

impl<S: Stream> Stream for Together<S> {
    fn rears(&self) -> bool {
        self.0[0].0.rears()
    }

    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        self.parts().all(|part| part.ready(frames, hurry))
    }

    fn late_work(&mut self) -> bool {
        self.parts().any(Stream::late_work)
    }

    fn news(&mut self) -> Option<String> {
        self.parts().find_map(Stream::news)
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        if let [(alone, _)] = &mut self.0[..] {
            return alone.render(out);
        }
        for out in out.chunks_mut(BLOCK) {
            let mut block = [0.0; BLOCK];
            let block = &mut block[..out.len()];
            out.fill(0.0);
            for (part, more) in self.0.iter_mut().filter(|(_, more)| *more) {
                *more = part.render(block);
                (out.iter_mut().zip(&*block)).for_each(|(out, part)| *out += part);
            }
        }
        self.0.iter().any(|&(_, more)| more)
    }

    fn set(&mut self, control: u16, value: f32) {
        match usize::from(control >> 8).checked_sub(1) {
            None => self.parts().for_each(|part| part.set(control, value)),
            Some(part) => {
                if let Some((part, _)) = self.0.get_mut(part) {
                    part.set(control & 0xff, value);
                }
            }
        }
    }

    fn mark(&self) -> Mark {
        self.0[0].0.mark()
    }
}

#[cfg(test)]
mod tests {
    use super::{Together, of_part};
    use crate::audio::{Mark, Stream};

    /// Sounds its level for so many samples.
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
            if control == 3 {
                self.0 = value;
            }
        }

        fn mark(&self) -> Mark {
            Mark([self.1 as u64, 0])
        }
    }

    #[test]
    fn the_parts_sound_at_once_each_under_its_own_controls_until_the_last_ends() {
        let mut two = Together::new(vec![Hum(1.0, 3000), Hum(0.25, 5000)]).expect("two");
        let render = |two: &mut Together<Hum>| {
            let mut out = vec![9.0; 2500];
            let more = two.render(&mut out);
            (out[0], out[2499], more)
        };
        assert_eq!(render(&mut two), (1.25, 1.25, true));
        two.set(of_part(1, 3), 0.5);
        assert_eq!(render(&mut two), (1.5, 0.5, false), "the first ended in it");
        two = Together::new(vec![Hum(1.0, 9000), Hum(0.25, 9000)]).expect("two");
        two.set(3, 2.0);
        assert_eq!(
            render(&mut two),
            (4.0, 4.0, true),
            "a plain control is everyone's"
        );
        two.set(of_part(7, 3), 1.0);
        assert_eq!(render(&mut two), (4.0, 4.0, true), "there is no part 7");
        assert!(Together::<Hum>::new(Vec::new()).is_none());
    }
}
