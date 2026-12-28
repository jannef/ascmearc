//! A tone in place of an instrument's own, on a patch and on a network's voice: where it is heard, and
//! that nothing else moves.

use ascmearc_score::perform::file::Spanned;
use ascmearc_synth::Formant;

use crate::chorus::tests::SECTION;
use crate::networks_tests::HEAD;
use crate::packed::{PlaybackLimits, pack_sung};
use crate::playback::{Playback, Refusal};
use crate::sing::tests::artist;
use crate::test_support::{patches, score};
use crate::timed::{Quality, TimedScore};
use crate::tones::{Tone, Tones};
use crate::words::Alphabet;
use crate::{Artists, Cast, MusicStream};

const HZ: u32 = 8000;
const VOICE: &str = "[[voice]]\nid = \"1\"\ngate = \"1/2\"\n";
/// A note begins at each second but the third, a half long; the last two are open again.
const NOTES: &str = "A A z A | A A A z |\n";
const MUTED: &str =
    "[[expression]]\nword = \"mit Dämpfer\"\nat = \"1:3\"\nvoices = \"all\"\ntone = \"muted\"\n";
const OPEN: &str =
    "[[expression]]\nword = \"ohne Dämpfer\"\nat = \"2:2\"\nvoices = \"all\"\ntone = \"open\"\n";

fn mutes() -> Tones {
    let bell = Formant {
        freq: 440.0,
        gain: -12.0,
        q: 0.5,
    };
    let tone = Tone {
        id: "muted".into(),
        patches: vec!["sine".into()],
        bells: vec![bell],
    };
    Tones { tone: vec![tone] }
}

fn packed(playback: &Playback, cues: &str, tones: &Tones) -> Result<Vec<u8>, Refusal> {
    let score = score(&format!("{HEAD}{NOTES}"), &format!("{VOICE}{cues}"));
    let (limits, ipa) = (PlaybackLimits::DEFAULT, Alphabet::default());
    pack_sung(&score, playback, &patches(), &limits, &ipa, tones)
}

fn on_a_patch() -> Playback {
    Playback::default().voice("1", "sine")
}

/// By a network, in place of the patch.
fn by_a_network() -> Playback {
    let mut playback = on_a_patch();
    let voice = playback.voice.remove(0);
    let mut own = voice.get_ref().clone();
    own.network = Some(Spanned::new(0..0, "someone".into()));
    playback.voice.push(Spanned::new(0..0, own));
    playback
}

fn stream(playback: &Playback, cues: &str) -> MusicStream<Vec<u8>> {
    let packed = packed(playback, cues, &mutes()).expect("it packs");
    let timed = TimedScore::build(&packed, HZ, Quality::Auto).expect("it is timed");
    let artists = Artists::from([("someone".into(), vec![artist(false)])]);
    let stream = MusicStream::new(timed).expect("it streams");
    (stream.sung_by(Cast::new(artists, 2, SECTION))).expect("it is played")
}

fn heard(stream: &mut MusicStream<Vec<u8>>, seconds: usize) -> Vec<f32> {
    let mut out = vec![0.0; 2 * seconds * HZ as usize];
    stream.render(&mut out);
    out
}

/// dB of the second from `at` on.
fn loud(out: &[f32], at: usize) -> f64 {
    let second = &out[2 * at * HZ as usize..][..2 * HZ as usize];
    let power = second
        .iter()
        .map(|x| f64::from(*x) * f64::from(*x))
        .sum::<f64>();
    10.0 * libm::log10(power)
}

#[test]
fn a_mute_is_heard_under_its_notes_alone() {
    for playback in [on_a_patch(), by_a_network()] {
        let open = heard(&mut stream(&playback, ""), 8);
        let muted = heard(&mut stream(&playback, &format!("{MUTED}{OPEN}")), 8);
        // Before the first muted note, and after the last, not a bit is another. A network's voice
        // changes in the rest.
        let bits = |out: &[f32], from: f64, to: f64| {
            let at = |seconds: f64| 2 * (seconds * f64::from(HZ)) as usize;
            out[at(from)..at(to)].to_vec()
        };
        for (from, to) in [(0.0, 2.0), (5.9, 8.0)] {
            assert!(bits(&open, from, to) == bits(&muted, from, to), "{from}");
        }
        for at in [3, 4] {
            let less = loud(&open, at) - loud(&muted, at);
            assert!((1.5..12.5).contains(&less), "{less} dB at {at}");
        }
    }
    // A patch's own loudness is measured without it: a sine at the bell's middle loses all of it.
    let of = |cues| loud(&heard(&mut stream(&on_a_patch(), cues), 8), 4);
    let less = of("") - of(MUTED);
    assert!((11.5..12.5).contains(&less), "{less}");
}

/// Music that begins in the middle has the tone it would have come to.
#[test]
fn a_mark_under_a_mute_has_the_mute() {
    for playback in [on_a_patch(), by_a_network()] {
        let mut whole = stream(&playback, MUTED);
        heard(&mut whole, 4);
        let mark = whole.mark();
        let on = heard(&mut whole, 2);
        let mut later = stream(&playback, MUTED);
        later.reset_at(mark).expect("the mark holds");
        let from_there = heard(&mut later, 2);
        let mut open = stream(&playback, "");
        open.reset_at(mark).expect("the mark holds");
        let without = heard(&mut open, 2);
        assert!((loud(&on, 1) - loud(&from_there, 1)).abs() < 0.1);
        assert!(loud(&without, 1) - loud(&from_there, 1) > 4.0);
    }
}

#[test]
fn a_tone_that_the_instrument_lacks_is_refused() {
    let none = Tones::default();
    for playback in [
        on_a_patch(),
        by_a_network(),
        Playback::default().network("1", "x"),
    ] {
        let refusal = packed(&playback, MUTED, &none).expect_err("no such tone");
        let tone = "muted".into();
        assert_eq!(refusal, Refusal::NoTone { voice: 0, tone });
        packed(&playback, "", &none).expect("no tone is asked for");
    }
}

#[test]
fn the_tones_are_checked() {
    mutes().check().expect("they hold");
    let mut twice = mutes();
    twice.tone.extend(mutes().tone);
    assert!(twice.check().unwrap_err().contains("a second tone"));
    let mut wild = mutes();
    wild.tone[0].bells[0].gain = -30.0;
    assert!(wild.check().unwrap_err().contains("gain = -30"));
    wild.tone[0].bells.clear();
    assert!(wild.check().unwrap_err().contains("0 bells"));
}
