//! The tempo map's hand fixtures (design §15.3, §15.4): every expected number below was worked
//! out with a pencil from §7.3's rules, not read off the code.

use super::tempo::{BASE_MAX, PERIOD_MAX, PERIOD_MIN, RATE_MAX, SECONDS_MAX, SEGMENTS_MAX};
use super::*;
use crate::expand::{GRID, Limits, parse_and_expand};

fn t(num: i64, den: i64) -> Time {
    Time::new(num, den).expect("a time")
}

/// A plan of one piece with the base tempos given, and nothing else.
fn plan(length: Time, tempos: &[(Time, Time)]) -> TempoPlan {
    TempoPlan {
        length,
        grid: 1,
        tempos: tempos
            .iter()
            .map(|&(at, period)| Tempo { at, period })
            .collect(),
        ramps: Vec::new(),
        fermatas: Vec::new(),
        fermata: Time::whole(2),
        rest: Time::ZERO,
    }
}

fn segments(map: &TempoMap) -> Vec<(u64, u64)> {
    map.segments.iter().map(|s| (s.from, s.period)).collect()
}

fn seconds(map: &TempoMap, at: Time) -> Time {
    let s = map.seconds_at(at).expect("on the grid");
    Time::new(
        i64::try_from(s.num).expect("small"),
        i64::try_from(s.den).expect("small"),
    )
    .expect("seconds")
}

#[test]
fn a_period_is_seconds_a_whole_note() {
    assert_eq!(period(t(3, 8), Time::whole(60)), Some(t(8, 3)));
    assert_eq!(period(t(3, 8), Time::whole(52)), Some(t(40, 13)));
    assert_eq!(period(t(1, 4), Time::whole(120)), Some(Time::whole(2)));
    assert_eq!(period(t(1, 4), t(121, 2)), Some(t(480, 121)));
    assert_eq!(period(t(1, 4), Time::ZERO), None);
    assert_eq!(period(Time::ZERO, Time::whole(60)), None);
}

/// Design §7.3's worked example, whole: the *Vorspiel*'s own tempo mark and length (136 bars of
/// 6/8 at 3/8 = 60, written here as rests), with a ramp to 52 over its last twelve bars in
/// eighths.
#[test]
fn the_worked_example() {
    let mut text = String::from("%abc-2.1\nX:1\nT:t\nM:6/8\nL:1/8\nQ:3/8=60\nK:Eb\n");
    for _ in 0..136 {
        text.push_str("z6|");
    }
    text.push_str("]\n");
    let timeline =
        parse_and_expand(&text, None, &Limits::DEFAULT).unwrap_or_else(|e| panic!("{}", e.first()));
    let p0 = timeline.tempo[0].period().expect("a period");
    assert_eq!(p0, t(8, 3));
    let p1 = period(t(3, 8), Time::whole(52)).expect("a period");
    assert_eq!(p1, t(40, 13));
    // Bar 125 starts after 124 bars of 6/8: 93 whole notes. The piece is 102.
    let from = timeline.bars[124].start;
    assert_eq!((timeline.bars[124].number, from), (125, Time::whole(93)));
    assert_eq!(timeline.length, Time::whole(102));
    let mut p = plan(timeline.length, &[(Time::ZERO, p0)]);
    p.ramps.push(Ramp {
        from,
        to: timeline.length,
        period: p1,
        step: t(1, 8),
    });
    let map = TempoMap::build(&p).expect("the worked example builds");

    // D = 8; B = 351, which divides 3 × 13 × 72 = 2808.
    assert_eq!((map.grid, map.base), (8, 351));
    assert_eq!(2808 % map.base, 0);
    // 8/3 = 936/351; step k = 0 … 71 is 8/3 + (16/39)(k + 1)/72 = (936 + 2(k + 1))/351.
    let mut expected = vec![(0, 936)];
    expected.extend((0..72).map(|k| (93 * 8 + k, 936 + 2 * (k + 1))));
    assert_eq!(segments(&map), expected);
    assert_eq!(map.end, 816);
    // The last step is the new tempo: 40/13 = 1080/351.
    assert_eq!(map.segments[72].period, 1080);

    // Bars 1 to 124: 93 × 8/3 = 248 s. The ramp: 1/8 × (72 × 8/3 + 16/39 × 73/2) = 1009/39 s.
    assert_eq!(seconds(&map, Time::whole(93)), Time::whole(248));
    let ramp = seconds(&map, Time::whole(102))
        .checked_sub(seconds(&map, Time::whole(93)))
        .expect("seconds");
    assert_eq!(ramp, t(1009, 39));
    let whole = seconds(&map, Time::whole(102));
    assert_eq!(whole, t(10681, 39));

    // The last sample, at five rates: floor(10681 × rate / 39 + 1/2).
    let end = map.seconds(map.end).expect("the end");
    let at = |rate| samples(end, rate).expect("a sample");
    assert_eq!(at(44_100), 12_077_746);
    assert_eq!(at(48_000), 13_145_846);
    assert_eq!(at(96_000), 26_291_692);
    assert_eq!(at(384_000), 105_166_769);
    assert_eq!(at(768_000), 210_333_538);
}

#[test]
fn samples_round_half_up_and_floor_below_zero() {
    let s = |num: i128, den: i128| Seconds { num, den };
    // Half a sample rounds up; just under half rounds down.
    assert_eq!(samples(s(1, 2), 1), Some(1));
    assert_eq!(samples(s(49, 100), 1), Some(0));
    assert_eq!(samples(s(3, 2), 1), Some(2));
    // Below zero (the lead): −1/2 rounds up to 0, −3/4 down to −1, −3/2 up to −1.
    assert_eq!(samples(s(-1, 2), 1), Some(0));
    assert_eq!(samples(s(-3, 4), 1), Some(-1));
    assert_eq!(samples(s(-3, 2), 1), Some(-1));
    // A second at 48 kHz; the rates past the bound and zero are refused.
    assert_eq!(samples(s(39, 39), 48_000), Some(48_000));
    assert_eq!(samples(s(1, 1), RATE_MAX), Some(1 << 20));
    assert_eq!(samples(s(1, 1), RATE_MAX + 1), None);
    assert_eq!(samples(s(1, 1), 0), None);
    assert_eq!(samples(s(1, 0), 48_000), None);
}

/// 4/4 at `Q:1/4=120` (2 s a whole note), two whole notes, a fermata over the second quarter.
fn fermata_plan() -> TempoPlan {
    let mut p = plan(Time::whole(2), &[(Time::ZERO, Time::whole(2))]);
    p.fermatas.push(Fermata {
        from: t(1, 4),
        to: t(1, 2),
    });
    p
}

#[test]
fn a_fermatas_segments() {
    let map = TempoMap::build(&fermata_plan()).expect("builds");
    // D = 4, B = 1: the stretch's two ends are boundaries, its period doubled.
    assert_eq!((map.grid, map.base), (4, 1));
    assert_eq!(segments(&map), [(0, 2), (1, 4), (2, 2)]);
    // 4 s of music and the quarter's half second more.
    assert_eq!(seconds(&map, Time::whole(2)), t(9, 2));
    // Half a second for the first quarter, a whole one for the held second.
    assert_eq!(seconds(&map, t(1, 2)), t(3, 2));
    // A fermata on the last note runs to the end.
    let mut p = plan(Time::whole(2), &[(Time::ZERO, Time::whole(2))]);
    p.fermatas.push(Fermata {
        from: t(3, 2),
        to: Time::whole(2),
    });
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!(segments(&map), [(0, 2), (3, 4)]);
    assert_eq!(seconds(&map, Time::whole(2)), Time::whole(5));
}

#[test]
fn two_fermatas_over_one_stretch_are_one() {
    let mut p = fermata_plan();
    p.fermatas.push(p.fermatas[0]);
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!(map, TempoMap::build(&fermata_plan()).expect("builds"));

    // Back to back they are one longer pause.
    let mut p = fermata_plan();
    p.fermatas.push(Fermata {
        from: t(1, 2),
        to: t(3, 4),
    });
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!(segments(&map), [(0, 2), (1, 4), (3, 2)]);

    // Overlapping and not the same: refused, naming both.
    let mut p = fermata_plan();
    p.fermatas.push(Fermata {
        from: t(3, 8),
        to: t(3, 4),
    });
    assert_eq!(TempoMap::build(&p), Err(TempoError::FermatasOverlap(0, 1)));
}

#[test]
fn a_fermata_inside_a_ramp() {
    // From 2 s a whole note to 4 over the first whole note in quarters: 5/2, 3, 7/2, 4. A
    // fermata over [3/8, 5/8) doubles the second step's second half and the third's first.
    let mut p = plan(t(3, 2), &[(Time::ZERO, Time::whole(2))]);
    p.ramps.push(Ramp {
        from: Time::ZERO,
        to: Time::WHOLE,
        period: Time::whole(4),
        step: t(1, 4),
    });
    p.fermatas.push(Fermata {
        from: t(3, 8),
        to: t(5, 8),
    });
    let map = TempoMap::build(&p).expect("builds");
    // D = 8, B = 2; the held 4 after the ramp is one segment with its last step.
    assert_eq!((map.grid, map.base), (8, 2));
    assert_eq!(
        segments(&map),
        [(0, 5), (2, 6), (3, 12), (4, 14), (5, 7), (6, 8)]
    );
    // 5/8 + 3/8 + 6/8 + 7/8 + 7/16 + 3/4 × 4 = 97/16.
    assert_eq!(seconds(&map, t(3, 2)), t(97, 16));
}

#[test]
fn base_tempos_and_ramps() {
    // The score's two Q: marks (2 s, then 1 s a whole note at 1), with no [tempo]: each holds
    // to the next.
    let p = plan(
        Time::whole(2),
        &[(Time::ZERO, Time::whole(2)), (Time::WHOLE, Time::WHOLE)],
    );
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!(segments(&map), [(0, 2), (1, 1)]);
    assert_eq!(seconds(&map, Time::whole(2)), Time::whole(3));
    // The same marks under one [tempo]: the caller gives one tempo, and that is the map.
    let map =
        TempoMap::build(&plan(Time::whole(2), &[(Time::ZERO, Time::whole(2))])).expect("builds");
    assert_eq!(segments(&map), [(0, 2)]);

    // A ramp to 3 over [1/2, 1) in quarters starts from the 2 in force: 5/2, 3. The base mark
    // inside it (at 3/4) is replaced; the one at its end (at 1) takes over there.
    let mut p = plan(
        Time::whole(2),
        &[
            (Time::ZERO, Time::whole(2)),
            (t(3, 4), Time::whole(5)),
            (Time::WHOLE, Time::WHOLE),
        ],
    );
    p.ramps.push(Ramp {
        from: t(1, 2),
        to: Time::WHOLE,
        period: Time::whole(3),
        step: t(1, 4),
    });
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!((map.grid, map.base), (4, 2));
    assert_eq!(segments(&map), [(0, 4), (2, 5), (3, 6), (4, 2)]);

    // With no mark at its end, the ramp's tempo holds to the next mark; a second ramp starts
    // from that held tempo.
    let mut p = plan(
        Time::whole(3),
        &[(Time::ZERO, Time::whole(2)), (Time::whole(2), Time::WHOLE)],
    );
    p.ramps.push(Ramp {
        from: Time::ZERO,
        to: t(1, 2),
        period: Time::whole(4),
        step: t(1, 4),
    });
    p.ramps.push(Ramp {
        from: Time::WHOLE,
        to: t(3, 2),
        period: Time::whole(2),
        step: t(1, 2),
    });
    let map = TempoMap::build(&p).expect("builds");
    // 3, 4 (held to 1), then one step to 2 (held to 2), then the mark's 1.
    assert_eq!(segments(&map), [(0, 3), (1, 4), (4, 2), (8, 1)]);
    // The ramps given in another order give the same map.
    p.ramps.reverse();
    assert_eq!(
        TempoMap::build(&p).map(|m| segments(&m)),
        Ok(segments(&map))
    );
}

#[test]
fn the_grid_includes_what_will_be_asked() {
    let mut p = plan(Time::whole(1), &[(Time::ZERO, Time::WHOLE)]);
    p.grid = 3 * 64;
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!(map.grid, 192);
    assert_eq!(map.ticks(t(1, 3)), Some(64));
    assert_eq!(map.ticks(t(1, 5)), None);
    assert_eq!(map.ticks(t(-1, 3)), None);
    assert_eq!(map.ticks(t(4, 3)), None);
    assert_eq!(seconds(&map, t(2, 3)), t(2, 3));
    assert_eq!(map.seconds(map.end + 1), None);
}

#[test]
fn refusals_name_their_cause() {
    let base = || plan(Time::whole(2), &[(Time::ZERO, Time::whole(2))]);
    let build = TempoMap::build;
    assert_eq!(build(&plan(Time::ZERO, &[])), Err(TempoError::Empty));
    assert_eq!(build(&plan(Time::WHOLE, &[])), Err(TempoError::NoTempo));
    assert_eq!(
        build(&plan(Time::WHOLE, &[(t(1, 4), Time::WHOLE)])),
        Err(TempoError::NoTempo)
    );
    assert_eq!(
        build(&plan(
            Time::WHOLE,
            &[
                (Time::ZERO, Time::WHOLE),
                (t(1, 2), Time::WHOLE),
                (t(1, 4), Time::WHOLE)
            ]
        )),
        Err(TempoError::TempoOrder(2))
    );
    let ramp = |from, to, step| Ramp {
        from,
        to,
        period: Time::WHOLE,
        step,
    };
    for (r, e) in [
        (ramp(t(1, 2), t(1, 2), t(1, 4)), TempoError::RampSpan(0)),
        (
            ramp(t(1, 2), Time::whole(3), t(1, 4)),
            TempoError::RampSpan(0),
        ),
        (
            ramp(t(1, 2), Time::WHOLE, Time::ZERO),
            TempoError::RampSpan(0),
        ),
        (
            ramp(Time::ZERO, Time::WHOLE, t(3, 8)),
            TempoError::RampStep(0),
        ),
    ] {
        let mut p = base();
        p.ramps.push(r);
        assert_eq!(build(&p), Err(e), "{r:?}");
    }
    let mut p = base();
    p.ramps.push(ramp(Time::WHOLE, Time::whole(2), t(1, 4)));
    p.ramps.push(ramp(Time::ZERO, t(5, 4), t(1, 4)));
    assert_eq!(build(&p), Err(TempoError::RampsOverlap(1, 0)));
    let mut p = base();
    p.fermatas.push(Fermata {
        from: Time::WHOLE,
        to: Time::whole(3),
    });
    assert_eq!(build(&p), Err(TempoError::FermataSpan(0)));
    let mut p = base();
    p.fermata = Time::ZERO;
    assert_eq!(build(&p), Err(TempoError::Value));
    let mut p = base();
    p.rest = t(-1, 2);
    assert_eq!(build(&p), Err(TempoError::Value));
    // A ramp of more steps than a map may hold, before any is made.
    let mut p = base();
    p.ramps.push(ramp(Time::ZERO, Time::WHOLE, t(1, 1 << 21)));
    assert_eq!(build(&p), Err(TempoError::Segments(Source::Ramp(0))));
    assert_eq!(SEGMENTS_MAX, 1 << 20);
}

/// `2^e` as a time.
fn pow2(e: i32) -> Time {
    if e >= 0 {
        Time::whole(1 << e)
    } else {
        t(1, 1 << -e)
    }
}

/// Design §15.4's "the bound", by hand: one piece at all five limits at once, and each limit
/// one past, refused with what pushed it over.
#[test]
fn the_limits_and_one_past_each() {
    assert_eq!((GRID, BASE_MAX, SECONDS_MAX), (1 << 32, 1 << 48, 1 << 17));
    assert_eq!((PERIOD_MIN, PERIOD_MAX), (pow2(-14), pow2(15)));
    // 2^31 − 2^29 whole notes at 2^-14 s, then one at 2^15 − 2^-48 s, then 2^-48 s of rest:
    // 2^17 − 2^15 + 2^15 − 2^-48 + 2^-48 = 2^17 s exactly. D = 2^32 by the grid, B = 2^48.
    let a = (1_i64 << 31) - (1 << 29);
    let long = t(i64::MAX, 1 << 48); // (2^63 − 1) / 2^48 = 2^15 − 2^-48
    let at_limits = || TempoPlan {
        length: Time::whole(a + 1),
        grid: 1 << 32,
        tempos: vec![
            Tempo {
                at: Time::ZERO,
                period: PERIOD_MIN,
            },
            Tempo {
                at: Time::whole(a),
                period: long,
            },
        ],
        ramps: Vec::new(),
        fermatas: Vec::new(),
        fermata: Time::whole(2),
        rest: pow2(-48),
    };
    let map = TempoMap::build(&at_limits()).expect("a piece at every limit loads");
    assert_eq!((map.grid, map.base), (1 << 32, 1 << 48));
    assert_eq!(
        segments(&map),
        [(0, 1 << 34), ((a as u64) << 32, i64::MAX as u64)]
    );
    assert_eq!(map.end, ((a + 1) as u64) << 32);
    // S(end) = 2^17 − 2^-48 s: at 2^20 Hz that is 2^37 samples less 2^-28, which rounds up.
    let end = map.seconds(map.end).expect("the end");
    assert_eq!(end.den, 1 << 80);
    assert_eq!(end.num, (1_i128 << 97) - (1 << 32));
    assert_eq!(samples(end, RATE_MAX), Some(1 << 37));

    // One past each.
    let mut p = at_limits();
    p.rest = pow2(-47);
    assert_eq!(TempoMap::build(&p), Err(TempoError::Length));
    let mut p = at_limits();
    p.grid = 1 << 33;
    assert_eq!(TempoMap::build(&p), Err(TempoError::Grid(Source::Plan)));
    let mut p = at_limits();
    p.fermatas.push(Fermata {
        from: Time::ZERO,
        to: t(1, 1 << 33),
    });
    assert_eq!(
        TempoMap::build(&p),
        Err(TempoError::Grid(Source::Fermata(0)))
    );
    let mut p = at_limits();
    p.tempos[1].period = t((1 << 50) + 1, 1 << 49);
    assert_eq!(TempoMap::build(&p), Err(TempoError::Base(Source::Tempo(1))));
    let mut p = at_limits();
    p.tempos[1].period = t((1 << 55) + 1, 1 << 40); // 2^15 + 2^-40
    assert_eq!(
        TempoMap::build(&p),
        Err(TempoError::Period(Source::Tempo(1)))
    );
    let mut p = at_limits();
    p.tempos[0].period = PERIOD_MIN.checked_sub(pow2(-48)).expect("under the least");
    assert_eq!(
        TempoMap::build(&p),
        Err(TempoError::Period(Source::Tempo(0)))
    );
    // A fermata that slows a period past the longest is named, not the tempo.
    let mut p = plan(Time::WHOLE, &[(Time::ZERO, PERIOD_MAX)]);
    p.fermatas.push(Fermata {
        from: Time::ZERO,
        to: t(1, 2),
    });
    assert_eq!(
        TempoMap::build(&p),
        Err(TempoError::Period(Source::Fermata(0)))
    );
    // And one whose factor's denominator takes B past 2^48.
    let mut p = plan(Time::WHOLE, &[(Time::ZERO, Time::WHOLE)]);
    p.fermatas.push(Fermata {
        from: Time::ZERO,
        to: t(1, 2),
    });
    p.fermata = t((1 << 49) + 1, 1 << 49);
    assert_eq!(
        TempoMap::build(&p),
        Err(TempoError::Base(Source::Fermata(0)))
    );
    // The piece's own seconds past 2^17 with no rest.
    let p = plan(Time::whole((1 << 17) + 1), &[(Time::ZERO, Time::WHOLE)]);
    assert_eq!(TempoMap::build(&p), Err(TempoError::Length));
    let p = plan(Time::whole(1 << 17), &[(Time::ZERO, Time::WHOLE)]);
    assert!(TempoMap::build(&p).is_ok());
}

#[test]
fn errors_read_as_sentences() {
    assert_eq!(
        TempoError::Base(Source::Ramp(0)).to_string(),
        "ramp 1 takes the periods' common denominator past 2^48: use a rounder tempo or a \
         coarser step"
    );
    assert_eq!(
        TempoError::FermatasOverlap(1, 2).to_string(),
        "fermatas 2 and 3 overlap without being the same stretch: two pauses at one moment"
    );
}

/// A tempo past the end is ignored, but the one after it is still checked for order.
#[test]
fn a_tempo_past_the_end_keeps_the_order_checked() {
    let p = plan(
        Time::whole(4),
        &[
            (Time::ZERO, Time::WHOLE),
            (Time::whole(5), Time::WHOLE),
            (Time::whole(3), Time::WHOLE),
        ],
    );
    assert_eq!(TempoMap::build(&p), Err(TempoError::TempoOrder(2)));
}

/// A tempo under the shortest period is refused whether or not a fermata brings it level with
/// its neighbour, so that the two merge into one segment.
#[test]
fn a_period_is_checked_before_neighbours_merge() {
    for first in [PERIOD_MIN, t(1, 1 << 13)] {
        let mut p = plan(
            Time::whole(2),
            &[(Time::ZERO, first), (Time::WHOLE, t(1, 1 << 15))],
        );
        p.fermatas.push(Fermata {
            from: Time::WHOLE,
            to: Time::whole(2),
        });
        assert_eq!(
            TempoMap::build(&p),
            Err(TempoError::Period(Source::Tempo(1)))
        );
    }
}

/// The rest's denominator joins `B` (design §7.4), so a pass's length is over `D × B`.
#[test]
fn the_rest_joins_the_base() {
    let mut p = plan(Time::WHOLE, &[(Time::ZERO, Time::WHOLE)]);
    p.rest = t(1, 3);
    let map = TempoMap::build(&p).expect("builds");
    assert_eq!((map.grid, map.base), (1, 3));
    assert_eq!(seconds(&map, Time::WHOLE), Time::WHOLE);
    // Past 2^48 with it: refused, naming the piece.
    let mut p = plan(Time::WHOLE, &[(Time::ZERO, t((1 << 48) + 1, 1 << 48))]);
    p.rest = t(1, 3);
    assert_eq!(TempoMap::build(&p), Err(TempoError::Base(Source::Plan)));
}
