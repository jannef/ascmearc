//! The flat list of a singing patch's numbers: whole, bounded, and set back.

use crate::numbers::{Number, numbers, set_numbers};
use crate::sound::{Layer, Move, Part, PatchLimits, Say, Singer, Sound, Vowel, Wave};
use crate::validate_patch;

fn patch() -> Sound {
    let formants = Some([[500.0, -3.0, 80.0]; 5]);
    let mut singer = Singer::new(Part::Alto, Vowel::Ah);
    singer.formants = formants;
    singer.vowels = vec![Say {
        at: 0.5,
        vowel: Vowel::Oh,
        over: 0.1,
        formants,
    }];
    let mut layer = Layer::new(Wave::Glottal);
    layer.freq = Some(Move::fixed(440.0));
    layer.duty = Some(Move::fixed(0.6));
    layer.singer = Some(Box::new(singer));
    let mut patch = Sound::new("singer", vec![layer]);
    patch.root = Some(69);
    patch
}

#[test]
fn every_number_is_named_once_inside_its_bounds_and_set_back() {
    let mut patch = patch();
    let list = numbers(&patch);
    for number in &list {
        let Number {
            name,
            value,
            low,
            high,
        } = number;
        assert!(low <= value && value <= high, "{number:?}");
        assert_eq!(
            list.iter().filter(|other| other.name == *name).count(),
            1,
            "{name}"
        );
    }
    // Each moved a little of its way to the middle: a patch still, and the list reads back.
    let moved: Vec<Number> = (list.iter().cloned())
        .map(|mut n| {
            n.value += 0.01 * (0.5 * (n.low + n.high) - n.value);
            n
        })
        .collect();
    set_numbers(&mut patch, &moved).expect("its own names");
    assert_eq!(numbers(&patch), moved);
    validate_patch(&patch, &PatchLimits::CEILING).expect("a patch still");
}

#[test]
fn a_name_the_patch_has_not_changes_nothing() {
    let mut given = patch();
    let mut list = numbers(&given);
    list[0].value = 0.4;
    list[1].name = "layer.1.nothing".into();
    assert_eq!(
        set_numbers(&mut given, &list),
        Err("layer.1.nothing".into())
    );
    assert_eq!(given, patch());
}
