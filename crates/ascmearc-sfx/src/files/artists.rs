//! `data/sounds/artists.toml`: who sings and plays by networks ([`Artist`]), each a place among those
//! that the networks of its `lessons` learned from and a few numbers of its own. A piece's voice names
//! one of them as its `network`.
//!
//! The networks themselves are no text: whoever holds their files gives them ([`Sounds::cast`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ascmearc_music::packed::TIERS;
use ascmearc_music::section::TAIL;
use ascmearc_music::sing::{APART, Artist, Mouth};
use ascmearc_music::told::{Dynamics, Usual};
use ascmearc_music::{Artists, Cast, Section};
use ascmearc_neural::{Fault, Network, Performer, Poser, Singer, Speech};
use serde::Deserialize;

use super::load::ARTISTS;
use super::mix::within;
use super::{Refused, Sounds};

/// `artists.toml`; the file says what each number is.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArtistsFile {
    all: Option<All>,
    #[serde(default)]
    lessons: BTreeMap<String, Lessons>,
    #[serde(default)]
    artist: Vec<Row>,
}

/// What holds for all who sing and play.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct All {
    players: [u16; TIERS],
    copies: u16,
    wide: f64,
    late: [f64; 2],
    wander: f64,
    turns: [f64; 2],
}

impl All {
    fn check(&self) -> Result<(), String> {
        for players in self.players {
            within("players", f64::from(players), (1.0, 64.0))?;
        }
        within("copies", f64::from(self.copies), (0.0, 8.0))?;
        within("wide", self.wide, (0.0, 1.0))?;
        within("wander", self.wander, (0.0, 0.01))?;
        for late in self.late {
            within("late", late, (self.wander, TAIL - self.wander))?;
        }
        (self.turns.iter()).try_for_each(|&turns| within("turns", turns, (0.0, 5.0)))
    }
}

/// What holds for all whose networks had the same lessons.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lessons {
    /// Whose files the voice's and the performer's networks are: these lessons' own, unless named.
    voice: Option<String>,
    performer: Option<String>,
    rest: [f32; 4],
    breath: [[f32; 2]; 2],
    calm: [[f32; 2]; 2],
    manner: Vec<f32>,
    brighter: f32,
    #[serde(default)]
    sure: bool,
    #[serde(default)]
    speed: f32,
    #[serde(default)]
    steady: bool,
    #[serde(default)]
    beating: bool,
    loud: f64,
    #[serde(default)]
    swing: f32,
    full: Option<f64>,
    /// Whoever writes music for them keeps within it; the networks do not hear of it.
    taught: Option<[f64; 2]>,
    dynamics: Option<[[f64; 3]; 5]>,
    most: [f32; 2],
    #[serde(default)]
    uneven: [f32; 2],
    #[serde(default)]
    varied: f32,
    /// With it they sing words.
    clearer: Option<[f32; 2]>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    lessons: String,
    voice: Vec<f32>,
    performer: Vec<f32>,
    #[serde(default)]
    mouth: Vec<f32>,
    size: f32,
    usual: [[f32; 2]; 5],
    breath: f32,
    apart: f64,
    #[serde(default)]
    higher: f32,
    #[serde(default = "last")]
    highest: f32,
    gain: f64,
}

fn last() -> f32 {
    127.0
}

impl Lessons {
    fn check(&self) -> Result<(), String> {
        all("rest", &self.rest, (-10.0, 10.0))?;
        for (name, [[low, a], [high, b]], range) in [
            ("breath", self.breath, (-60.0, 60.0)),
            ("calm", self.calm, (0.0, 1.0)),
        ] {
            all(name, &[low, high], (0.0, 127.0))?;
            all(name, &[a, b], range)?;
            if low >= high {
                return Err(format!("`{name}`: the lower key comes first"));
            }
        }
        all("manner", &self.manner, (-10.0, 10.0))?;
        all("brighter", &[self.brighter], (-10.0, 10.0))?;
        all("speed", &[self.speed], (0.0, 100.0))?;
        within("loud", self.loud, (-100.0, 100.0))?;
        all("swing", &[self.swing], (0.0, 40.0))?;
        within("full", self.full.unwrap_or_default(), (-20.0, 20.0))?;
        if let Some([soft, loud]) = self.taught {
            within("taught", soft, (-60.0, 0.0))?;
            within("taught", loud, (0.0, 60.0))?;
        }
        for (k, row) in self.dynamics.iter().flatten().enumerate() {
            (row.iter()).try_for_each(|&db| within("dynamics", db, (-40.0, 40.0)))?;
            let before = k
                .checked_sub(1)
                .zip(self.dynamics)
                .map(|(k, all)| all[k][0]);
            if before.is_some_and(|before| before >= row[0]) {
                return Err("`dynamics`: the softer mark comes first".into());
            }
        }
        if self.dynamics.is_some() && self.full.is_some() {
            return Err("`full` and `dynamics` both say how loud it is asked".into());
        }
        all("most", &self.most, (0.0, 60.0))?;
        all("uneven", &self.uneven, (0.0, 0.05))?;
        all("varied", &[self.varied], (0.0, 1.0))?;
        all("clearer", &self.clearer.unwrap_or_default(), (0.0, 1.0))
    }
}

impl Row {
    fn check(&self) -> Result<(), String> {
        all("voice", &self.voice, (-10.0, 10.0))?;
        all("performer", &self.performer, (-10.0, 10.0))?;
        all("mouth", &self.mouth, (-10.0, 10.0))?;
        all("size", &[self.size], (0.5, 2.0))?;
        all("usual", self.usual.as_flattened(), (-100.0, 100.0))?;
        all("breath", &[self.breath], (-60.0, 60.0))?;
        within("apart", self.apart, (0.0, APART))?;
        all("higher", &[self.higher], (-48.0, 48.0))?;
        all("highest", &[self.highest], (0.0, 127.0))?;
        within("gain", self.gain, (-60.0, 60.0))
    }
}

/// Whether each of the numbers is in its range.
fn all(name: &str, numbers: &[f32], range: (f64, f64)) -> Result<(), String> {
    (numbers.iter()).try_for_each(|&x| within(name, f64::from(x), range))
}

impl ArtistsFile {
    pub(super) fn check(&self) -> Result<(), String> {
        match &self.all {
            Some(all) => all.check().map_err(|why| format!("all: {why}"))?,
            None if self.artist.is_empty() => {}
            None => return Err("there is no `[all]`".into()),
        }
        for (name, lessons) in &self.lessons {
            let blame = |why| format!("lessons \"{name}\": {why}");
            lessons.check().map_err(blame)?;
        }
        for (k, row) in self.artist.iter().enumerate() {
            let id = &row.id;
            // Those who share a voice stand together.
            let before = self.artist[..k].iter().rev().skip_while(|o| o.id == *id);
            if before.clone().any(|other| other.id == *id) {
                return Err(format!("a second artist \"{id}\""));
            }
            if !self.lessons.contains_key(&row.lessons) {
                return Err(format!("\"{id}\": no lessons \"{}\"", row.lessons));
            }
            row.check().map_err(|why| format!("\"{id}\": {why}"))?;
        }
        Ok(())
    }
}

/// The networks of one kind that are read already, by the lessons whose files they are.
type Read<T> = BTreeMap<String, Arc<T>>;

/// The network `lessons`_`kind`, read once from the file of that name.
fn network<T>(
    seen: &mut Read<T>,
    (lessons, kind): (&str, &str),
    files: &[(&str, &[u8])],
    read: impl Fn(&[u8]) -> Result<T, Fault>,
) -> Result<Arc<T>, Refused> {
    if let Some(network) = seen.get(lessons) {
        return Ok(Arc::clone(network));
    }
    let name = format!("{lessons}_{kind}.net");
    let file = files.iter().find(|(path, _)| *path == name);
    let (_, bytes) = file.ok_or_else(|| Refused::new(ARTISTS, format!("there is no {name}")))?;
    let network = Arc::new(read(bytes).map_err(|why| Refused::new(&name, why.to_string()))?);
    seen.insert(lessons.to_string(), Arc::clone(&network));
    Ok(network)
}

impl Sounds {
    /// Who performs a piece at a tier of the Music quality setting: the artists with their networks,
    /// `files` by their names, as they are in `music/networks/`. It takes a while: never on the game's
    /// thread.
    pub fn cast(&self, files: &[(&str, &[u8])], tier: usize) -> Result<Cast, Refused> {
        let section =
            (self.section(tier)).ok_or_else(|| Refused::new(ARTISTS, "there is no `[all]`"))?;
        Ok(Cast::new(self.artists(files)?, section))
    }

    /// How those who share a voice are made at a tier: for a [`Cast`] that is there, which so keeps what it
    /// performed. `None` where there are no artists.
    pub fn section(&self, tier: usize) -> Option<Section> {
        let all = self.artists.all?;
        Some(Section {
            players: all.players[tier.min(TIERS - 1)],
            copies: all.copies,
            wide: all.wide,
            late: all.late,
            wander: all.wander,
            turns: all.turns,
        })
    }

    fn artists(&self, files: &[(&str, &[u8])]) -> Result<Artists, Refused> {
        let (mut voices, mut performers, mut mouths) = Default::default();
        let (mut lengths, mut moves) = Default::default();
        let mut speeches = Read::<Speech>::new();
        let mut all = Artists::new();
        for row in &self.artists.artist {
            let from = row.lessons.as_str();
            let Some(lessons) = self.artists.lessons.get(from) else {
                continue;
            };
            let voice = lessons.voice.as_deref().unwrap_or(from);
            let performer = lessons.performer.as_deref().unwrap_or(from);
            let mouth = match lessons.clearer {
                Some(clearer) => Some(Mouth {
                    poser: network(&mut mouths, (from, "mouth"), files, Poser::read)?,
                    place: row.mouth.clone(),
                    speech: match speeches.get(from) {
                        Some(speech) => Arc::clone(speech),
                        None => {
                            let lengths =
                                network(&mut lengths, (from, "lengths"), files, Network::read)?;
                            let moves = network(&mut moves, (from, "moves"), files, Network::read)?;
                            let speech = Speech::new(lengths, moves, lessons.varied).ok_or_else(|| {
                                let why = "the networks of its words are of other sizes than those of any";
                                Refused::new(ARTISTS, format!("lessons \"{from}\": {why}"))
                            })?;
                            let speech = Arc::new(speech);
                            speeches.insert(from.to_string(), Arc::clone(&speech));
                            speech
                        }
                    },
                    clearer,
                }),
                None => None,
            };
            let mut singer = Singer::new(row.size, lessons.rest, &row.voice).slowed(lessons.speed);
            if lessons.steady {
                singer = singer.calmed();
            }
            if lessons.beating {
                singer = singer.beating();
            }
            let artist = Artist {
                voice: network(&mut voices, (voice, "voice"), files, Network::read)?,
                singer,
                performer: network(
                    &mut performers,
                    (performer, "performer"),
                    files,
                    Performer::read,
                )?,
                place: row.performer.clone(),
                brighter: lessons.brighter,
                sure: lessons.sure,
                usual: row.usual,
                breath: row.breath,
                low: [lessons.breath, lessons.calm],
                mouth,
                manner: lessons.manner.clone(),
                zero: Usual {
                    loud: lessons.loud,
                    swing: lessons.swing,
                },
                higher: row.higher,
                full: lessons.full,
                dynamics: lessons.dynamics.map(Dynamics),
                most: lessons.most,
                highest: row.highest,
                uneven: lessons.uneven,
                gain: row.gain,
                apart: row.apart,
            };
            if !artist.fits() {
                let why = format!(
                    "\"{}\": its networks take more or fewer numbers than `voice`, `performer`, \
                     `mouth`, or its lessons' `manner` has",
                    row.id
                );
                return Err(Refused::new(ARTISTS, why));
            }
            all.entry(row.id.clone()).or_default().push(artist);
        }
        Ok(all)
    }
}
