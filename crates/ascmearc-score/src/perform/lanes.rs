//! Lanes to channel ramps. A lane is a curve over the **whole** piece:
//! before its first point its first value, between points a straight line against the
//! position, after its last point its last value. Two points at one position are a step. A
//! channel's lanes of one param are added, exactly, and the sum is written as ramps that cover
//! the piece from 0 to its end with no gap, each end rounded once to fixed point. So a channel's
//! value at any position does not depend on what was played before it.

use super::file::Performance;
use super::position::Position;
use super::settings;
use super::{Fault, voice_list};
use crate::expand::Timeline;
use crate::fixed::Fixed;
use crate::score::{ChanParam, Channel, ChannelRamp};
use crate::time::Time;
use alloc::vec::Vec;

/// A lane's points, rising: (position, value in raw fixed point as a fraction).
pub(crate) type Knots = Vec<(Time, Time)>;

/// The value of a lane just before `t` (from the left), and at `t` (from the right).
pub(crate) fn value(knots: &Knots, t: Time, right: bool) -> Option<Time> {
    let k = if right {
        knots.partition_point(|k| k.0 <= t)
    } else {
        knots.partition_point(|k| k.0 < t)
    };
    let Some(a) = k.checked_sub(1).map(|k| knots[k]) else {
        return Some(knots[0].1);
    };
    let Some(&b) = knots.get(k) else {
        return Some(a.1);
    };
    if b.0 == a.0 {
        return Some(b.1);
    }
    let share = t.checked_sub(a.0)?.checked_div(b.0.checked_sub(a.0)?)?;
    a.1.checked_add(b.1.checked_sub(a.1)?.checked_mul(share)?)
}

/// The channel ramps, and every lane point's time with its place in the file (for the grid's
/// refusal: a ramp sums lanes, and has no one place).
pub(crate) struct Lanes {
    pub ramps: Vec<ChannelRamp>,
    pub points: Vec<(Time, core::ops::Range<usize>)>,
}

pub(crate) fn build(
    timeline: &Timeline,
    perf: &Performance,
    channels: &[Channel],
) -> Result<Lanes, Fault> {
    let mut points = Vec::new();
    // (channel, param) → the lanes on it, each with its span.
    let mut on: Vec<((usize, ChanParam), Knots, core::ops::Range<usize>)> = Vec::new();
    for lane in &perf.lane {
        let l = lane.get_ref();
        let voices = voice_list(timeline, &l.voices)?;
        let (param, range) = match l.param.get_ref().as_str() {
            "gain" => (ChanParam::Gain, settings::GAIN),
            "pan" => (ChanParam::Pan, settings::PAN),
            other => {
                return Err(Fault::perf(
                    l.param.span(),
                    format!("a lane's param is \"gain\" or \"pan\", not \"{other}\""),
                ));
            }
        };
        if l.points.is_empty() {
            return Err(Fault::perf(lane.span(), "the lane has no points".into()));
        }
        // A point in a repeated bar with no pass named is on every pass: the points rise in
        // the order written on their first passes, and each pass of a repeat gets them all.
        let mut knots: Knots = Vec::new();
        let mut first: Option<Time> = None;
        for p in &l.points {
            let point = p.get_ref();
            let v = range.check(&point.value, super::Origin::Performance, "a lane's value")?;
            let times = Position::parse(point.at.get_ref())
                .and_then(|x| x.times(&timeline.bars, timeline.length))
                .map_err(|m| Fault::perf(point.at.span(), m))?;
            if first.is_some_and(|f| f > times[0]) {
                return Err(Fault::perf(
                    point.at.span(),
                    format!(
                        "a lane's points must rise in time: {} is before the point before it",
                        point.at.get_ref()
                    ),
                ));
            }
            first = Some(times[0]);
            points.extend(times.iter().map(|&t| (t, point.at.span())));
            knots.extend(times.into_iter().map(|t| (t, v.ratio())));
        }
        // Stable: two points at one position keep their order, a step.
        knots.sort_by_key(|k| k.0);
        for c in voices {
            on.push(((c, param), knots.clone(), lane.span()));
        }
    }
    on.sort_by_key(|x| x.0);
    let mut out = Vec::new();
    let mut k = 0;
    while k < on.len() {
        let key = on[k].0;
        let end = k + on[k..].partition_point(|x| x.0 == key);
        let lanes = &on[k..end];
        let mut cuts = vec![Time::ZERO, timeline.length];
        for (_, knots, _) in lanes {
            cuts.extend(knots.iter().map(|k| k.0));
        }
        cuts.sort();
        cuts.dedup();
        let (c, param) = key;
        let blame = lanes.last().expect("one at least").2.clone();
        let sum = |t: Time, right: bool| -> Result<Fixed, Fault> {
            let mut x = Time::ZERO;
            for (_, knots, span) in lanes {
                x = value(knots, t, right)
                    .and_then(|v| x.checked_add(v))
                    .ok_or_else(|| {
                        Fault::perf(
                            span.clone(),
                            "the lane runs past the exact arithmetic".into(),
                        )
                    })?;
            }
            let v = Fixed::nearest(x).ok_or_else(|| {
                Fault::perf(blame.clone(), "the lanes add up past fixed point".into())
            })?;
            if param == ChanParam::Pan {
                let total = channels[c].pan.checked_add(v);
                if !total.is_some_and(|p| p.0 >= settings::PAN.min && p.0 <= settings::PAN.max) {
                    return Err(Fault::perf(
                        blame.clone(),
                        format!(
                            "voice {}'s pan and its pan lanes add up past -1 to 1 at {}",
                            channels[c].id,
                            super::position_name(t, &timeline.bars, timeline.length)
                        ),
                    ));
                }
            }
            Ok(v)
        };
        for pair in cuts.windows(2) {
            out.push(ChannelRamp {
                channel: u16::try_from(c).expect("at most u16::MAX voices"),
                param,
                from: pair[0],
                to: pair[1],
                start: sum(pair[0], true)?,
                end: sum(pair[1], false)?,
            });
        }
        k = end;
    }
    Ok(Lanes { ramps: out, points })
}
