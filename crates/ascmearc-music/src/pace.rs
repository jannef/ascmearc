//! Whether a machine keeps up with a piece's networks ([`Pace`]), and with how many players it does.
//!
//! It is told how much sound is made ahead, and counts in the music's own samples: it knows no clock. Where
//! too little is ahead, long before a voice would stop, half of the players go, or three quarters where it
//! went fast, and again while that is not enough, until none is left and the stream says so ([`crate::MusicStream::overtaxed`]). After a good while
//! without trouble they come back, but only once: a machine that then falls behind again stays as it is. How
//! little is ahead at a stream's beginning, and right after a step, says nothing.

/// Seconds made ahead: with less a machine falls behind, and with so many it has got over a beginning.
const LITTLE: i64 = 1;
const ENOUGH: i64 = 2;
/// Seconds of music within which it must have got over it, and those within which a step must have helped.
const BEGINNING: i64 = 10;
const HELPS: i64 = 3;
/// Seconds of music within which what is ahead falls from enough to too little where a machine does less
/// than half of the work.
const FAST: i64 = 2;
/// Seconds of music without trouble before players come back.
const WHILE: i64 = 180;

#[derive(Clone, Debug)]
pub(crate) struct Pace {
    /// Samples a second.
    rate: i64,
    /// The players of the fullest voice, and how often they were halved.
    most: u16,
    halved: u32,
    /// Samples until too little ahead is trouble, for a beginning or a step.
    grace: i64,
    /// Samples since enough was ahead, and since the last trouble.
    falls: i64,
    well: i64,
    /// Players came back once.
    back: bool,
}

impl Pace {
    pub(crate) fn new(rate: u32, most: u16) -> Self {
        Self {
            rate: rate.into(),
            most,
            halved: 0,
            grace: BEGINNING * i64::from(rate),
            falls: i64::MAX / 2,
            well: 0,
            back: false,
        }
    }

    /// How many may play a voice at most; 0 where the machine cannot keep up with one.
    pub(crate) fn players(&self) -> u16 {
        self.most.checked_shr(self.halved).unwrap_or(0)
    }

    /// After a beginning: the stream was put elsewhere.
    pub(crate) fn begin(&mut self) {
        self.grace = BEGINNING * self.rate;
    }

    /// `frames` more were made, and of what sounds or comes soon at least so many are ahead (`None`:
    /// nothing does). Says whether other players are to go on.
    pub(crate) fn went(&mut self, frames: i64, ahead: Option<i64>) -> bool {
        self.grace -= frames;
        self.well += frames;
        let ahead = ahead.unwrap_or(i64::MAX);
        self.falls += frames;
        if ahead >= ENOUGH * self.rate {
            (self.grace, self.falls) = (0, 0);
        }
        let trouble = ahead < LITTLE * self.rate;
        if trouble {
            self.well = 0;
        }
        let halved = if trouble && self.players() > 0 {
            let steps = 1 + u32::from(self.falls <= FAST * self.rate);
            self.halved + if self.grace <= 0 { steps } else { 0 }
        } else if self.well >= WHILE * self.rate && !self.back && self.players() > 0 {
            self.halved.saturating_sub(1)
        } else {
            self.halved
        };
        let changed = halved != self.halved;
        if changed {
            self.back |= halved < self.halved;
            (self.halved, self.well, self.grace) = (halved, 0, HELPS * self.rate);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    const RATE: i64 = 100;

    /// The players after each second, so many tenths of a second being ahead in it.
    fn players(pace: &mut Pace, ahead: impl IntoIterator<Item = i64>) -> Vec<u16> {
        let second = |tenths: i64| {
            (0..10).for_each(|_| _ = pace.went(RATE / 10, Some(tenths * RATE / 10)));
            pace.players()
        };
        ahead.into_iter().map(second).collect()
    }

    fn pace() -> Pace {
        Pace::new(RATE as u32, 6)
    }

    /// A beginning has little ahead and is no trouble; one that never gets over it is.
    #[test]
    fn a_beginning_is_no_trouble() {
        let mut quick = pace();
        assert_eq!(players(&mut quick, [2, 4, 9, 15, 25, 40, 11]), [6; 7]);
        quick.begin();
        assert_eq!(players(&mut quick, [2, 4, 9]), [6; 3]);
        let slow = players(&mut pace(), [5; 32]);
        let steps = [vec![6; 9], vec![3; 3], vec![1; 3], vec![0; 17]].concat();
        assert_eq!(slow, steps);
    }

    /// Later it goes down at once, by two steps where the store falls fast, and not again before that had time
    /// to help.
    #[test]
    fn it_goes_down_before_anything_is_missed() {
        let mut slow = pace();
        assert_eq!(
            players(&mut slow, [30, 18, 15, 12, 9, 5, 5, 15]),
            [6, 6, 6, 6, 3, 3, 3, 3]
        );
        assert_eq!(players(&mut slow, [9]), [1]);
        assert!(!slow.went(1, None));
        let mut slower = pace();
        assert_eq!(
            players(&mut slower, [30, 14, 5, 5, 5, 5]),
            [6, 6, 1, 1, 1, 0]
        );
    }

    /// They come back after a good while, once.
    #[test]
    fn they_come_back_once() {
        let mut pace = pace();
        assert_eq!(players(&mut pace, [30, 15, 15, 5]), [6, 6, 6, 3]);
        let calm = players(&mut pace, [30; 200]);
        let back = calm.iter().position(|n| *n == 6);
        assert!(back.is_some_and(|at| (175..=181).contains(&at)), "{back:?}");
        assert_eq!(players(&mut pace, [30, 15, 15, 5]), [6, 6, 6, 3]);
        assert_eq!(players(&mut pace, [30; 1000]), [3; 1000]);
    }

    /// One who is at the end stays there.
    #[test]
    fn none_stays_none() {
        let mut pace = pace();
        players(&mut pace, [5; 32]);
        assert_eq!(players(&mut pace, [30; 1000]), [0; 1000]);
    }
}
