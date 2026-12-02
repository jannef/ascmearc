//! Space and stereo against their definitions (docs/design/audio.md §4.9, §8.2): the echo and
//! its spread, the room and its width, a layer's pan, the LFE feed, and the trim; music's hall
//! (#2452): its rears the wide room's answer, apart, falling in its decay, quiet by its tail, and
//! cleared to silence.

use crate::filter::flush;
use crate::loudness::{self, Loudness};
use crate::sound::{Category, Echo, Layer, Reverb, Sound, Wave};
use crate::space::{Hall, LowFeed, Space};
use crate::test_support::rms;
use crate::voice::{Rendering, Voice, render};

/// The three rates the stereo tests hold at.
const RATES: [u32; 3] = [44100, 48000, 96000];

/// A crack and a boom, an echo, and a room: thunder in small.
fn thunder() -> Sound {
    let mut crack = Layer::new(Wave::White);
    crack.decay = 0.09;
    crack.drive = Some(9.0);
    let mut boom = Layer::new(Wave::Brown);
    boom.at = 0.03;
    boom.hold = 0.15;
    boom.decay = 0.6;
    let mut sound = Sound::new("thunder", Category::Magic, vec![crack, boom]);
    sound.echo = Some(Echo {
        delay: 0.29,
        feedback: 0.33,
        mix: 0.55,
        lowpass: 400.0,
        spread: 0.0,
    });
    sound.reverb = Some(Reverb {
        size: 2.0,
        decay: 0.8,
        damp: 1800.0,
        mix: 0.8,
        width: 0.0,
    });
    sound
}

/// Every plane of the voice's rendering, in blocks of `block` (its feed at the design's
/// crossover).
fn planes(sound: &Sound, rate: u32, block: usize) -> Vec<Vec<f32>> {
    let mut voice = Voice::new(sound, rate, 7)
        .and_then(|voice| voice.fed(Loudness::DEFAULT.crossover))
        .expect("a voice");
    let count = voice.samples();
    let (stereo, fed) = (voice.channels() == 2, voice.has_feed());
    let (mut left, mut right, mut feed) = (vec![0.0; count], vec![0.0; count], vec![0.0; count]);
    let mut at = 0;
    while at < count {
        let to = at.saturating_add(block).min(count);
        voice.render_planes(
            &mut left[at..to],
            stereo.then_some(&mut right[at..to]),
            fed.then_some(&mut feed[at..to]),
        );
        at = to;
    }
    let mut planes = vec![left];
    if stereo {
        planes.push(right);
    }
    if fed {
        planes.push(feed);
    }
    planes
}

/// A one-channel voice's rendering, whole.
fn mono(sound: &Sound, rate: u32) -> Vec<f32> {
    let mut voice = Voice::new(sound, rate, 7).expect("a voice");
    let mut out = vec![0.0; voice.samples()];
    voice.render(&mut out);
    out
}

/// A sound made stereo by nothing but an `lfe` is not stereo: its one channel is the sound
/// without the feed, to the bit, and the feed is a plane of its own that starts and ends at
/// zero. A `pan` of 0 written out changes nothing either.
#[test]
fn a_feed_or_a_centred_pan_leaves_the_sound_as_it_was() {
    for rate in RATES {
        let plain = thunder();
        let mut fed = thunder();
        fed.lfe = Some(-6.0);
        fed.layers[1].pan = 0.0;
        assert!(!fed.stereo());
        let planes = planes(&fed, rate, 4096);
        assert_eq!(planes.len(), 2, "one channel and the feed");
        assert_eq!(planes[0], mono(&plain, rate), "{rate} Hz");
        let feed = &planes[1];
        assert_eq!((feed[0], feed[feed.len() - 1]), (0.0, 0.0));
        assert!(rms(feed) > 0.0);
    }
}

/// With nothing put to a side, the two-eared space is the one-eared one in both ears, bit for
/// bit: an echo of spread 0 and a room of width 0 (a sound made stereo by something else).
#[test]
fn a_space_of_spread_and_width_zero_is_the_mono_space_in_both_ears() {
    let sound = thunder();
    for rate in RATES {
        let rate = f64::from(rate);
        let echo = sound.echo.as_ref();
        let reverb = sound.reverb.as_ref();
        let mut one = Space::new(echo, reverb, rate, false).expect("a space");
        let mut two = Space::new(echo, reverb, rate, true).expect("a space");
        for n in 0..20000 {
            // A burst and then silence, so the tails are heard too.
            let x = if n < 400 {
                libm::sin(f64::from(n) * 0.37) * 0.5
            } else {
                0.0
            };
            let mono = one.tick(x);
            let (left, right) = two.tick_stereo(x, x);
            assert_eq!((left, right), (mono, mono), "sample {n} at {rate} Hz");
        }
    }
}

/// The ping-pong's two ears add up to the mono echo times the pair's mean, `(near + far) / 2`,
/// within 10⁻⁵ of the peak, and the echo's energy over both ears is the mono echo's within the
/// overlap of its repeats.
#[test]
fn a_spread_echo_folds_down_to_the_mono_echo() {
    for rate in RATES {
        for spread in [0.7, -0.4, 1.0] {
            let mut plain = thunder();
            plain.reverb = None;
            let mut dry = plain.clone();
            dry.echo = None;
            let mut wide = plain.clone();
            wide.echo.as_mut().expect("an echo").spread = spread;
            let (dry, plain) = (mono(&dry, rate), mono(&plain, rate));
            let planes = planes(&wide, rate, 4096);
            let (left, right) = (&planes[0], &planes[1]);
            assert_ne!(left, right);
            let angle = (1.0 - f64::abs(spread)) * std::f64::consts::PI / 4.0;
            let fold = libm::sqrt(0.5) * (libm::cos(angle) + libm::sin(angle));
            let peak = plain
                .iter()
                .fold(0.0_f64, |p, &s| p.max(f64::from(s).abs()));
            let (mut worst, mut wet_mono, mut wet_stereo) = (0.0_f64, 0.0, 0.0);
            for index in 0..dry.len() {
                let d = f64::from(dry[index]);
                let echo = f64::from(plain[index]) - d;
                let (l, r) = (f64::from(left[index]), f64::from(right[index]));
                worst = worst.max((0.5 * (l + r) - d - fold * echo).abs());
                wet_mono += 2.0 * echo * echo;
                wet_stereo += (l - d) * (l - d) + (r - d) * (r - d);
            }
            assert!(
                worst < 1.0e-5 * peak,
                "{worst} at {rate} Hz, spread {spread}"
            );
            let ratio = wet_stereo / wet_mono;
            assert!(
                (0.8..1.25).contains(&ratio),
                "{ratio} at {rate} Hz, spread {spread}"
            );
        }
    }
}

/// A positive spread throws the first repeat left, a negative one right.
#[test]
fn the_spread_names_the_side_of_the_first_repeat() {
    let rate = 48000;
    let mut sound = thunder();
    sound.reverb = None;
    sound.layers.truncate(1);
    let echo = sound.echo.expect("an echo");
    // Just after the first repeat starts, before the second.
    let from = (echo.delay * f64::from(rate)) as usize;
    let to = from + (0.05 * f64::from(rate)) as usize;
    for (spread, louder_left) in [(0.8, true), (-0.8, false)] {
        sound.echo.as_mut().expect("an echo").spread = spread;
        let planes = planes(&sound, rate, 4096);
        let (left, right) = (rms(&planes[0][from..to]), rms(&planes[1][from..to]));
        assert_eq!(
            left > 2.0 * right,
            louder_left,
            "{spread}: {left} and {right}"
        );
        assert_eq!(
            right > 2.0 * left,
            !louder_left,
            "{spread}: {left} and {right}"
        );
    }
}

/// The room's answer to a click, by the energy left after each moment (Schroeder's backward
/// integral): the seconds it takes to fall 60 dB, from the time it takes to fall from 5 to
/// 35 dB under the whole (ISO 3382's T30). Measured below 1 kHz, where the combs' damping
/// takes nothing: above it a room falls faster, as `damp` asks.
fn decay_time(answer: &[f64], rate: f64) -> f64 {
    let share = 1.0 - libm::exp(-2.0 * std::f64::consts::PI * 1000.0 / rate);
    let mut low = 0.0;
    let answer: Vec<f64> = answer
        .iter()
        .map(|&x| {
            low += share * (x - low);
            low
        })
        .collect();
    let total: f64 = answer.iter().map(|x| x * x).sum();
    let mut left = total;
    let (mut start, mut end) = (None, None);
    for (index, x) in answer.iter().enumerate() {
        left -= x * x;
        if start.is_none() && left < total * libm::pow(10.0, -0.5) {
            start = Some(index);
        }
        if left < total * libm::pow(10.0, -3.5) {
            end = Some(index);
            break;
        }
    }
    let (start, end) = (start.expect("5 dB down"), end.expect("35 dB down"));
    2.0 * (end - start) as f64 / rate
}

/// A wide room's two ears differ, and each, like a mono room, falls 60 dB in `decay` within a
/// tenth, at every rate.
#[test]
fn a_room_falls_sixty_decibels_in_its_decay_and_a_wide_one_differs_by_ear() {
    for rate in RATES {
        let rate = f64::from(rate);
        for decay in [0.5, 1.8] {
            let reverb = Reverb {
                size: 1.0,
                decay,
                // Nothing damped, so every frequency falls at the room's rate.
                damp: 20000.0,
                mix: 1.0,
                width: 1.0,
            };
            let mut wide = Space::new(None, Some(&reverb), rate, true).expect("a room");
            let mut one = Space::new(None, Some(&reverb), rate, false).expect("a room");
            let count = (2.0 * decay * rate) as usize;
            let (mut left, mut right, mut mono) = (vec![], vec![], vec![]);
            for n in 0..count {
                let x = if n == 0 { 1.0 } else { 0.0 };
                let (l, r) = wide.tick_stereo(x, x);
                left.push(l - x);
                right.push(r - x);
                mono.push(one.tick(x) - x);
            }
            assert_ne!(left, right);
            for (name, answer) in [("left", &left), ("right", &right), ("mono", &mono)] {
                let measured = decay_time(answer, rate);
                assert!(
                    (measured - decay).abs() < 0.1 * decay,
                    "{name} at {rate} Hz: {measured} s for {decay}"
                );
            }
        }
    }
}

/// The feed's low-pass is 6 dB down at its crossover and falls 24 dB an octave above it, as
/// two Butterworth sections at one corner do: 1 / (1 + (f / fc)⁴) in amplitude.
#[test]
fn the_feed_falls_twenty_four_decibels_an_octave_above_its_crossover() {
    for rate in RATES {
        let rate = f64::from(rate);
        for crossover in [80.0, 120.0, 250.0] {
            for octaves in [0.0, 1.0, 2.0] {
                let freq = crossover * libm::pow(2.0, octaves);
                let mut feed = LowFeed::new(crossover, 0.0, rate);
                let count = (2.0 * rate) as usize;
                let mut power = 0.0;
                for n in 0..count {
                    let x = libm::sin(2.0 * std::f64::consts::PI * freq * n as f64 / rate);
                    let y = feed.tick(x);
                    // The second half: past the filter's start.
                    if n >= count / 2 {
                        power += y * y;
                    }
                }
                let gain = 10.0 * libm::log10(power / (count / 2) as f64 / 0.5);
                let ratio = freq / crossover;
                let wanted = -20.0 * libm::log10(1.0 + ratio * ratio * ratio * ratio);
                assert!(
                    (gain - wanted).abs() < 0.3,
                    "{freq} Hz over {crossover} at {rate} Hz: {gain} dB, not {wanted}"
                );
            }
        }
    }
    // And the sound's `lfe` is its level.
    let (mut plain, mut quiet) = (
        LowFeed::new(120.0, 0.0, 48000.0),
        LowFeed::new(120.0, -6.0, 48000.0),
    );
    let (a, b) = (plain.tick(1.0), quiet.tick(1.0));
    assert!((b / a - libm::pow(10.0, -6.0 / 20.0)).abs() < 1.0e-12);
}

/// §4.4's ring-down for the space and the feed: an echo and a room (mono, and spread and wide)
/// and the feed's low-pass, struck and then fed silence, are exactly zero within two seconds
/// at the slowest common rate and the fastest, and nothing on their way out is subnormal.
#[test]
fn a_ringing_space_and_feed_settle_to_zero_at_every_rate() {
    let echo = Echo {
        delay: 0.01,
        feedback: 0.5,
        mix: 1.0,
        lowpass: 20000.0,
        spread: 0.6,
    };
    let reverb = Reverb {
        size: 0.5,
        decay: 0.1,
        damp: 20000.0,
        mix: 2.0,
        width: 1.0,
    };
    for rate in [48000.0, 768_000.0] {
        let count = (2.0 * rate) as usize;
        let settled = |name: &str, out: &mut dyn FnMut(f64) -> f64| {
            let mut last = out(1.0);
            for _ in 1..count {
                last = out(0.0);
                assert!(!last.is_subnormal(), "{name}: {last} at {rate} Hz");
            }
            assert_eq!(last, 0.0, "{name} at {rate} Hz");
        };
        let mut one = Space::new(Some(&echo), Some(&reverb), rate, false).expect("a space");
        settled("mono", &mut |x| one.tick(x));
        let mut two = Space::new(Some(&echo), Some(&reverb), rate, true).expect("a space");
        settled("left", &mut |x| two.tick_stereo(x, x).0);
        let mut two = Space::new(Some(&echo), Some(&reverb), rate, true).expect("a space");
        settled("right", &mut |x| two.tick_stereo(x, x).1);
        let mut feed = LowFeed::new(250.0, 0.0, rate);
        settled("feed", &mut |x| feed.tick(x));
    }
}

/// Each layer's pan is constant power: the two ears' energies add up to the centred layer's
/// in both ears, and the sign says the side.
#[test]
fn a_pan_puts_a_layer_to_its_side_at_constant_power() {
    let mut layer = Layer::new(Wave::Sine);
    layer.freq = Some(crate::sound::Move::fixed(440.0));
    layer.hold = 0.2;
    let centred = Sound::new("tone", Category::World, vec![layer.clone()]);
    let centre = rms(&mono(&centred, 48000));
    for pan in [-1.0, -0.3, 0.5, 1.0] {
        let mut panned = centred.clone();
        panned.layers[0].pan = pan;
        let planes = planes(&panned, 48000, 4096);
        let (left, right) = (rms(&planes[0]), rms(&planes[1]));
        let power = (left * left + right * right) / (2.0 * centre * centre);
        assert!((power - 1.0).abs() < 1.0e-6, "{pan}: {power}");
        assert_eq!(left > right, pan < 0.0, "{pan}");
    }
}

/// The rendering of a sound with a room, before its silent end is cut: the voice's planes,
/// made equal.
fn untrimmed(sound: &Sound, rate: u32, mix: &Loudness) -> Rendering {
    let planes = {
        let mut voice = Voice::slot(sound, rate, 0)
            .and_then(|voice| voice.fed(mix.crossover))
            .expect("a voice");
        let count = voice.samples();
        let (mut left, mut right, mut feed) =
            (vec![0.0; count], vec![0.0; count], vec![0.0; count]);
        voice.render_planes(&mut left, Some(&mut right), Some(&mut feed));
        [left, right, feed]
    };
    let mut samples = planes.concat();
    let length = sound.length();
    let levelled = loudness::level_planes(&mut samples, 2, true, rate, length, sound.gain, mix);
    Rendering {
        samples,
        channels: 2,
        feed: true,
        loudness: levelled.loudness,
        scale: levelled.scale,
    }
}

/// The trim cuts only what is under its level, 5 ms after the last sample above it, and fades
/// those 5 ms by the raised cosine to an exact zero, in every plane.
#[test]
fn the_trim_cuts_only_the_silent_end() {
    let mix = Loudness::DEFAULT;
    for rate in RATES {
        let mut sound = thunder();
        sound.layers[1].pan = -0.3;
        sound.reverb.as_mut().expect("a room").width = 1.0;
        sound.lfe = Some(-6.0);
        let whole = untrimmed(&sound, rate, &mix);
        let cut = render(&sound, rate, 0, &mix).expect("a rendering");
        assert_eq!((cut.channels, cut.feed), (2, true));
        let (frames, kept) = (whole.frames(), cut.frames());
        assert!(
            kept < frames * 3 / 4,
            "{kept} of {frames} kept at {rate} Hz"
        );
        let peak = whole
            .samples
            .iter()
            .fold(0.0_f64, |p, &s| p.max(f64::from(s).abs()));
        let floor = peak * libm::pow(10.0, mix.trim / 20.0);
        let fade = libm::ceil(0.005 * f64::from(rate)) as usize;
        for plane in 0..3 {
            let (whole, cut) = (whole.plane(plane), cut.plane(plane));
            // Nothing louder than the trim's level was cut, nor faded.
            assert!(
                whole[kept - fade..]
                    .iter()
                    .all(|&s| f64::from(s).abs() <= floor)
            );
            assert_eq!(cut[..kept - fade], whole[..kept - fade]);
            for step in 0..fade {
                let index = kept - fade + step;
                let share = (step + 1) as f64 / fade as f64;
                let gain = 0.5 * (1.0 + libm::cos(std::f64::consts::PI * share));
                let wanted = if step + 1 == fade {
                    0.0
                } else {
                    (f64::from(whole[index]) * gain) as f32
                };
                assert_eq!(cut[index], wanted, "plane {plane}, {step} into the fade");
            }
        }
        // A sound with no echo and no room is never cut.
        let mut dry = sound.clone();
        dry.echo = None;
        dry.reverb = None;
        let voice = Voice::slot(&dry, rate, 0).expect("a voice");
        let rendering = render(&dry, rate, 0, &mix).expect("a rendering");
        assert_eq!(rendering.frames(), voice.samples());
    }
}

/// Every plane is the same samples however the rendering is cut into blocks, and each keeps
/// its level across rates as far as the mono sound's own does, and no further.
#[test]
fn stereo_is_block_independent_and_keeps_its_levels_across_rates() {
    let mut sound = thunder();
    sound.layers[1].pan = -0.3;
    sound.echo.as_mut().expect("an echo").spread = -0.7;
    sound.reverb.as_mut().expect("a room").width = 1.0;
    sound.lfe = Some(-6.0);
    let whole = planes(&sound, 48000, usize::MAX);
    assert_eq!(whole.len(), 3);
    assert_eq!(whole, planes(&sound, 48000, 61));
    assert_eq!(whole, planes(&sound, 48000, 1024));
    // The noise is another draw at each rate (a boom is few cycles of it), so a channel's
    // level moves with the rate as far as the mono sound's own does, and no further.
    let mut plain = thunder();
    plain.layers[1].pan = 0.0;
    let reference = mono(&plain, 48000);
    let mut worst = 0.0_f64;
    for rate in [44100, 96000] {
        let other = planes(&sound, rate, 4096);
        let own = 20.0 * libm::log10(rms(&mono(&plain, rate)) / rms(&reference));
        for (a, b) in whole.iter().zip(&other) {
            let off = 20.0 * libm::log10(rms(b) / rms(a));
            worst = worst.max((off - own).abs());
        }
    }
    assert!(worst < 1.0, "{worst} dB");
}

/// A sound's `seed` names the noise: it renders as a sound of that id does.
#[test]
fn the_seed_names_the_noise() {
    let mix = Loudness::DEFAULT;
    let mut named = thunder();
    named.id = "lightning".into();
    named.seed = Some("thunder".into());
    let original = render(&thunder(), 48000, 0, &mix).expect("a rendering");
    assert_eq!(
        render(&named, 48000, 0, &mix).expect("a rendering"),
        original
    );
    named.seed = None;
    assert_ne!(
        render(&named, 48000, 0, &mix).expect("a rendering"),
        original
    );
}

/// A hall of the shipped kind's shape: wide, so each rear its own room.
fn hall_reverb(width: f64) -> Reverb {
    Reverb {
        size: 2.5,
        decay: 1.8,
        damp: 20000.0,
        mix: 0.5,
        width,
    }
}

/// The hall's rears to a click and `count - 1` samples of silence.
fn hall_answer(hall: &mut Hall, count: usize) -> (Vec<f64>, Vec<f64>) {
    (0..count)
        .map(|n| hall.tick(if n == 0 { 1.0 } else { 0.0 }))
        .unzip()
}

/// At width 1 the hall's rears are apart (each its own room), and each falls 60 dB in its
/// decay, at every rate.
#[test]
fn the_halls_rears_are_apart_and_fall_in_their_decay() {
    for rate in RATES {
        let rate = f64::from(rate);
        let reverb = hall_reverb(1.0);
        let mut hall = Hall::new(&reverb, rate);
        let count = (2.0 * reverb.decay * rate) as usize;
        let (left, right) = hall_answer(&mut hall, count);
        // The two rears never agree, and how alike they are is small.
        assert_ne!(left, right);
        let dot: f64 = left.iter().zip(&right).map(|(a, b)| a * b).sum();
        let norm = (left.iter().map(|a| a * a).sum::<f64>()
            * right.iter().map(|b| b * b).sum::<f64>())
        .sqrt();
        assert!(
            (dot / norm).abs() < 0.2,
            "{rate} Hz: alike by {}",
            dot / norm
        );
        for (name, answer) in [("left", &left), ("right", &right)] {
            let measured = decay_time(answer, rate);
            assert!(
                (measured - reverb.decay).abs() < 0.1 * reverb.decay,
                "{name} at {rate} Hz: {measured} s"
            );
            assert!(answer.iter().all(|x| x.is_finite()));
        }
    }
}

/// The hall is the wide room's answer: fed the same, the room's ears where there is no dry
/// signal are the hall's rears, to the bit.
#[test]
fn the_hall_is_the_rooms_answer_without_the_dry_sound() {
    let rate = 48000.0;
    for width in [0.0, 0.5, 1.0] {
        let reverb = hall_reverb(width);
        let mut hall = Hall::new(&reverb, rate);
        // At width 0 a sound's room is one room in both ears; the hall's two rooms are then
        // shared alike, so its rears are one answer too.
        if width == 0.0 {
            let (left, right) = hall_answer(&mut hall, 4800);
            assert_eq!(left, right, "width 0: one answer in both rears");
            continue;
        }
        let mut room = Space::new(None, Some(&reverb), rate, true).expect("a room");
        for n in 0..9600 {
            let x = if n % 977 == 0 { 0.5 } else { 0.0 };
            let (a, b) = hall.tick(x);
            let (l, r) = room.tick_stereo(x, x);
            if x == 0.0 {
                let (l, r) = (flush(l), flush(r));
                assert_eq!(
                    (a.to_bits(), b.to_bits()),
                    (l.to_bits(), r.to_bits()),
                    "{n}"
                );
            }
        }
    }
}

/// By its tail the hall's answer is 60 dB under its loudest; cleared, it answers as a new one.
#[test]
fn the_hall_is_quiet_by_its_tail_and_clears_to_new() {
    for rate in RATES {
        let rate = f64::from(rate);
        let reverb = Reverb {
            damp: 5000.0,
            ..hall_reverb(1.0)
        };
        let tail = Hall::tail(&reverb, rate) as usize;
        let mut hall = Hall::new(&reverb, rate);
        let (left, right) = hall_answer(&mut hall, tail + 1);
        let peak = left
            .iter()
            .chain(&right)
            .fold(0.0_f64, |m, x| m.max(x.abs()));
        let end = left[tail].abs().max(right[tail].abs());
        assert!(end < peak * 1e-3, "{rate} Hz: {end} of {peak}");
        hall.clear();
        let mut new = Hall::new(&reverb, rate);
        assert_eq!(hall_answer(&mut hall, 4000), hall_answer(&mut new, 4000));
    }
}

/// Every hall number out of its range is refused by name; the shipped shape is taken.
#[test]
fn a_hall_out_of_range_is_named() {
    assert!(Hall::check(&hall_reverb(1.0)).is_ok());
    let wrong = |reverb: Reverb| Hall::check(&reverb).map_err(|(field, _, _)| field);
    let good = hall_reverb(1.0);
    assert_eq!(wrong(Reverb { size: 9.0, ..good }), Err("size"));
    assert_eq!(wrong(Reverb { decay: 0.0, ..good }), Err("decay"));
    assert_eq!(wrong(Reverb { damp: 10.0, ..good }), Err("damp"));
    assert_eq!(
        wrong(Reverb {
            mix: f64::NAN,
            ..good
        }),
        Err("mix")
    );
    assert_eq!(wrong(Reverb { width: 2.0, ..good }), Err("width"));
}
