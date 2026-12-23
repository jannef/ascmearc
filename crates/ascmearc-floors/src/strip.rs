//! A drawing that comes in more than one size: a run of its rows or columns, the strip, is
//! repeated, and all else stays as it is drawn.

use alloc::vec;
use alloc::vec::Vec;

/// The rows or columns `from` to `to` of a drawing, both included and counted from 0, which may
/// stand up to `most` times one after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Strip {
    pub from: usize,
    pub to: usize,
    pub most: usize,
}

impl Strip {
    /// Whether it lies inside the outer wall of a drawing `size` across, and repeats at all.
    pub fn fits(&self, size: usize) -> bool {
        1 <= self.from && self.from <= self.to && self.to + 1 < size && self.most > 1
    }

    /// `line` with the strip in it `times` over. The strip lies in it ([`Strip::fits`]).
    pub fn repeat<T: Clone>(&self, line: &[T], times: usize) -> Vec<T> {
        let strip = &line[self.from..=self.to];
        [
            &line[..self.from],
            &vec![strip; times].concat(),
            &line[self.to + 1..],
        ]
        .concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_strip_repeats() {
        let strip = |from, to| Strip { from, to, most: 3 };
        let line = [0, 1, 2, 3, 4];
        assert_eq!(strip(2, 3).repeat(&line, 1), line);
        assert_eq!(strip(2, 3).repeat(&line, 3), [0, 1, 2, 3, 2, 3, 2, 3, 4]);
        let fits = [(1, 3), (0, 1), (3, 4), (3, 2)].map(|(from, to)| strip(from, to).fits(5));
        assert_eq!(fits, [true, false, false, false], "never the outer wall");
    }
}
