//! Networks' singers who sing together.

use crate::networks::{Sung, Written};
use crate::networks_tests::alphabet;
use crate::packed::{PlaybackLimits, pack_sung};
use crate::playback::Playback;
use crate::test_support::{patches, score};
use crate::timed::{Quality, TimedScore};
use crate::together::{Together, chance};

const RATE: u32 = 8000;
const RULE: Together = Together {
    vibrato: 0.5,
    apart: [0.035, 0.030, 0.045],
};

/// `voices` sung to words, a voice each, with the rule `together`.
fn sung(voices: &[&str], more: &str, together: Together) -> TimedScore<Vec<u8>> {
    let mut abc = String::from("X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n");
    let (mut perf, mut play) = (String::new(), Playback::default().language("one"));
    for (k, voice) in voices.iter().enumerate() {
        abc += &format!("V:{k}\n{voice}\n");
        perf += &format!("[[voice]]\nid = \"{k}\"\nwords = true\n");
        play = play.network(&k.to_string(), "x");
    }
    let score = score(&abc, &(perf + more));
    let mut ipa = alphabet();
    ipa.together = together;
    let limits = PlaybackLimits::DEFAULT;
    let packed = pack_sung(&score, &play, &patches(), &limits, &ipa).expect("it packs");
    let built = TimedScore::build(&packed, RATE, Quality::Auto).expect("it is timed");
    TimedScore::new(built.bytes().to_vec()).expect("its bytes hold")
}

/// Each breath's voice, and its notes' ends and beginnings in samples of its pass.
fn moments(timed: &TimedScore<Vec<u8>>) -> Vec<(u16, Vec<i64>)> {
    let mut out: Vec<_> = (0..timed.breaths())
        .map(|k| {
            let breath = timed.breath(k).expect("a breath");
            let written: Vec<Written> = timed.written(&breath).collect();
            assert!(written.windows(2).all(|w| w[0].to == w[1].from));
            let begins = written.iter().map(|w| w.from);
            let all = begins.chain(written.last().map(|w| w.to));
            (breath.channel, all.map(|at| breath.at + at).collect())
        })
        .collect();
    out.sort();
    out
}

/// What two singers share is moved, each for itself and not far; what one sings alone stays, to the
/// sample, and so does all of it where the rule is not given.
#[test]
fn shared_moments_part_and_no_others() {
    let voices = ["z C2 C|z4|C2 z2|\nw: ma ma ma", "z E2 E|z4|z4|\nw: ma ma"];
    let plain = moments(&sung(&voices, "", Together::default()));
    assert_eq!(plain[0], (0, vec![8000, 24_000, 32_000]));
    let apart = moments(&sung(&voices, "", RULE));
    assert_eq!(apart[1], plain[1], "nobody else sings there");
    for (k, far) in [(0, RULE.apart[0]), (1, RULE.apart[1]), (2, RULE.apart[2])] {
        let by = |b: usize| apart[b].1[k] - plain[b].1[k];
        assert!(by(0) != 0 && by(0) != by(2), "{} {}", by(0), by(2));
        let most = (2.0 * far * f64::from(RATE)) as i64 + 1;
        assert!([by(0), by(2)].iter().all(|x| x.abs() <= most));
    }
    assert_eq!(
        apart,
        moments(&sung(&voices, "", RULE)),
        "each time the same"
    );
    let alone = &voices[..1];
    let one = |rule| moments(&sung(alone, "", rule));
    assert_eq!(one(RULE), one(Together::default()));
}

/// The words go with their notes: a consonant is as long as before, to the piece's own
/// thousandth of a second or so, and ends on its moved beat.
#[test]
fn the_words_go_with_their_notes() {
    let voices = ["z C2 C|\nw: ma ma", "z E2 E|\nw: ma ma"];
    let timed = sung(&voices, "", RULE);
    for k in 0..2 {
        let breath = timed.breath(k).expect("a breath");
        let beats: Vec<i64> = timed.written(&breath).map(|w| w.from).collect();
        let held = timed.sounds(&breath).filter_map(|s| match s {
            Sung::Consonant { from, to, .. } => Some((from, to)),
            Sung::Vowel { .. } => None,
        });
        for ((from, to), beat) in held.zip(beats) {
            assert!(
                (to - beat).abs() <= 1 && (to - from - 640).abs() <= 8,
                "{from} {to} {beat}"
            );
        }
    }
}

/// None is moved out of its place: over the turn of a loop, into its own next breath, or past a
/// short note.
#[test]
fn a_moment_keeps_its_place() {
    let fast = "C/8D/8E/8F/8 G/8A/8B/8c/8 z/8C/8z/8D/8 z/8E/8F/8G/8|".repeat(4);
    let syllables = "\nw: ".to_string() + &"a ".repeat(4 * 14);
    let voice = format!("z4|{fast}{syllables}");
    let far = Together {
        apart: [0.15; 3],
        ..RULE
    };
    let turn = "[loop]\nfrom = \"2\"\nrest = 0\n";
    let timed = sung(&[&voice, &voice], turn, far);
    let all = moments(&timed);
    for channel in 0..2 {
        let own = all.iter().filter(|m| m.0 == channel).flat_map(|m| &m.1);
        let own: Vec<i64> = own.copied().collect();
        assert!(own.is_sorted() && own[0] >= 0, "{own:?}");
    }
}

/// The vibrato is narrower where another sings through half of a breath.
#[test]
fn a_breath_is_told_that_another_sings() {
    let voices = ["C4|z4|C4|\nw: a a", "z E3|C4|z3 C|\nw: a a a"];
    let timed = sung(&voices, "", RULE);
    let taken: Vec<_> = (0..timed.breaths())
        .map(|k| timed.breath(k).expect("one"))
        .map(|breath| (breath.channel, timed.taken(&breath, &RULE)))
        .collect();
    let of = |c| taken.iter().filter(move |t| t.0 == c).map(|t| t.1);
    assert_eq!(of(0).collect::<Vec<_>>(), [0.5, 0.0]);
    assert_eq!(
        of(1).collect::<Vec<_>>(),
        [0.0, 0.5],
        "three beats of seven, and all"
    );
    // The one is before the loop, the other the first in it.
    let turn = "[loop]\nfrom = \"2\"\nrest = 0\n";
    let timed = sung(&["C4|z4|\nw: a", "z4|C4|\nw: a"], turn, RULE);
    assert_eq!(
        [0, 1].map(|k| timed.taken(&timed.breath(k).expect("one"), &RULE)),
        [0.0; 2]
    );
}

/// Chance has a middle of 0 and a deviation of nearly 1, for draws of one breath and of many.
#[test]
fn chance_is_even() {
    let mut all = Vec::new();
    for seed in 0..500 {
        all.extend((0..4).map(|k| chance(seed, k)));
    }
    let mean = all.iter().sum::<f64>() / all.len() as f64;
    let spread = (all.iter().map(|x| x * x).sum::<f64>() / all.len() as f64).sqrt();
    assert!(
        mean.abs() < 0.06 && (0.9..1.05).contains(&spread),
        "{mean} {spread}"
    );
    assert!(all.iter().all(|x| x.abs() <= 2.0));
}
