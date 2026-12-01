//! Ducking: a play that makes room for itself (docs/design/audio.md §6.3). From the frame it
//! starts, the other buses go down to its `duck` over the attack and come back over the
//! release.
//!
//! Each duck is a line down and a line up, a closed formula of the frames since it began, and
//! a bus is held at the lowest of the ducks that reach it. The lowest of lines that each move
//! without a jump moves without a jump, so ducks that overlap, in any number and order, never
//! click; and a formula of the frame's number is the same in any cut into blocks.

/// The most ducks at once. One more than that is not begun (its play still sounds): the mix is
/// held down by this many already.
pub const DUCKS: usize = 8;

/// One duck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    /// The bus of the play that asked for it: the one bus it leaves alone.
    pub bus: u8,
    /// The gain the others are held at, in `[0, 1)`.
    pub depth: f32,
    /// The frame it begins on.
    pub start: u64,
    /// Frames down, and frames back up: at least one each.
    pub attack: u32,
    pub release: u32,
}

impl Duck {
    /// The gain it asks for on `frame`: 1 on the frame it begins, `depth` at the attack's end,
    /// 1 again from the release's end on.
    pub fn level(&self, frame: u64) -> f32 {
        let Some(age) = frame.checked_sub(self.start) else {
            return 1.0;
        };
        let (attack, release) = (u64::from(self.attack), u64::from(self.release));
        let room = 1.0 - self.depth;
        if age < attack {
            1.0 - room * (age as f32 / attack as f32)
        } else if age < attack + release {
            self.depth + room * ((age - attack) as f32 / release as f32)
        } else {
            1.0
        }
    }

    fn over(&self, frame: u64) -> bool {
        frame >= self.start + u64::from(self.attack) + u64::from(self.release)
    }
}

/// The ducks that are running.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ducks {
    running: [Option<Duck>; DUCKS],
}

impl Ducks {
    /// Begins a duck, if it would duck anything and there is a place for it.
    pub fn begin(&mut self, duck: Duck) -> bool {
        if !(0.0..1.0).contains(&duck.depth) {
            return false;
        }
        let duck = Duck {
            attack: duck.attack.max(1),
            release: duck.release.max(1),
            ..duck
        };
        match self.running.iter_mut().find(|place| place.is_none()) {
            Some(place) => {
                *place = Some(duck);
                true
            }
            None => false,
        }
    }

    /// Whether no duck is running: every gain is 1.
    pub fn idle(&self) -> bool {
        self.running.iter().all(Option::is_none)
    }

    /// The gain ducking holds `bus` at on `frame`.
    pub fn gain(&self, bus: u8, frame: u64) -> f32 {
        self.running
            .iter()
            .flatten()
            .filter(|duck| duck.bus != bus)
            .fold(1.0, |gain, duck| gain.min(duck.level(frame)))
    }

    /// Forgets the ducks that are over by `frame`.
    pub fn retire(&mut self, frame: u64) {
        for place in &mut self.running {
            if place.is_some_and(|duck| duck.over(frame)) {
                *place = None;
            }
        }
    }
}
