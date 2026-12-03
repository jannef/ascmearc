//! The sound set as bytes (docs/design/audio.md §2.4): every field round-trips, damaged bytes
//! are refused, the numbering is the sounds' slots in turn, and a buffer made in steps is
//! [`render`]'s, bit for bit, at every rate.

use crate::loudness::Loudness;
use crate::set::{BLOCK, KIND, Maker, Muffled, Set, Step, muffled_number, number, pack};
use crate::sound::{
    Breath, Category, Curve, Echo, Formant, Jitter, Jump, Layer, Move, Onset, Pluck, Reverb, Scoop,
    Sound, Tremolo, Unison, Vibrato, Wave,
};
use crate::test_support::patches;
use crate::voice::{Rendering, render, render_muffled};

/// A stereo sound with every optional field of a sound and of a layer given, an echo, a room,
/// and a feed: what the codec must carry whole.
pub(crate) fn everything() -> Sound {
    let mut tone = Layer::new(Wave::Pulse);
    tone.freq = Some(Move::over(440.0, 220.0, 0.05));
    tone.duty = Some(Move::new(0.25, 0.5));
    tone.pit = true;
    tone.jumps = vec![Jump {
        at: 0.05,
        semitones: 7.0,
    }];
    tone.vibrato = Some(Vibrato {
        depth: 0.3,
        rate: 6.0,
        after: 0.02,
    });
    tone.repeat = Some(12.0);
    tone.attack = 0.004;
    tone.hold = 0.05;
    tone.decay = 0.2;
    tone.curve = Curve::Linear;
    tone.tremolo = Some(Tremolo {
        depth: 0.2,
        rate: 9.0,
    });
    tone.level = -3.0;
    tone.lowpass = Some(Move::fixed(4000.0));
    tone.resonance = Some(1.2);
    tone.highpass = Some(Move::fixed(80.0));
    tone.pan = -0.4;
    tone.bright = Some(0.05);
    tone.scoop = Some(Scoop {
        semitones: -1.0,
        over: 0.03,
    });
    tone.breath = Some(Breath {
        level: -30.0,
        centre: 2500.0,
        q: Some(0.8),
        onset: Some(Onset {
            level: -6.0,
            fall: 0.02,
        }),
    });
    tone.formants = [
        Some(Formant {
            freq: 1100.0,
            gain: 9.0,
            q: 4.0,
        }),
        Some(Formant {
            freq: 2800.0,
            gain: -4.0,
            q: 2.0,
        }),
        None,
    ];
    tone.unison = Some(Unison {
        voices: 3,
        detune: 12.0,
        spread: 0.7,
        phase: 0.5,
    });
    let mut grit = Layer::new(Wave::LfsrShort);
    grit.freq = Some(Move::fixed(2000.0));
    grit.at = 0.01;
    grit.crush_rate = Some(Move::new(8000.0, 3000.0));
    grit.crush_bits = Some(6);
    grit.drive = Some(4.0);
    grit.pan = 0.5;
    let mut string = Layer::new(Wave::Pluck);
    string.freq = Some(Move::fixed(330.0));
    string.pluck = Some(Pluck {
        ring: 0.8,
        damp: 2500.0,
        bright: 0.3,
        lowest: 110.0,
    });
    let mut sound = Sound::new("everything", Category::Alerts, vec![tone, grit, string]);
    sound.priority = 9;
    sound.instances = 3;
    sound.cooldown = 0.2;
    sound.spatial = false;
    sound.gain = -2.0;
    sound.duck = 6.0;
    sound.variations = 3;
    sound.jitter = Some(Jitter {
        pitch: 0.5,
        time: 0.05,
        filter: 0.1,
        gain: 1.0,
    });
    sound.seed = Some("named".into());
    sound.echo = Some(Echo {
        delay: 0.12,
        feedback: 0.3,
        mix: 0.4,
        lowpass: 3000.0,
        spread: 0.5,
    });
    sound.reverb = Some(Reverb {
        size: 1.0,
        decay: 0.4,
        damp: 2000.0,
        mix: 0.3,
        width: 0.6,
    });
    sound.lfe = Some(-6.0);
    sound
}

/// The patches and the full sound: one set.
fn sounds() -> Vec<Sound> {
    let mut sounds: Vec<Sound> = patches().into_iter().map(|(_, sound)| sound).collect();
    sounds.push(everything());
    sounds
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
    crate::validate(&everything(), &crate::Limits::CEILING).expect("the full sound is valid");
    let mix = Loudness {
        reference: -20.0,
        ceiling: -3.0,
        window: [0.2, 0.3],
        trim: -70.0,
        crossover: 90.0,
    };
    let muffled = [Muffled {
        sound: 1,
        corner: 1200.0,
    }];
    let set = Set::read(&pack(&sounds, &mix, &muffled)).expect("the set reads back");
    assert_eq!(set.sounds, sounds);
    assert_eq!(set.loudness, mix);
    assert_eq!(set.muffled, muffled);
    assert_eq!(KIND, 6);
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
    let patches = sounds.len() as u32 - 1;
    // Every patch has one slot; the last sound three.
    assert_eq!(set.buffers(), patches + 3);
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
    for cut in [0, 3, 4, bytes.len() / 2, bytes.len() - 1] {
        assert!(Set::read(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(Set::read(&longer).unwrap_err().contains("runs on"));
    // A count of four billion sounds asks for no memory: it is past the end.
    let mut huge = bytes.clone();
    huge[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(
        Set::read(&huge)
            .unwrap_err()
            .contains("past the bytes' end")
    );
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
    // The first sound's category, after its id.
    let mut category = bytes;
    let at = 2 + 4 + 4 + sounds()[0].id.len();
    category[at] = 9;
    assert!(Set::read(&category).unwrap_err().contains("no category 9"));
}

#[test]
fn a_buffer_made_in_steps_is_the_rendering_bit_for_bit() {
    let sounds = sounds();
    let mix = Loudness::DEFAULT;
    let mut maker = Maker::default();
    let buffers = maker.load(&pack(&sounds, &mix, &[])).expect("loads");
    for rate in [8000, 44100, 48000, 96000, 768_000] {
        for (index, sound) in sounds.iter().enumerate() {
            for slot in 0..sound.variations {
                let n = number(&sounds, index, slot).expect("a buffer");
                assert!(n < buffers);
                let (made, steps) = made(&mut maker, n, rate);
                let whole = render(sound, rate, slot, &mix).expect("renders");
                assert_eq!(made, whole, "{} slot {slot} at {rate} Hz", sound.id);
                // A step is a block at the most: the fill's steps, then the finish's, which
                // measures and scales a block a step (and a spaced sound's trim after).
                let voice = crate::Voice::slot(sound, rate, slot).expect("a voice");
                let blocks = voice.samples().div_ceil(BLOCK);
                assert_eq!(steps, blocks + finish_steps(sound, rate, slot, &mix));
                assert!(steps >= 3 * blocks, "{} at {rate} Hz: {steps}", sound.id);
            }
        }
    }
}

/// How many steps a [`Finish`](crate::Finish) of slot `slot` alone takes.
fn finish_steps(sound: &Sound, rate: u32, slot: u32, mix: &Loudness) -> usize {
    let mut voice = crate::voice::voice_for(sound, rate, slot, mix, None).expect("a voice");
    let mut samples = vec![0.0; crate::voice::planar_len(&voice)];
    voice.fill(&mut samples, 0, voice.samples());
    let mut finish = crate::Finish::new(&voice, samples, sound, rate, mix);
    let mut steps = 1;
    while finish.step().is_none() {
        steps += 1;
    }
    steps
}

#[test]
fn a_buffer_the_renderer_refuses_fails_in_its_first_step() {
    let mut sound = everything();
    sound.layers[0].attack = -1.0;
    let mut maker = Maker::default();
    maker
        .load(&pack(&[sound], &Loudness::DEFAULT, &[]))
        .expect("the bytes read: the maker checks the sound itself");
    assert!(maker.begin(0, 48000));
    match maker.step() {
        Step::Failed(why) => assert!(why.contains("everything"), "{why}"),
        other => panic!("{other:?}"),
    }
    // A rate the renderer is not defined for: the same.
    let mut maker = Maker::default();
    maker
        .load(&pack(&[everything()], &Loudness::DEFAULT, &[]))
        .expect("loads");
    assert!(maker.begin(0, 1000));
    assert!(matches!(maker.step(), Step::Failed(_)));
    // Nothing begun.
    assert!(matches!(Maker::default().step(), Step::Failed(_)));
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
            sound: 0,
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
    assert!(refused.contains("names sound"), "{refused}");
}

#[test]
fn a_muffled_buffer_made_in_steps_is_the_muffled_rendering_bit_for_bit() {
    let sounds = vec![everything()];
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
