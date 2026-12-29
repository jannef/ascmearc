//! The orchestra: what a piece's own file does not say of a voice, and the shipped one's use.

use super::*;
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};

const TWO: &str = "[[voice]]\nid = \"A\"\npatch = \"flute\"\nnetwork = \"flutes\"\npan = -0.5\ngain = -3.0\n\
                   players = 2\n[[voice]]\nid = \"B\"\npatch = \"tuba\"\npan = 0.5\n";

/// The ids, seats, levels, players, and networks of the piece with the voices `ids`, performed as `text` says.
fn played(ids: &str, text: &str) -> Vec<(String, f64, f64, u16, Option<String>)> {
    let abc: String = ids.chars().map(|id| format!("V:{id}\nCDEF|\n")).collect();
    let abc = format!("%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n{abc}");
    let mut file = (Orchestra::read(TWO).expect("it reads").perform(text)).expect("a performance");
    let sources = Sources::new(&abc, text, "");
    let score = file.score.get_ref();
    let score = compile_piece(&sources, score, &Defaults::standard(), &Limits::DEFAULT);
    let score = score.expect("a piece").score;
    file.join(&score, &sources).expect("every voice is played");
    let of = |x: Fixed| x.raw() as f64 / Fixed::ONE.raw() as f64;
    let one = |c: &ascmearc_score::score::Channel| {
        let k = file.play.get_ref().find(&c.id).expect("it is played");
        let network = &file.play.get_ref().voice[k].get_ref().network;
        let network = network.as_ref().map(|name| name.get_ref().clone());
        (c.id.clone(), of(c.pan), of(c.gain), c.players, network)
    };
    score.channels.iter().map(one).collect()
}

#[test]
fn a_piece_says_only_in_what_its_voices_differ() {
    let flutes = Some("flutes".to_string());
    let a = ("A".to_string(), -0.5, -3.0, 2, flutes.clone());
    let b = ("B".to_string(), 0.5, 0.0, 1, None);
    let empty = "[score]\n[play]\n";
    assert_eq!(played("BA", empty), [b.clone(), a.clone()]);
    assert_eq!(played("A", empty), [a], "it need not have them all");
    let level = "[[score.voice]]\nid = \"A\"\ngain = 0\n[play]\n";
    let louder = ("A".to_string(), -0.5, 0.0, 2, flutes);
    assert_eq!(played("AB", level), [louder, b]);
}

#[test]
fn a_voice_stands_in_the_orchestra_once() {
    let twice = format!("{TWO}[[voice]]\nid = \"A\"\npan = 0.0\n");
    let error = Orchestra::read(&twice).expect_err("twice").to_string();
    assert!(error.contains("voice `A` stands here twice"), "{error}");
}

/// Nobody sits in the orchestra whom no score has, and no piece says of a voice what the orchestra says already.
#[test]
fn the_shipped_orchestra_is_what_the_pieces_need() {
    let music = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music");
    let read = |path: &std::path::Path| std::fs::read_to_string(path).expect("it reads");
    let orchestra = Orchestra::read(&read(&music.join("orchestra.toml"))).expect("the orchestra");
    let mut idle: BTreeSet<&str> = orchestra.voice.iter().map(|v| &*v.id).collect();
    let mut said = Vec::new();
    for entry in std::fs::read_dir(&music).expect("assets/music") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|e| e != "abc") {
            continue;
        }
        for line in read(&path).lines() {
            let id = line
                .strip_prefix("V:")
                .and_then(|v| v.split_whitespace().next());
            id.map(|id| idle.remove(id));
        }
        let file: PerformanceFile =
            toml::from_str(&read(&path.with_extension("toml"))).expect("a file");
        for own in &file.score.get_ref().voice {
            let own = own.get_ref();
            let Some(known) = orchestra.find(own.id.get_ref()).map(Member::seated) else {
                continue;
            };
            let same = |a: &Option<Spanned<Fixed>>, b: &Option<Spanned<Fixed>>| {
                a.is_some() && a.as_ref().map(Spanned::get_ref) == b.as_ref().map(Spanned::get_ref)
            };
            if same(&own.pan, &known.pan) || same(&own.gain, &known.gain) {
                said.push(format!("{}: {}", path.display(), own.id.get_ref()));
            }
        }
    }
    assert!(idle.is_empty(), "in no score: {idle:?}");
    assert!(said.is_empty(), "said twice:\n{}", said.join("\n"));
}
