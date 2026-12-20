//! The calendar's flavor (`assets/data/calendar.toml`): month names. The calendar's structure
//! (12 months of 30 days, 24-hour days) is fixed in [`crate::time`].

use crate::time::{GameTime, MONTHS_PER_YEAR};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CalendarFile {
    months: Vec<String>,
}

/// Month names, in calendar order.
#[derive(Clone, Debug, PartialEq, Eq)]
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

impl super::table::Rules for Calendar {
    const PATH: &'static str = "data/calendar.toml";
    type File = CalendarFile;

    fn resolve(parsed: CalendarFile, _: &super::Content) -> Result<Self, String> {
        if parsed.months.len() as u64 != MONTHS_PER_YEAR {
            return Err(format!(
                "expected {MONTHS_PER_YEAR} month names, found {}",
                parsed.months.len()
            ));
        }
        Ok(Self {
            months: parsed.months,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::content::table::Rules as _;
    use super::*;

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
