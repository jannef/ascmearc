//! A breath of a piece from its notes to its sound, by the networks of one [`Artist`]: first how it
//! is performed ([`Rehearsal`]), then how it sounds ([`Take`]).
//!
//! Both go on in small pieces of work, off the thread that must not wait, and how the work is cut
//! up changes no bit. A performance is small and comes out the same each time, so whoever plays a
//! piece can keep it; a take is made ahead of the sound, each time it is heard ([`Take`] says how far).
//!
//! All times are seconds from the breath's beginning, which is its first sound's.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::array::from_fn;

use ascmearc_neural::curves::{exp, sin_cos, smooth};
use ascmearc_neural::{
    Asked, Breath, Colour, Desk, HOP, Limiter, Loudness, Moment, Network, Note, Performer, Phrase,
    Pose, Poser, Posing, RATE, Room, Said, Sieve, Singer, Speech, Tone, VOWELS, Voice, Wish,
};

use crate::told::{Dynamics, MARKS, Usual};

/// Hundredths of a second that a performer sings before the first note and after the last, as in its
/// lessons.
const LEAD: f32 = 10.0;
const TAIL: f32 = 16.0;
/// Seconds the voice has before the first of all that sounds, and after the last.
const BEFORE: f32 = 0.1;
pub(crate) const AFTER: f64 = 0.6;
/// Seconds that a voice begins sooner than it is heard, where it begins in the middle of a line.
const WARM: f32 = 0.5;
/// dB a second by which a singer comes before the first moment that sounds and goes after the last.
const STEEP: f32 = 300.0;
/// Seconds that an instrument is let in before its first note and out after its last, and those in
/// which it rises: in its lessons none ever stood there at full strength, and there it clicks.
const PLAYS: [f32; 3] = [0.05, 0.15, 0.08];
/// dB from which it rises.
const RISES: f32 = 24.0;
/// The vowel of what has no words.
const AH: [f32; VOWELS] = [1.0, 0.0, 0.0, 0.0, 0.0];
/// Frames of the voice in one piece of work, steps of the performer, and steps of the mouth's
/// network.
const FRAMES: usize = 8;
const DRAWN: usize = 4;
const POSED: usize = 96;
const SECOND: f32 = RATE as f32;

/// What sings the words of a breath: the mouth's network, what is done with its poses, and how people say
/// words.
#[derive(Debug)]
pub struct Mouth {
    /// The mouth's network, which artists may share.
    pub poser: Arc<Poser>,
    /// Where the artist stands among the singers of its lessons.
    pub place: Vec<f32>,
    /// How the words are said, which all artists may share.
    pub speech: Arc<Speech>,
    /// How far a vowel goes to that mouth's: one that the voice has learned, and one between a front
    /// and a back one ([`Colour::share`]).
    pub clearer: [f32; 2],
}

/// Whoever sings or plays: networks, and the numbers that tell one artist from another. Shared by
/// all that is heard of them.
///
/// One without a [`Mouth`] is an instrument: it sings no words, and where its performer rests it is
/// silent.
#[derive(Debug)]
pub struct Artist {
    /// The voice's network, which artists may share, and the singer's place in it.
    pub voice: Arc<Network>,
    /// See `voice`.
    pub singer: Singer,
    /// The performer's network.
    pub performer: Arc<Performer>,
    /// Where the artist stands among those of its lessons.
    pub place: Vec<f32>,
    /// dB brighter for each dB louder ([`Asked::brighter`]).
    pub brighter: f32,
    /// Whether its performer leaves nothing to chance ([`Asked::sure`]).
    pub sure: bool,
    /// The middle loudness and brightness on each vowel, as [`Wish`] counts them.
    pub usual: [[f32; 2]; VOWELS],
    /// dB laid on the breath.
    pub breath: f32,
    /// How low notes are calmed: a key and what holds from there down, and a higher key and what
    /// holds from there up; first of the dB on the breath, then of how much of the moving chance
    /// there is.
    pub low: [[[f32; 2]; 2]; 2],
    /// For words.
    pub mouth: Option<Mouth>,
    /// The performer's first numbers for how a note is meant, the same for every note; those of the
    /// piece ([`crate::told::marks`]) come after them, as many as its network knows.
    pub manner: Vec<f32>,
    /// What the performer counts a piece's loudness and swing from.
    pub zero: Usual,
    /// Semitones above what sounds that the performer hears and answers: those of a cello's from a violin's,
    /// where a violin's lessons are all that it had.
    pub higher: f32,
    /// dB that bring the artist to its place among the synthesiser's voices.
    pub gain: f64,
    /// How loud a voice's loudest note is asked, in dB over the artist's middle; what that differs from
    /// the piece's own loudness is made up in its sound. So every voice is played where the lessons had
    /// most, whether the piece has it loud or soft: a network that is asked for more than it heard makes
    /// noise. `None` for one that is asked as loud as the piece has it over [`Artist::zero`].
    pub full: Option<f64>,
    /// What the piece's marks mean to a performer that was taught real dynamics; `manner` is then followed by
    /// two numbers ([`Dynamics::told`]).
    pub dynamics: Option<Dynamics>,
    /// How far its sound may go over its middle loudness, in dB: the mean of 0.1 s, and a sample. What
    /// is louder is turned down, so it is the most that real ones do.
    pub most: [f32; 2],
    /// The highest key of its lessons. Who had no higher one leaves a breath that has one to another
    /// artist of its name.
    pub highest: f32,
    /// Seconds by which an instrument's player is before or behind the others, now more and now less, and
    /// by which each of its notes is for itself: the spread of both.
    pub uneven: [f32; 2],
    /// The most seconds, up to [`APART`], that a breath begins before or after its time: singers
    /// who come in together are never quite together.
    pub apart: f64,
}

/// The most that [`Artist::apart`] may be.
pub const APART: f64 = 0.15;

impl Artist {
    /// The last guard of its voice.
    fn limiter(&self) -> Option<Limiter> {
        let [mean, sample] = self.most;
        Limiter::new(self.usual[0][0], mean, sample)
    }

    /// Whether its numbers are finite and fit its networks: what does not fit sings nothing.
    #[must_use]
    pub fn fits(&self) -> bool {
        let note = Note {
            on: 0.0,
            off: 0.2,
            key: 60.0,
        };
        let line = Line {
            notes: vec![note],
            manner: vec![0.0; self.performer.shape().manner],
            vibrato: Vec::new(),
            tones: Vec::new(),
            course: Vec::new(),
            dynamics: vec![0.0],
            back: Vec::new(),
            loud: 0.0,
            vowels: Vec::new(),
            said: Vec::new(),
            end: 0.2,
            seed: 0,
        };
        let moment = Moment {
            key: 60.0,
            level: 0.0,
            bright: 0.0,
        };
        let performance = Performance {
            first: 0.0,
            moments: vec![moment; 20],
        };
        let own = self.manner.len();
        let manner = match self.dynamics {
            Some(_) => own + 2..=own + 2,
            None => own..=own + MARKS,
        };
        manner.contains(&line.manner.len())
            && self.manner.iter().all(|x| x.is_finite())
            && [self.zero.swing, self.higher, self.uneven[0], self.uneven[1]]
                .iter()
                .all(|x| x.is_finite())
            && [self.zero.loud, self.gain, self.full.unwrap_or_default()]
                .iter()
                .all(|x| x.is_finite())
            && (0.0..=APART).contains(&self.apart)
            && Rehearsal::new(self, &line).is_some()
            && Take::new(self, &line, &performance).is_some()
    }
}

/// What an artist sings in one breath.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The notes as the voice meets them.
    pub notes: Vec<Note>,
    /// How each is meant, one after the other ([`Asked::manner`]).
    pub manner: Vec<f32>,
    /// What is left of the performer's vibrato on each ([`Asked::vibrato`]); with none, all of it.
    pub vibrato: Vec<f32>,
    /// The tone each has in place of the instrument's own; with none, all have that.
    pub tones: Vec<Option<Arc<Tone>>>,
    /// The breath's written loudness, in dB over the one that is the artist's middle
    /// ([`crate::told::loud`]). The performance
    /// is brought to it, so 0 for want of a better one would make every breath as loud.
    pub loud: f32,
    /// How the loudness goes about that over the breath ([`TimedScore::course`]).
    ///
    /// [`TimedScore::course`]: crate::TimedScore::course
    pub course: Vec<[f32; 2]>,
    /// The dB that each note was told, for one who draws only its departure from them ([`Artist::dynamics`]).
    pub dynamics: Vec<f32>,
    /// dB laid on the sound, in seconds from the breath's beginning: straight from one to the next, the ends
    /// held; with none it stays.
    pub back: Vec<[f32; 2]>,
    /// The vowels' shares for each [`HOP`] samples of [`RATE`] from the breath's beginning on, best up
    /// to 0.6 s after its end; the last goes on. With none all of it is an ah, as an instrument's is.
    pub vowels: Vec<[f32; VOWELS]>,
    /// The sounds of its words, in order, and the semitones that the pitch sags under each.
    pub said: Vec<(Said, f32)>,
    /// When the last sound ends.
    pub end: f32,
    /// For all that is drawn by chance: another for each breath and for each of those who sing it, or
    /// two of a choir are one.
    pub seed: u64,
}

/// How a line is performed.
#[derive(Clone, Debug, PartialEq)]
pub struct Performance {
    /// When its first moment is.
    pub first: f32,
    /// A moment for each hundredth of a second.
    pub moments: Vec<Moment>,
}

/// A line on its way to a performance.
#[derive(Debug)]
pub struct Rehearsal {
    phrase: Phrase,
    higher: f32,
    first: f32,
}

impl Line {
    /// When the first moment of its performance is; `None` where it has no note.
    fn performed(&self) -> Option<f32> {
        let begin = self.notes.first()?.on;
        Some((libm::floorf(100.0 * begin) - LEAD) / 100.0)
    }

    /// When its sound begins that is performed from `first` on: before its first consonant too, for the voice
    /// to come.
    fn sounds(&self, first: f32) -> f32 {
        let starts = self.said.iter().map(|(said, _)| said.from);
        starts.fold(first, f32::min) - BEFORE
    }

    /// When its sound begins ([`Take::first`]), as it is performed or before it is; `None` where it has no note.
    pub(crate) fn first(&self, performance: Option<&Performance>) -> Option<f32> {
        let first = performance.map(|performance| performance.first);
        Some(self.sounds(first.or(self.performed())?))
    }
}

impl Rehearsal {
    /// Begins one. `None` where the line has no note or does not fit the performer, or a number of it
    /// is none.
    #[must_use]
    pub fn new(artist: &Artist, line: &Line) -> Option<Self> {
        let (first, end) = (line.performed()?, line.notes.last()?.off);
        let from = |note: &Note| Note {
            on: note.on - first,
            off: note.off - first,
            key: note.key + artist.higher,
        };
        let notes: Vec<Note> = line.notes.iter().map(from).collect();
        let course = line.course.iter().map(|&[at, db]| [at - first, db]);
        let course: Vec<[f32; 2]> = course.collect();
        // An hour in one breath is a mistake.
        let long = 100.0 * (end - first) + TAIL;
        let long = Some(long).filter(|long| (0.0..360_000.0).contains(long))?;
        let asked = Asked {
            manner: &line.manner,
            loudness: match artist.dynamics {
                Some(_) => Loudness::Departs(&line.dynamics),
                None if artist.performer.shape().manner > artist.manner.len() => Loudness::Told,
                None => Loudness::Untold,
            },
            vibrato: &line.vibrato,
            place: &artist.place,
            loud: line.loud,
            course: &course,
            brighter: artist.brighter,
            sure: artist.sure,
        };
        let phrase = (artist.performer).begin(&notes, long as usize, &asked, line.seed)?;
        Some(Self {
            phrase,
            higher: artist.higher,
            first,
        })
    }

    /// Goes on by one piece of work, and says whether there is more to do.
    pub fn go_on(&mut self, artist: &Artist) -> bool {
        self.phrase.draw(&artist.performer, DRAWN)
    }

    /// The performance; `None` before it is done.
    #[must_use]
    pub fn performance(&self) -> Option<Performance> {
        let (first, mut moments) = (self.first, self.phrase.sung()?);
        moments.iter_mut().for_each(|x| x.key -= self.higher);
        Some(Performance { first, moments })
    }
}

/// Room to work in, for one take after another by artists whose voices have networks of one size. In a
/// stream each breath on its way has its own, so that any thread can go on with it.
#[derive(Debug)]
pub struct Studio {
    desk: Desk,
    sieve: Sieve,
    /// For the words' network.
    room: Option<Room>,
    /// What the sound is made without.
    #[cfg(feature = "watched")]
    pub off: Off,
}

/// Stages that a sound can be made without, to hear what each does to it. All else of it stays as it was.
#[cfg(feature = "watched")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Off {
    /// The noises of the consonants.
    pub consonants: bool,
    /// The noise in the voice's own sound.
    pub breath: bool,
    /// The limiter after the voice.
    pub limiter: bool,
}

impl Studio {
    /// For an artist, and all whose networks are as large.
    #[must_use]
    pub fn new(artist: &Artist) -> Self {
        Self {
            desk: Desk::new(&artist.voice),
            sieve: Sieve::new(),
            room: artist.mouth.as_ref().map(|mouth| mouth.speech.room()),
            #[cfg(feature = "watched")]
            off: Off::default(),
        }
    }
}

/// What the stages of a [`Take`] made on the way, all from its first sample on.
#[cfg(feature = "watched")]
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Seen {
    /// What the voice was asked for, one for each [`HOP`] samples.
    pub wishes: Vec<Wish>,
    /// The mouth in each of these, for words.
    pub poses: Vec<Pose>,
    /// The voice's own sound.
    pub voice: Vec<f32>,
    /// The same with its consonants and its air: what the limiter is given.
    pub spoken: Vec<f32>,
}

/// A line on its way to its sound.
///
/// Of one with words nothing sounds until the mouth of all of it is known, so it must begin ahead of
/// its time: `cargo xtask voice-bench` had the first sample of a breath of 10 s after 60 ms of work on
/// Linux, of which one piece took 18 ms, and without words after 13 ms. While it lasts it holds some
/// 64 kB for each second of a line with words, and 9 kB of one without, for its frames.
#[derive(Debug)]
pub struct Take {
    first: f32,
    /// What the words need of the line, in seconds from `first`: its sounds, and its end.
    said: Vec<Said>,
    end: f32,
    seed: u64,
    wishes: Vec<Wish>,
    /// The tone of each, or with no tone at all none.
    tones: Vec<Option<Arc<Tone>>>,
    posing: Option<Posing>,
    /// With words, once the mouth is known.
    voice: Option<Voice>,
    breath: Option<Breath>,
    limiter: Limiter,
    /// Frames that the voice has heard.
    heard: usize,
    /// The voice's samples that are not laid under the words yet.
    raw: Vec<f32>,
    /// Samples to come before the first that counts, from the voice and from all after it, and those
    /// that count.
    late: [usize; 2],
    left: usize,
    /// [`Line::back`], and the samples that it was laid on.
    back: Vec<[f32; 2]>,
    laid: usize,
    #[cfg(feature = "watched")]
    seen: Option<Seen>,
}

impl Take {
    /// Begins one. `None` where nothing sounds in the performance, as in that of a single note too
    /// short to come up, where the artist's numbers do not fit its networks, or where a number is none.
    #[must_use]
    pub fn new(artist: &Artist, line: &Line, performance: &Performance) -> Option<Self> {
        let sizes = artist.voice.sizes();
        let whole = |(said, _): &(Said, f32)| said.from.is_finite() && said.to.is_finite();
        let fits = artist.singer.sizes(sizes.nodes, sizes.layers) == sizes;
        if !fits || !line.said.iter().all(whole) {
            return None;
        }
        let first = line.sounds(performance.first);
        let wishes = wishes(artist, line, performance, first)?;
        let posing = match &artist.mouth {
            Some(mouth) => Some(mouth.poser.begin(&wishes, &mouth.place)?),
            None => None,
        };
        let from = |(said, _): &(Said, f32)| Said {
            from: said.from - first,
            to: said.to - first,
            ..*said
        };
        let words = if posing.is_some() { Breath::LATE } else { 0 };
        let tones = line.toned(first, wishes.len());
        let voice = || Voice::new(&artist.voice, wishes.len(), line.seed).toned(tones.clone());
        Some(Self {
            first,
            said: line.said.iter().map(from).collect(),
            end: line.end - first,
            seed: line.seed,
            limiter: artist.limiter()?,
            voice: posing.is_none().then(voice),
            raw: Vec::new(),
            late: [
                Voice::late(&artist.voice, &artist.singer),
                words + Limiter::LATE,
            ],
            left: wishes.len() * HOP,
            back: line.back.clone(),
            laid: 0,
            wishes,
            tones,
            posing,
            breath: None,
            heard: 0,
            #[cfg(feature = "watched")]
            seen: None,
        })
    }

    /// When its first sample is: before the breath's beginning, for the voice to come.
    #[must_use]
    pub fn first(&self) -> f32 {
        self.first
    }

    /// Begins anew shortly before `time`, in seconds from the breath's beginning, where it is more than a
    /// second behind that, and says whether it did: [`Take::first`] is another then, and what was made
    /// before is not followed by what comes. One with words stays: its mouth is moved as a whole.
    pub fn skip(&mut self, artist: &Artist, time: f32) -> bool {
        let gone = ((time - WARM - self.first) * SECOND / HOP as f32).max(0.0) as usize;
        let behind = gone > self.heard + (SECOND / HOP as f32) as usize;
        if !behind || gone >= self.wishes.len() || artist.mouth.is_some() {
            return false;
        }
        let Some(limiter) = artist.limiter() else {
            return false;
        };
        self.wishes.drain(..gone);
        self.tones.drain(..gone.min(self.tones.len()));
        self.first += (gone * HOP) as f32 / SECOND;
        let voice = Voice::new(&artist.voice, self.wishes.len(), self.seed);
        self.voice = Some(voice.toned(self.tones.clone()));
        self.late = [Voice::late(&artist.voice, &artist.singer), Limiter::LATE];
        self.left = self.wishes.len() * HOP;
        self.laid = 0;
        self.limiter = limiter;
        self.raw.clear();
        self.heard = 0;
        true
    }

    /// The same take, which keeps what its stages make.
    #[cfg(feature = "watched")]
    #[must_use]
    pub fn seen(mut self) -> Self {
        self.seen = Some(Seen {
            wishes: self.wishes.clone(),
            ..Seen::default()
        });
        self
    }

    /// What its stages made, if it kept it.
    #[cfg(feature = "watched")]
    pub fn stages(self) -> Option<Seen> {
        let mut seen = self.seen?;
        if self.breath.is_some() {
            seen.spoken.drain(..Breath::LATE.min(seen.spoken.len()));
        }
        Some(seen)
    }

    /// What its limiter has turned down so far.
    #[cfg(feature = "watched")]
    pub(crate) fn held(&self) -> ascmearc_neural::Down {
        self.limiter.held()
    }

    /// Goes on by one piece of work, lays the samples that are done behind those in `sound`, at
    /// [`RATE`], and says whether more are to come.
    ///
    /// # Panics
    ///
    /// When the artist is not the one it was begun with, or the studio is for another size.
    pub fn go_on(&mut self, artist: &Artist, studio: &mut Studio, sound: &mut Vec<f32>) -> bool {
        if let Some((posing, mouth)) = self.posing.as_mut().zip(artist.mouth.as_ref()) {
            if !posing.go_on(&mouth.poser, POSED) {
                let own = |pose: &Pose| artist.singer.standing(*pose);
                let poses = posing.poses().iter().map(own).collect();
                self.posing = None;
                self.speak(artist, mouth, poses);
            }
            return true;
        }
        let Some(voice) = &mut self.voice else {
            return false;
        };
        // After the last frame the voice is silent, whatever it is asked for.
        let last = self.wishes.len() - 1;
        #[cfg_attr(not(feature = "watched"), expect(unused_mut))]
        let mut wishes: [Wish; FRAMES] = from_fn(|k| self.wishes[(self.heard + k).min(last)]);
        #[cfg(feature = "watched")]
        {
            if studio.off.breath {
                wishes.iter_mut().for_each(|wish| wish.breath = -60.0);
            }
            if let Some(breath) = &mut self.breath {
                breath.silent = studio.off.consonants;
            }
            if studio.off.limiter && self.heard == 0 {
                // One that nothing reaches: the sound comes as late as ever.
                self.limiter = Limiter::new(0.0, 200.0, 200.0).expect("they are finite");
            }
        }
        self.heard += FRAMES;
        let mut block = [0.0; FRAMES * HOP];
        let desk = &mut studio.desk;
        voice.sing(&artist.voice, &artist.singer, &wishes, &mut block, desk);
        let new = after(&mut self.late[0], &block);
        #[cfg(feature = "watched")]
        (self.seen.iter_mut()).for_each(|seen| seen.voice.extend(new));
        self.raw.extend(new);
        let whole = self.raw.len() - self.raw.len() % Breath::STEP;
        let (steps, _) = self.raw[..whole].as_chunks_mut::<{ Breath::STEP }>();
        let words = self.breath.as_mut().zip(studio.room.as_mut());
        if let (Some((breath, room)), Some(mouth)) = (words, &artist.mouth) {
            for step in steps {
                breath.pass(step, &mut studio.sieve, (&mouth.speech, room));
            }
        }
        #[cfg(feature = "watched")]
        (self.seen.iter_mut()).for_each(|seen| seen.spoken.extend(&self.raw[..whole]));
        self.limiter.limit(&mut self.raw[..whole]);
        let done = after(&mut self.late[1], &self.raw[..whole]);
        let done = &done[..done.len().min(self.left)];
        self.left -= done.len();
        let from = sound.len();
        sound.extend(done);
        self.raw.drain(..whole);
        self.lay(&mut sound[from..]);
        self.left > 0
    }

    /// Lays [`Line::back`] on the next samples.
    fn lay(&mut self, sound: &mut [f32]) {
        let ([first, ..], [.., last]) = (&self.back[..], &self.back[..]) else {
            return;
        };
        let mut two = self.back.windows(2).peekable();
        for sample in sound {
            let at = self.first + self.laid as f32 / SECOND;
            self.laid += 1;
            while two.next_if(|two| two[1][0] <= at).is_some() {}
            let db = match two.peek() {
                None => last[1],
                Some(_) if at <= first[0] => first[1],
                Some(two) => {
                    let ([from, a], [to, b]) = (two[0], two[1]);
                    a + (b - a) * (at - from) / (to - from)
                }
            };
            *sample *= exp(db * (core::f32::consts::LN_10 / 20.0));
        }
    }

    /// The mouth's poses are known: with them the vowels get clearer, and the words are said.
    fn speak(&mut self, artist: &Artist, mouth: &Mouth, poses: Vec<Pose>) {
        #[cfg(feature = "watched")]
        (self.seen.iter_mut()).for_each(|seen| seen.poses.clone_from(&poses));
        let [learned, mixed] = mouth.clearer;
        let each = poses.iter().zip(&self.wishes);
        let colours: Vec<Colour> = each
            .map(|(pose, wish)| Colour {
                pose: *pose,
                share: Colour::share(&wish.vowels, learned, mixed),
            })
            .collect();
        let louder = |wish: &Wish| {
            let each = wish.vowels.iter().zip(&artist.usual);
            wish.level - each.map(|(share, usual)| share * usual[0]).sum::<f32>()
        };
        let louder: Vec<f32> = self.wishes.iter().map(louder).collect();
        let voice = Voice::new(&artist.voice, colours.len(), self.seed);
        self.voice = Some(voice.coloured(colours).toned(self.tones.clone()));
        // Another row of chance than the voice's two.
        self.breath = Breath::new(
            &mouth.speech,
            &self.said,
            self.end,
            self.seed ^ (1 << 63),
            (poses, &louder),
        );
    }
}

/// What is left of `sound` once so many samples have come before it.
fn after<'a>(late: &mut usize, sound: &'a [f32]) -> &'a [f32] {
    let first = sound.len().min(*late);
    *late -= first;
    &sound[first..]
}

impl Line {
    /// The tone of each of so many frames from `first` on; none where no note has one. It changes with the
    /// note, in the middle of what is silent before it.
    fn toned(&self, first: f32, frames: usize) -> Vec<Option<Arc<Tone>>> {
        if self.tones.iter().all(Option::is_none) {
            return Vec::new();
        }
        let turns = (self.notes.iter().zip(self.notes.iter().skip(1)))
            .map(|(note, next)| (note.off.min(next.on) + next.on) / 2.0);
        let turns: Vec<f32> = turns.collect();
        let one = |frame: usize| {
            let at = first + (frame * HOP) as f32 / SECOND;
            let note = turns.partition_point(|turn| *turn <= at);
            self.tones.get(note).cloned().flatten()
        };
        (0..frames).map(one).collect()
    }
}

/// What the voice is asked for in each frame, from `first` until [`AFTER`] the line's end; `None` where
/// one of its numbers is none.
fn wishes(
    artist: &Artist,
    line: &Line,
    performance: &Performance,
    first: f32,
) -> Option<Vec<Wish>> {
    let moments = &performance.moments;
    let sounds = |moment: &Moment| moment.level > Performer::SILENT;
    let notes = [line.notes.first()?.on, line.notes.last()?.off];
    let time = |k: usize| performance.first + k as f32 / 100.0;
    let from = time(moments.iter().position(sounds)?);
    let to = time(moments.iter().rposition(sounds)?);
    let one = |frame: usize| {
        let t = first + (frame * HOP) as f32 / SECOND;
        let moment = moment(moments, 100.0 * (t - performance.first));
        let away = (from - t).max(t - to);
        let level = if artist.mouth.is_none() {
            played(moment.level, t, notes)
        } else if away > 0.0 {
            Some(Performer::SILENT - STEEP * away)
        } else {
            Some(moment.level)
        };
        let key = moment.key - line.sag(t);
        let own = libm::roundf(t * SECOND / HOP as f32).max(0.0) as usize;
        let vowels = (line.vowels.get(own).or(line.vowels.last())).map_or(AH, |shares| *shares);
        let usual = |k: usize| -> f32 {
            let each = vowels.iter().zip(&artist.usual);
            each.map(|(share, usual)| share * usual[k]).sum()
        };
        let [breath, life] = artist.low.map(|low| between(low, key));
        let wish = Wish {
            hertz: 440.0 * exp((key - 69.0) * (core::f32::consts::LN_2 / 12.0)),
            level: level.map_or(Wish::QUIET, |level| (level + usual(0)).max(Wish::QUIET)),
            bright: moment.bright + usual(1),
            voiced: if level.is_some() { 1.0 } else { 0.0 },
            vowels,
            life,
            breath: breath + artist.breath,
        };
        let numbers = [
            moment.level,
            wish.hertz,
            wish.bright,
            wish.breath,
            wish.life,
        ];
        let whole = numbers.iter().chain(&vowels).all(|x| x.is_finite());
        whole.then_some(wish)
    };
    let frames = (line.end + AFTER as f32 - first) * SECOND / HOP as f32;
    let frames = Some(frames).filter(|frames| (1.0..720_000.0).contains(frames))?;
    (0..frames as usize).map(one).collect()
}

/// Between two moments straight, and outside them the nearest.
fn moment(moments: &[Moment], at: f32) -> Moment {
    let at = at.clamp(0.0, moments.len() as f32 - 1.0);
    let next = moments[(at as usize + 1).min(moments.len() - 1)];
    moments[at as usize].towards(&next, at - at as usize as f32)
}

/// How loud an instrument is at `t` whose performer is at `level`: its first note begins `on`, its last
/// ends `off`. `None` where it is silent.
fn played(level: f32, t: f32, [on, off]: [f32; 2]) -> Option<f32> {
    let [before, after, long] = PLAYS;
    if level <= Performer::SILENT || t < on - before || t > off + after {
        return None;
    }
    let rises = level - RISES * (1.0 - ((t - on + before) / long).clamp(0.0, 1.0));
    Some(rises).filter(|level| *level > Performer::SILENT)
}

impl Line {
    /// How far the pitch sags under the sounds, in semitones.
    fn sag(&self, t: f32) -> f32 {
        let one = |(said, deep): &(Said, f32)| {
            // One of no length has no middle to sag in.
            let far = ((t - said.from) / (said.to - said.from).max(1e-6)).clamp(0.0, 1.0);
            let (sin, _) = sin_cos(0.5 * far);
            deep * sin * sin
        };
        self.said.iter().map(one).sum()
    }
}

/// What holds at a key, between the two that are given: from one to the other with no corner.
fn between([[low, under], [high, over]]: [[f32; 2]; 2], key: f32) -> f32 {
    under + (over - under) * smooth((key - low) / (high - low))
}

#[cfg(test)]
#[path = "sing_tests.rs"]
pub(crate) mod tests;
