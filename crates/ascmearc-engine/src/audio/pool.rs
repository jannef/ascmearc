//! The voice pool: a fixed number of places for sounding voices, and who gives way when a
//! newcomer finds none (docs/design/audio.md §6.1).
//!
//! [`decide`] is the whole rule, a pure function of plain numbers, so every output shares it:
//! the mixer here, and a browser's nodes later (which keeps the same bookkeeping by end
//! times). [`Pool`] is the mixer's storage around it, made once and never grown.
//!
//! **The rule.** A newcomer finds room unless its group already sounds `instances` times, or
//! the pool is at its limit. Then one voice gives way: among the group's voices in the first
//! case, among all in the second; of those the one with the lowest priority, of those the
//! quietest, of those the oldest. If the newcomer's priority is under that voice's (and so
//! under every candidate's) the newcomer is dropped instead. A voice that gives way fades
//! out, it is never cut; while it fades it is no longer counted, and it can not give way
//! twice.

use super::ramp::Ramp;

/// What the rule reads of a voice that sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounding {
    pub group: u32,
    pub priority: u8,
    /// How loud it was asked to be (linear).
    pub gain: f32,
    /// Its number in the order of arrival: the lower, the older.
    pub serial: u64,
}

/// What the rule reads of a voice that wants in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Newcomer {
    pub group: u32,
    /// The most voices of its group at once. None means it never plays.
    pub instances: u8,
    pub priority: u8,
}

/// What becomes of a newcomer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// There is room.
    Room,
    /// The voice with this name (the caller's, as it came with [`Sounding`]) gives way.
    GiveWay(usize),
    /// The newcomer does not play.
    Dropped,
}

/// The rule: what becomes of `newcomer` among the `sounding` voices (each with the caller's
/// name for it) in a pool of `limit`. Voices that are already giving way are not `sounding`.
pub fn decide<I>(sounding: I, limit: usize, newcomer: Newcomer) -> Verdict
where
    I: Iterator<Item = (usize, Sounding)> + Clone,
{
    if newcomer.instances == 0 || limit == 0 {
        return Verdict::Dropped;
    }
    let of_group = |(_, voice): &(usize, Sounding)| voice.group == newcomer.group;
    let weakest = |a: &(usize, Sounding), b: &(usize, Sounding)| {
        (a.1.priority.cmp(&b.1.priority))
            .then(a.1.gain.total_cmp(&b.1.gain))
            .then(a.1.serial.cmp(&b.1.serial))
            // Two voices of one serial are a caller's mistake; the name still settles it.
            .then(a.0.cmp(&b.0))
    };
    let candidate = if sounding.clone().filter(of_group).count() >= usize::from(newcomer.instances)
    {
        sounding.filter(of_group).min_by(weakest)
    } else if sounding.clone().count() >= limit {
        sounding.min_by(weakest)
    } else {
        return Verdict::Room;
    };
    match candidate {
        Some((_, voice)) if newcomer.priority < voice.priority => Verdict::Dropped,
        Some((name, _)) => Verdict::GiveWay(name),
        None => Verdict::Room,
    }
}

/// What every voice of a pool has, whatever it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub group: u32,
    pub priority: u8,
    pub gain: f32,
    /// The bus it sounds on.
    pub bus: u8,
    /// What its samples are multiplied by for the left and the right channel.
    pub left: f32,
    pub right: f32,
}

/// One voice of a pool: its head, the pool's own bookkeeping, and what it plays.
#[derive(Clone, Debug)]
pub struct Voice<B> {
    pub head: Head,
    pub body: B,
    serial: u64,
    /// 1 while it sounds; on its way to 0 once it gives way.
    fade: Ramp,
    leaving: bool,
}

impl<B> Voice<B> {
    /// Whether it is giving way (or was told to stop).
    pub fn leaving(&self) -> bool {
        self.leaving
    }

    /// Whether it has given way and faded to nothing: its place can be taken.
    pub fn gone(&self) -> bool {
        self.leaving && self.fade.steady()
    }

    /// Tells it to go, over `frames` frames. Told twice, it keeps the first fade.
    pub fn leave(&mut self, frames: u32) {
        if !self.leaving {
            self.leaving = true;
            self.fade.aim(0.0, frames);
        }
    }

    /// The next frame's fade: 1 while it sounds.
    pub fn fade(&mut self) -> f32 {
        self.fade.advance()
    }
}

/// A fixed pool of voices. It has twice the places of its ceiling: a voice that gives way
/// still needs its place while it fades, and the newcomer needs one now.
#[derive(Clone, Debug)]
pub struct Pool<B> {
    places: Box<[Option<Voice<B>>]>,
    limit: usize,
    serial: u64,
}

impl<B> Pool<B> {
    /// A pool that can ever sound `ceiling` voices at once; it sounds none until
    /// [`Pool::set_limit`].
    pub fn new(ceiling: usize) -> Pool<B> {
        Pool {
            places: (0..ceiling * 2).map(|_| None).collect(),
            limit: 0,
            serial: 0,
        }
    }

    /// How many voices may sound at once from now on: at most the ceiling. Voices over a
    /// lowered limit play on, and give way one by one as newcomers arrive.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.min(self.places.len() / 2);
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Every place, for the mixer's loop: it plays what is in each and empties a place whose
    /// voice has ended.
    pub fn places(&mut self) -> &mut [Option<Voice<B>>] {
        &mut self.places
    }

    /// The voices in it, fading ones too.
    pub fn voices(&self) -> impl Iterator<Item = &Voice<B>> {
        self.places.iter().flatten()
    }

    pub fn voices_mut(&mut self) -> impl Iterator<Item = &mut Voice<B>> {
        self.places.iter_mut().flatten()
    }

    /// Lets a voice in by the rule ([`decide`]). The voice that gives way starts a fade of
    /// `fade` frames. `None` if the newcomer is dropped: by the rule, or because every place
    /// is taken by voices still fading (more than a ceiling's worth gave way within one fade).
    pub fn admit(
        &mut self,
        head: Head,
        instances: u8,
        body: B,
        fade: u32,
    ) -> Option<&mut Voice<B>> {
        let free = self.places.iter().position(Option::is_none)?;
        let sounding = self.places.iter().enumerate().filter_map(|(name, place)| {
            let voice = place.as_ref().filter(|voice| !voice.leaving)?;
            Some((
                name,
                Sounding {
                    group: voice.head.group,
                    priority: voice.head.priority,
                    gain: voice.head.gain,
                    serial: voice.serial,
                },
            ))
        });
        let newcomer = Newcomer {
            group: head.group,
            instances,
            priority: head.priority,
        };
        match decide(sounding, self.limit, newcomer) {
            Verdict::Dropped => return None,
            Verdict::Room => {}
            Verdict::GiveWay(name) => {
                if let Some(voice) = &mut self.places[name] {
                    voice.leave(fade);
                }
            }
        }
        self.serial += 1;
        Some(self.places[free].insert(Voice {
            head,
            body,
            serial: self.serial,
            fade: Ramp::at(1.0),
            leaving: false,
        }))
    }
}
