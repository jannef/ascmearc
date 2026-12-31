//! The calendar's flavor (`assets/data/calendar.toml`): month names. The calendar's structure
//! (12 months of 30 days, 24-hour days) is fixed in [`crate::time`].

use crate::time::{DAY, GameTime, MONTH, MONTHS_PER_YEAR, YEAR, parse_time_of_day};
use serde::Deserialize;

/// Month names, in calendar order.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calendar {
    months: Vec<String>,
}

impl Calendar {
    /// The name of the month `time` falls in.
    pub fn month_name(&self, time: GameTime) -> &str {
        &self.months[time.month_index()]
    }

    /// The name of month `month` (1 to 12; others are clamped into that range).
    pub fn month(&self, month: u32) -> &str {
        let index = (month.clamp(1, MONTHS_PER_YEAR as u32) - 1) as usize;
        &self.months[index]
    }

    /// The number (1 to 12) of the month named `name`, if one is.
    pub fn month_number(&self, name: &str) -> Option<u32> {
        let index = self.months.iter().position(|m| m == name)?;
        u32::try_from(index + 1).ok()
    }

    /// Day and month, e.g. `12 Rainmoon`.
    pub fn date(&self, time: GameTime) -> String {
        format!("{} {}", time.day(), self.month_name(time))
    }

    /// Day, month, and year, e.g. `12 Rainmoon, Year 1`.
    pub fn full_date(&self, time: GameTime) -> String {
        format!("{}, Year {}", self.date(time), time.year())
    }
}

/// A stretch of the calendar year, of every year: seconds into it, `from` until `until`
/// (exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dates {
    from: u64,
    until: u64,
}

impl Dates {
    /// The stretch content writes as two dates ([`moment_of`]), the first before the second.
    pub(super) fn read(from: &str, until: &str, calendar: &Calendar) -> Result<Self, String> {
        let (from, until) = (moment_of(from, calendar)?, moment_of(until, calendar)?);
        if from >= until {
            return Err("`from` must come before `until`, in one year".into());
        }
        Ok(Self { from, until })
    }

    pub fn hold(self, time: GameTime) -> bool {
        (self.from..self.until).contains(&(time.seconds() % YEAR))
    }

    pub(super) fn meet(self, other: Self) -> bool {
        self.from < other.until && other.from < self.until
    }
}

/// `Darkening 9` or `Darkening 9 06:00` as seconds into the year, by `calendar`'s month names.
fn moment_of(text: &str, calendar: &Calendar) -> Result<u64, String> {
    let bad = || format!("`{text}` is not a date (a month, a day 1-30, and an optional hh:mm)");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let of_day = match words.last() {
        Some(w) if w.contains(':') => parse_time_of_day(words.pop().unwrap_or_default())?,
        _ => 0,
    };
    let day: u64 = words.pop().and_then(|d| d.parse().ok()).ok_or_else(bad)?;
    let month = calendar.month_number(&words.join(" ")).ok_or_else(bad)?;
    if !(1..=MONTH / DAY).contains(&day) {
        return Err(bad());
    }
    Ok(u64::from(month - 1) * MONTH + (day - 1) * DAY + of_day)
}

impl super::table::Rules for Calendar {
    const PATH: &'static str = "data/calendar.toml";
    type File = Self;

    fn resolve(parsed: Self, _: &super::Content) -> Result<Self, String> {
        if parsed.months.len() as u64 != MONTHS_PER_YEAR {
            return Err(format!(
                "expected {MONTHS_PER_YEAR} month names, found {}",
                parsed.months.len()
            ));
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::Rules as _;

    #[test]
    fn names_months_and_validates_the_file() {
        let t = GameTime::from_calendar(1, 4, 12, 14, 32).expect("valid");
        let names: Vec<String> = (1..=12).map(|m| format!("\"M{m}\"")).collect();
        let text = format!("months = [{}]", names.join(", "));
        let calendar = Calendar::read(&text, &Default::default()).expect("valid");
        assert_eq!(calendar.month_name(t), "M4");
        assert_eq!((calendar.month(1), calendar.month(12)), ("M1", "M12"));
        assert_eq!((calendar.month(0), calendar.month(13)), ("M1", "M12"));
        assert_eq!(calendar.month_number("M4"), Some(4));
        assert_eq!(calendar.month_number("M13"), None);
        assert!(Calendar::read("months = [\"A\"]", &Default::default()).is_err());
    }
}
