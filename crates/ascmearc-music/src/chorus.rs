//! What networks sing and play of a piece, beside the synthesiser's voices: the [`Chorus`] of a
//! [`MusicStream`](crate::MusicStream).
//!
//! Each breath ([`crate::networks::Breath`]) is performed and then made, by [`crate::sing`], ahead of
//! its time, a little with every block: always the one whose sound is done the least far. What is not
//! done when its time comes is done at once: how the work falls is a matter of time alone, and the
//! samples are the same. So a chorus may have others make its breaths ([`Hands`]): then it only waits
//! for what is not there in time.
//!
//! **One that plays as it is heard waits for nothing**: from the first [`Chorus::ready`] on, until it is
//! put elsewhere, a breath whose sound does not come in time fades out before it ends ([`DOWN`]), and
//! comes in from where the music is ([`UP`]) once it is there, a long one without all that is over
//! ([`crate::sing::Take::skip`]). Such a one is worked on only when the
//! others want nothing, but for the [`Hands`]' work that lay there before it was late; without hands, only
//! where whoever plays the stream has time for it ([`Chorus::late_work`]).
//!
//! A performance is kept while there is room (`kept.rs`), so a loop's later passes, a stream begun
//! again, and another one of the piece perform nothing that was kept. A repeat that the score writes
//! out is other breaths, performed anew. Of the sound only what is to come is held, up to [`AHEAD`]
//! seconds of it, 0.7 MB, for each player that networks make; and of each breath on its way what [`crate::sing::Take`] says,
//! and a [`crate::sing::Studio`].

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::iter;
use core::ops::Range;
use core::sync::atomic::{AtomicU16, Ordering::Relaxed};
use core::time::Duration;

use ascmearc_neural::{HOP, RATE, Sign, Tone};
use ascmearc_synth::{Tables, pan_gains};

use crate::Error;
use crate::kept::{self, Kept};
use crate::making::{Hands, Making};
use crate::networks::{Breath, Networks, Swell};
use crate::pace::Pace;
use crate::packed::LEAD;
use crate::resample::Resampler;
use crate::section::{Copy, Heard, Player, Section, TAIL, seed, uneven};
use crate::sing::{AFTER, Artist, Line, Performance, Rehearsal, Take};
use crate::timed::TimedScore;
use crate::told::{Usual, loud, marks};

#[cfg(feature = "watched")]
#[path = "soundings.rs"]
pub mod soundings;

/// The artists of a program, by the names that its pieces have for them ([`Networks::names`]). Under one
/// name there may be several, for a voice of more than one player: the players take them in turn.
pub type Artists = BTreeMap<String, Vec<Artist>>;

/// Who sings and plays a piece, and with how much care. What was performed is kept for the streams of its
/// clones too, some 16 MB of it: one that goes on at a mark, or with fewer players or more, performs only
/// what is new. So a program makes one, and clones it for each stream. Where nothing is kept yet, a start
/// in the middle of a piece performs whole passages first, and takes far longer than one at its beginning.
#[derive(Clone, Debug)]
pub struct Cast {
    artists: Arc<Artists>,
    /// How those who share a voice are made.
    pub section: Section,
    /// Whether players go where the machine does not keep up ([`crate::MusicStream::ready`]), and come back.
    /// The next stream of these artists begins with as many as the last one ended with.
    pub yields: bool,
    /// So many players a voice the machine kept up with last.
    last: Arc<AtomicU16>,
    /// What these artists performed.
    kept: Kept,
    given: Arc<BTreeMap<u32, Given>>,
    #[cfg(feature = "watched")]
    watch: Option<Watch>,
    /// See [`Cast::told_sounds`].
    #[cfg(feature = "watched")]
    sounds: Option<Sounds>,
    #[cfg(feature = "watched")]
    pub(crate) off: crate::sing::Off,
}

/// A breath that its artist's limiter held down: more was asked of it than it can sing or play.
#[cfg(feature = "watched")]
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct HeldDown {
    /// Its artist's name.
    pub artist: String,
    /// Its voice: an index into the score's channels.
    pub channel: u16,
    /// When it begins, in seconds from the piece's first beat, whichever pass it is.
    pub at: f64,
    /// The dB over its artist's middle loudness that it was asked for where it is loudest.
    pub asked: f32,
    /// The most it was turned down, in dB.
    pub off: f32,
    /// The seconds it was turned down for.
    pub seconds: f32,
}

#[cfg(feature = "watched")]
impl core::fmt::Display for HeldDown {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{} is asked for {:+.1} dB over the middle at {:.1} s, and was turned down by up to {:.1} dB for {:.2} s",
            self.artist, self.asked, self.at, self.off, self.seconds
        )
    }
}

#[cfg(feature = "watched")]
#[derive(Clone)]
struct Watch(Arc<dyn Fn(HeldDown) + Send + Sync>);

#[cfg(feature = "watched")]
impl core::fmt::Debug for Watch {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Watch")
    }
}

/// What of a breath is given in place of what the artists work out: to hear what it makes of the voice, such as what
/// was measured on a recording. All else is as ever.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Given {
    /// How it is performed.
    pub performance: Option<Performance>,
    /// The sounds of its words, all of them in order, and when each begins and ends, in seconds from its beginning.
    pub said: Option<Vec<(Sign, [f32; 2])>>,
}

#[cfg(feature = "watched")]
#[derive(Clone)]
struct Sounds(Arc<dyn Fn(soundings::SoundingId, u64) + Send + Sync>);

#[cfg(feature = "watched")]
impl core::fmt::Debug for Sounds {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Sounds")
    }
}

impl Cast {
    /// A cast that has performed nothing yet.
    pub fn new(artists: Artists, section: Section) -> Self {
        Self {
            artists: Arc::new(artists),
            section,
            yields: false,
            last: Arc::new(AtomicU16::new(u16::MAX)),
            kept: Kept::default(),
            given: Arc::default(),
            #[cfg(feature = "watched")]
            watch: None,
            #[cfg(feature = "watched")]
            sounds: None,
            #[cfg(feature = "watched")]
            off: Default::default(),
        }
    }

    /// The cast with `tell` told of each breath that a limiter held down, once in a stream however many players it has,
    /// when all of its sound is made: by the thread that renders the stream.
    #[cfg(feature = "watched")]
    #[must_use]
    pub fn watched(mut self, tell: impl Fn(HeldDown) + Send + Sync + 'static) -> Self {
        self.watch = Some(Watch(Arc::new(tell)));
        self
    }

    /// The cast with what is given for some breaths, by their numbers ([`TimedScore::breath`]) and for all who
    /// sing them. A stream refuses one that nobody can sing so, or whose sounds are not the breath's.
    #[must_use]
    pub fn given(mut self, given: BTreeMap<u32, Given>) -> Self {
        self.given = Arc::new(given);
        self
    }

    /// What the first player of each breath of `timed` works out, by the breath's number, but for those that
    /// nobody can sing; what was [given](Cast::given) is left aside.
    pub fn performs<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
    ) -> Result<BTreeMap<u32, Given>, Error> {
        let Some(chorus) = Chorus::new(timed, self.clone().given(BTreeMap::new()), None)? else {
            return Ok(BTreeMap::new());
        };
        let performed = |index: u32| {
            let (artist, line) = chorus.first(timed, index)?;
            let mut rehearsal = Rehearsal::new(artist, &line)?;
            while rehearsal.go_on(artist) {}
            let said = line
                .said
                .iter()
                .map(|(said, _)| (said.sign, [said.from, said.to]));
            let given = Given {
                performance: Some(rehearsal.performance()?),
                said: Some(said.collect()),
            };
            Some((index, given))
        };
        Ok((0..timed.breaths()).filter_map(performed).collect())
    }

    /// Whether the last stream that [yields](Cast::yields) was [overtaxed](crate::MusicStream::overtaxed).
    pub fn gave_up(&self) -> bool {
        self.last.load(Relaxed) == 0
    }

    /// The next stream tries again, with one player a voice.
    pub fn try_again(&self) {
        self.last.store(1, Relaxed);
    }

    /// All that may be named.
    pub fn artists(&self) -> &Artists {
        &self.artists
    }
}

/// Which of `all` is player `number` in a breath whose highest key is `top`: its own turn, but for one who
/// had no lessons up there. That one takes its turn among those who had.
fn turn(all: &[Artist], number: u16, top: f64) -> usize {
    let own = usize::from(number) % all.len().max(1);
    let reaches = |artist: &Artist| f64::from(artist.highest) >= top;
    match all.get(own).is_some_and(reaches) {
        true => own,
        false => {
            let who = (0..all.len()).filter(|k| reaches(&all[*k]));
            who.cycle().nth(number.into()).unwrap_or(own)
        }
    }
}

/// Seconds before a breath sounds that its work may begin, and half its own length more, for the
/// performer has all of it to do before the first sample; and how far ahead its sound is made.
const AHEAD: i64 = 4;
/// Seconds more than it is asked for that a chorus makes ready before it begins: a breath that begins
/// soon after has not had the time before it that others have.
const SOON: i64 = 1;
/// Seconds that no breath lasts: an hour.
const LONGEST: i64 = 3600;
/// Seconds over which a breath that is late fades out, and comes in.
const DOWN: f64 = 0.02;
const UP: f64 = 0.2;
/// Seconds over which a player leaves who is one too many, and the dB by which the others come up in them.
const AWAY: f64 = 0.3;
const TURN: f64 = 3.0;
/// Pieces of work a second for each breath on its way. Each second of one has some 50, some 15 of
/// them before its first sample.
const PIECES: u64 = 130;
/// Samples from one place to the next where a breath's loudness and pan are worked out.
const GRID: usize = 64;

/// What a player is to make of a breath.
struct Asks {
    /// The artist's number among those of its name.
    which: usize,
    /// The artist's dB for it.
    gain: f64,
    line: Line,
    /// The stream's sample where it begins.
    at: i64,
}

/// A breath on its way.
#[derive(Debug)]
struct Coming {
    /// Its number among those of the stream.
    serial: u64,
    /// Its performance's.
    key: u64,
    breath: Breath,
    /// What the mix moves under it: looked for once, among all its lines.
    mixes: Vec<Swell>,
    /// The samples over which it steps from one note to the next.
    glide: i64,
    player: Player,
    /// Its artist's and its player's, in dB, and where that goes now that others have left.
    gain: f64,
    goal: f64,
    /// It fades out for good: its player goes.
    leaves: bool,
    /// Samples that its copies sound longer.
    tail: i64,
    heard: Heard,
    /// The stream's sample of its pass's first, and of its own.
    origin: i64,
    at: i64,
    /// Here unless others have it, or it is done.
    making: Option<Box<Making>>,
    done: bool,
    /// The place of its sound's first sample among the breath's own, in the resampler's steps.
    first: i64,
    sound: Vec<f32>,
    /// How strong it is at the next sample, and by how much more at each that follows: from 0 to 1, less
    /// than 1 only for one that is late, or was.
    share: f64,
    rises: f64,
    /// [`soundings::hashed`] of the sound that was made so far.
    #[cfg(feature = "watched")]
    hash: u64,
}

/// The networks' voices of a piece that is playing.
#[derive(Debug)]
pub(crate) struct Chorus {
    cast: Cast,
    networks: Networks,
    /// Its tones, made once: every breath shares them.
    tones: Vec<Arc<Tone>>,
    resampler: Resampler,
    /// The piece's samples a second.
    rate: u32,
    /// Samples made.
    position: u64,
    /// The breaths in the order in which their work begins: of the first pass, and of a later one.
    order: [Vec<u32>; 2],
    /// See [`room`].
    room: Vec<i64>,
    /// The dB of each voice's loudest note, by its channel.
    tops: BTreeMap<u16, f64>,
    /// The pass that is met now, whether it is a later one, and the next place in its order; and in that
    /// of the pass after it, whose first may begin its work before this one's last.
    origin: u64,
    carry: u128,
    later: bool,
    next: [usize; 2],
    coming: Vec<Coming>,
    /// Breaths begun.
    begun: u64,
    hands: Option<Box<dyn Hands>>,
    /// It waits for no breath.
    live: bool,
    /// Breaths that fell silent since [`Chorus::lost`] was asked.
    lost: u64,
    /// See [`Chorus::step`].
    step: Option<(u16, f64)>,
    /// Whether the machine keeps up, where players may go.
    pace: Option<Pace>,
    /// What the cast's last step was when this stream looked.
    last: u16,
    /// Work that is due where it has no hands but its own, in pieces times the rate.
    owed: u64,
    /// The breaths that were told of, by their voice and time.
    #[cfg(feature = "watched")]
    told: alloc::collections::BTreeSet<(u16, i64)>,
    /// See [`soundings::Soundings::unsung`]; only where that is asked for.
    #[cfg(feature = "watched")]
    unsung: Option<Vec<(i64, Breath)>>,
    /// The samples before the loop.
    #[cfg(feature = "watched")]
    lead: u64,
}

impl Chorus {
    /// The chorus of `timed` at its beginning, made by `hands` if there are any; `None` for a piece
    /// without networks. Refused where the piece names one that is not in the cast.
    pub(crate) fn new<B: AsRef<[u8]>>(
        timed: &TimedScore<B>,
        mut cast: Cast,
        hands: Option<Box<dyn Hands>>,
    ) -> Result<Option<Self>, Error> {
        if timed.breaths() == 0 {
            return Ok(None);
        }
        let networks = timed.networks()?;
        for name in &networks.names {
            let missing = || Error::invalid(alloc::format!("no network is named \"{name}\""));
            let all = cast.artists.get(name).filter(|all| !all.is_empty());
            if !all.ok_or_else(missing)?.iter().all(Artist::fits) {
                return Err(Error::invalid(alloc::format!(
                    "the numbers of \"{name}\" do not fit its networks"
                )));
            }
        }
        let order = |first: u32| {
            let mut order: Vec<u32> = (first..timed.breaths()).collect();
            order.sort_by_key(|k| timed.breath(*k).map(|breath| breath.at - lead(&breath)));
            order
        };
        let origins = timed.origins();
        let written = (0..timed.breaths()).filter_map(|k| timed.breath(k));
        let written = written.map(|breath| breath.players.max(1)).max();
        let most = cast.section.players.min(written.unwrap_or(1));
        let last = cast.last.load(Relaxed);
        let pace = cast.yields.then(|| Pace::new(timed.rate(), most, last));
        if let Some(pace) = &pace {
            cast.section.players = pace.players();
        }
        let chorus = Self {
            pace,
            last,
            room: room(timed),
            tops: tops(timed),
            order: [order(0), order(timed.breaths_body())],
            tones: tones(&networks),
            networks,
            cast,
            resampler: Resampler::new(RATE, timed.rate()),
            rate: timed.rate(),
            position: 0,
            later: false,
            origin: origins.origin,
            carry: origins.carry,
            next: [0; 2],
            coming: Vec::new(),
            begun: 0,
            hands,
            live: false,
            lost: 0,
            step: None,
            owed: 0,
            #[cfg(feature = "watched")]
            told: Default::default(),
            #[cfg(feature = "watched")]
            unsung: None,
            #[cfg(feature = "watched")]
            lead: origins.origin,
        };
        for (index, given) in chorus.cast.given.iter() {
            let first = chorus.first(timed, *index);
            let sung = first.is_some_and(|(artist, line)| {
                let own = line
                    .said
                    .iter()
                    .map(|(said, _)| (said.sign.ipa(), [said.from, said.to]));
                // Which r one is only the breath knows. Times that are none are not equal to themselves.
                let given_said = |said: &Vec<(Sign, _)>| {
                    let told = said.iter().map(|(sign, times)| (sign.ipa(), *times));
                    own.clone().eq(told)
                };
                let said = given.said.iter().all(given_said);
                // The game's own meet but for the last bit.
                let in_order = line.said.is_sorted_by(|a, b| a.0.to <= b.0.from + 1e-3)
                    && line.said.iter().all(|(said, _)| said.from <= said.to);
                let performed = (given.performance.iter())
                    .all(|performance| Take::new(artist, &line, performance).is_some());
                said && performed && (in_order || given.said.is_none())
            });
            if !sung {
                return Err(Error::invalid(alloc::format!(
                    "breath {index} cannot be sung as it was given"
                )));
            }
        }
        Ok(Some(chorus))
    }

    /// The first player of breath `index`, and what it is to sing.
    fn first<B: AsRef<[u8]>>(&self, timed: &TimedScore<B>, index: u32) -> Option<(&Artist, Line)> {
        let breath = timed.breath(index)?;
        let Asks { which, line, .. } = self.asks(timed, (0, index), &breath, 0)?;
        let name = self.networks.names.get(usize::from(breath.network))?;
        Some((self.cast.artists.get(name)?.get(which)?, line))
    }

    /// The samples by which the first breaths of the pass that begins at `origin` sound before the stream's first:
    /// a voice comes before its note. What of a pass is far enough in asks for none.
    pub(crate) fn opening<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        origin: u64,
        later: bool,
    ) -> u64 {
        let soon = self.samples(LEAD) - origin as i64;
        let all = self.order[usize::from(later)].iter();
        let all = all.filter_map(|&k| Some((k, timed.breath(k)?)));
        let first = all.take_while(|(_, breath)| breath.at - lead(breath) < soon);
        let begins = first.filter(|(_, breath)| breath.at < soon);
        let begins = begins.flat_map(|(k, breath)| {
            let given = self.cast.given.get(&k);
            let given = given.and_then(|given| given.performance.as_ref());
            let players = self.cast.section.seated(breath.players);
            players.filter_map(move |player| {
                let asks = self.asks(timed, (origin, k), &breath, player.number)?;
                let first = asks.line.first(given)?;
                let first = f64::from(first) * f64::from(self.rate);
                Some(asks.at + libm::floor(first) as i64)
            })
        });
        begins.min().map_or(0, |begins| (-begins).max(0) as u64)
    }

    /// Puts it to the stream's sample `position` in the pass that begins at `origin`, the first one or
    /// a later one. What was performed is kept.
    pub(crate) fn put(&mut self, (position, origin, carry): (u64, u64, u128), later: bool) {
        (self.position, self.origin, self.carry) = (position, origin, carry);
        (self.later, self.next) = (later, [0; 2]);
        self.recall();
        (self.owed, self.coming, self.live) = (0, Vec::new(), false);
        self.pace.iter_mut().for_each(Pace::begin);
    }

    /// Whether a breath sounds or is on its way.
    pub(crate) fn sounds(&self) -> bool {
        !self.coming.is_empty()
    }

    /// See [`crate::MusicStream::lost`].
    pub(crate) fn lost(&mut self) -> u64 {
        core::mem::take(&mut self.lost)
    }

    /// See [`crate::MusicStream::step`].
    pub(crate) fn step(&mut self) -> Option<(u16, f64)> {
        self.step.take()
    }

    /// See [`crate::MusicStream::ready`].
    pub(crate) fn ready<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        frames: usize,
        hurry: bool,
    ) -> bool {
        let to = self.position as i64 + frames as i64 + SOON * i64::from(timed.rate());
        self.live = true;
        self.meet(timed, to);
        self.take_back(Duration::ZERO);
        if hurry {
            // They are given out anew, each with its own time.
            self.recall();
            let soon = self.position as i64 + self.samples(DOWN);
            for coming in &mut self.coming {
                if !coming.covers(soon, &self.resampler) {
                    self.lost += u64::from(coming.share > 0.0);
                    coming.share = 0.0;
                }
            }
            return true;
        }
        // One breath is finished before the next, the shortest first, so that few are late in a hurry.
        // After those that sound soon, the first sound of each whose work should have begun before now: it
        // has less time than others have, and nobody knows how fast this machine is.
        let rate = i64::from(self.rate);
        let ahead = self.position as i64 + AHEAD * rate;
        let wants = |coming: &Coming, resampler: &Resampler| {
            let begun = coming.done || !coming.sound.is_empty();
            let after = match coming.covers(to, resampler) {
                false => 0,
                true if !begun && coming.at - lead(&coming.breath) < ahead => LONGEST * rate,
                true => return None,
            };
            Some(coming.breath.length as i64 + after)
        };
        self.give(wants);
        let next = self.coming.iter().enumerate();
        let next = next.filter_map(|(k, coming)| Some((wants(coming, &self.resampler)?, k)));
        let Some((_, k)) = next.min() else {
            // What hands have not begun on they get anew, each with its own time.
            self.recall();
            return true;
        };
        self.help(k, Duration::from_millis(1));
        false
    }

    /// See [`crate::MusicStream::late_work`].
    pub(crate) fn late_work(&mut self) -> bool {
        let late = self.next_late().filter(|_| self.hands.is_none());
        late.inspect(|k| self.work(*k)).is_some()
    }

    /// The late breath that is there soonest.
    fn next_late(&self) -> Option<usize> {
        let to = self.position as i64;
        let all = self.coming.iter().enumerate();
        let late = all.filter_map(|(k, coming)| Some((coming.spare(to, 0, &self.resampler)?, k)));
        late.filter(|late| late.0 < 0).max().map(|(_, k)| k)
    }

    /// Adds the next frames to `out`, two samples each; `mono` reads every pan as 0.
    pub(crate) fn add<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        out: &mut [f32],
        mono: bool,
    ) {
        let (from, frames) = (self.position as i64, out.len() / 2);
        let rate = f64::from(self.rate);
        let to = from + frames as i64;
        self.meet(timed, to);
        match self.live {
            true => self.take_back(Duration::ZERO),
            false => _ = self.catch_up(to),
        }
        self.work_ahead(frames, to);
        let (up, down, away) = (1.0 / (UP * rate), 1.0 / (DOWN * rate), 1.0 / (AWAY * rate));
        let (soon, past) = (to + self.samples(DOWN), self.samples(TAIL + 0.05));
        for coming in &mut self.coming {
            let there = !self.live || coming.covers(soon, &self.resampler);
            if there && !coming.leaves && coming.step(from, &self.resampler) < 0 {
                coming.share = 1.0;
            }
            self.lost +=
                u64::from(!there && !coming.leaves && coming.share > 0.0 && coming.rises >= 0.0);
            coming.rises = match there {
                false => -down,
                true if coming.leaves => -away,
                true => up,
            };
            let step = TURN * frames as f64 * away;
            coming.gain += (coming.goal - coming.gain).clamp(-step, step);
            coming.add(timed, &self.resampler, from..to, out, mono);
            coming.share = coming.share_at(to - from);
            // What its copies may still want stays.
            coming.forget(to - past, &self.resampler);
        }
        // One that is late may be over before it is done.
        let (live, rings) = (self.live, self.samples(AFTER));
        let late = |c: &Coming| {
            let over = c.at + c.breath.length as i64 + rings <= to;
            live && !c.done && over || c.leaves && c.share == 0.0
        };
        if self.coming.iter().any(late) {
            self.recall();
        }
        let resampler = &self.resampler;
        (self.coming).retain(|c| !(late(c) || c.done && c.ends(resampler) + c.tail <= to));
        self.position = to as u64;
        self.keep_up(frames as i64);
    }

    /// Seats those who play from now on, after so many frames more, by how the machine keeps up.
    fn keep_up(&mut self, frames: i64) {
        let now = self.position as i64;
        let left = (self.coming.iter()).filter(|coming| !coming.done && !coming.leaves);
        let ahead = left.map(|coming| coming.ends(&self.resampler) - now).min();
        let Some(pace) = self.pace.as_mut().filter(|_| self.live) else {
            return;
        };
        // What another stream of the cast found too many is too many for both.
        let last = self.cast.last.load(Relaxed);
        let fewer = last != self.last && last < pace.players() && pace.players() > 1;
        self.last = last;
        if fewer {
            pace.follow(last);
            let players = pace.players();
            return self.seat(players);
        }
        if pace.went(frames, ahead) {
            let players = pace.players();
            self.cast.last.store(players, Relaxed);
            self.last = players;
            let ahead = ahead.map_or(f64::INFINITY, |ahead| ahead as f64);
            self.step = Some((players, ahead / f64::from(self.rate)));
            self.seat(players.max(1));
        }
    }

    /// Whether the machine does not even keep up with one player a voice.
    pub(crate) fn overtaxed(&self) -> bool {
        self.pace.as_ref().is_some_and(|pace| pace.players() == 0)
    }

    /// So many players a voice from now on. Of the breaths that sound some players fade out, and the others
    /// come up to what all were. Of those to come whoever stays has what was done; one more plays from the
    /// next breath that is met.
    fn seat(&mut self, players: u16) {
        let fewer = players < self.cast.section.players;
        self.cast.section.players = players;
        if !fewer {
            return;
        }
        self.recall();
        // A breath's first sound is before its beginning.
        let soon = self.position as i64 + self.samples(0.5);
        let goes = |c: &Coming| c.player.number >= players;
        let sounds = |c: &Coming| c.origin + c.breath.at <= soon;
        // How many are heard of each breath, and how many of them stay.
        let mut heard: BTreeMap<(i64, u64), [f64; 2]> = BTreeMap::new();
        for coming in self.coming.iter().filter(|c| sounds(c) && !c.leaves) {
            let [all, stay] = heard.entry(coming.whose()).or_default();
            let own = 1.0 + coming.player.copies.len() as f64;
            *all += own;
            *stay += if goes(coming) { 0.0 } else { own };
        }
        self.coming.retain(|coming| sounds(coming) || !goes(coming));
        for coming in &mut self.coming {
            if goes(coming) {
                coming.leaves = true;
            } else if sounds(coming) {
                let [all, stay] = heard.get(&coming.whose()).copied().unwrap_or([1.0; 2]);
                coming.goal += 10.0 * libm::log10(all / stay);
            } else {
                let mut seated = self.cast.section.seated(coming.breath.players);
                if let Some(player) = seated.nth(coming.player.number.into()) {
                    coming.goal += player.share - coming.player.share;
                    coming.gain = coming.goal;
                    coming.tail = player.tail(self.rate);
                    coming.player = player;
                }
            }
        }
    }

    fn samples(&self, seconds: f64) -> i64 {
        (seconds * f64::from(self.rate)) as i64
    }

    /// Has all done that is needed up to the stream's sample `to`, however long it takes, and says how
    /// often it had to go on for that.
    fn catch_up(&mut self, to: i64) -> usize {
        let mut late = 0;
        let ahead = AHEAD * i64::from(self.rate);
        for k in 0..self.coming.len() {
            loop {
                self.take_back(Duration::ZERO);
                self.give(|coming, resampler| coming.spare(to, ahead, resampler));
                if self.coming[k].covers(to, &self.resampler) {
                    break;
                }
                late += 1;
                self.help(k, Duration::MAX);
            }
        }
        late
    }

    /// Does one piece of work on breath `k` if nobody else has begun on it, or waits so long at most for
    /// one that is out.
    fn help(&mut self, k: usize, wait: Duration) {
        let coming = &mut self.coming[k];
        if let (None, Some(hands)) = (&coming.making, &mut self.hands) {
            coming.making = hands.recall(coming.serial);
        }
        match coming.making {
            Some(_) => self.work(k),
            None => self.take_back(wait),
        }
    }

    /// Does the work that is due after so many frames more, up to the stream's sample `to`, or gives it
    /// to others.
    fn work_ahead(&mut self, frames: usize, to: i64) {
        let ahead = AHEAD * i64::from(self.rate);
        // Those that are late come after the others, the one that is there soonest first.
        let last = LONGEST * i64::from(self.rate);
        let spare = |coming: &Coming, resampler: &Resampler| coming.spare(to, ahead, resampler);
        if self.hands.is_some() {
            return self.give(|coming, resampler| {
                let spare = spare(coming, resampler)?;
                Some(if spare < 0 { last - spare } else { spare })
            });
        }
        let spare = |coming: &Coming, resampler: &Resampler| {
            spare(coming, resampler).filter(|spare| *spare >= 0)
        };
        let rate = u64::from(self.rate);
        self.owed += frames as u64 * PIECES * self.coming.len() as u64;
        while self.owed >= rate {
            self.owed -= rate;
            let all = self.coming.iter().enumerate();
            let open = all.filter_map(|(k, coming)| Some((spare(coming, &self.resampler)?, k)));
            let Some((_, k)) = open.min() else {
                self.owed = 0;
                break;
            };
            self.work(k);
        }
    }

    /// Gives every breath that is here and wants work to those who help, if any do: in so many samples, as
    /// `wants` says.
    fn give(&mut self, wants: impl Fn(&Coming, &Resampler) -> Option<i64>) {
        let Some(hands) = &mut self.hands else {
            return;
        };
        let now = self.live.then_some(self.position);
        for coming in &mut self.coming {
            let Some(spare) = wants(coming, &self.resampler) else {
                continue;
            };
            if let Some(mut making) = coming.making.take() {
                making.now = now.map(|now| coming.reached(now, self.rate));
                let spare = spare * 1_000_000 / i64::from(self.rate);
                hands.give(coming.serial, spare, making);
            }
        }
    }

    /// Takes back every breath that nobody has begun on.
    fn recall(&mut self) {
        let Some(hands) = &mut self.hands else {
            return;
        };
        for coming in &mut self.coming {
            if coming.making.is_none() && !coming.done {
                coming.making = hands.recall(coming.serial);
            }
        }
    }

    /// Takes back the breaths that others are done with for now, and waits so long at most for the
    /// first.
    fn take_back(&mut self, mut wait: Duration) {
        while let Some((serial, making)) = self.hands.as_mut().and_then(|h| h.back(wait)) {
            wait = Duration::ZERO;
            // One from before the stream was put elsewhere is nobody's.
            if let Some(k) = self.coming.iter().position(|c| c.serial == serial) {
                self.take_in(k, making);
            }
        }
    }

    /// Takes in the breaths whose work begins before the stream's sample `to`.
    fn meet<B: AsRef<[u8]>>(&mut self, timed: &TimedScore<B>, to: i64) {
        let until = to + AHEAD * i64::from(timed.rate());
        let looped = timed.looped() && !self.order[1].is_empty();
        loop {
            let (origin, carry) = timed.origins().turn(self.origin, self.carry);
            let next = |later: bool, k: usize, origin: u64| {
                let index = *self.order[usize::from(later)].get(k)?;
                let breath = timed.breath(index)?;
                Some((origin as i64 + breath.at - lead(&breath), index, breath))
            };
            let this = next(self.later, self.next[0], self.origin);
            let after = looped.then(|| next(true, self.next[1], origin)).flatten();
            if this.is_none() && looped {
                (self.origin, self.carry) = (origin, carry);
                (self.later, self.next) = (true, [self.next[1], 0]);
                continue;
            }
            // In the order of their work, however many samples are asked for at once.
            let begins =
                |next: &Option<(i64, u32, Breath)>| next.as_ref().map_or(i64::MAX, |n| n.0);
            let turned = begins(&after) < begins(&this);
            let Some((begins, index, breath)) = (if turned { after } else { this }) else {
                return;
            };
            if begins >= until {
                return;
            }
            self.next[usize::from(turned)] += 1;
            if timed.mutes(breath.channel) {
                continue;
            }
            let origin = if turned { origin } else { self.origin };
            for player in self.cast.section.seated(breath.players) {
                let coming = self.begin(timed, (origin, index), &breath, player);
                #[cfg(feature = "watched")]
                if let (None, Some(unsung)) = (&coming, &mut self.unsung) {
                    unsung.push((origin as i64 + breath.at, breath.clone()));
                }
                self.coming.extend(coming);
            }
        }
    }

    /// What player `number` is to make of a breath in the pass that begins at `origin`; `None` where nobody is
    /// there for it.
    fn asks<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        (origin, index): (u64, u32),
        breath: &Breath,
        number: u16,
    ) -> Option<Asks> {
        let name = self.networks.names.get(usize::from(breath.network))?;
        let all = self.cast.artists.get(name)?;
        let keys = timed.written(breath).map(|note| note.key);
        let which = turn(all, number, keys.fold(0.0, f64::max));
        let artist = all.get(which)?;
        let top = self.tops.get(&breath.channel);
        let zero = Usual {
            loud: (artist.full.zip(top)).map_or(artist.zero.loud, |(full, top)| top - full),
            ..artist.zero
        };
        let seed = seed(breath.seed, number);
        let line = line(
            timed,
            (&self.networks, &self.tones),
            breath,
            (artist, zero),
            seed,
            (self.cast.given.get(&index)).and_then(|given| given.said.as_deref()),
        );
        let moved = moved(
            line.seed,
            artist.apart * f64::from(self.rate),
            self.room[index as usize],
        );
        Some(Asks {
            which,
            gain: artist.gain + (zero.loud - artist.zero.loud),
            line,
            at: origin as i64 + breath.at + moved,
        })
    }

    /// A player's breath in the pass that begins at `origin`; `None` for one that cannot be sung, or is over where the stream begins in the
    /// middle.
    fn begin<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        (origin, index): (u64, u32),
        breath: &Breath,
        player: Player,
    ) -> Option<Coming> {
        let asks = self.asks(timed, (origin, index), breath, player.number)?;
        let Asks {
            which,
            gain,
            line,
            at,
        } = asks;
        if at + breath.length as i64 <= self.position as i64 {
            return None;
        }
        let gain = gain + player.share;
        let who = (
            &**self.networks.names.get(usize::from(breath.network))?,
            which,
        );
        let key = kept::key(&line, who);
        let given = Arc::clone(&self.cast.given);
        let given = (given.get(&index)).and_then(|given| given.performance.as_ref());
        // Whoever waits for it does so from there on, before it is performed.
        let first = line.first(given)?;
        let kept = match given {
            Some(_) => None,
            None => self.cast.kept.find(key),
        };
        let performed = given.or(kept.as_deref());
        let making = Making::new(&self.cast.artists, who, line, performed)?;
        #[cfg(feature = "watched")]
        let making = making.without(self.cast.off);
        self.begun += 1;
        Some(Coming {
            serial: self.begun,
            key,
            breath: breath.clone(),
            mixes: timed.mixes(breath).collect(),
            glide: self.samples(DOWN),
            gain,
            goal: gain,
            leaves: false,
            tail: player.tail(self.rate),
            player,
            heard: Heard::default(),
            origin: origin as i64,
            at,
            first: self.resampler.steps(f64::from(first)),
            making: Some(Box::new(making)),
            done: false,
            sound: Vec::new(),
            share: 1.0,
            rises: 0.0,
            #[cfg(feature = "watched")]
            hash: soundings::UNHEARD,
        })
    }

    /// Does one piece of work on a breath that is here.
    fn work(&mut self, k: usize) {
        let now = self.live.then_some(self.position);
        if let Some(mut making) = self.coming[k].making.take() {
            making.now = now.map(|now| self.coming[k].reached(now, self.rate));
            making.go_on();
            self.take_in(k, making);
        }
    }

    /// Takes in what was done on a breath.
    fn take_in(&mut self, k: usize, mut making: Box<Making>) {
        let coming = &mut self.coming[k];
        if core::mem::take(&mut making.skipped) {
            coming.sound.clear();
            if let Some(first) = making.first {
                coming.first = self.resampler.steps(f64::from(first));
            }
        }
        #[cfg(feature = "watched")]
        if self.cast.sounds.is_some() {
            coming.hash = soundings::hashed(coming.hash, &making.sound);
        }
        coming.sound.append(&mut making.sound);
        if let Some(performance) = making.performance.take() {
            self.cast.kept.keep(coming.key, performance);
        }
        coming.done = making.done();
        #[cfg(feature = "watched")]
        if let Some(Sounds(tell)) = self.cast.sounds.as_ref().filter(|_| coming.done) {
            tell(coming.id(), coming.hash);
        }
        #[cfg(feature = "watched")]
        if let (Some(held), Some(Watch(tell))) = (making.held.take(), &self.cast.watch)
            && (self.told).insert((coming.breath.channel, coming.breath.at))
        {
            let line = making.line();
            let over = line.course.iter().map(|[_, db]| *db);
            let told = line.dynamics.iter().copied().reduce(f32::max);
            tell(HeldDown {
                artist: making.artist().0,
                channel: coming.breath.channel,
                at: (coming.breath.at + self.lead as i64) as f64 / f64::from(self.rate),
                asked: line.loud + told.unwrap_or(0.0) + over.fold(0.0, f32::max),
                off: held.off,
                seconds: held.samples as f32 / RATE as f32,
            });
        }
        coming.making = (!coming.done).then_some(making);
    }
}

/// How far each breath may be moved, in samples: a quarter of the voice's rest on either side. What a
/// breath of the lead has before the loop, or one of the body before its turn, is a rest too.
fn room<B: AsRef<[u8]>>(timed: &TimedScore<B>) -> Vec<i64> {
    let (origin, body) = (timed.origins().origin as i64, timed.breaths_body());
    let end = match timed.looped() {
        true => timed.loop_length() as i64,
        false => i64::MAX,
    };
    let mut most: Vec<i64> = Vec::new();
    for (part, from, to) in [(0..body, -origin, 0), (body..timed.breaths(), 0, end)] {
        // The last one so far of each line of a voice, with its end.
        let mut lines: BTreeMap<u16, Vec<(usize, i64)>> = BTreeMap::new();
        for breath in part.filter_map(|k| timed.breath(k)) {
            let voice = lines.entry(breath.channel).or_default();
            // It goes on where the latest has ended; beside all that still sound it is a line more.
            let ended = voice.iter_mut().filter(|(_, ends)| *ends <= breath.at);
            let before = ended.max_by_key(|(_, ends)| *ends);
            let rest = breath.at - before.as_ref().map_or(from, |(_, ends)| *ends);
            let own = (most.len(), breath.at + breath.length as i64);
            match before {
                Some(before) => {
                    most[before.0] = most[before.0].min(rest);
                    *before = own;
                }
                None => voice.push(own),
            }
            most.push(rest);
        }
        for (k, ends) in lines.into_values().flatten() {
            most[k] = most[k].min(to - ends);
        }
    }
    most.into_iter().map(|most| most.max(0) / 4).collect()
}

/// The dB of each voice's loudest note.
fn tops<B: AsRef<[u8]>>(timed: &TimedScore<B>) -> BTreeMap<u16, f64> {
    let mut tops = BTreeMap::new();
    for breath in (0..timed.breaths()).filter_map(|k| timed.breath(k)) {
        let top = tops.entry(breath.channel).or_insert(f64::NEG_INFINITY);
        *top = timed
            .written(&breath)
            .fold(*top, |top, note| top.max(note.gain));
    }
    tops
}

/// How many samples a breath sounds after its time, or before it, all of it as one: by its own chance up
/// to `apart`, and no more than it has room.
fn moved(seed: u64, apart: f64, room: i64) -> i64 {
    // From -1 to 1.
    let chance = (seed >> 32) as f64 / f64::from(1_u32 << 31) - 1.0;
    ((chance * apart) as i64).clamp(-room, room)
}

/// Samples more than [`AHEAD`] before a breath that its work begins.
fn lead(breath: &Breath) -> i64 {
    breath.length as i64 / 2
}

/// The tones of the piece as its players have them, in the order of [`Networks::tones`].
fn tones(networks: &Networks) -> Vec<Arc<Tone>> {
    (networks.tones.iter())
        .map(|bells| Arc::new(Tone::new(bells.iter().map(|b| [b.freq, b.gain, b.q]))))
        .collect()
}

/// What `artist` sings in a breath, counting its loudness from `zero`; `tones` are the piece's.
fn line<B: AsRef<[u8]>>(
    timed: &TimedScore<B>,
    (networks, tones): (&Networks, &[Arc<Tone>]),
    breath: &Breath,
    (artist, zero): (&Artist, Usual),
    seed: u64,
    said: Option<&[(Sign, [f32; 2])]>,
) -> Line {
    // Who has no mouth plays the notes alone.
    let mut words = (artist.mouth.as_ref())
        .map(|mouth| timed.words(networks, &mouth.speech, breath))
        .unwrap_or_default();
    // Only where they are the same sounds: then what comes out has those times ([`Chorus::new`]).
    let same = |given: &&[(Sign, [f32; 2])]| {
        let own = words.said.iter().map(|said| said.sign.ipa());
        own.eq(given.iter().map(|(sign, _)| sign.ipa()))
    };
    if let Some(given) = said.filter(same) {
        for (said, (_, [from, to])) in words.said.iter_mut().zip(given) {
            (said.from, said.to) = (*from, *to);
        }
    }
    let mut told = timed.told(networks, &words, breath, zero);
    if artist.mouth.is_none() {
        uneven(&mut told, artist.uneven, seed);
    }
    let width = artist.performer.shape().manner;
    let manner = |marks: &[f32]| -> Vec<f32> {
        let all = artist.manner.iter().chain(marks);
        all.take(width).copied().collect()
    };
    let (dynamics, manner, loud, [course, back]) = match &artist.dynamics {
        Some(dynamics) => {
            let (each, marks) = dynamics.told(&told, zero);
            let manner = marks.iter().flat_map(|marks| manner(marks)).collect();
            (
                each,
                manner,
                0.0,
                timed.real(breath, &told, (dynamics, zero)),
            )
        }
        None => {
            let marks = marks(&told, zero.swing);
            let manner = marks.iter().flat_map(|marks| manner(marks)).collect();
            let course = timed.course(breath, &told, zero);
            (Vec::new(), manner, loud(&told), [course, Vec::new()])
        }
    };
    let whole = (breath.length as f64 / f64::from(timed.rate())) as f32;
    let end = words.end().unwrap_or(whole);
    // Up to so long after its end.
    let frames = ((f64::from(end) + AFTER) * f64::from(RATE)) as usize / HOP;
    let curve = |tone: Option<u16>| tones.get(usize::from(tone?)).cloned();
    Line {
        manner,
        vibrato: told.iter().map(|told| told.vibrato).collect(),
        tones: told.iter().map(|told| curve(told.tone)).collect(),
        notes: told.iter().map(|told| told.note).collect(),
        loud,
        course,
        dynamics,
        back,
        vowels: timed.vowels(networks, &words, frames),
        said: (words.said.iter().copied())
            .zip(words.sags(networks))
            .collect(),
        end,
        seed,
    }
}

impl Coming {
    /// Its breath among all: its pass, and its own chance.
    fn whose(&self) -> (i64, u64) {
        (self.origin, self.breath.seed)
    }

    /// The step of the sound that sounds at the stream's sample `at`.
    fn step(&self, at: i64, resampler: &Resampler) -> i64 {
        (at - self.at) * resampler.stride() - self.first
    }

    /// Seconds from its beginning to the stream's sample `position`.
    fn reached(&self, position: u64, rate: u32) -> f32 {
        ((position as i64 - self.at) as f64 / f64::from(rate)) as f32
    }

    /// Whether the sound is there up to the stream's sample `to`.
    fn covers(&self, to: i64, resampler: &Resampler) -> bool {
        self.done || resampler.needs(self.step(to, resampler)) <= self.sound.len() as i64
    }

    /// How many samples after the stream's sample `to` its next work must be done, where any may be done
    /// already: at most `ahead` of them, but for its beginning.
    fn spare(&self, to: i64, ahead: i64, resampler: &Resampler) -> Option<i64> {
        let spare = self.ends(resampler) - to;
        (!self.done && (self.sound.is_empty() || spare < ahead)).then_some(spare)
    }

    /// Lets go of what sounds no more after the stream's sample `to`, some of it at a time.
    fn forget(&mut self, to: i64, resampler: &Resampler) {
        let heard = resampler
            .passed(self.step(to, resampler))
            .min(self.sound.len());
        if heard >= RATE as usize / 4 {
            self.sound.drain(..heard);
            self.first += resampler.old(heard);
        }
    }

    /// The stream's sample up to which its sound is there.
    fn ends(&self, resampler: &Resampler) -> i64 {
        self.at + resampler.after(self.first, self.sound.len())
    }

    /// How strong it is so many samples on.
    fn share_at(&self, samples: i64) -> f64 {
        (self.share + self.rises * samples as f64).clamp(0.0, 1.0)
    }

    /// Adds its samples of `span` to `out`, and its copies'.
    fn add<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        resampler: &Resampler,
        span: Range<i64>,
        out: &mut [f32],
        mono: bool,
    ) {
        if self.share == 0.0 {
            // There may be holes in it.
            self.heard = Heard::default();
        }
        let left_out = self.share == 0.0 && self.rises < 0.0;
        let silent = left_out || self.sound.is_empty() && self.heard.is_empty();
        if silent || self.ends(resampler) + self.tail <= span.start {
            return;
        }
        let mut heard = core::mem::take(&mut self.heard);
        let sample = |at: i64| resampler.sample(&self.sound, self.step(at, resampler));
        if self.player.copies.is_empty() {
            let own = |at: i64, _| f64::from(sample(at));
            return self.lay(timed, (self.player.seat, None), own, span, out, mono);
        }
        heard.hold(&span, timed.rate(), sample);
        let each = self
            .player
            .copies
            .iter()
            .map(|copy| (copy.seat, Some(copy)));
        for who in iter::once((self.player.seat, None)).chain(each) {
            let own = |at: i64, late: f64| heard.at(at as f64 - late);
            self.lay(timed, who, own, span.clone(), out, mono);
        }
        self.heard = heard;
    }

    /// The two sides' strengths of a player or copy at a sample of the stream, and how late it is.
    fn sides<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        (seat, copy): (f64, Option<&Copy>),
        at: i64,
        mono: bool,
    ) -> [f64; 3] {
        let curve = |range: &Range<u32>| value(range, at - self.origin, |k| timed.curve(k));
        let moved = mixed(&self.mixes, at - self.at, self.glide);
        let db = self.gain + self.breath.mix + moved + curve(&self.breath.gain);
        let pan = if mono {
            0.0
        } else {
            (curve(&self.breath.pan) + seat).clamp(-1.0, 1.0)
        };
        let (left, right) = pan_gains(pan);
        let strength = libm::exp(db * (core::f64::consts::LN_10 / 20.0));
        let late = copy.map_or(0.0, |copy| copy.late(at - self.at, timed.rate()));
        [left * strength, right * strength, late]
    }

    /// Adds one player or copy from its seat: `sound` at a sample of the stream, so many samples late.
    fn lay<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        (seat, copy): (f64, Option<&Copy>),
        sound: impl Fn(i64, f64) -> f64,
        span: Range<i64>,
        out: &mut [f32],
        mono: bool,
    ) {
        let sides = |at: i64| self.sides(timed, (seat, copy), at, mono);
        let grid = GRID as i64;
        let mut now = [0.0; 3];
        let mut next = None;
        for (at, frame) in (span.start..).zip(out.as_chunks_mut::<2>().0) {
            let share = at.rem_euclid(grid);
            if share == 0 || next.is_none() {
                now = next.unwrap_or_else(|| sides(at - share));
                next = Some(sides(at - share + grid));
            }
            let between = |k: usize| {
                let to = next.map_or(0.0, |next| next[k]);
                now[k] + (to - now[k]) * (share as f64 / GRID as f64)
            };
            let sample = sound(at, between(2)) * self.share_at(at - span.start);
            for (k, side) in frame.iter_mut().enumerate() {
                *side += (sample * between(k)) as f32;
            }
        }
    }
}

/// What the mix moves at a sample of a breath. Its lines may step from one note to the next, and it is
/// there `glide` samples later: a step would click.
fn mixed(mixes: &[Swell], at: i64, glide: i64) -> f64 {
    let begun = mixes.partition_point(|swell| swell.from <= at);
    let Some(now) = begun.checked_sub(1).map(|k| &mixes[k]) else {
        return 0.0;
    };
    let value = now.value(at as f64);
    let share = (at - now.from) as f64 / glide as f64;
    if share >= 1.0 {
        return value;
    }
    let before = (begun.checked_sub(2)).map_or(0.0, |k| mixes[k].value(now.from as f64));
    before + (value - before) * share
}

/// The value of a channel's curve at `at`: its last line that has begun, or its first; 0 with none.
fn value(range: &Range<u32>, at: i64, line: impl Fn(u32) -> ascmearc_synth::Ramp) -> f64 {
    let (mut low, mut high) = (range.start, range.end);
    if low >= high {
        return 0.0;
    }
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if line(middle).from <= at {
            low = middle;
        } else {
            high = middle;
        }
    }
    line(low).value(at)
}

#[cfg(test)]
#[path = "chorus_tests.rs"]
pub(crate) mod tests;
