//! A number read off a spell's difficulty (the spell difficulty design §10): a line through
//! points `[[difficulty, value], ...]`, rising in difficulty, straight between them and rounded
//! down (as the skills' curves, `skills::Growth`), level before the first point and after the
//! last. The base mana (`data/spells.toml` `[mana] curve`), the study time (`data/study.toml`
//! `turns`), and the learning experience (`data/experience.toml` `[spell] xp`) are each one, so
//! an author tunes them by difficulty without touching code.

use serde::Deserialize;

/// A curve over the spell difficulty (module docs).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<(u8, i32)>")]
pub struct DifficultyCurve(Vec<(u8, i32)>);

impl TryFrom<Vec<(u8, i32)>> for DifficultyCurve {
    type Error = &'static str;

    /// At least two points, rising in difficulty.
    fn try_from(points: Vec<(u8, i32)>) -> Result<Self, Self::Error> {
        if points.len() < 2 {
            return Err("a difficulty curve needs at least two points");
        }
        if points.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err("a difficulty curve's difficulties must rise from point to point");
        }
        Ok(Self(points))
    }
}

impl DifficultyCurve {
    /// Its points, `(difficulty, value)`, as written.
    pub fn points(&self) -> &[(u8, i32)] {
        &self.0
    }

    /// What it gives at `difficulty`.
    pub fn at(&self, difficulty: u8) -> i32 {
        let points = &self.0;
        match points.iter().position(|&(d, _)| d > difficulty) {
            // Before the first point: its value.
            Some(0) => points[0].1,
            Some(i) => {
                let ((x0, y0), (x1, y1)) = (points[i - 1], points[i]);
                let (x0, y0, x1, y1) = (i64::from(x0), i64::from(y0), i64::from(x1), i64::from(y1));
                let y = y0 + ((y1 - y0) * (i64::from(difficulty) - x0)).div_euclid(x1 - x0);
                // Between two `i32`s, so within them.
                i32::try_from(y).unwrap_or_default()
            }
            None => points.last().map_or(0, |&(_, y)| y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_level_outside_its_points_and_straight_between_them() {
        let c = DifficultyCurve::try_from(vec![(8, 4), (12, 4), (78, 70)]).expect("valid");
        assert_eq!(
            [c.at(1), c.at(12), c.at(13), c.at(19), c.at(78), c.at(90)],
            [4, 4, 5, 11, 70, 70]
        );
    }

    #[test]
    fn a_curve_of_one_point_or_falling_difficulties_is_refused() {
        assert!(DifficultyCurve::try_from(vec![(8, 4)]).is_err());
        assert!(DifficultyCurve::try_from(vec![(8, 4), (8, 5)]).is_err());
    }
}
