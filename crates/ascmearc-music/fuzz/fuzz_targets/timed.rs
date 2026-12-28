//! `TimedScore::build` over arbitrary bytes (docs/design/music.md §15.5): the first byte picks the
//! device's rate and the Music quality (its low bits the rate, its high three the quality), the
//! rest is a packed piece. It returns; what it accepts has the size
//! `timed_size` says, reads back as a timed score, and plays finite samples, none subnormal.

#![no_main]

use ascmearc_neural::{Network, Sizes, Speech};
use ascmearc_music::{MusicStream, Quality, TimedScore, timed_size};
use libfuzzer_sys::fuzz_target;

/// Rates from the ends of the range and the usual ones.
const RATES: [u32; 8] = [8_000, 11_025, 44_100, 48_000, 96_000, 192_000, 384_000, 768_000];

/// Networks that share every time evenly.
fn speech() -> Speech {
    let network = |inputs, outputs| {
        let sizes = Sizes { inputs, nodes: 1, layers: 0, outputs };
        Network::new(sizes, &vec![0.0; sizes.weights()]).expect("a network").into()
    };
    Speech::new(network(49, 1), network(81, 110), 0.5).expect("they fit")
}

fuzz_target!(|bytes: &[u8]| {
    let Some((&pick, packed)) = bytes.split_first() else {
        return;
    };
    let rate = RATES[usize::from(pick) % RATES.len()];
    let quality = Quality::from_byte((pick >> 5) % 5).unwrap_or_default();
    let Ok(timed) = TimedScore::build(packed, rate, quality) else {
        return;
    };
    assert_eq!(Some(timed.bytes().len()), timed_size(packed).ok());
    let speech = speech();
    let again = TimedScore::new(timed.bytes().to_vec()).expect("a built score reads back");
    for breath in (0..again.breaths()).filter_map(|k| again.breath(k)) {
        let networks = again.networks().expect("they read back");
        assert!(usize::from(breath.network) < networks.names.len());
        assert!(again.written(&breath).all(|n| n.key.is_finite() && n.gain.is_finite()));
        let mut moves = again.swells(&breath).chain(again.mixes(&breath));
        assert!(moves.all(|s| s.start.is_finite() && s.end.is_finite()));
        let words = again.words(&networks, &speech, &breath);
        assert!(words.said.iter().all(|s| s.from <= s.to));
        let told = again.told(&networks, &words, &breath, Default::default());
        assert!(told.iter().all(|t| t.loud.is_finite()));
        let vowels = again.vowels(&networks, &words, 50);
        assert!(vowels.iter().flatten().all(|x| (0.0..=1.1).contains(x)));
        assert!(again.sounds(&breath).count() < again.bytes().len());
    }
    let mut stream = MusicStream::new(again).expect("a built score plays");
    let mut out = vec![0.0_f32; 2 * 2048];
    for _ in 0..4 {
        stream.render(&mut out);
        for &x in &out {
            assert!(x == 0.0 || (x.is_normal() && x.abs() >= 1e-20), "{x:e}");
        }
    }
});
