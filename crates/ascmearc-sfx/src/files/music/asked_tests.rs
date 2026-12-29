//! No piece asks a network for a loudness that its performer's lessons did not hold. Past them it does not
//! know how to sing or play, and what comes is held down by a limiter.

use std::collections::BTreeMap;

use ascmearc_score::expand::Limits;
use ascmearc_score::fixed::Fixed;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::score::{Note, NoteParam, Score};
use ascmearc_score::time::Time;
use serde::Deserialize;

const DEFAULTS: &str = include_str!("../../../../../assets/music/defaults.toml");
const ARTISTS: &str = include_str!("../../../../../assets/data/sounds/artists.toml");

/// Of `artists.toml`, what is asked of whom.
#[derive(Deserialize)]
struct Artists {
    lessons: BTreeMap<String, Lessons>,
    artist: Vec<Artist>,
}

#[derive(Deserialize)]
struct Lessons {
    performer: Option<String>,
    loud: f64,
    full: Option<f64>,
    taught: Option<[f64; 2]>,
    dynamics: Option<toml::Value>,
}

#[derive(Deserialize)]
struct Artist {
    id: String,
    lessons: String,
}

/// A piece's file.
#[derive(Deserialize)]
struct Piece {
    score: Performance,
    play: Play,
}

#[derive(Deserialize)]
struct Play {
    #[serde(default)]
    voice: Vec<Voice>,
}

#[derive(Deserialize)]
struct Voice {
    id: String,
    network: Option<String>,
}

fn db(x: Fixed) -> f64 {
    x.ratio().num() as f64 / x.ratio().den() as f64
}

/// The dB that `note` is played at where it begins, and at both ends of all that bends it, without what is the
/// mix's: a breath of words is one note, bent to each that is written.
fn levels(score: &Score, note: &Note) -> Vec<(Time, f64)> {
    let ramps =
        |param| (score.note_ramps.iter()).filter(move |r| r.note == note.id && r.param == param);
    let mixed = |at: Time| {
        let mut over = ramps(NoteParam::Mix).filter(|r| r.from <= at && at < r.to);
        over.next().map_or(0.0, |r| db(r.start))
    };
    let own = db(note.gain) - db(note.mix);
    let bent = ramps(NoteParam::Gain).flat_map(|r| {
        let own = own - mixed(r.from);
        [(r.from, own + db(r.start)), (r.to, own + db(r.end))]
    });
    let mut all: Vec<_> = bent.collect();
    if all.iter().all(|(at, _)| *at != note.onset) {
        all.push((note.onset, own));
    }
    all
}

/// The dB over its artist's middle, that a note is told and that a hairpin takes it to, is within `taught`.
/// Where the lessons have `dynamics` there is nothing to hold: that table's ends do.
#[test]
fn nobody_is_asked_for_a_loudness_they_were_not_taught() {
    let artists: Artists = toml::from_str(ARTISTS).expect("the artists");
    let defaults: Defaults = toml::from_str(DEFAULTS).expect("the defaults");
    let (mut asked, mut wrong) = (0, Vec::new());
    let music = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/music");
    for entry in std::fs::read_dir(music).expect("assets/music") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|e| e != "abc") {
            continue;
        }
        let name = path.file_stem().expect("a name").to_string_lossy();
        let abc = std::fs::read_to_string(&path).expect("the score reads");
        let file = std::fs::read_to_string(path.with_extension("toml")).expect("its file reads");
        let piece: Piece = toml::from_str(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        let compiled = compile_piece(
            &Sources::new(&abc, &file, DEFAULTS),
            &piece.score,
            &defaults,
            &Limits::DEFAULT,
        )
        .unwrap_or_else(|e| panic!("{name}: {}", e.first()));
        let score = &compiled.score;
        for (channel, own) in score.channels.iter().enumerate() {
            let voice = piece.play.voice.iter().find(|voice| voice.id == own.id);
            let Some(network) = voice.and_then(|voice| voice.network.as_ref()) else {
                continue;
            };
            let artist = artists.artist.iter().find(|artist| artist.id == *network);
            let lessons = &artists.lessons[&artist.expect("an artist").lessons];
            if lessons.dynamics.is_some() {
                continue;
            }
            let teacher = lessons.performer.as_ref();
            let taught = teacher
                .map_or(lessons, |name| &artists.lessons[name])
                .taught;
            let [soft, loud] = taught.unwrap_or_else(|| panic!("{network}: no `taught`"));
            let own_notes =
                (score.notes.iter()).filter(|note| usize::from(note.channel) == channel);
            let told: Vec<(Time, f64)> = own_notes.flat_map(|note| levels(score, note)).collect();
            let top = told
                .iter()
                .map(|(_, level)| *level)
                .fold(f64::MIN, f64::max);
            let middle = lessons.full.map_or(lessons.loud, |full| top - full);
            asked += told.len();
            for (at, level) in told {
                let over = level - middle;
                if !(soft..=loud).contains(&over) {
                    let at = compiled.position(at);
                    wrong.push(format!("{name}, voice {}, {at}: {over:+.1} dB", own.id));
                }
            }
        }
    }
    assert!(asked > 0, "somebody sings");
    assert!(
        wrong.is_empty(),
        "asked for more or less than the lessons' `taught` (data/sounds/artists.toml):\n{}",
        wrong.join("\n")
    );
}
