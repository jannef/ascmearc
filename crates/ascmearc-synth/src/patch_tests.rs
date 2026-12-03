//! A patch (docs/design/music.md §9.1): its `root` as a pitch name, and `validate_patch`, which
//! holds it to everything a sound is held to but `hold` and the whole length, and to its own
//! rules.

use crate::check::{self, Problem, range};
use crate::sound::{Echo, Jitter, Jump, Layer, Limits, Move, PatchLimits, Reverb, key};
use crate::test_support::sound;
use crate::{Sound, Wave};

/// A sine at A4, written at A4.
pub(crate) fn sine() -> Sound {
    let mut patch = sound([Layer {
        freq: Some(Move::fixed(440.0)),
        attack: 0.002,
        hold: 0.1,
        decay: 0.05,
        ..Layer::new(Wave::Sine)
    }]);
    patch.root = Some(69);
    patch
}

fn refused(patch: &Sound) -> (Option<usize>, &'static str, Problem) {
    let error =
        check::validate_patch(patch, &crate::test_support::PATCH_LIMITS).expect_err("refused");
    (error.layer, error.field, error.problem)
}

#[test]
fn pitch_names_are_key_numbers() {
    for (name, number) in [
        ("C-1", 0),
        ("C#-1", 1),
        ("Db-1", 1),
        ("B-1", 11),
        ("C0", 12),
        ("C4", 60),
        ("A4", 69),
        ("A#4", 70),
        ("Bb4", 70),
        ("B#3", 60),
        ("Cb4", 59),
        ("G9", 127),
    ] {
        assert_eq!(key(name), Some(number), "{name}");
    }
    for name in [
        "", "A", "H4", "a4", "A10", "A-2", "G#9", "Ab", "Cb-1", "A4 ", "A##4", "A+4", "A-0",
    ] {
        assert_eq!(key(name), None, "{name:?}");
    }
}

#[test]
fn a_sound_with_a_root_is_a_patch() {
    assert_eq!(
        check::validate_patch(&sine(), &crate::test_support::PATCH_LIMITS),
        Ok(())
    );
    // Two layers, one a noise, both at the patch limit's default.
    let mut breath = sine();
    breath.layers.push(Layer {
        level: -18.0,
        lowpass: Some(Move::fixed(3000.0)),
        ..Layer::new(Wave::Pink)
    });
    assert_eq!(
        check::validate_patch(&breath, &crate::test_support::PATCH_LIMITS),
        Ok(())
    );
}

#[test]
fn a_patchs_hold_and_length_are_its_notes() {
    // A hold no sound may have, and a sound longer than any may be: a note replaces both.
    let mut drone = sine();
    drone.layers[0].hold = 240.0;
    drone.layers[0].decay = 4.0;
    assert_eq!(
        check::validate(&drone, &Limits::CEILING)
            .expect_err("a sound")
            .field,
        "hold"
    );
    assert_eq!(
        check::validate_patch(&drone, &crate::test_support::PATCH_LIMITS),
        Ok(())
    );
    // A jump may fall as late as the longest hold would reach, and no later.
    drone.layers[0].jumps = vec![Jump {
        at: 0.002 + range::HOLD.max + 4.0,
        semitones: 2.0,
    }];
    assert_eq!(
        check::validate_patch(&drone, &crate::test_support::PATCH_LIMITS),
        Ok(())
    );
    drone.layers[0].jumps[0].at += 0.01;
    assert_eq!(refused(&drone).1, "jumps.at");
}

#[test]
fn what_a_patch_may_not_have_is_refused_by_name() {
    let mut patch = sine();
    patch.root = None;
    assert_eq!(refused(&patch), (None, "root", Problem::Missing));
    let mut patch = sine();
    patch.root = Some(128);
    assert_eq!(refused(&patch), (None, "root", Problem::NotAPitch));

    let mut patch = sine();
    patch.layers[0].pan = 0.5;
    assert_eq!(refused(&patch), (Some(1), "pan", Problem::NotInPatch));
    let mut patch = sine();
    patch.echo = Some(Echo {
        delay: 0.1,
        feedback: 0.3,
        mix: 0.3,
        lowpass: 3000.0,
        spread: 0.0,
    });
    assert_eq!(refused(&patch), (None, "echo", Problem::NotInPatch));
    let mut patch = sine();
    patch.reverb = Some(Reverb {
        size: 1.0,
        decay: 0.5,
        damp: 4000.0,
        mix: 0.3,
        width: 0.0,
    });
    assert_eq!(refused(&patch), (None, "reverb", Problem::NotInPatch));
    let mut patch = sine();
    patch.lfe = Some(0.0);
    assert_eq!(refused(&patch), (None, "lfe", Problem::NotInPatch));
    let mut patch = sine();
    patch.jitter = Some(Jitter {
        pitch: 0.0,
        time: 0.0,
        filter: 0.0,
    });
    assert_eq!(refused(&patch), (None, "jitter", Problem::NotInPatch));
    let mut patch = sine();
    patch.variations = 2;
    assert_eq!(refused(&patch).1, "variations");

    // Three layers, past the default of two; and none.
    let mut patch = sine();
    patch.layers.push(patch.layers[0].clone());
    patch.layers.push(patch.layers[0].clone());
    assert_eq!(
        refused(&patch),
        (
            None,
            "layer",
            Problem::Count {
                count: 3,
                min: 1,
                max: 2
            }
        )
    );
    patch.layers.clear();
    assert_eq!(refused(&patch).1, "layer");

    // And everything else a sound is held to.
    let mut patch = sine();
    patch.layers[0].decay = 0.0;
    assert_eq!(refused(&patch).1, "decay");
    let mut patch = sine();
    patch.layers[0].freq = None;
    assert_eq!(refused(&patch), (Some(1), "freq", Problem::Missing));
}

#[test]
fn the_ceiling_is_four_layers() {
    let mut patch = sine();
    for _ in 0..3 {
        patch.layers.push(patch.layers[0].clone());
    }
    assert_eq!(check::validate_patch(&patch, &PatchLimits::CEILING), Ok(()));
    patch.layers.push(patch.layers[0].clone());
    assert!(check::validate_patch(&patch, &PatchLimits::CEILING).is_err());
}
