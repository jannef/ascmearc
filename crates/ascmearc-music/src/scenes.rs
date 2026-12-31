//! Scenes in one stream: a programme as long as it likes, of which two scenes are timed at once: the one that
//! sounds and the next. Whoever keeps the [`Reel`] that the stream was made from keeps its first scene beside them.
//!
//! **A programme** is scenes packed one after the other ([`bind`]), each the part of a score that begins in it
//! ([`Playback::scene`](crate::Playback::scene)), with its neighbours' notes counted where they reach over the
//! line. A piece packed alone is a programme of one, and its stream is a [`MusicStream`]'s, bit for bit.
//!
//! **At the line** ([`Scenes`]) the next scene's stream begins on the sample where the one before ends. That one
//! sounds on beside it for as long as it has something: its tied notes, the passages that began in it, and its
//! hall, which with the next one's adds up to one hall that hears both. Then it is let go, and the scene after
//! the next is timed, in [steps](Reel::step) between the blocks. Scenes begin on whole samples. After the last
//! comes the first. A scene is a pass of its own: as when a loop turns, what counts from a pass's origin, the slow
//! drift of a player's tuning, begins again for its notes.
//!
//! **Nothing waits at the line**, if a scene is as long as the next one takes to be made ready: it is, the first
//! sounds of its networks too, before its time comes. Otherwise the block takes as long as the timing does, and a
//! network's breath that is not there yet comes in late, as at a beginning.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::sync::Arc;
use alloc::vec::Vec;

use ascmearc_synth::Crew;

use crate::Error;
use crate::bytes::Out;
use crate::cursor::Mark;
use crate::stream::MusicStream;
use crate::timed::{Progress, Quality, TimedBuilder, TimedScore, budgets};

/// What a programme's bytes begin with: no packed piece's kind.
const KIND: u16 = u16::MAX;

/// Steps of the work on the next scene for each second of sound; one takes less than a millisecond.
const STEPS: u64 = 200;

/// A scene, timed.
pub type Timed = TimedScore<Arc<[u8]>>;

/// The packed scenes as one programme.
pub fn bind(scenes: &[&[u8]]) -> Vec<u8> {
    let mut out = Out::default();
    out.u16(KIND);
    for scene in scenes {
        out.len(scene.len());
        out.0.extend_from_slice(scene);
    }
    out.0
}

/// The packed scenes of a programme, or the one piece that `packed` is.
pub fn unbind(packed: &[u8]) -> Result<Vec<&[u8]>, Error> {
    let Some(mut rest) = packed.strip_prefix(&KIND.to_le_bytes()) else {
        return Ok(alloc::vec![packed]);
    };
    let mut scenes = Vec::new();
    while let Some((length, after)) = rest.split_first_chunk() {
        let length = u32::from_le_bytes(*length) as usize;
        let cut = after.split_at_checked(length);
        let (scene, after) = cut.ok_or_else(|| Error::damaged("a programme that is cut short"))?;
        scenes.push(scene);
        rest = after;
    }
    if scenes.is_empty() || !rest.is_empty() {
        return Err(Error::damaged("a programme that is cut short"));
    }
    Ok(scenes)
}

/// A programme's packed scenes, and those of them that are timed for a device.
#[derive(Debug)]
pub struct Reel {
    packed: Arc<[Arc<[u8]>]>,
    device: u32,
    quality: Quality,
    /// Two at most, each with its number.
    timed: Vec<(usize, Timed)>,
    build: Option<(usize, TimedBuilder<Arc<[u8]>>)>,
    budgets: u32,
    /// The channels left out of each scene ([`Reel::part`]); none said, none left out.
    muted: Arc<[BTreeSet<u16>]>,
}

/// The clone has what is timed, and not what is being timed.
impl Clone for Reel {
    fn clone(&self) -> Self {
        Self {
            packed: Arc::clone(&self.packed),
            timed: self.timed.clone(),
            build: None,
            muted: Arc::clone(&self.muted),
            ..*self
        }
    }
}

impl Reel {
    /// The programme or the piece `packed`, for a device of `device` Hz; nothing of it is timed yet, and only the
    /// scenes' heads are read.
    pub fn new(packed: &[u8], device: u32, quality: Quality) -> Result<Self, Error> {
        let scenes = unbind(packed)?;
        let mut most = 1;
        for scene in &scenes {
            most = most.max(budgets(scene, device, quality)?);
        }
        Ok(Self {
            packed: scenes.into_iter().map(Arc::from).collect(),
            device,
            quality,
            timed: Vec::new(),
            build: None,
            budgets: most,
            muted: Arc::new([]),
        })
    }

    /// The same with only the voices that are `part`'s by `shares`, a part for every channel of every scene. The
    /// parts of a piece, played side by side from one beat, are the piece: each voice sounds as it does in the whole.
    #[must_use]
    pub fn part(&self, shares: &[Vec<u8>], part: u8) -> Self {
        let others = |scene: &Vec<u8>| {
            let channels = (0..).zip(scene).filter(|&(_, &whose)| whose != part);
            channels.map(|(channel, _)| channel).collect()
        };
        Self {
            muted: shares.iter().map(others).collect(),
            ..self.clone()
        }
    }

    /// How many scenes there are.
    pub fn scenes(&self) -> usize {
        self.packed.len()
    }

    /// The scene, if it is timed.
    pub fn timed(&self, scene: usize) -> Option<&Timed> {
        (self.timed.iter()).find_map(|(k, timed)| (*k == scene).then_some(timed))
    }

    /// One bounded step of timing the scene; whether it is there. Of the others only the one before it stays.
    pub fn step(&mut self, scene: usize) -> Result<bool, Error> {
        if self.timed(scene).is_some() {
            return Ok(true);
        }
        let before = (scene + self.scenes()).saturating_sub(1) % self.scenes();
        self.timed.retain(|(k, _)| *k == before);
        let build = match self.build.take() {
            Some((k, build)) if k == scene => build,
            _ => {
                let packed = self.packed.get(scene);
                let packed = packed.ok_or_else(|| Error::invalid("no such scene"))?;
                TimedBuilder::new(Arc::clone(packed), self.device, self.quality)?
            }
        };
        let (_, build) = self.build.insert((scene, build));
        match build.step() {
            Progress::More => return Ok(false),
            Progress::Done(timed) => {
                self.timed.push((scene, timed.shared()));
            }
            Progress::Failed(e) => return Err(e),
        }
        self.build = None;
        Ok(true)
    }

    /// The budgets that the costliest scene costs ([`budgets`]): the threads that a stream of them needs.
    pub fn budgets(&self) -> u32 {
        self.budgets
    }

    /// The scene, timed now if it is not yet.
    pub fn take(&mut self, scene: usize) -> Result<Timed, Error> {
        while !self.step(scene)? {}
        let timed = self.timed(scene).cloned();
        let timed = timed.ok_or_else(|| Error::invalid("no such scene"))?;
        let muted = self.muted.get(scene).cloned();
        Ok(timed.without(muted.unwrap_or_default()))
    }
}

/// A scene's stream.
pub type Sounding<C> = MusicStream<Arc<[u8]>, C>;

/// Makes a scene's stream, from its beginning or from a mark.
pub type Make<C> = Box<dyn Fn(Timed, Option<Mark>) -> Result<Sounding<C>, Error> + Send>;

/// What a stream is set to; `None` where it never was.
#[derive(Clone, Copy, Debug, Default)]
struct Settings {
    mono: Option<bool>,
    pan: Option<f64>,
    muffle: Option<f64>,
    level: Option<f64>,
}

/// A programme sounding: see the module's documentation.
pub struct Scenes<C> {
    reel: Reel,
    make: Make<C>,
    settings: Settings,
    /// The scene that sounds, and its stream.
    scene: usize,
    now: Sounding<C>,
    /// Those before that sound on.
    before: Vec<Sounding<C>>,
    /// The next one's stream, and whether it is ready.
    next: Option<(Sounding<C>, bool)>,
    /// The host works ahead: it asked whether the stream is ready.
    live: bool,
    /// What those before add to a block.
    block: Vec<f32>,
    /// Steps of the next scene's work that are due, times the device's rate.
    owed: u64,
}

impl<C> core::fmt::Debug for Scenes<C> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Scenes")
            .field("scene", &self.scene)
            .field("of", &self.reel.scenes())
            .finish_non_exhaustive()
    }
}

impl<C: Crew<Timed>> Scenes<C> {
    /// The programme of `reel` from its beginning, or from `mark` in a scene; each scene's stream is what `make`
    /// makes. A scene that is not timed yet is timed now.
    pub fn new(mut reel: Reel, mark: Option<(usize, Mark)>, make: Make<C>) -> Result<Self, Error> {
        let (scene, mark) = mark.map_or((0, None), |(scene, mark)| (scene, Some(mark)));
        let now = make(reel.take(scene)?, mark)?;
        Ok(Self {
            reel,
            make,
            settings: Settings::default(),
            scene,
            now,
            before: Vec::new(),
            next: None,
            live: false,
            block: Vec::new(),
            owed: 0,
        })
    }

    /// The scene that sounds, and the place in it.
    pub fn mark(&self) -> (usize, Mark) {
        (self.scene, self.now.mark())
    }

    /// The scene's stream.
    pub fn now(&self) -> &Sounding<C> {
        &self.now
    }

    /// See [`MusicStream::rears`]: one hall is every scene's, or none's.
    pub fn rears(&self) -> bool {
        self.now.rears()
    }

    /// See [`MusicStream::ready`].
    pub fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        self.live = true;
        self.now.ready(frames, hurry)
    }

    /// See [`MusicStream::late_work`].
    pub fn late_work(&mut self) -> bool {
        self.all().any(MusicStream::late_work)
    }

    /// See [`MusicStream::lost`].
    pub fn lost(&mut self) -> u64 {
        self.all().map(MusicStream::lost).sum()
    }

    /// See [`MusicStream::step`]; a step of one scene's stream is one of the others' too.
    pub fn step(&mut self) -> Option<(u16, f64)> {
        self.all().find_map(MusicStream::step)
    }

    /// See [`MusicStream::overtaxed`].
    pub fn overtaxed(&self) -> bool {
        self.now.overtaxed() || self.before.iter().any(MusicStream::overtaxed)
    }

    /// See [`MusicStream::set_mono`].
    pub fn set_mono(&mut self, mono: bool) {
        self.settings.mono = Some(mono);
        self.all().for_each(|stream| stream.set_mono(mono));
    }

    /// See [`MusicStream::set_pan`].
    pub fn set_pan(&mut self, pan: f64) {
        self.settings.pan = Some(pan);
        self.all().for_each(|stream| stream.set_pan(pan));
    }

    /// See [`MusicStream::set_muffle`].
    pub fn set_muffle(&mut self, corner: f64) {
        self.settings.muffle = Some(corner);
        self.all().for_each(|stream| stream.set_muffle(corner));
    }

    /// See [`MusicStream::set_level`].
    pub fn set_level(&mut self, level: f64) {
        self.settings.level = Some(level);
        self.all().for_each(|stream| stream.set_level(level));
    }

    /// How many scenes are timed, and whether the next one is ready.
    #[cfg(test)]
    pub(crate) fn held(&self) -> (usize, bool) {
        (self.reel.timed.len(), matches!(self.next, Some((_, true))))
    }

    /// The streams that sound.
    fn all(&mut self) -> impl Iterator<Item = &mut Sounding<C>> {
        core::iter::once(&mut self.now).chain(&mut self.before)
    }

    /// The scene after this one; `None` for a piece alone.
    fn after(&self) -> Option<usize> {
        let leads = self.now.timed().leads_on().is_some();
        leads.then(|| (self.scene + 1) % self.reel.scenes())
    }

    /// Whether more than half of the scene is over.
    fn late(&self) -> bool {
        let timed = self.now.timed();
        let long = timed.leads_on().unwrap_or(0) * u64::from(timed.rate_divisor());
        self.now.left().is_some_and(|left| 2 * left < long)
    }

    /// One piece of the work on the next scene; whether none is left.
    fn prepare(&mut self) -> Result<bool, Error> {
        let Some(after) = self.after() else {
            return Ok(true);
        };
        let may = self.before.is_empty() || self.late();
        match &mut self.next {
            Some((_, true)) => {}
            Some((next, ready)) => {
                let soon = next.timed().rate() * next.timed().rate_divisor() / 3;
                *ready = next.ready(soon as usize, false);
            }
            // No more than two are held, unless one before this has a note that lasts through half of it.
            None if may && self.reel.step(after)? => {
                let next = (self.make)(self.reel.take(after)?, None)?;
                // One that nobody works ahead for does its work in its blocks, the same bits.
                self.next = Some((next, !self.live));
            }
            None => {}
        }
        Ok(matches!(self.next, Some((_, true))))
    }

    /// The next scene begins.
    fn turn(&mut self) -> Result<(), Error> {
        let Some(after) = self.after() else {
            return Ok(());
        };
        if self.next.is_none() {
            // The scenes are short: those before are still heard.
            let next = (self.make)(self.reel.take(after)?, None)?;
            self.next = Some((next, !self.live));
        }
        let Some((mut next, ready)) = self.next.take() else {
            return Ok(());
        };
        if !ready {
            // What is not there yet is late, and nothing else waits for it.
            next.ready(0, true);
        }
        let Settings {
            mono,
            pan,
            muffle,
            level,
        } = self.settings;
        mono.into_iter().for_each(|mono| next.set_mono(mono));
        pan.into_iter().for_each(|pan| next.set_pan(pan));
        (muffle.into_iter()).for_each(|corner| next.set_muffle(corner));
        (level.into_iter()).for_each(|level| next.set_level(level));
        self.before.push(core::mem::replace(&mut self.now, next));
        self.scene = after;
        Ok(())
    }

    /// The next frames, as [`MusicStream::render`] gives them; whether more is to come. A programme ends only with
    /// a scene that cannot be timed, which [`Reel::step`] would say of it too.
    pub fn render(&mut self, out: &mut [f32]) -> bool {
        let wide = if self.rears() { 4 } else { 2 };
        let frames = out.len() / wide;
        let mut more = true;
        let mut rest = out;
        while !rest.is_empty() {
            let left = self.now.left().map(|left| left as usize);
            if left == Some(0) {
                if self.turn().is_err() {
                    // Nothing leads on: this scene rings out.
                    more = self.now.render(rest);
                    break;
                }
                continue;
            }
            let frames = left.map_or(rest.len(), |left| (left * wide).min(rest.len()));
            let (out, after) = rest.split_at_mut(frames);
            rest = after;
            more = self.now.render(out) || left.is_some();
            let block = &mut self.block;
            self.before.retain_mut(|stream| {
                block.resize(out.len(), 0.0);
                let more = stream.render(block);
                (out.iter_mut().zip(&*block)).for_each(|(out, before)| *out += before);
                more
            });
        }
        let timed = self.now.timed();
        self.owed += frames as u64 * STEPS;
        let second = u64::from(timed.rate()) * u64::from(timed.rate_divisor());
        while self.owed >= second {
            self.owed -= second;
            // What fails says so where the scene should begin.
            if !matches!(self.prepare(), Ok(false)) {
                self.owed %= second;
            }
        }
        more
    }
}
