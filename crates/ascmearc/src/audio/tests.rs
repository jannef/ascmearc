//! The client's sound: what a frame says and when, the levels the settings make, the set
//! packed in its order, and the maker the host is given, which renders the built-in set as the
//! synthesiser does.

use super::*;
use crate::frontend::{Buffer, Speakers, Step};
use std::sync::LazyLock;

fn content() -> Arc<Content> {
    static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
        ascmearc_assets::content()
            .expect("built-in content loads")
            .into()
    });
    CONTENT.clone()
}

/// A frame's length: 60 a second.
const FRAME: f32 = 1.0 / 60.0;

const OPENED: InputEvent = InputEvent::AudioOpened { rate: 48000 };

#[test]
fn the_mix_goes_first_and_the_set_once_a_device_is_open() {
    let (content, settings) = (content(), AudioSettings::default());
    let mut sound = Sound::new(false);
    assert!(sound.maker().is_some());
    // The first frame: the mixer's numbers, which let the host open a device; no set yet.
    let first = sound.frame(&settings, &content, &[], FRAME, false);
    assert_eq!(first.mix, Some(mix_params(&content)));
    assert!(first.sounds.is_none() && first.plays.is_empty());
    let second = sound.frame(&settings, &content, &[], FRAME, false);
    assert!(second.mix.is_none() && second.sounds.is_none());
    // A device opens: the set, once.
    sound.event(&OPENED);
    let set = sound
        .frame(&settings, &content, &[], FRAME, false)
        .sounds
        .expect("the set");
    assert_eq!(set.kind, ascmearc_sfx::set::KIND);
    assert!(
        sound
            .frame(&settings, &content, &[], FRAME, false)
            .sounds
            .is_none()
    );
    // The device closes and another opens: the host kept the set, so nothing is sent again.
    sound.event(&InputEvent::AudioClosed);
    assert!(
        sound
            .frame(&settings, &content, &[], FRAME, false)
            .sounds
            .is_none()
    );
    sound.event(&OPENED);
    let again = sound.frame(&settings, &content, &[], FRAME, false);
    assert!(again.sounds.is_none() && again.mix.is_none());
    // Another content (the Mods screen's Apply): its set is sent; its numbers are the same.
    let other: Arc<Content> = ascmearc_assets::content().expect("loads").into();
    let swapped = sound.frame(&settings, &other, &[], FRAME, false);
    assert_eq!(swapped.sounds.expect("the new set").bytes, set.bytes);
    assert!(swapped.mix.is_none());
}

#[test]
fn with_the_sound_off_nothing_opens_and_nothing_is_sent() {
    let content = content();
    let off = AudioSettings {
        sound: false,
        ..AudioSettings::default()
    };
    let mut sound = Sound::new(false);
    for _ in 0..3 {
        let audio = sound.frame(&off, &content, &[], FRAME, false);
        assert!(audio.mix.is_none() && audio.sounds.is_none());
        assert_eq!(audio.params.master, 0.0);
    }
    // Turned on: the numbers, then the set when the device has opened.
    let on = AudioSettings::default();
    assert!(sound.frame(&on, &content, &[], FRAME, false).mix.is_some());
    sound.event(&OPENED);
    assert!(
        sound
            .frame(&on, &content, &[], FRAME, false)
            .sounds
            .is_some()
    );
    // Off again: silent at once, and nothing more is sent.
    let audio = sound.frame(&off, &content, &[], FRAME, false);
    assert_eq!(audio.params.master, 0.0);
    assert!(audio.mix.is_none() && audio.sounds.is_none());
}

#[test]
fn no_audio_gives_no_maker_and_sends_nothing() {
    let content = content();
    let mut sound = Sound::new(true);
    assert!(sound.maker().is_none());
    sound.event(&OPENED);
    let audio = sound.frame(&AudioSettings::default(), &content, &[], FRAME, false);
    assert!(audio.mix.is_none() && audio.sounds.is_none());
}

#[test]
fn the_rows_set_the_buses_by_the_square_of_their_share() {
    let settings = AudioSettings {
        master: 60,
        interface: 50,
        game: 100,
        alerts: 0,
        music: 30,
        mute_unfocused: false,
        speakers: Speakers::TwoOne,
        ..AudioSettings::default()
    };
    let params = params(&settings);
    assert!((params.master - 0.36).abs() < 1e-6);
    assert_eq!(params.buses[usize::from(BUS_INTERFACE)], 0.25);
    for bus in [BUS_WORLD, BUS_COMBAT, BUS_MAGIC] {
        assert_eq!(params.buses[usize::from(bus)], 1.0);
    }
    assert_eq!(params.buses[usize::from(BUS_ALERTS)], 0.0);
    assert!((params.buses[usize::from(BUS_MUSIC)] - 0.09).abs() < 1e-6);
    assert!(!params.mute_unfocused);
    assert_eq!(params.speakers, Speakers::TwoOne);
}

#[test]
fn the_mixer_numbers_are_the_mix_files() {
    let content = content();
    let (mix, limits) = (content.sounds().mix(), content.sounds().limits());
    let params = mix_params(&content);
    assert_eq!(params.voices, mix.voices.count);
    assert_eq!(params.wake, mix.setup.wake as f32);
    assert_eq!(params.cache_mb, limits.cache_mb as f32);
    assert_eq!(params.resume_fade, mix.music.resume_fade as f32);
    assert_eq!(params.music_kib, content.music().limits().music_kib);
    let ahead = mix.music.ahead;
    assert_eq!(params.ahead.lead, ahead.lead as f32);
    assert!(
        params.ahead.lead > 0.0,
        "the desktop renders the music ahead"
    );
    let threads = (ahead.spare_cores, ahead.most_threads);
    assert_eq!(
        (params.ahead.spare_cores, params.ahead.most_threads),
        threads
    );
    // −1 dBFS.
    assert!((params.limiter_ceiling - 0.891_250_9).abs() < 1e-6);
    // The shipped file spares the alerts, and nothing else.
    let spared: Vec<usize> = (0..BUSES).filter(|&bus| params.spares[bus]).collect();
    assert_eq!(spared, vec![usize::from(BUS_ALERTS)]);
}

#[test]
fn a_plays_loudness_jitter_is_its_own_and_within_the_sounds() {
    // A sound with no `jitter.gain` plays at its gain every time.
    let mut mix = Mix::new(Category::Combat);
    assert!((0..100).all(|count| jitter(&mix, 3, count) == 0.0));
    // With 2 dB, each play is 0 to 2 dB quieter, spread over the whole of it, and the same
    // play numbered the same is as loud again: a replay sounds the same.
    mix.jitter_gain = 2.0;
    let draws: Vec<f64> = (0..1000).map(|count| jitter(&mix, 3, count)).collect();
    assert!(
        draws.iter().all(|db| (-2.0..=0.0).contains(db)),
        "{draws:?}"
    );
    let mean = draws.iter().sum::<f64>() / draws.len() as f64;
    assert!((mean + 1.0).abs() < 0.1, "evenly drawn: mean {mean}");
    for quarter in 0..4 {
        let (low, high) = (-0.5 * f64::from(quarter + 1), -0.5 * f64::from(quarter));
        let n = draws.iter().filter(|&&db| low < db && db <= high).count();
        assert!((200..300).contains(&n), "{n} in ({low}, {high}]");
    }
    assert_eq!(
        draws,
        (0..1000).map(|c| jitter(&mix, 3, c)).collect::<Vec<_>>()
    );
    // Two sounds of one count are drawn apart.
    assert_ne!(jitter(&mix, 3, 7), jitter(&mix, 4, 7));
}

#[test]
fn the_shipped_jittered_sounds_play_up_to_their_jitter_quieter() {
    // `hit` and `step` (2 dB each) are the shipped sounds that set a `jitter.gain`.
    let content = content();
    let jittered: Vec<(&str, f64)> = (content.sounds().all().iter())
        .filter(|s| s.mix.jitter_gain > 0.0)
        .map(|s| (s.sound.id.as_str(), s.mix.jitter_gain))
        .collect();
    assert_eq!(jittered, [("hit", 2.0), ("step", 2.0)]);
}

#[test]
fn the_set_puts_the_interface_first_and_numbers_each_slot() {
    let content = content();
    let packed = Packed::of(&content);
    let sounds = content.sounds();
    let interface: Vec<&str> = (sounds.all().iter())
        .filter(|sound| sound.mix.category == Category::Interface)
        .map(|sound| sound.sound.id.as_str())
        .collect();
    assert!(!interface.is_empty());
    // The interface's sounds are the first buffers, in the content's order.
    for (n, id) in interface.iter().enumerate() {
        assert_eq!(packed.number(id, 0, None), Some(n as u32), "{id}");
    }
    assert_eq!(u64::from(packed.buffers()), sounds.buffers());
    assert_eq!(packed.number("no such sound", 0, None), None);
    let set = ascmearc_sfx::set::Set::read(&packed.set.bytes).expect("reads");
    assert_eq!(set.buffers(), packed.buffers());
    assert_eq!(set.loudness, sounds.mix().loudness);
    // The muffled renderings follow every sound's own: each sound a heard rule plays, at each
    // muffle class, every slot, in the set's order; a sound no heard rule plays has none.
    let own: u32 = sounds.all().iter().map(|s| s.sound.variations).sum();
    let corners = sounds.mix().heard.muffles();
    let mut muffled = Vec::new();
    for sound in sounds.all().iter().map(|s| &s.sound) {
        for &corner in &corners {
            for slot in 0..sound.variations {
                let n = packed.number(&sound.id, slot, Some(corner));
                if sounds.map().heard_sounds().contains(&sound.id.as_str()) {
                    let n = n.expect("a muffled buffer");
                    assert!(n >= own, "{}", sound.id);
                    let (of, at, muffle) = set.buffer(n).expect("in the set");
                    assert_eq!(
                        (of.id.as_str(), at, muffle),
                        (sound.id.as_str(), slot, Some(corner))
                    );
                    muffled.push(n);
                } else {
                    assert_eq!(n, None, "{}", sound.id);
                }
            }
        }
    }
    muffled.sort_unstable();
    assert_eq!(muffled, (own..packed.buffers()).collect::<Vec<u32>>());
    assert_eq!(packed.number("step", 0, Some(1.0)), None, "no such class");
}

/// The maker the host is given renders every buffer of the built-in set as the synthesiser's
/// `render` does, in bounded steps: a block of frames a step in the fill and in the finish
/// alike, so the finish (the measure, the scale) takes a step a block, never one step for the
/// whole buffer.
#[test]
fn the_maker_renders_the_built_in_set() {
    let content = content();
    let packed = Packed::of(&content);
    let mut maker = Sound::new(false).maker().expect("a maker");
    let buffers = maker.load(&packed.set.bytes).expect("loads");
    assert_eq!(buffers, packed.buffers());
    let mix = content.sounds().mix().loudness;
    for sound in content.sounds().all().iter().map(|s| &s.sound) {
        for slot in 0..sound.variations {
            let n = packed.number(&sound.id, slot, None).expect("a buffer");
            assert!(maker.begin(n, 48000));
            let mut steps = 0_usize;
            let buffer = loop {
                steps += 1;
                match maker.step() {
                    Step::More => {}
                    Step::Done(buffer) => break buffer,
                    Step::Failed(why) => panic!("{}: {why}", sound.id),
                }
            };
            let rendering = ascmearc_synth::render(sound, 48000, slot, &mix).expect("renders");
            let expected = Buffer {
                channels: rendering.channels as u8,
                lfe: rendering.feed,
                samples: rendering.samples,
            };
            assert!(buffer == expected, "{} slot {slot}", sound.id);
            // The fill, the measure, and the scale: each a step per block at the least.
            let frames = ascmearc_synth::Voice::slot(sound, 48000, slot)
                .expect("a voice")
                .samples();
            let blocks = frames.div_ceil(ascmearc_synth::finish::BLOCK);
            assert!(
                steps >= 3 * blocks,
                "{} slot {slot}: {steps} steps",
                sound.id
            );
        }
    }
    // The muffled renderings: the synthesiser's own, muffled.
    for id in content.sounds().map().heard_sounds() {
        let sound = &content.sounds().get(id).expect("a sound").sound;
        for corner in content.sounds().mix().heard.muffles() {
            let n = packed.number(id, 0, Some(corner)).expect("a buffer");
            assert!(maker.begin(n, 48000));
            let buffer = loop {
                match maker.step() {
                    Step::More => {}
                    Step::Done(buffer) => break buffer,
                    Step::Failed(why) => panic!("{id}: {why}"),
                }
            };
            let rendering =
                ascmearc_synth::render_muffled(sound, 48000, 0, &mix, corner).expect("renders");
            assert!(buffer.samples == rendering.samples, "{id} at {corner} Hz");
        }
    }
    assert!(!maker.begin(buffers, 48000));
}
