//! Whether a machine keeps up with a piece's networks ([`Pace`]), and with how many players it does.
//!
//! It is told how much sound is made ahead, and counts in the music's own samples: it knows no clock. Where
//! too little is ahead, long before a voice would stop, half of the players go, and again while that is not
//! enough, until none is left and the stream says so ([`crate::MusicStream::overtaxed`]). After a good while
//! without trouble they come back, but only once: a machine that then falls behind again stays as it is. How
//! little is ahead at a stream's beginning, and right after a step, says nothing; only what is lost from there.

/// Seconds made ahead: with less a machine falls behind, and with so many it has got over a beginning.
const LITTLE: i64 = 1;
const ENOUGH: i64 = 2;
/// Seconds of music within which it must have got over it, and those within which a step must have helped.
const BEGINNING: i64 = 10;
const HELPS: i64 = 3;
/// What part of a second a machine loses in that time only if it falls behind fast.
const LOST: i64 = 2;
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
    /// With less ahead it is trouble until then too, once it is known.
    least: Option<i64>,
    /// Samples since the last trouble.
    well: i64,
    /// Players came back once.
    back: bool,
}

impl Pace {
    /// It begins with no more than `last` players, but one at least: so many the machine kept up with.
    pub(crate) fn new(rate: u32, most: u16, last: u16) -> Self {
        let mut pace = Self {
            rate: rate.into(),
            most,
            halved: 0,
            grace: BEGINNING * i64::from(rate),
            least: None,
            well: 0,
            back: false,
        };
        pace.follow(last);
        pace
    }

    /// Goes down to no more than `last` players, but one at least.
    pub(crate) fn follow(&mut self, last: u16) {
        let halved = (0..16).find(|by| self.most >> by <= last.max(1));
        self.halved = halved.unwrap_or(0);
    }

    /// How many may play a voice at most; 0 where the machine cannot keep up with one.
    pub(crate) fn players(&self) -> u16 {
        self.most.checked_shr(self.halved).unwrap_or(0)
    }

    /// After a beginning: the stream was put elsewhere.
    pub(crate) fn begin(&mut self) {
        (self.grace, self.least) = (BEGINNING * self.rate, None);
    }

    /// `frames` more were made, and of what sounds or comes soon at least so many are ahead (`None`:
    /// nothing does). Says whether other players are to go on.
    pub(crate) fn went(&mut self, frames: i64, ahead: Option<i64>) -> bool {
        self.grace -= frames;
        self.well += frames;
        let ahead = ahead.unwrap_or(i64::MAX);
        if ahead >= ENOUGH * self.rate {
            self.grace = 0;
        }
        let little = LITTLE * self.rate;
        let least = ahead.min(little) - self.rate / LOST;
        let trouble = match self.grace > 0 {
            true => ahead < *self.least.get_or_insert(least),
            false => ahead < little,
        };
        if ahead < little {
            self.well = 0;
        }
        let halved = if trouble && self.players() > 0 {
            self.halved + 1
        } else if self.well >= WHILE * self.rate && !self.back && self.players() > 0 {
            self.halved.saturating_sub(1)
        } else {
            self.halved
        };
        let changed = halved != self.halved;
        if changed {
            self.back |= halved < self.halved;
            (self.halved, self.well) = (halved, 0);
            (self.grace, self.least) = (HELPS * self.rate, Some(least));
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
        Pace::new(RATE as u32, 6, u16::MAX)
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

    /// Later it goes down at once, and not again before that had time to help, unless it falls on.
    #[test]
    fn it_goes_down_before_anything_is_missed() {
        let mut slow = pace();
        let ahead = [30, 18, 15, 12, 9, 6, 5, 15];
        assert_eq!(players(&mut slow, ahead), [6, 6, 6, 6, 3, 3, 3, 3]);
        assert_eq!(players(&mut slow, [9]), [1]);
        assert!(!slow.went(1, None));
        assert_eq!(players(&mut pace(), [30, 9, 3, 2, 2]), [6, 3, 1, 1, 1]);
        // And a beginning that loses what it had.
        assert_eq!(players(&mut pace(), [11, 8, 6, 4, 3]), [6, 6, 6, 3, 3]);
    }

    #[test]
    fn it_begins_where_the_last_one_ended() {
        let begins = |most, last| Pace::new(RATE as u32, most, last).players();
        assert_eq!([6, 3, 2, 1, 0].map(|last| begins(6, last)), [6, 3, 1, 1, 1]);
        assert_eq!([begins(2, 3), begins(1, 0)], [2, 1]);
    }

    /// They come back after a good while, once.
    #[test]
    fn they_come_back_once() {
        let mut pace = pace();
        assert_eq!(players(&mut pace, [30, 5]), [6, 3]);
        let calm = players(&mut pace, [30; 200]);
        let back = calm.iter().position(|n| *n == 6);
        assert!(back.is_some_and(|at| (175..=181).contains(&at)), "{back:?}");
        assert_eq!(players(&mut pace, [30, 5]), [6, 3]);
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
