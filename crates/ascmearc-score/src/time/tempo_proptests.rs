//! The tempo map's properties (design §15.3) and §15.4's "the bound": over plans generated
//! valid by construction, the map is checked against the layers' definition evaluated directly
//! (no segment list), and every sample number against big integers that share no code with
//! `tempo.rs`.

use proptest::prelude::*;

use super::big::{self, Big};
use super::tempo::{RATE_MAX, SECONDS_MAX};
use super::*;

fn t(num: i64, den: i64) -> Time {
    Time::new(num, den).expect("a time")
}

/// Sixteenths of a whole note.
fn s16(n: i64) -> Time {
    t(n, 16)
}

/// Spans `[a, b)` from pairs, sorted, the empty and the overlapping dropped.
fn disjoint(pairs: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    let mut spans: Vec<(i64, i64)> = pairs
        .into_iter()
        .map(|(a, b)| (a.min(b), a.max(b)))
        .filter(|(a, b)| a < b)
        .collect();
    spans.sort();
    let mut out: Vec<(i64, i64)> = Vec::new();
    for s in spans {
        if out.last().is_none_or(|l| l.1 <= s.0) {
            out.push(s);
        }
    }
    out
}

/// A small plan on a grid of sixteenths: base tempos, ramps, and fermatas (one of them
/// sometimes twice, as two voices' marks over one stretch).
fn small_plan() -> impl Strategy<Value = TempoPlan> {
    (4_i64..=48).prop_flat_map(|length| {
        let period =
            (1_i64..=20, prop::sample::select(vec![1_i64, 2, 3, 5])).prop_map(|(n, d)| t(n, d));
        (
            Just(length),
            prop::collection::vec((1..length, period.clone()), 0..3),
            period.clone(),
            prop::collection::vec(((0..=length, 0..=length), period, 1_i64..=2), 0..3),
            prop::collection::vec((0..=length, 0..=length), 0..3),
            prop::sample::select(vec![t(2, 1), t(3, 2), t(5, 4)]),
            any::<bool>(),
        )
            .prop_map(|(length, marks, first, ramps, fermatas, factor, twice)| {
                let mut tempos = vec![Tempo {
                    at: Time::ZERO,
                    period: first,
                }];
                let mut marks = marks;
                marks.sort_by_key(|m| m.0);
                marks.dedup_by_key(|m| m.0);
                tempos.extend(marks.into_iter().map(|(at, period)| Tempo {
                    at: s16(at),
                    period,
                }));
                let periods: Vec<(Ratio, i64)> =
                    ramps.iter().map(|(_, p, step)| (*p, *step)).collect();
                let ramps = disjoint(ramps.into_iter().map(|r| r.0).collect())
                    .into_iter()
                    .zip(periods)
                    .map(|((a, b), (period, step))| Ramp {
                        from: s16(a),
                        to: s16(b),
                        period,
                        step: s16(if (b - a) % step == 0 { step } else { 1 }),
                    })
                    .collect();
                let mut fermatas: Vec<Fermata> = disjoint(fermatas)
                    .into_iter()
                    .map(|(a, b)| Fermata {
                        from: s16(a),
                        to: s16(b),
                    })
                    .collect();
                if twice && let Some(&f) = fermatas.first() {
                    fermatas.push(f);
                }
                TempoPlan {
                    length: s16(length),
                    grid: 16,
                    tempos,
                    ramps,
                    fermatas,
                    fermata: factor,
                    rest: Time::ZERO,
                }
            })
    })
}

/// The period at `x` by design §6.3's layers, evaluated directly: a ramp's step if `x` is in a
/// ramp, else the latest of the base tempos outside every ramp and the ramps' ends (a base
/// tempo winning at one place); times a fermata's factor under one. `skip` leaves a ramp out,
/// to find what is in force where it starts.
fn layered(plan: &TempoPlan, x: Time, skip: Option<usize>) -> Ratio {
    for (i, r) in plan.ramps.iter().enumerate() {
        if Some(i) != skip && r.from <= x && x < r.to {
            let p0 = layered(plan, r.from, Some(i));
            let n =
                r.to.checked_sub(r.from)
                    .unwrap()
                    .checked_div(r.step)
                    .unwrap();
            let k = x.checked_sub(r.from).unwrap().checked_div(r.step).unwrap();
            let k = k.num() / k.den(); // floor, both above 0
            return r
                .period
                .checked_sub(p0)
                .unwrap()
                .checked_scale(k + 1, n.num())
                .unwrap()
                .checked_add(p0)
                .unwrap();
        }
    }
    let inside = |at: Time| {
        plan.ramps
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != skip && r.from <= at && at < r.to)
    };
    let mut best: Option<(Time, u8, Ratio)> = None; // (place, base tempo first at a tie, period)
    let mut offer = |at: Time, rank: u8, p: Ratio| {
        if at <= x && best.is_none_or(|(b, r, _)| (at, rank) >= (b, r)) {
            best = Some((at, rank, p));
        }
    };
    for (i, r) in plan.ramps.iter().enumerate() {
        if Some(i) != skip {
            offer(r.to, 0, r.period);
        }
    }
    for m in &plan.tempos {
        if !inside(m.at) {
            offer(m.at, 1, m.period);
        }
    }
    best.expect("a tempo at 0").2
}

fn direct(plan: &TempoPlan, x: Time) -> Ratio {
    let p = layered(plan, x, None);
    if plan.fermatas.iter().any(|f| f.from <= x && x < f.to) {
        p.checked_mul(plan.fermata).unwrap()
    } else {
        p
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// §15.3's "the tempo map's segments cover the piece with no gap and no overlap; `D` and
    /// `B` divide as they claim", and `S(t)` against the layers' definition summed directly.
    #[test]
    fn the_map_is_the_layers(plan in small_plan()) {
        let map = TempoMap::build(&plan).expect("valid by construction");
        let segs = &map.segments;
        prop_assert_eq!(segs[0].from, 0);
        prop_assert!(segs.windows(2).all(|w| w[0].from < w[1].from && w[0].period != w[1].period));
        prop_assert!(segs.last().unwrap().from < map.end);
        prop_assert_eq!(map.ticks(plan.length), Some(map.end));
        // D is the plan's grid of sixteenths, a multiple of every time's denominator.
        prop_assert_eq!(map.grid, 16);
        let mut times: Vec<Time> = vec![plan.length];
        times.extend(plan.tempos.iter().map(|m| m.at));
        times.extend(plan.ramps.iter().flat_map(|r| [r.from, r.to, r.step]));
        times.extend(plan.fermatas.iter().flat_map(|f| [f.from, f.to]));
        for x in &times {
            prop_assert_eq!(map.grid % x.den() as u64, 0, "{}", x);
        }
        // B is exactly the lcm of the periods' denominators; every cell's period is the
        // layers'; S at every sixteenth is their sum.
        let cells = plan.length.num() * 16 / plan.length.den();
        let mut b: u64 = 1;
        let mut sum = Time::ZERO;
        for c in 0..cells {
            let x = s16(c);
            let p = direct(&plan, x);
            b = crate::time::lcm(b, p.den() as u64).unwrap();
            let tick = map.ticks(x).unwrap();
            let seg = segs.iter().rev().find(|s| s.from <= tick).unwrap();
            prop_assert_eq!(t(seg.period as i64, map.base as i64), p, "at {}", x);
            let s = map.seconds(tick).unwrap();
            prop_assert_eq!(t(s.num as i64, s.den as i64), sum, "S({})", x);
            sum = sum.checked_add(p.checked_mul(s16(1)).unwrap()).unwrap();
        }
        prop_assert_eq!(map.base, b);
        let s = map.seconds(map.end).unwrap();
        prop_assert_eq!(t(s.num as i64, s.den as i64), sum);
    }
}

/// A big fraction, unreduced: `num / den`.
#[derive(Clone)]
struct BigRatio {
    num: Big,
    den: Big,
}

impl BigRatio {
    fn of(x: Time) -> BigRatio {
        assert!(x >= Time::ZERO);
        BigRatio {
            num: Big::from_u128(x.num() as u128),
            den: Big::from_u128(x.den() as u128),
        }
    }
    fn add(&self, o: &BigRatio) -> BigRatio {
        BigRatio {
            num: self.num.mul(&o.den).add(&o.num.mul(&self.den)),
            den: self.den.mul(&o.den),
        }
    }
    fn mul(&self, o: &BigRatio) -> BigRatio {
        BigRatio {
            num: self.num.mul(&o.num),
            den: self.den.mul(&o.den),
        }
    }
}

/// A plan of base tempos near the limits: the grid's, the periods' (a denominator up to 2^48,
/// a period near either end of its range), and the length's, which is chosen so that the
/// piece lasts about 2^17 seconds, a little under or over.
fn plan_at_the_limits() -> impl Strategy<Value = TempoPlan> {
    let period = (0_u32..=48, any::<u64>(), any::<bool>()).prop_map(|(f, r, low)| {
        // num / 2^f within [2^-14, 2^15], close to an end when `low` says so, else anywhere.
        let lo = (1_u128 << f) >> 14.min(f);
        let hi = ((1_u128 << f) << 15).min(i64::MAX as u128);
        let span = hi - lo + 1;
        let n = if low {
            lo + u128::from(r) % span.min(1 << 20)
        } else {
            lo + u128::from(r) % span
        };
        t(n.max(1) as i64, 1 << f)
    });
    (
        0_u32..=32,
        period.clone(),
        prop::option::of((1_u64..8, period)),
        -2_i64..=2,
        prop::sample::select(vec![Time::ZERO, t(1, 1 << 48), t(7, 2), t(1, 3)]),
    )
        .prop_map(|(e, p, second, nudge, rest)| {
            // Ticks of 1/2^e for 2^17 seconds at p: 2^(17 + e) / p, clamped to i64.
            let ticks = (1_u128 << (17 + e)) * p.den() as u128 / p.num() as u128;
            let ticks = (ticks as i128 + i128::from(nudge)).clamp(1, i64::MAX as i128);
            let length = t(ticks as i64, 1 << e);
            let mut tempos = vec![Tempo {
                at: Time::ZERO,
                period: p,
            }];
            if let Some((eighths, q)) = second {
                // On the grid: eighths of the length, rounded down to a tick.
                let at = t((ticks * i128::from(eighths) / 8) as i64, 1 << e);
                if at.is_positive() {
                    tempos.push(Tempo { at, period: q });
                }
            }
            TempoPlan {
                length,
                grid: 1 << e,
                tempos,
                ramps: Vec::new(),
                fermatas: Vec::new(),
                fermata: Time::whole(2),
                rest,
            }
        })
}

/// A plan's seconds and rest, in big fractions from the plan alone (its base tempos).
fn big_seconds(plan: &TempoPlan) -> BigRatio {
    let mut sum = BigRatio::of(plan.rest);
    let marks: Vec<&Tempo> = plan.tempos.iter().filter(|m| m.at < plan.length).collect();
    for (k, m) in marks.iter().enumerate() {
        let next = marks.get(k + 1).map_or(plan.length, |n| n.at);
        let span = next.checked_sub(m.at).unwrap();
        sum = sum.add(&BigRatio::of(span).mul(&BigRatio::of(m.period)));
    }
    sum
}

/// `N(t)` from the map's segments, in big integers.
fn big_n(map: &TempoMap, tick: u64) -> Big {
    let mut n = Big::zero();
    for (k, s) in map.segments.iter().enumerate() {
        let next = map
            .segments
            .get(k + 1)
            .map_or(map.end, |n| n.from)
            .min(tick);
        if next > s.from {
            n = n.add(
                &Big::from_u128(u128::from(next - s.from))
                    .mul(&Big::from_u128(u128::from(s.period))),
            );
        }
    }
    n
}

const RATES: [u32; 11] = [
    8_000, 11_025, 22_050, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000, 768_000,
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// §15.4's "the bound": a plan is refused for its length exactly when its seconds pass
    /// 2^17, and for every plan accepted, every sample number at every rate up to 2^20 equals
    /// the big-integer one, with no checked operation failing.
    #[test]
    fn the_bound(plan in plan_at_the_limits(), picks in prop::collection::vec(any::<u64>(), 4), rate in 1_u32..=RATE_MAX) {
        let total = big_seconds(&plan);
        let over = total.num > total.den.mul(&Big::from_u128(u128::from(SECONDS_MAX)));
        match TempoMap::build(&plan) {
            Err(TempoError::Length) => prop_assert!(over, "refused under 2^17 s"),
            Err(e) => prop_assert!(matches!(e, TempoError::Base(_) | TempoError::Period(_)), "{}", e),
            Ok(map) => {
                prop_assert!(!over, "accepted past 2^17 s");
                let db = Big::from_u128(u128::from(map.grid) * u128::from(map.base));
                let mut ticks: Vec<u64> = map.segments.iter().map(|s| s.from).collect();
                ticks.push(map.end);
                ticks.extend(picks.iter().map(|p| p % (map.end + 1)));
                for &tick in &ticks {
                    let s = map.seconds(tick).expect("S(t) fits");
                    let n = big_n(&map, tick);
                    prop_assert_eq!(Some(s.num), n.to_i128());
                    for r in RATES.iter().copied().chain([rate, RATE_MAX]) {
                        let ours = samples(s, r).expect("a sample number");
                        prop_assert_eq!(i128::from(ours), big::samples(false, &n, &db, r));
                    }
                    // Seconds before a later point, as a lead's are: below zero.
                    let e = map.seconds(map.end).unwrap();
                    let back = s.checked_sub(e).unwrap();
                    let m = big_n(&map, map.end).sub(&n);
                    let ours = samples(back, rate).expect("a sample number");
                    prop_assert_eq!(i128::from(ours), big::samples(true, &m, &db, rate));
                }
            }
        }
    }
}
