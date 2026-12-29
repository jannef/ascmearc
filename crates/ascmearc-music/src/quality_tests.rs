//! Section players and the quality tiers: a channel's `players`, each tier's share of
//! them, its cost, the tier a build chooses, and the pool that holds them.

use crate::Quality;
use crate::packed::{PackedPiece, PlaybackLimits, TIERS, players_at, players_of, weight};
use crate::render::render;
use crate::test_support::{THREE, clean, packed_with, patches};
use crate::timed::{TimedScore, tier};

/// Two voices: a section of `players` and a lone sine, a chord of three on the section.
fn piece(players: u32, music: &PlaybackLimits) -> Vec<u8> {
    let abc =
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=120\nK:C\nV:S\n[CEG]2 [DFA]2|\nV:L\nc d e f|\n";
    let perf = format!(
        "[[voice]]\nid = \"S\"\nplayers = {players}\n\
         [[voice]]\nid = \"L\"\n"
    );
    packed_with(abc, &perf, music)
}

#[test]
fn a_tiers_players_are_its_share_of_the_written() {
    assert_eq!(players_at(16, 0), 1);
    assert_eq!(players_at(16, 250), 4);
    assert_eq!(players_at(16, 500), 8);
    assert_eq!(players_at(16, 1000), 16);
    assert_eq!(players_at(12, 250), 3);
    // A share past nothing is at least two players, and never more than written.
    assert_eq!(players_at(3, 100), 2);
    assert_eq!(players_at(1, 1000), 1);
    assert_eq!(players_at(32, 1000), 32);
    // Who has a place of their own is not left out, but in the lowest tier.
    let mut smiths = patches()[0].clone();
    assert_eq!(players_of(&smiths, 3, 500), 2);
    smiths.apart = Some(ascmearc_synth::Apart {
        tuning: 25.0,
        onset: 0.02,
        level: 1.5,
        width: 0.6,
    });
    assert_eq!([0, 250, 1000].map(|s| players_of(&smiths, 3, s)), [1, 3, 3]);
}

#[test]
fn each_tier_costs_its_players() {
    let p = PackedPiece::read(&piece(16, &PlaybackLimits::DEFAULT)).expect("it reads");
    let sine = &patches()[0];
    // Three notes of the section and one lone note at once.
    for (t, share) in PlaybackLimits::DEFAULT.quality.into_iter().enumerate() {
        let players = players_at(16, share);
        let expected = 3 * weight(sine, players) + weight(sine, 1);
        assert_eq!(p.costs[t], expected, "tier {t}");
    }
    assert!(p.costs.windows(2).all(|pair| pair[0] < pair[1]));
    // With no section every tier is the same.
    let plain = PackedPiece::read(&piece(1, &PlaybackLimits::DEFAULT)).expect("it reads");
    assert!(plain.costs.iter().all(|&cost| cost == plain.costs[0]));
}

#[test]
fn auto_is_the_highest_tier_that_fits_and_max_ignores_the_budget() {
    let packed = piece(16, &PlaybackLimits::DEFAULT);
    let p = PackedPiece::read(&packed).expect("it reads");
    let budget_for = |cost: u64| cost * 48;
    for fits in 0..TIERS {
        // A budget that holds tier `fits` at 48 kHz and not the one above.
        let music = PlaybackLimits {
            budget: budget_for(p.costs[fits]),
            ..PlaybackLimits::DEFAULT
        };
        let p = PackedPiece::read(&piece(16, &music)).expect("it reads");
        assert_eq!(tier(&p, 48000, Quality::Auto), Some((fits, 48000, 1)));
        assert_eq!(tier(&p, 48000, Quality::MAX), Some((TIERS - 1, 48000, 1)));
        // An explicit tier past the budget is held to it: here no rate over `least_rate` holds
        // the one above, at 48 kHz or at 96 kHz.
        if fits + 1 < TIERS - 1 {
            let above = Quality::Tier(fits as u8 + 1);
            assert_eq!(tier(&p, 48000, above), None);
            assert_eq!(
                tier(&p, 96000, Quality::Tier(fits as u8)),
                Some((fits, 48000, 2))
            );
        }
    }
    // A budget nothing fits at the device's rate: the lowest tier, held.
    let music = PlaybackLimits {
        budget: budget_for(p.costs[0]),
        ..PlaybackLimits::DEFAULT
    };
    let p = PackedPiece::read(&piece(16, &music)).expect("it reads");
    assert_eq!(tier(&p, 96000, Quality::Auto), Some((0, 48000, 2)));
    for byte in 0..=TIERS as u8 {
        let quality = Quality::from_byte(byte).expect("a quality");
        assert_eq!(quality.byte(), byte);
    }
    assert_eq!(Quality::from_byte(TIERS as u8 + 1), None);
}

#[test]
fn the_pool_holds_every_player() {
    let packed = piece(16, &PlaybackLimits::DEFAULT);
    for (t, players) in [(0, 1), (1, 4), (2, 8), (3, 16)] {
        let timed = TimedScore::build(&packed, 48000, Quality::Tier(t)).expect("it times");
        assert_eq!(timed.tier(), usize::from(t));
        // The chord's three notes of the section and the lone note, at the change of chord
        // with the tails of the first under the second.
        assert!(timed.peak() > 3 * players, "tier {t}: {}", timed.peak());
        assert!(
            timed.peak() <= 6 * players + 2,
            "tier {t}: {}",
            timed.peak()
        );
        assert_eq!(
            timed.setup().expect("a setup").voices,
            timed.peak() as usize
        );
    }
}

#[test]
fn every_tier_plays_the_same_bits_however_it_is_cut() {
    let packed = piece(12, &PlaybackLimits::DEFAULT);
    for rate in THREE {
        for quality in [Quality::Tier(0), Quality::Tier(2), Quality::MAX] {
            // Within the piece, which ends (and the rendering with the block it ends in).
            let frames = u64::from(rate) * 3 / 2;
            let whole = render(&packed, (rate, quality), &[4096], frames).expect("it renders");
            clean(&whole);
            assert!(whole.iter().any(|&x| x != 0.0));
            for blocks in [&[1, 7, 300][..], &[64], &[2049, 3]] {
                let cut = render(&packed, (rate, quality), blocks, frames).expect("it renders");
                assert!(whole == cut, "{rate} Hz, {quality:?}, blocks of {blocks:?}");
            }
        }
    }
}

#[test]
fn the_lowest_tier_is_the_piece_as_written() {
    // A share of 0 plays each note as one voice, its patch as written: the bits of a piece
    // with no section at all.
    let rate = 48000;
    let frames = 3 * u64::from(rate);
    let section = render(
        &piece(16, &PlaybackLimits::DEFAULT),
        (rate, Quality::Tier(0)),
        &[512],
        frames,
    );
    let plain = render(
        &piece(1, &PlaybackLimits::DEFAULT),
        (rate, Quality::MAX),
        &[512],
        frames,
    );
    assert!(section.expect("it renders") == plain.expect("it renders"));
}

/// A budget of `u64::MAX` turns the rate divisor off: the costliest piece the reader lets
/// through (the pool's 256 voices, each a section of `section::MOST` players at the most a
/// player may cost) fits it at the highest rate a device may have.
#[test]
fn the_largest_budget_never_divides_the_rate() {
    let most = 256 * u64::from(ascmearc_synth::section::MOST) * u64::from(u32::MAX);
    let top = 768_000;
    assert_eq!(
        crate::timed::choose(top, most, u64::MAX, 8_000),
        Some((top, 1))
    );
    let open = PlaybackLimits {
        budget: u64::MAX,
        ..PlaybackLimits::DEFAULT
    };
    let p = PackedPiece::read(&piece(32, &open)).expect("it reads");
    for quality in Quality::ALL {
        assert_eq!(tier(&p, 192_000, quality).map(|t| t.2), Some(1));
    }
}

/// What a build refuses, by kind: a rate no device has, a piece no rate holds within the
/// budget, and bytes that are not a piece.
#[test]
fn a_build_says_why_it_fails() {
    use crate::{Error, Progress, TimedBuilder};
    let packed = piece(16, &PlaybackLimits::DEFAULT);
    let rate = TimedBuilder::new(&packed[..], 7_999, Quality::Auto).map(|_| ());
    assert_eq!(rate, Err(Error::UnsupportedRate(7_999)));
    // A budget under the piece at the least rate: no rate holds it.
    let tight = PlaybackLimits {
        budget: 1,
        ..PlaybackLimits::DEFAULT
    };
    let starved = piece(16, &tight);
    let peak = PackedPiece::read(&starved).expect("it reads").peak;
    let mut build = TimedBuilder::new(&starved[..], 48_000, Quality::Tier(0)).expect("a rate");
    let failed = loop {
        match build.step() {
            Progress::More => {}
            Progress::Done(_) => panic!("timed past its budget"),
            Progress::Failed(e) => break e,
        }
    };
    assert_eq!(failed, Error::OverBudget { peak, rate: 48_000 });
    assert!(matches!(
        TimedScore::build(&packed[..7], 48_000, Quality::Auto),
        Err(Error::Damaged(_))
    ));
    assert!(matches!(
        PackedPiece::read(b"not a piece"),
        Err(Error::Damaged(_))
    ));
}
