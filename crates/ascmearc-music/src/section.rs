//! Several who sing or play one voice ([`Section`]): so many of them are made by the networks, each a
//! performance of its own, and the rest are **copies**, the sound of one of those heard a little later
//! from another seat, its pitch wandering a little.

use alloc::vec::Vec;
use core::ops::Range;

use ascmearc_neural::curves::exp;
use ascmearc_neural::{Chance, Note};
use ascmearc_synth::section::share_db;
use libm::{floor, sin};

use crate::told::Told;

/// Seconds after which no copy sounds any more, once its player has ended: more than any is late.
pub const TAIL: f64 = 0.08;

/// How those who sing or play one voice together are made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// The most players that the networks make; the others are copies of these.
    pub players: u16,
    /// The most copies of one player.
    pub copies: u16,
    /// How far the outermost sit from their voice's pan.
    pub wide: f64,
    /// Seconds that the first copy is late, and the last; the others lie evenly between.
    pub late: [f64; 2],
    /// Seconds by which a copy comes sooner and later, to and fro.
    pub wander: f64,
    /// How many times a second it does: the first copy, and the last.
    pub turns: [f64; 2],
}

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
    wander: f64,
    turns: f64,
    begins: f64,
}

impl Section {
    /// Those who play a voice written for `written`: as many as may be are made by the networks, and
    /// the rest are their copies, as many as they may have. Each has a seat of its own.
    pub(crate) fn seated(self, written: u16) -> impl Iterator<Item = Player> {
        let made = written.min(self.players).max(1);
        let copies = (written.max(1) - made).min(made.saturating_mul(self.copies));
        let all = made + copies;
        // The players sit evenly among all, and the copies on the seats between, from the middle on.
        let own =
            move |number: u16| (2 * u32::from(number) + 1) * u32::from(all) / (2 * u32::from(made));
        let taken = move |seat: &u32| (0..made).any(|number| own(number) == *seat);
        let free: Vec<u32> = (0..u32::from(all)).filter(|seat| !taken(seat)).collect();
        let place = move |seat: u32| match all {
            1 => 0.0,
            _ => self.wide * (2.0 * f64::from(seat) / f64::from(all - 1) - 1.0),
        };
        (0..made).map(move |number| Player {
            number,
            seat: place(own(number)),
            share: share_db(all),
            copies: (number..copies)
                .step_by(usize::from(made))
                .map(|k| {
                    let along = f64::from(k) / f64::from(copies.max(2) - 1);
                    let of = |[first, last]: [f64; 2]| first + (last - first) * along;
                    Copy {
                        seat: place(free[usize::from((k + copies / 2) % copies)]),
                        late: of(self.late),
                        wander: self.wander,
                        turns: of(self.turns),
                        begins: 0.618 * f64::from(k),
                    }
                })
                .collect(),
        })
    }
}

/// What a player draws its chances from: the first has the breath's own, and the others share nothing
/// with it or with each other.
pub(crate) fn seed(breath: u64, number: u16) -> u64 {
    if number == 0 {
        return breath;
    }
    // SplitMix64's.
    let z = breath.wrapping_add(u64::from(number).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Moves each of a player's notes a little before or behind its time: by a lead over the others that comes
/// and goes within a second, `spread` seconds of it, and by `own` seconds that are that note's alone. Were all
/// of it each note's own, a fast passage would fall apart. No beginning moves by more than a quarter of its
/// note, nor of the one that ends there, so half of every note is left.
pub(crate) fn uneven(told: &mut [Told], [spread, own]: [f32; 2], seed: u64) {
    if (spread, own) == (0.0, 0.0) {
        return;
    }
    // Not the chance of its performance.
    let mut chance = Chance(!seed);
    let (mut lead, mut last) = (chance.normal(), f32::NEG_INFINITY);
    let mut ended = f32::NEG_INFINITY;
    for k in 0..told.len() {
        let Note { on, off, .. } = told[k].note;
        let keep = exp(last - on);
        lead = keep * lead + libm::sqrtf(1.0 - keep * keep) * chance.normal();
        // The one before is held until this one comes.
        let tied = k > 0 && (ended - on).abs() < 0.02;
        let shorter = if tied {
            (off - on).min(ended - last)
        } else {
            off - on
        };
        let room = shorter / 4.0;
        let by = spread * lead.clamp(-2.0, 2.0) + own * chance.normal().clamp(-2.0, 2.0);
        let at = on + by.clamp(-room, room);
        told[k].note.on = at;
        if tied {
            told[k - 1].note.off = at;
        }
        (last, ended) = (on, off);
    }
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
        (self.late + self.wander * sin(core::f64::consts::TAU * turn)) * rate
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
    use crate::chorus::tests::SECTION;
    use alloc::format;

    /// As many as are written, up to two copies of each; all together as strong as one; each on a seat
    /// of its own, none further out than the section, and none as late as another.
    #[test]
    fn a_section_is_seated() {
        for (written, players, made, copies) in [
            (0, 3, 1, 0),
            (1, 3, 1, 0),
            (2, 3, 2, 0),
            (8, 1, 1, 2),
            (8, 3, 3, 5),
            (14, 2, 2, 4),
            (14, 6, 6, 8),
            (30, 6, 6, 12),
        ] {
            let section = Section { players, ..SECTION };
            let all: Vec<Player> = section.seated(written).collect();
            let heard: Vec<&Copy> = all.iter().flat_map(|player| &player.copies).collect();
            let what = format!("{written}, {players}");
            assert_eq!((all.len(), heard.len()), (made, copies), "{what}");
            let whole = all[0].share + 10.0 * libm::log10((made + copies) as f64);
            assert!(whole.abs() < 1e-9);
            let mut seats: Vec<f64> = (all.iter().map(|player| player.seat))
                .chain(heard.iter().map(|copy| copy.seat))
                .collect();
            seats.sort_by(f64::total_cmp);
            assert!(seats.windows(2).all(|two| two[1] - two[0] > 1e-3), "{what}");
            assert!(seats.iter().all(|seat| seat.abs() <= SECTION.wide + 1e-9));
            for (k, copy) in heard.iter().enumerate() {
                let near = |other: &&Copy| (other.late - copy.late).abs() < 1e-3;
                assert!(!heard[..k].iter().any(near), "{what}");
                for at in 0..480 {
                    let late = copy.late(at * 1000, 48_000) / 48_000.0;
                    assert!(late > 0.01 && late < TAIL, "{late}");
                }
            }
        }
    }

    /// Over many players the notes lie as far off as is asked, those near each other nearly alike; one that
    /// ends where the next begins still does, a rest stays one, and none is moved by more than it has room.
    #[test]
    fn a_player_leads_and_lags() {
        let note = |on: f32, off: f32| Told {
            note: Note { on, off, key: 60.0 },
            loud: 0.0,
            vibrato: 1.0,
            tone: None,
        };
        // Two halves of a second, a rest, a grace note before a long one, and one 5 s later.
        let written =
            [(0.0, 0.5), (0.5, 1.0), (1.2, 1.26), (1.26, 2.0), (6.3, 8.0)].map(|(a, b)| note(a, b));
        let mut by = [[0.0_f32; 5]; 2000];
        for (seed, by) in by.iter_mut().enumerate() {
            let mut told = written;
            uneven(&mut told, [0.03, 0.005], seed as u64);
            assert_eq!(told[0].note.off, told[1].note.on);
            assert_eq!(told[2].note.off, told[3].note.on);
            assert_eq!((told[1].note.off, told[4].note.off), (1.0, 8.0));
            for (by, (told, written)) in by.iter_mut().zip(told.iter().zip(&written)) {
                *by = told.note.on - written.note.on;
            }
            assert!(by[2..4].iter().all(|by| by.abs() < 0.01501));
            assert!(by.iter().all(|by| by.abs() < 0.0701));
        }
        let of = |f: fn(&[f32; 5]) -> f32| by.iter().map(f).sum::<f32>() / 2000.0;
        let spread = libm::sqrtf(of(|by| by[0] * by[0]));
        assert!((0.027..0.032).contains(&spread), "{spread}");
        // e^-0.5 of the lead is left, and nothing after 5 s.
        let (near, far) = (of(|by| by[0] * by[1]), of(|by| by[0] * by[4]));
        let [near, far] = [near, far].map(|both| both / (spread * spread));
        assert!(
            (0.5..0.7).contains(&near) && far.abs() < 0.1,
            "{near} {far}"
        );
        let mut told = written;
        uneven(&mut told, [0.0; 2], 7);
        assert_eq!(told, written);
    }

    /// Players share no chance: over many breaths two of them are as often near each other as any two
    /// numbers are.
    #[test]
    fn players_draw_for_themselves() {
        let of = |breath: u64, number| (seed(breath, number) >> 32) as f64 / f64::from(1_u32 << 31);
        for (a, b) in [(0, 1), (0, 2), (1, 2), (4, 5)] {
            let near = |breath: &u64| {
                let breath = crate::chorus::tests::a_seed(*breath);
                (of(breath, a) - of(breath, b)).abs() < 0.2
            };
            // 0.19 of all, of two that are drawn from 0 to 2.
            let near = (0..20_000).filter(near).count();
            assert!((3500..4100).contains(&near), "{a}, {b}: {near}");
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
