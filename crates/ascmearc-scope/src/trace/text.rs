//! How a trace reads.

use super::{Row, Trace};
use crate::ui::clock;
use std::fmt::{Display, Formatter, Result};

impl Display for Row {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{:<10} {}", self.stage, self.says)?;
        if let Some(ends) = self.made {
            write!(f, " | {}", range(ends))?;
        }
        let more = |ends: &[f64; 2]| self.made.is_none_or(|made| range(made) != range(*ends));
        if let Some(ends) = self.heard.filter(more) {
            write!(f, " | listened to {}", range(ends))?;
        }
        Ok(())
    }
}

impl Display for Trace {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        writeln!(f, "{}", self.title)?;
        for source in &self.sources {
            writeln!(f, "\n{}", source.title)?;
            for row in &source.rows {
                writeln!(f, "  {row}")?;
            }
        }
        Ok(())
    }
}

pub fn range([from, to]: [f64; 2]) -> String {
    format!("{}–{}", clock(from, 3), clock(to, 3))
}

/// `least to most`, or the one that both are.
pub fn between(all: impl Iterator<Item = f32>, places: usize) -> String {
    let start = [f32::INFINITY, f32::NEG_INFINITY];
    let [least, most] = all.fold(start, |[least, most], x| [least.min(x), most.max(x)]);
    // No "-0.0".
    let [a, b] = [least, most].map(|x| format!("{:.places$}", x + 0.0));
    match a == b {
        true => a,
        false => format!("{a} to {b}"),
    }
}

pub fn key_name(key: f64) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let whole = key.round() as i64;
    let name = NAMES[whole.rem_euclid(12) as usize];
    format!("{name}{}", whole.div_euclid(12) - 1)
}
