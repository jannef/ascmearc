//! What [`pack`](crate::pack()) and [`fit`] refuse of a piece's playback (docs/dev/music.md
//! "The performance file"): each voice of the score played, its patch among the patches and a
//! patch, its `voices` in range and never passed, and the pool never passed. Each refusal names
//! the entry, the channel, and the count, for the caller to place.

use ascmearc_score::perform::file::Spanned;

use crate::packed::{PlaybackLimits, pack};
use crate::playback::{Playback, Refusal, VOICES, fit};
use crate::test_support::{packed_by, patches, play, score, sine};
use crate::voices::Moment;

/// Two voices: A's C rings under its E (at 0.2 s of tail), and B enters on beat 2.
const TWO: &str = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\nC2 E2|\nV:B\nz C3|\n";
const TWO_PERF: &str = "[[voice]]\nid = \"A\"\n[[voice]]\nid = \"B\"\n";

/// `playback` with entry `k`'s `voices` set to `n`.
fn holding(mut playback: Playback, k: usize, n: u32) -> Playback {
    playback.voice[k].get_mut().voices = Some(Spanned::new(0..0, n));
    playback
}

#[test]
fn every_voice_of_the_score_is_played() {
    let s = score(TWO, TWO_PERF);
    let only_a = play(&[("A", "sine")]);
    let unplayed = Refusal::Unplayed {
        channel: 1,
        id: "B".into(),
    };
    assert_eq!(fit(&s, &only_a, &[1, 1], 52), Err(unplayed.clone()));
    assert_eq!(
        pack(&s, &only_a, &patches(), &PlaybackLimits::DEFAULT),
        Err(unplayed)
    );
    // An entry for a voice the score does not have is the caller's to refuse: here it is
    // never read.
    let extra = play(&[("A", "sine"), ("B", "sine"), ("Q", "sine")]);
    assert!(pack(&s, &extra, &patches(), &PlaybackLimits::DEFAULT).is_ok());
}

#[test]
fn each_patch_is_among_the_patches_and_is_a_patch() {
    let s = score(TWO, TWO_PERF);
    let missing = play(&[("A", "sine"), ("B", "ophicleide")]);
    assert_eq!(
        pack(&s, &missing, &patches(), &PlaybackLimits::DEFAULT),
        Err(Refusal::NoPatch { voice: 1 })
    );
    // A sound with no root is no patch.
    let mut rootless = sine("rootless", 0.02);
    rootless.root = None;
    let not = play(&[("A", "rootless"), ("B", "sine")]);
    match pack(
        &s,
        &not,
        &[rootless, sine("sine", 0.02)],
        &PlaybackLimits::DEFAULT,
    ) {
        Err(Refusal::NotAPatch { voice: 0, why }) => assert!(why.contains("root"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_voices_own_limit_has_a_range() {
    let s = score(TWO, TWO_PERF);
    let both = play(&[("A", "sine"), ("B", "sine")]);
    for n in [VOICES.start() - 1, VOICES.end() + 1] {
        assert_eq!(
            fit(&s, &holding(both.clone(), 1, n), &[1, 1], 52),
            Err(Refusal::Voices { voice: 1 }),
            "{n}"
        );
    }
    assert!(fit(&s, &holding(both, 1, *VOICES.end()), &[1, 1], 52).is_ok());
}

#[test]
fn a_voice_past_its_own_limit_is_refused_at_its_peak() {
    let s = score(TWO, TWO_PERF);
    let both = play(&[("A", "sine"), ("B", "sine")]);
    // A's C rings under its E: A holds 2 at its E, the third note written (id 2).
    match fit(&s, &holding(both.clone(), 0, 1), &[200_000, 1], 52) {
        Err(Refusal::Polyphony {
            voice: 0,
            channel: 0,
            voices,
        }) => {
            assert_eq!(voices.channels[0].voices, 2);
            assert_eq!(voices.channels[0].at, Some(Moment { note: 2, pass: 0 }));
        }
        other => panic!("{other:?}"),
    }
    // B's own limit is not reached.
    assert!(fit(&s, &holding(both.clone(), 1, 1), &[200_000, 1], 52).is_ok());
    // The pool comes first: at a pool of 2, the piece's 3 are refused before A's 2.
    match fit(&s, &holding(both, 0, 1), &[200_000, 1], 2) {
        Err(Refusal::Pool { voices, limit: 2 }) => {
            assert_eq!(voices.piece.voices, 3);
            assert_eq!(voices.most, Some((0, 2)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn pack_holds_the_piece_to_the_pool_and_each_voice() {
    let both = play(&[("A", "long"), ("B", "sine")]);
    let pool = PlaybackLimits {
        voices: 2,
        ..PlaybackLimits::DEFAULT
    };
    let s = score(TWO, TWO_PERF);
    assert!(matches!(
        pack(&s, &both, &patches(), &pool),
        Err(Refusal::Pool { limit: 2, .. })
    ));
    assert!(matches!(
        pack(
            &s,
            &holding(both.clone(), 0, 1),
            &patches(),
            &PlaybackLimits::DEFAULT
        ),
        Err(Refusal::Polyphony { voice: 0, .. })
    ));
    packed_by(
        TWO,
        TWO_PERF,
        &holding(both, 0, 2),
        &PlaybackLimits::DEFAULT,
    );
}
