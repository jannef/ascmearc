//! Section players and the quality tiers (#2451): a channel's `players`, each tier's share of
//! them, its cost, the tier a build chooses, and the pool that holds them.

use crate::Quality;
use crate::pack::{Music, Piece, TIERS, players_at, weight};
use crate::render::render;
use crate::test_support::{THREE, clean, packed_with, patches};
use crate::timed::{Timed, tier};

/// Two voices: a section of `players` and a lone sine, a chord of three on the section.
fn piece(players: u32, music: &Music) -> Vec<u8> {
    let abc =
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=120\nK:C\nV:S\n[CEG]2 [DFA]2|\nV:L\nc d e f|\n";
    let perf = format!(
        "[[voice]]\nid = \"S\"\npatch = \"sine\"\nplayers = {players}\n\
         [[voice]]\nid = \"L\"\npatch = \"sine\"\n"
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
}

#[test]
fn each_tier_costs_its_players() {
    let p = Piece::read(&piece(16, &Music::DEFAULT)).expect("it reads");
    let sine = &patches()[0];
    // Three notes of the section and one lone note at once.
    for (t, share) in Music::DEFAULT.quality.into_iter().enumerate() {
        let players = players_at(16, share);
        let expected = 3 * weight(sine, players) + weight(sine, 1);
        assert_eq!(p.costs[t], expected, "tier {t}");
    }
    assert!(p.costs.windows(2).all(|pair| pair[0] < pair[1]));
    // With no section every tier is the same.
    let plain = Piece::read(&piece(1, &Music::DEFAULT)).expect("it reads");
    assert!(plain.costs.iter().all(|&cost| cost == plain.costs[0]));
}

#[test]
fn auto_is_the_highest_tier_that_fits_and_max_ignores_the_budget() {
    let packed = piece(16, &Music::DEFAULT);
    let p = Piece::read(&packed).expect("it reads");
    let budget_for = |cost: u64| cost * 48;
    for fits in 0..TIERS {
        // A budget that holds tier `fits` at 48 kHz and not the one above.
        let music = Music {
            budget: budget_for(p.costs[fits]),
            ..Music::DEFAULT
        };
        let p = Piece::read(&piece(16, &music)).expect("it reads");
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
    let music = Music {
        budget: budget_for(p.costs[0]),
        ..Music::DEFAULT
    };
    let p = Piece::read(&piece(16, &music)).expect("it reads");
    assert_eq!(tier(&p, 96000, Quality::Auto), Some((0, 48000, 2)));
    for byte in 0..=TIERS as u8 {
        let quality = Quality::from_byte(byte).expect("a quality");
        assert_eq!(quality.byte(), byte);
    }
    assert_eq!(Quality::from_byte(TIERS as u8 + 1), None);
}

#[test]
fn the_pool_holds_every_player() {
    let packed = piece(16, &Music::DEFAULT);
    for (t, players) in [(0, 1), (1, 4), (2, 8), (3, 16)] {
        let timed = Timed::build(&packed, 48000, Quality::Tier(t)).expect("it times");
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
    let packed = piece(12, &Music::DEFAULT);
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
        &piece(16, &Music::DEFAULT),
        (rate, Quality::Tier(0)),
        &[512],
        frames,
    );
    let plain = render(
        &piece(1, &Music::DEFAULT),
        (rate, Quality::MAX),
        &[512],
        frames,
    );
    assert!(section.expect("it renders") == plain.expect("it renders"));
}
