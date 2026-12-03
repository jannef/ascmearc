//! The sound set as bytes (docs/design/audio.md §2.4): the sounds, the loudness, and the
//! muffled renderings round-trip, damaged bytes are refused, the numbering is the sounds' slots
//! in turn, and a buffer made by the maker in steps is the synthesiser's rendering, bit for
//! bit. (That a rendering in steps is `render`'s at every rate is the synthesiser's own test.)

use crate::set::{
    BLOCK, Error, Failure, KIND, Maker, Muffled, Set, Step, muffled_number, number, pack,
};
use ascmearc_synth::{
    Curve, Echo, Jitter, Layer, Limits, Loudness, Move, Rendering, Reverb, Sound, Wave, bank,
    render, render_muffled,
};

/// A beep: one square, mono, one slot.
fn beep() -> Sound {
    let mut layer = Layer::new(Wave::Pulse);
    layer.freq = Some(Move::fixed(880.0));
    layer.hold = 0.07;
    layer.decay = 0.03;
    layer.curve = Curve::Linear;
    Sound::new("beep", vec![layer])
}

/// A crack of three slots, each a little other.
fn crack() -> Sound {
    let mut layer = Layer::new(Wave::White);
    layer.highpass = Some(Move::fixed(2000.0));
    layer.decay = 0.06;
    let mut sound = Sound::new("crack", vec![layer]);
    sound.variations = 3;
    sound.jitter = Some(Jitter {
        pitch: 0.0,
        time: 0.1,
        filter: 2.0,
    });
    sound
}

/// A rumble in two ears, with an echo, a room, and a feed: a spaced stereo sound.
fn rumble() -> Sound {
    let mut layer = Layer::new(Wave::Brown);
    layer.lowpass = Some(Move::fixed(900.0));
    layer.pan = -0.3;
    layer.hold = 0.05;
    layer.decay = 0.25;
    let mut sound = Sound::new("rumble", vec![layer]);
    sound.gain = -2.0;
    sound.echo = Some(Echo {
        delay: 0.12,
        feedback: 0.3,
        mix: 0.4,
        lowpass: 3000.0,
        spread: 0.5,
    });
    sound.reverb = Some(Reverb {
        size: 1.0,
        decay: 0.3,
        damp: 3000.0,
        mix: 0.3,
        width: 0.8,
    });
    sound.lfe = Some(-6.0);
    sound
}

fn sounds() -> Vec<Sound> {
    vec![beep(), crack(), rumble()]
}

/// A buffer made by a maker in steps, and how many steps it took.
fn made(maker: &mut Maker, buffer: u32, rate: u32) -> (Rendering, usize) {
    assert!(maker.begin(buffer, rate));
    let mut steps = 0;
    loop {
        steps += 1;
        match maker.step() {
            Step::More => {}
            Step::Done(rendering) => return (rendering, steps),
            Step::Failed(why) => panic!("buffer {buffer} at {rate} Hz: {why}"),
        }
    }
}

#[test]
fn every_field_round_trips() {
    let sounds = sounds();
    for sound in &sounds {
        ascmearc_synth::validate(sound, &Limits::CEILING).expect("the sound is valid");
    }
    let mut mix = Loudness::DEFAULT;
    mix.reference = -20.0;
    mix.ceiling = -3.0;
    mix.window = [0.2, 0.3];
    mix.trim = -70.0;
    mix.crossover = 90.0;
    let muffled = [Muffled {
        sound: 1,
        corner: 1200.0,
    }];
    let set = Set::read(&pack(&sounds, &mix, &muffled)).expect("the set reads back");
    assert_eq!(set.sounds, sounds);
    assert_eq!(set.loudness, mix);
    assert_eq!(set.muffled, muffled);
    assert_eq!(KIND, 7);
}

#[test]
fn the_set_holds_the_synthesisers_list_after_its_length() {
    let sounds = sounds();
    let list = bank::write(&sounds);
    let set = pack(&sounds, &Loudness::DEFAULT, &[]);
    assert_eq!(set[..4], (list.len() as u32).to_le_bytes());
    assert_eq!(&set[4..4 + list.len()], &list[..]);
    // A list of another kind is refused through the set.
    let mut other = set;
    other[4..6].copy_from_slice(&(bank::KIND + 1).to_le_bytes());
    let refused = Set::read(&other).unwrap_err();
    let Error::Sounds(list) = &refused else {
        panic!("{refused:?}")
    };
    assert_eq!(
        list.damage,
        bank::Damage::Kind {
            found: bank::KIND + 1
        }
    );
    assert!(refused.to_string().contains("of kind"), "{refused}");
}

#[test]
fn a_set_with_no_sound_is_a_set_of_no_buffers() {
    let mut maker = Maker::default();
    let bytes = pack(&[], &Loudness::DEFAULT, &[]);
    assert_eq!(maker.load(&bytes), Ok(0));
    assert!(!maker.begin(0, 48000));
}

#[test]
fn the_buffers_are_each_sounds_slots_in_turn() {
    let sounds = sounds();
    let set = Set::read(&pack(&sounds, &Loudness::DEFAULT, &[])).expect("reads");
    assert_eq!(set.buffers(), 1 + 3 + 1);
    for (index, sound) in sounds.iter().enumerate() {
        for slot in 0..sound.variations {
            let n = number(&sounds, index, slot).expect("a buffer");
            let (found, found_slot, muffle) = set.buffer(n).expect("in the set");
            assert_eq!((found.id.as_str(), found_slot), (sound.id.as_str(), slot));
            assert_eq!(muffle, None);
        }
        assert_eq!(number(&sounds, index, sound.variations), None);
    }
    assert_eq!(number(&sounds, sounds.len(), 0), None);
    assert!(set.buffer(set.buffers()).is_none());
}

#[test]
fn damaged_bytes_are_refused_not_read() {
    let bytes = pack(&sounds(), &Loudness::DEFAULT, &[]);
    for cut in [0, 3, 4, 7, bytes.len() / 2, bytes.len() - 1] {
        assert!(Set::read(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(Set::read(&longer), Err(Error::RunsOn { bytes: 1 }));
    // A list's length of four billion bytes asks for no memory: it is past the end.
    let mut huge = bytes.clone();
    huge[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    let count = usize::try_from(u32::MAX).unwrap();
    assert_eq!(Set::read(&huge), Err(Error::Count { count }));
    // Four billion variations of a sound ask for no memory either: the buffers are counted.
    let mut many = sounds();
    many[0].variations = u32::MAX;
    let set = Set::read(&pack(&many, &Loudness::DEFAULT, &[])).expect("reads");
    assert_eq!(set.buffers(), u32::MAX);
    let (last, slot, _) = set
        .buffer(u32::MAX - 1)
        .expect("the first sound's last slot");
    assert_eq!(
        (last.id.as_str(), slot),
        (many[0].id.as_str(), u32::MAX - 1)
    );
}

#[test]
fn a_buffer_made_in_steps_is_the_rendering_bit_for_bit() {
    let sounds = sounds();
    let mix = Loudness::DEFAULT;
    let mut maker = Maker::default();
    let buffers = maker.load(&pack(&sounds, &mix, &[])).expect("loads");
    for rate in [8000, 48000, 96000] {
        for (index, sound) in sounds.iter().enumerate() {
            for slot in 0..sound.variations {
                let n = number(&sounds, index, slot).expect("a buffer");
                assert!(n < buffers);
                let (made, steps) = made(&mut maker, n, rate);
                let whole = render(sound, rate, slot, &mix).expect("renders");
                assert_eq!(made, whole, "{} slot {slot} at {rate} Hz", sound.id);
                // Really in steps: at least the fill's blocks and a step of the finish.
                let frames = ascmearc_synth::Voice::slot(sound, rate, slot)
                    .expect("a voice")
                    .samples();
                assert!(steps > frames.div_ceil(BLOCK), "{} at {rate} Hz", sound.id);
            }
        }
    }
}

#[test]
fn a_buffer_the_renderer_refuses_fails_in_its_first_step() {
    let mut sound = rumble();
    sound.layers[0].attack = -1.0;
    let mut maker = Maker::default();
    maker
        .load(&pack(&[sound], &Loudness::DEFAULT, &[]))
        .expect("the bytes read: the maker checks the sound itself");
    assert!(maker.begin(0, 48000));
    match maker.step() {
        Step::Failed(Failure::Refused { sound, error }) => {
            assert_eq!((sound.as_str(), error.field), ("rumble", "attack"));
        }
        other => panic!("{other:?}"),
    }
    // A rate the renderer is not defined for: the same.
    let mut maker = Maker::default();
    maker
        .load(&pack(&[rumble()], &Loudness::DEFAULT, &[]))
        .expect("loads");
    assert!(maker.begin(0, 1000));
    match maker.step() {
        Step::Failed(Failure::Refused { error, .. }) => assert_eq!(error.field, "rate"),
        other => panic!("{other:?}"),
    }
    // Nothing begun.
    assert!(matches!(
        Maker::default().step(),
        Step::Failed(Failure::NotBegun)
    ));
}

#[test]
fn the_muffled_renderings_follow_the_sounds_own() {
    let sounds = sounds();
    let last = sounds.len() - 1;
    let muffled = [
        Muffled {
            sound: last as u32,
            corner: 3000.0,
        },
        Muffled {
            sound: 1,
            corner: 1200.0,
        },
        Muffled {
            sound: last as u32,
            corner: 1200.0,
        },
    ];
    let set = Set::read(&pack(&sounds, &Loudness::DEFAULT, &muffled)).expect("reads");
    let own: u32 = sounds.iter().map(|s| s.variations.max(1)).sum();
    let slots = |m: &Muffled| sounds[m.sound as usize].variations.max(1);
    assert_eq!(set.buffers(), own + muffled.iter().map(slots).sum::<u32>());
    let mut next = own;
    for (entry, m) in muffled.iter().enumerate() {
        for slot in 0..slots(m) {
            let n = muffled_number(&sounds, &muffled, entry, slot).expect("a buffer");
            assert_eq!(n, next, "entry {entry} slot {slot}");
            next += 1;
            let (found, found_slot, corner) = set.buffer(n).expect("in the set");
            assert_eq!(found.id, sounds[m.sound as usize].id);
            assert_eq!((found_slot, corner), (slot, Some(m.corner)));
        }
        assert_eq!(muffled_number(&sounds, &muffled, entry, slots(m)), None);
    }
    assert_eq!(muffled_number(&sounds, &muffled, muffled.len(), 0), None);
    assert!(set.buffer(set.buffers()).is_none());
    // A muffled rendering of a sound the set has not is refused.
    let wrong = [Muffled {
        sound: sounds.len() as u32,
        corner: 1200.0,
    }];
    let refused = Set::read(&pack(&sounds, &Loudness::DEFAULT, &wrong)).unwrap_err();
    let wanted = Error::NoSound {
        sound: sounds.len() as u32,
        sounds: sounds.len(),
    };
    assert_eq!(refused, wanted);
}

#[test]
fn a_muffled_buffer_made_in_steps_is_the_muffled_rendering_bit_for_bit() {
    let sounds = vec![rumble()];
    let mix = Loudness::DEFAULT;
    let muffled = [Muffled {
        sound: 0,
        corner: 1200.0,
    }];
    let mut maker = Maker::default();
    maker.load(&pack(&sounds, &mix, &muffled)).expect("loads");
    for rate in [8000, 48000, 96000] {
        let n = muffled_number(&sounds, &muffled, 0, 0).expect("a buffer");
        let (made, _) = made(&mut maker, n, rate);
        let whole = render_muffled(&sounds[0], rate, 0, &mix, 1200.0).expect("renders");
        assert_eq!(made, whole, "at {rate} Hz");
        assert_ne!(made, render(&sounds[0], rate, 0, &mix).expect("renders"));
    }
}
