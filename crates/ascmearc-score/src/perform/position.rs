//! Positions in a performance file: `"17"`, `"17:4"`, `"17:2+1/2"`, `"end"`, a
//! pass after the bar (`"12@2"`, `"12@2:3"`).
//!
//! Bars are numbered as the score is written: the first whole bar is 1, a pickup 0. A beat is
//! the meter's denominator, counted from 1 at the bar's start; the fraction after `+` is a share
//! of a beat, below 1. A position in a bar played more than once means every pass, unless it
//! names one.

use crate::expand::Bar;
use crate::time::Time;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// A position as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Position {
    End,
    At {
        bar: u32,
        pass: Option<u32>,
        /// The beat from 1, and the share of a beat after it.
        beat: Option<(u32, Time)>,
    },
}

impl Position {
    pub(crate) fn parse(text: &str) -> Result<Position, String> {
        let bad = || {
            format!(
                "\"{text}\" is not a position: write \"bar\", \"bar:beat\", \"bar:beat+1/2\", \
                 or \"end\", with \"@pass\" after the bar for one pass of a repeat"
            )
        };
        if text == "end" {
            return Ok(Position::End);
        }
        let number = |s: &str| -> Option<u32> {
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            s.parse().ok()
        };
        let (bar_part, beat_part) = match text.split_once(':') {
            Some((b, rest)) => (b, Some(rest)),
            None => (text, None),
        };
        let (bar, pass) = match bar_part.split_once('@') {
            Some((b, p)) => (
                number(b).ok_or_else(bad)?,
                Some(number(p).filter(|&p| p > 0).ok_or_else(bad)?),
            ),
            None => (number(bar_part).ok_or_else(bad)?, None),
        };
        let beat = match beat_part {
            None => None,
            Some(s) => {
                let (b, share) = match s.split_once('+') {
                    Some((b, f)) => {
                        let (n, d) = f.split_once('/').ok_or_else(bad)?;
                        let share = Time::new(
                            i64::from(number(n).ok_or_else(bad)?),
                            i64::from(number(d).filter(|&d| d > 0).ok_or_else(bad)?),
                        )
                        .ok_or_else(bad)?;
                        if !share.is_positive() || share >= Time::WHOLE {
                            return Err(format!(
                                "\"{text}\": the share of a beat after + must be above 0 and below 1"
                            ));
                        }
                        (b, share)
                    }
                    None => (s, Time::ZERO),
                };
                Some((number(b).filter(|&b| b > 0).ok_or_else(bad)?, share))
            }
        };
        Ok(Position::At { bar, pass, beat })
    }

    /// The bar line `text` names (a bar with no beat, or the end) and its time; `what` says what
    /// wants one.
    pub(crate) fn bar_line(
        text: &str,
        what: &str,
        bars: &[Bar],
        length: Time,
    ) -> Result<Time, String> {
        let position = Position::parse(text)?;
        if let Position::At { beat: Some(_), .. } = position {
            return Err(format!(
                "{what} is \"{text}\": it must be a bar line, a bar with no beat"
            ));
        }
        position.time(bars, length)
    }

    /// Whether it is in the written bar `first` or a later one.
    pub(crate) fn reaches(&self, first: &Position) -> bool {
        match (self, first) {
            (Position::End, _) => true,
            (_, Position::End) => false,
            (Position::At { bar, .. }, Position::At { bar: first, .. }) => bar >= first,
        }
    }

    /// Every time it names, in order: one for each pass of its bar it reaches.
    pub(crate) fn times(&self, bars: &[Bar], length: Time) -> Result<Vec<Time>, String> {
        let (bar, pass, beat) = match *self {
            Position::End => return Ok(vec![length]),
            Position::At { bar, pass, beat } => (bar, pass, beat),
        };
        let mut out = Vec::new();
        let mut passes = 0;
        for (k, b) in bars.iter().enumerate() {
            if b.number != bar {
                continue;
            }
            passes += 1;
            if pass.is_some_and(|p| p != b.pass) {
                continue;
            }
            let end = bars.get(k + 1).map_or(length, |n| n.start);
            let at = match beat {
                None => b.start,
                Some((n, share)) => {
                    let Some(unit) = b.beat else {
                        return Err(format!(
                            "bar {bar} is in free meter, which has no beats: name the bar alone"
                        ));
                    };
                    let offset = Time::whole(i64::from(n) - 1)
                        .checked_add(share)
                        .and_then(|x| x.checked_mul(unit))
                        .ok_or_else(|| format!("beat {n} of bar {bar} is too far"))?;
                    let at = b
                        .start
                        .checked_add(offset)
                        .ok_or_else(|| "too far".to_string())?;
                    if at >= end {
                        return Err(format!(
                            "bar {bar} is {} beats of {unit} long: beat {n}{} is past it",
                            end.checked_sub(b.start)
                                .and_then(|l| l.checked_div(unit))
                                .unwrap_or(Time::ZERO),
                            if share.is_zero() {
                                String::new()
                            } else {
                                format!("+{share}")
                            }
                        ));
                    }
                    at
                }
            };
            out.push(at);
        }
        if out.is_empty() {
            return Err(match pass {
                Some(p) if passes > 0 => format!(
                    "bar {bar} is played {passes} time{}: it has no pass {p}",
                    if passes == 1 { "" } else { "s" }
                ),
                _ => format!("the score has no bar {bar}"),
            });
        }
        Ok(out)
    }

    /// The one time it names; a bar played more than once must name its pass.
    pub(crate) fn time(&self, bars: &[Bar], length: Time) -> Result<Time, String> {
        let times = self.times(bars, length)?;
        if times.len() > 1 {
            let Position::At { bar, .. } = self else {
                unreachable!("the end is one time")
            };
            return Err(format!(
                "bar {bar} is played {} times: name the pass, as \"{bar}@1\"",
                times.len()
            ));
        }
        Ok(times[0])
    }
}

/// A time as a position the performance file could write: `12:1`, `12@2:3+1/2`, `end`. For
/// the dump.
pub(crate) fn name(t: Time, bars: &[Bar], length: Time) -> String {
    if t == length {
        return "end".to_string();
    }
    let k = bars.partition_point(|b| b.start <= t);
    let Some(b) = k.checked_sub(1).map(|k| &bars[k]) else {
        return t.to_string();
    };
    let pass = if bars.iter().filter(|x| x.number == b.number).count() > 1 {
        format!("@{}", b.pass)
    } else {
        String::new()
    };
    let Some(unit) = b.beat else {
        return format!("{}{pass}+{}", b.number, t.checked_sub(b.start).unwrap_or(t));
    };
    let beats = t
        .checked_sub(b.start)
        .and_then(|x| x.checked_div(unit))
        .unwrap_or(Time::ZERO);
    let whole = beats.num().div_euclid(beats.den());
    let share = beats.checked_sub(Time::whole(whole)).unwrap_or(Time::ZERO);
    if share.is_zero() {
        format!("{}{pass}:{}", b.number, whole + 1)
    } else {
        format!("{}{pass}:{}+{share}", b.number, whole + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(n: i64, d: i64) -> Time {
        Time::new(n, d).expect("a time")
    }

    /// A pickup of 1/8, then bars 1 and 2 of 6/8, bar 2 played twice.
    fn bars() -> Vec<Bar> {
        let bar = |number, pass, start| Bar {
            number,
            pass,
            start,
            meter: Some(t(3, 4)),
            beat: Some(t(1, 8)),
        };
        vec![
            bar(0, 1, Time::ZERO),
            bar(1, 1, t(1, 8)),
            bar(2, 1, t(7, 8)),
            bar(2, 2, t(13, 8)),
        ]
    }

    #[test]
    fn positions_parse() {
        assert_eq!(Position::parse("end"), Ok(Position::End));
        assert_eq!(
            Position::parse("17"),
            Ok(Position::At {
                bar: 17,
                pass: None,
                beat: None
            })
        );
        assert_eq!(
            Position::parse("12@2:3+1/2"),
            Ok(Position::At {
                bar: 12,
                pass: Some(2),
                beat: Some((3, t(1, 2)))
            })
        );
        for bad in [
            "", "x", "1:", ":1", "1:0", "1@0", "1:1+1", "1:1+0/2", "1:1+2/2", "1.5", "-1", "1 ",
        ] {
            assert!(Position::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn positions_name_times() {
        let length = t(19, 8);
        let at = |s: &str| Position::parse(s).expect("parses").times(&bars(), length);
        assert_eq!(at("0"), Ok(vec![Time::ZERO]));
        assert_eq!(at("1"), Ok(vec![t(1, 8)]));
        assert_eq!(at("1:4"), Ok(vec![t(4, 8)]));
        assert_eq!(at("1:2+1/2"), Ok(vec![t(5, 16)]));
        assert_eq!(at("2"), Ok(vec![t(7, 8), t(13, 8)]));
        assert_eq!(at("2@2:6"), Ok(vec![t(18, 8)]));
        assert_eq!(at("end"), Ok(vec![length]));
        assert!(at("3").is_err_and(|e| e.contains("no bar 3")));
        assert!(at("2@3").is_err_and(|e| e.contains("no pass 3")));
        assert!(at("1:7").is_err_and(|e| e.contains("past it")));
        // The pickup is one beat long.
        assert!(at("0:2").is_err());
        let one = |s: &str| Position::parse(s).expect("parses").time(&bars(), length);
        assert!(one("2").is_err_and(|e| e.contains("\"2@1\"")));
        assert_eq!(one("2@1"), Ok(t(7, 8)));
    }

    #[test]
    fn times_are_named_as_positions() {
        let length = t(19, 8);
        assert_eq!(name(t(1, 8), &bars(), length), "1:1");
        assert_eq!(name(t(5, 16), &bars(), length), "1:2+1/2");
        assert_eq!(name(t(13, 8), &bars(), length), "2@2:1");
        assert_eq!(name(Time::ZERO, &bars(), length), "0:1");
        assert_eq!(name(length, &bars(), length), "end");
    }
}
