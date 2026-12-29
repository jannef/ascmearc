//! Section players (`section.rs`): a note played by `players` voices.

use super::*;
use crate::Apart;
use crate::section::{Entry, MOST, Musician, Players, share_db, soloist, width};

/// A note of [`wide`]'s or [`narrow`]'s patch played by `players`, from its pass's `origin`.
fn section(players: u16, length: u64, origin: u64) -> Start {
    Start {
        players,
        section: 3,
        origin,
        ..note(57.0, length)
    }
}

fn power(samples: &[f64]) -> f64 {
    samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64
}

#[test]
fn a_note_of_sixteen_players_is_sixteen_voices() {
    let rate = 48000;
    let mut player = player(&[wide()], 16, rate);
    let out = play(
        &mut player,
        &Lists::default(),
        &[(0, section(16, 24000, 0))],
        1200,
        &[256],
    );
    // Every player has entered by 12 ms, and none has ended.
    assert_eq!(player.sounding(), 16);
    assert!(out.iter().any(|&x| x != 0.0));
    // A pool of fewer voices plays as many players as it has places for.
    let mut small = super::player(&[wide()], 4, rate);
    play(
        &mut small,
        &Lists::default(),
        &[(0, section(16, 24000, 0))],
        1200,
        &[256],
    );
    assert_eq!(small.sounding(), 4);
}

#[test]
fn blocks_do_not_matter_for_a_section() {
    let notes = [
        (0, section(12, 6000, 0)),
        (900, section(5, 3000, 0)),
        (
            2500,
            Start {
                age: 700,
                ..section(8, 4000, 0)
            },
        ),
    ];
    for rate in [44100, 48000, 96000] {
        let frames = 9000;
        let whole = play(
            &mut player(&[wide()], 32, rate),
            &Lists::default(),
            &notes,
            frames,
            &[frames],
        );
        assert!(whole.iter().any(|&x| x != 0.0));
        for blocks in [&[1][..], &[7, 64, 1, 4096, 300], &[2049, 3]] {
            let cut = play(
                &mut player(&[wide()], 32, rate),
                &Lists::default(),
                &notes,
                frames,
                blocks,
            );
            assert!(whole == cut, "{rate} Hz, blocks of {blocks:?}");
        }
    }
}

#[test]
fn a_pass_plays_its_section_again() {
    // The drift counts from the pass's origin: the same note a pass later is the same bits.
    let rate = 48000;
    let first = play(
        &mut player(&[wide()], 16, rate),
        &Lists::default(),
        &[(0, section(16, 5000, 0))],
        8000,
        &[512],
    );
    let later = play(
        &mut player(&[wide()], 16, rate),
        &Lists::default(),
        &[(3000, section(16, 5000, 3000))],
        11000,
        &[512],
    );
    assert!(later[..6000].iter().all(|&x| x == 0.0));
    assert!(first == later[6000..], "a pass later");
}

#[test]
fn a_section_is_as_loud_as_its_unison_form() {
    let rate = 48000;
    let length = 24000;
    let unison = play(
        &mut player(&[wide()], 16, rate),
        &Lists::default(),
        &[(0, section(1, length, 0))],
        length as usize,
        &[256],
    );
    for players in [4, 8, 16] {
        let section = play(
            &mut player(&[wide()], 32, rate),
            &Lists::default(),
            &[(0, section(players, length, 0))],
            length as usize,
            &[256],
        );
        let both = |out: &[f32]| power(&left(out)) + power(&right(out));
        let db = 10.0 * libm::log10(both(&section) / both(&unison));
        assert!(
            db.abs() < 2.0,
            "{players} players: {db:.2} dB from the unison form"
        );
    }
}

#[test]
fn the_players_sit_across_the_sections_width() {
    let rate = 48000;
    let length = 12000;
    // A section with no width: every player in the middle, the ears the same to the bit.
    let middle = play(
        &mut player(&[narrow()], 16, rate),
        &Lists::default(),
        &[(0, section(8, length, 0))],
        length as usize,
        &[256],
    );
    assert!(middle.iter().any(|&x| x != 0.0));
    assert_eq!(left(&middle), right(&middle));
    // Spread: the ears differ, and the seats are even, so neither is much the louder.
    let wide = play(
        &mut player(&[wide()], 16, rate),
        &Lists::default(),
        &[(0, section(8, length, 0))],
        length as usize,
        &[256],
    );
    assert_ne!(left(&wide), right(&wide));
    let tilt = 10.0 * libm::log10(power(&left(&wide)) / power(&right(&wide)));
    assert!(tilt.abs() < 1.5, "{tilt:.2} dB");
}

#[test]
fn each_player_is_a_musician_of_their_own() {
    let numbers = Players::DEFAULT;
    let rate = 48000.0;
    let n = 16;
    let players: Vec<Musician> = (0..n)
        .map(|k| Musician::new(&numbers, 9, (k, n), 0.35, rate))
        .collect();
    // The seats run evenly from the left edge to the right.
    assert_eq!(players[0].seat, -0.35);
    assert_eq!(players[usize::from(n) - 1].seat, 0.35);
    assert!(players.windows(2).all(|pair| pair[0].seat < pair[1].seat));
    // Each tuning within its range, and no two alike.
    let most = (numbers.tuning + numbers.drift) / 100.0;
    for (k, musician) in players.iter().enumerate() {
        for samples in [0, 100_000, 10_000_000] {
            assert!(musician.detune(samples).abs() <= most, "player {k}");
        }
        assert!((musician.level).abs() <= numbers.level);
        assert!((musician.vibrato_rate - 1.0).abs() <= numbers.vibrato_rate);
    }
    for (a, b) in players.iter().zip(&players[1..]) {
        assert_ne!(a.detune(0), b.detune(0));
    }
    // The same seat of the same section is the same musician; another section's is not.
    assert_eq!(Musician::new(&numbers, 9, (3, n), 0.35, rate), players[3]);
    assert_ne!(Musician::new(&numbers, 10, (3, n), 0.35, rate), players[3]);
    // Entries are late by at most `onset`.
    for k in 0..MOST {
        let entry = Entry::new(&numbers, 77, k, rate);
        assert!(entry.delay as f64 <= numbers.onset * rate);
    }
}

#[test]
fn a_player_is_the_patch_as_one_instrument() {
    let patch = wide();
    let one = soloist(&patch);
    assert!(one.layers.iter().all(|layer| layer.unison.is_none()));
    assert!(!note::stereo(&one));
    assert_eq!(width(&patch), 0.7);
    assert_eq!(width(&sine()), 0.0);
    let mut smiths = patch.clone();
    smiths.apart = Some(Apart {
        tuning: 0.0,
        onset: 0.0,
        level: 0.0,
        width: 0.4,
    });
    assert_eq!(width(&smiths), 0.4);
    assert_eq!(share_db(1), 0.0);
    assert!((share_db(16) + 12.041).abs() < 0.001);
}

/// Three voices of one player each on one beat against one of them, in dB.
fn three_against_one(patch: &Sound) -> f64 {
    let rate = 48000;
    let loud = |voices: u64| {
        let mut player = player(core::slice::from_ref(patch), 32, rate);
        for section in 0..voices {
            let start = Start {
                section,
                ..note(93.0, 48000)
            };
            player.start(&start, 0);
        }
        let mut out = vec![0.0_f32; 96000];
        player.render(&Lists::default(), &mut out);
        out.iter().map(|x| f64::from(x * x)).sum::<f64>()
    };
    10.0 * (loud(3) / loud(1)).log10()
}

#[test]
fn voices_of_one_player_are_one_louder_but_of_a_patch_whose_players_are_apart() {
    let mut patch = sine();
    let in_step = three_against_one(&patch);
    assert!((in_step - 9.54).abs() < 0.01, "{in_step}");
    patch.apart = Some(Apart {
        tuning: 25.0,
        onset: 0.04,
        level: 0.0,
        width: 0.0,
    });
    let apart = three_against_one(&patch);
    assert!((apart - 4.77).abs() < 1.0, "{apart}");
}

#[test]
fn a_player_late_for_a_short_note_still_ends_with_it() {
    // A note shorter than a player's late entry: each player ends with the note all the same,
    // so the note's life, which the pool's peak counts, holds every one of them.
    let rate = 48000;
    let end = |players: u16| {
        let mut player = player(&[sine()], 32, rate);
        player.start(&section(players, 40, 0), 0);
        let mut frame = [0.0_f32; 2];
        let mut frames = 0_u64;
        loop {
            player.render(&Lists::default(), &mut frame);
            frames += 1;
            if player.sounding() == 0 {
                return frames;
            }
            assert!(frames < u64::from(rate), "{players} players still sound");
        }
    };
    let alone = end(1);
    assert!(end(16) <= alone, "{} frames past {alone}", end(16));
}
