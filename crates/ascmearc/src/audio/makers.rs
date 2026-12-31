//! The makers the game gives the host (docs/design/audio.md §2.4, docs/design/music.md §11.1):
//! the sound set's [`set::Maker`] (`ascmearc-sfx`) behind the seam's [`BufferMaker`], and
//! `ascmearc-music`'s timed scores and streams behind its [`StreamMaker`]. The host calls them
//! on its set-up thread and nowhere else; the game's thread never does. When the host renders
//! its streams ahead of the audio thread it gives the music more than one thread
//! ([`StreamMaker::threads`]), and each stream's voices are rendered by a shared [`Band`] of
//! them, on as many as its piece costs budgets ([`Reel::budgets`]; docs/dev/music.md
//! "Rendered ahead").
//!
//! **What networks sing and play** ([`Cast`]) needs threads of its own ([`Workshop`]), at most
//! `[music.ahead] most_workers` of the host's; the band then has the others. A piece comes packed for the
//! networks, and with Auto a second time on its patches alone, for a machine that cannot keep up
//! (`playing.rs`); the pieces after it then begin on theirs. A piece's first voices may need a second or two
//! before it begins. Within a piece nothing waits: each breath is begun 4 s and half its length before it sounds.
//!
//! **A programme** is one piece whose bytes are its scenes ([`Reel`]). Its first is timed when the piece is built, and
//! each later one while the one before it sounds, by the thread that renders ([`Scenes`]).
//!
//! **A troupe's piece** is a stream for each of its performers, with their voices alone, rendered as one ([`Together`]):
//! so each can be placed where they stand.

use super::playing::Playing;
use crate::frontend::{Buffer, BufferMaker, Mark, Step, Stream, StreamMaker, Together};
use ascmearc_music::scenes::{Make, Timed};
use ascmearc_music::{Band, Cast, MusicStream, Quality, Reel, Scenes, Workshop};
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::set;
use ascmearc_synth::{Crew, InTurn};
use std::collections::BTreeMap;
use std::iter;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Seconds of music on its patches, because the networks were too much, before they are tried once more.
const AGAIN: u64 = 180;

/// The kind of piece the [`MusicMaker`] builds: what a `Load` names it by.
pub const MUSIC: u16 = 1;

/// The sound set's buffers, rendered by the synthesiser.
#[derive(Debug, Default)]
pub struct SetMaker(set::Maker);

impl BufferMaker for SetMaker {
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        self.0.load(bytes).map_err(|error| error.to_string())
    }

    fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        self.0.begin(buffer, rate)
    }

    fn step(&mut self) -> Step<Buffer> {
        match self.0.step() {
            set::Step::More => Step::More,
            set::Step::Failed(why) => Step::Failed(why.to_string()),
            set::Step::Done(rendering) => Step::Done(Buffer {
                channels: rendering.channels as u8,
                lfe: rendering.feed,
                samples: rendering.samples,
            }),
        }
    }
}

/// One packing of a piece, and what of it is timed for the open device.
#[derive(Debug)]
struct Packing {
    packed: Arc<[u8]>,
    reel: Option<Reel>,
}

impl Packing {
    fn new(packed: &[u8]) -> Self {
        Self {
            packed: Arc::from(packed),
            reel: None,
        }
    }

    /// One step of timing its first scene; a piece that is no programme is one.
    fn step(&mut self, rate: u32, quality: Quality) -> Result<bool, String> {
        let reel = match &mut self.reel {
            Some(reel) => reel,
            None => {
                let reel = Reel::new(&self.packed, rate, quality).map_err(|e| e.to_string())?;
                self.reel.insert(reel)
            }
        };
        reel.step(0).map_err(|e| e.to_string())
    }

    /// The threads that its streams need.
    fn budgets(&self) -> u32 {
        self.reel.as_ref().map_or(1, Reel::budgets)
    }
}

/// A piece the maker holds, and the quality it is played at.
#[derive(Debug)]
struct Piece {
    quality: Quality,
    plays: Packing,
    /// Whether networks sing or play some of it; and then the piece on its patches, where it may be needed.
    sung: bool,
    relief: Option<Packing>,
    /// Whose each voice is, if a troupe plays it: a stream each, side by side ([`Together`]).
    shares: Vec<Vec<u8>>,
    parts: u8,
}

impl Piece {
    fn packings(&mut self) -> impl Iterator<Item = &mut Packing> {
        iter::once(&mut self.plays).chain(&mut self.relief)
    }
}

/// The sounds whose artists sing and play the music, as the client last had them: the client's end and the
/// [`MusicMaker`]'s, which reads the networks' files on its own thread.
#[derive(Clone, Debug, Default)]
pub struct Stage(Arc<Mutex<Option<Arc<Sounds>>>>);

impl Stage {
    fn with<T>(&self, what: impl FnOnce(&mut Option<Arc<Sounds>>) -> T) -> T {
        what(&mut self.0.lock().unwrap_or_else(|held| held.into_inner()))
    }

    /// The content's sounds are these from now on.
    pub fn set(&self, sounds: &Arc<Sounds>) {
        self.with(|held| {
            if !(held.as_ref()).is_some_and(|held| Arc::ptr_eq(held, sounds)) {
                *held = Some(Arc::clone(sounds));
            }
        });
    }
}

/// The music's pieces: each timed for the device's rate in a [`Reel`]'s steps, and played as a
/// [`MusicStream`] over the timed score's shared bytes. The maker keeps a
/// reference to each timed score, of a programme to its first scene's, for as long as its piece is loaded. The
/// later scenes are the stream's: whoever renders it frees them, the thread that renders ahead or the web's worker,
/// never the one that plays.
#[derive(Debug, Default)]
pub struct MusicMaker {
    rate: Option<u32>,
    pieces: BTreeMap<u32, Piece>,
    /// The threads the host gives its streams' voices (0 until it says: one).
    threads: usize,
    /// Those threads, made once a piece needs more than one.
    band: Option<Band<Arc<[u8]>>>,
    /// What the band's helpers call first (the host's priority for a render thread).
    start: Option<fn()>,
    /// The networks' artists, those of the sounds beside them, once a piece wants them: one cast for all
    /// streams, so that what one performed is there for the next.
    stage: Stage,
    auto: usize,
    cast: Option<(Arc<Sounds>, Cast)>,
    /// Who makes their breaths, of the host's threads too.
    workshop: Option<Workshop>,
    /// The frames that were made on patches because the networks were too much, and whether they had their second try.
    instead: Arc<AtomicU64>,
    tried: bool,
}

impl MusicMaker {
    /// One whose artists are those of the `stage`'s sounds. With Auto a voice that networks play has as many
    /// players as at tier `auto`.
    pub fn new(stage: Stage, auto: usize) -> Self {
        Self {
            stage,
            auto,
            ..Self::default()
        }
    }

    /// Has the networks read, and their threads begun, if they are not.
    fn engage(&mut self) -> Result<(), String> {
        let sounds = (self.stage.with(|held| held.clone())).ok_or("there are no artists")?;
        if !(self.cast.as_ref()).is_some_and(|(of, _)| Arc::ptr_eq(of, &sounds)) {
            // The web asks for none, and so its build holds none of their files.
            let files = match cfg!(target_arch = "wasm32") {
                true => &[],
                false => ascmearc_assets::NETWORKS,
            };
            let cast = sounds.cast(files, 0);
            self.cast = Some((Arc::clone(&sounds), cast.map_err(|e| e.to_string())?));
        }
        if self.workshop.is_none() {
            let most = sounds.mix().music.ahead.most_workers as usize;
            let workers = most.min(self.threads.saturating_sub(1));
            let start = self.start.unwrap_or(|| {});
            (self.workshop, self.band) = (Some(Workshop::new(workers, start)), None);
        }
        Ok(())
    }

    /// The cast as it plays at `quality`. With Auto a voice has fewer players where the machine does not keep up.
    fn cast(&self, quality: Quality) -> Option<(Cast, &Workshop)> {
        let ((sounds, cast), workshop) = (self.cast.as_ref()?, self.workshop.as_ref()?);
        let mut cast = cast.clone();
        cast.yields = quality == Quality::Auto;
        cast.section = sounds.section(match quality {
            Quality::Auto => self.auto,
            Quality::Tier(tier) => tier.into(),
        })?;
        Some((cast, workshop))
    }
}

impl MusicMaker {
    /// Whether a piece begins on its patches, for the networks were too much for this machine with the one before.
    /// They get one more try, after [`AGAIN`] seconds of music without them.
    fn on_patches(&mut self, quality: Quality) -> bool {
        let gave_up = self.cast.as_ref().filter(|(_, cast)| cast.gave_up());
        let Some((_, cast)) = gave_up.filter(|_| quality == Quality::Auto) else {
            return false;
        };
        let rate = u64::from(self.rate.unwrap_or(1));
        if self.tried || self.instead.load(Relaxed) < AGAIN * rate {
            return true;
        }
        self.tried = true;
        cast.try_again();
        false
    }
}

impl StreamMaker for MusicMaker {
    /// `bytes` is the client's request (`ascmearc_music::request`).
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String> {
        let request = ascmearc_music::requested(bytes).map_err(|e| e.to_string())?;
        let patches = Some(request.packed).filter(|packed| !packed.is_empty());
        let plays = request
            .sung
            .or(patches)
            .ok_or("a piece with nothing in it")?;
        let held = Piece {
            parts: request.parts(),
            quality: request.quality,
            plays: Packing::new(plays),
            sung: request.sung.is_some(),
            relief: patches.filter(|_| request.sung.is_some()).map(Packing::new),
            shares: request.shares,
        };
        self.pieces.insert(piece, held);
        Ok(())
    }

    fn open(&mut self, rate: u32) {
        if self.rate != Some(rate) {
            self.rate = Some(rate);
            for packing in self.pieces.values_mut().flat_map(Piece::packings) {
                packing.reel = None;
            }
        }
    }

    fn build(&mut self, piece: u32) -> Step<()> {
        let (Some(rate), Some(held)) = (self.rate, self.pieces.get_mut(&piece)) else {
            return Step::Failed(format!("piece {piece} is not loaded, or no device is open"));
        };
        let (quality, sung) = (held.quality, held.sung);
        for packing in held.packings() {
            match packing.step(rate, quality) {
                Ok(true) => {}
                Ok(false) => return Step::More,
                Err(why) => return Step::Failed(why),
            }
        }
        match sung.then(|| self.engage()) {
            Some(Err(why)) => Step::Failed(why),
            _ => Step::Done(()),
        }
    }

    /// A stream on as many threads as its piece costs budgets, at most the host's but for the workshop's: one
    /// renders on the render thread alone, more on a handle of the band ([`Band::limited`]).
    fn play(&mut self, piece: u32, resume: Option<Mark>) -> Option<Box<dyn Stream>> {
        let mark = match resume {
            None => None,
            Some(mark) => Some(ascmearc_sfx::music::scene_mark(mark.0)?),
        };
        let held = self.pieces.get(&piece)?;
        let (sung, quality) = (held.sung, held.quality);
        if sung {
            self.engage().ok()?;
        }
        let patched = sung && self.on_patches(quality);
        let held = self.pieces.get(&piece)?;
        let relief = held.relief.as_ref().and_then(|relief| relief.reel.clone());
        let (reel, relief) = match patched {
            true => (relief?, None),
            false => (held.plays.reel.clone()?, relief),
        };
        let costs = held.relief.as_ref().map_or(1, Packing::budgets);
        let costs = costs.max(held.plays.budgets());
        let workers = self.workshop.as_ref().map_or(0, Workshop::threads);
        let most = self.threads.saturating_sub(workers);
        let threads = (costs as usize).min(most);
        if threads > 1 && self.band.is_none() {
            self.band = Some(Band::with_start(most, self.start.unwrap_or(|| {})));
        }
        let cast = match sung && !patched {
            true => Some(self.cast(quality)?),
            false => None,
        };
        #[cfg(feature = "showcase")]
        let cast = cast.map(|(cast, workshop)| {
            let tell = move |held| tracing::warn!("music piece {piece}: {held}");
            (cast.watched(tell), workshop)
        });
        let band = self.band.as_ref().filter(|_| threads > 1);
        let one = |reels| {
            let instead = (Arc::clone(&self.instead), patched);
            match band {
                Some(band) => stream(reels, mark, cast.clone(), instead, band.limited(threads)),
                None => stream(reels, mark, cast.clone(), instead, InTurn(1)),
            }
        };
        if held.parts == 0 {
            return one((reel, relief));
        }
        // The scene it begins with is timed here, once for all the parts.
        let (mut reel, mut relief) = (reel, relief);
        for reel in iter::once(&mut reel).chain(&mut relief) {
            reel.take(mark.map_or(0, |(scene, _)| scene)).ok()?;
        }
        let part = |part| {
            let of = |reel: &Reel| reel.part(&held.shares, part);
            one((of(&reel), relief.as_ref().map(of)))
        };
        let parts = (0..held.parts).map(part).collect::<Option<Vec<_>>>()?;
        Some(Box::new(Together::new(parts, self.rate?)?))
    }

    fn forget(&mut self, piece: u32) {
        self.pieces.remove(&piece);
    }

    /// The threads for the streams made from now on (those made before keep theirs): another
    /// number lets the band go, and the next stream that needs one makes it anew, its helpers
    /// calling `start` first.
    fn threads(&mut self, threads: usize, start: fn()) {
        self.start = Some(start);
        if self.threads != threads {
            self.threads = threads;
            (self.band, self.workshop) = (None, None);
        }
    }
}

/// The stream of `reel` from `mark`, each scene of it rendered by the `crew` and sung by the cast, if networks
/// sing or play it; and of its `relief`, by the crew alone.
fn stream<C: Crew<Timed> + Clone + Send + 'static>(
    (reel, relief): (Reel, Option<Reel>),
    mark: Option<(usize, ascmearc_music::Mark)>,
    cast: Option<(Cast, &Workshop)>,
    instead: (Arc<AtomicU64>, bool),
    crew: C,
) -> Option<Box<dyn Stream>> {
    let cast = cast.map(|(cast, workshop)| (cast, workshop.clone()));
    let alone = crew.clone();
    let relief = relief.map(|reel| -> (Reel, Make<C>) {
        let make = move |timed, mark| MusicStream::with_crew(timed, mark, alone.clone());
        (reel, Box::new(make))
    });
    let make = move |timed, mark| {
        let stream = MusicStream::with_crew(timed, mark, crew.clone())?;
        match &cast {
            Some((cast, workshop)) => stream.sung_with(cast.clone(), workshop),
            None => Ok(stream),
        }
    };
    let mut stream = Playing::new(Scenes::new(reel, mark, Box::new(make)).ok()?, relief);
    stream.instead = Some(instead);
    Some(Box::new(stream))
}
