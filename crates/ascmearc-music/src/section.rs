//! Several who sing or play one voice ([`players`]): so many of them are made by the networks, each a
//! performance of its own, and the rest are **copies**, the sound of one of those heard a little later
//! from another seat, its pitch wandering a little.

use alloc::vec::Vec;
use core::ops::Range;

use ascmearc_synth::section::share_db;
use libm::{floor, sin};

/// How far the outermost sit from their voice's pan.
const WIDE: f64 = 0.12;
/// The most copies of one player: more of the same sound would come too late to be of one attack.
const COPIES: u16 = 2;
/// Seconds that a copy is late: the first of the first player, more for each further one, and more for
/// each player.
const LATE: [f64; 3] = [0.0204, 0.0113, 0.00136];
/// Seconds by which a copy comes sooner and later, to and fro, and how many times a second: the first of
/// the first player, more for each further one, and more for each player.
const WANDER: f64 = 0.00227;
const TURNS: [f64; 3] = [0.3, 0.1, 0.023];
/// Seconds after which no copy sounds any more, once its player has ended.
const TAIL: f64 = 0.08;

/// One of those who sing or play a voice.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Player {
    /// Its number.
    pub number: u16,
    /// From the voice's pan.
    pub seat: f64,
    /// dB, so that all together are as loud as one.
    pub share: f64,
    pub copies: Vec<Copy>,
}

/// A player's sound, heard once more.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Copy {
    pub seat: f64,
    late: f64,
    turns: f64,
    begins: f64,
}

/// Those who play a voice written for `written`: at most `real` made by the networks, and the rest their
/// copies, as many as they may have.
pub(crate) fn players(written: u16, real: u16) -> impl Iterator<Item = Player> {
    let made = written.min(real).max(1);
    let copies = (written.max(1) - made).min(made * COPIES);
    let across = |k: u16, of: u16| WIDE * (2.0 * f64::from(k) / f64::from(of.max(2) - 1) - 1.0);
    (0..made).map(move |number| Player {
        number,
        seat: if made > 1 { across(number, made) } else { 0.0 },
        share: share_db(made + copies),
        copies: (0..COPIES)
            .filter(|round| round * made + number < copies)
            .map(|round| {
                let of = |[first, further, each]: [f64; 3]| {
                    first + further * f64::from(round) + each * f64::from(number)
                };
                Copy {
                    // Elsewhere in the section than the player it is made of.
                    seat: across((number + 3 * (round + 1)) % 7, 7),
                    late: of(LATE),
                    turns: of(TURNS),
                    begins: 0.618 * f64::from(number + made * round),
                }
            })
            .collect(),
    })
}

impl Player {
    /// Samples after its own end until the last of its copies has ended, at so many a second.
    pub(crate) fn tail(&self, rate: u32) -> i64 {
        match self.copies.is_empty() {
            true => 0,
            false => (TAIL * f64::from(rate)) as i64,
        }
    }
}

impl Copy {
    /// How many samples late it is, `at` samples after its breath's beginning.
    pub(crate) fn late(&self, at: i64, rate: u32) -> f64 {
        let rate = f64::from(rate);
        let turn = self.begins + self.turns * at as f64 / rate;
        (self.late + WANDER * sin(core::f64::consts::TAU * turn)) * rate
    }
}

/// What was heard of a player lately, at the stream's rate: where its copies find their sound.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// The stream's sample of the first.
    from: i64,
    samples: Vec<f32>,
}

impl Heard {
    /// Holds all that the copies need for `span`, taken from `sample`.
    pub(crate) fn hold(&mut self, span: &Range<i64>, rate: u32, sample: impl Fn(i64) -> f32) {
        let old = span.start - (TAIL * f64::from(rate)) as i64;
        let gone = usize::try_from(old - self.from).unwrap_or(0);
        if self.samples.is_empty() || gone >= self.samples.len() {
            (self.from, self.samples) = (old, Vec::new());
        } else if 2 * gone > self.samples.len() {
            self.samples.drain(..gone);
            self.from = old;
        }
        let next = self.from + self.samples.len() as i64;
        self.samples.extend((next..span.end).map(sample));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The sound at a moment between two samples.
    pub(crate) fn at(&self, moment: f64) -> f64 {
        let before = floor(moment);
        let place = before as i64 - self.from;
        let of = |k: i64| {
            let sample = usize::try_from(k).ok().and_then(|k| self.samples.get(k));
            f64::from(sample.copied().unwrap_or(0.0))
        };
        of(place) + (moment - before) * (of(place + 1) - of(place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As many as are written, up to two copies of each; all together as strong as one; nobody sits
    /// further out than the section, nor two in one seat.
    #[test]
    fn a_section_is_seated() {
        for (written, real, made, copies) in [
            (0, 3, 1, 0),
            (1, 3, 1, 0),
            (2, 3, 2, 0),
            (8, 3, 3, 5),
            (14, 2, 2, 4),
            (14, 6, 6, 8),
            (30, 6, 6, 12),
        ] {
            let all: Vec<Player> = players(written, real).collect();
            let heard: Vec<&Copy> = all.iter().flat_map(|player| &player.copies).collect();
            assert_eq!(
                (all.len(), heard.len()),
                (made, copies),
                "{written}, {real}"
            );
            let whole = all[0].share + 10.0 * libm::log10((made + copies) as f64);
            assert!(whole.abs() < 1e-9);
            let seats = all.iter().map(|player| player.seat);
            for seat in seats.chain(heard.iter().map(|copy| copy.seat)) {
                assert!(seat.abs() <= WIDE + 1e-9);
            }
            for (k, copy) in heard.iter().enumerate() {
                assert!(heard[..k].iter().all(|other| other.late != copy.late));
                for at in 0..480 {
                    let late = copy.late(at * 1000, 48_000) / 48_000.0;
                    assert!(late > 0.01 && late < TAIL, "{late}");
                }
            }
        }
    }

    /// A moment between two samples is between them, and what is held reaches back far enough,
    /// however the spans are cut.
    #[test]
    fn what_was_heard_lately_is_there() {
        for block in [1, 480, 7000] {
            let mut heard = Heard::default();
            for k in 0..20_000 / block {
                let span = 5000 + k * block..5000 + (k + 1) * block;
                heard.hold(&span, 48_000, |at| at as f32);
                for at in [span.start, span.end - 1] {
                    let late = at as f64 - 3000.25;
                    assert_eq!(heard.at(late), late);
                }
            }
            assert!(heard.samples.len() < 2 * (3840 + 7000) + 2);
        }
    }
}
