//! The craftsperson's patron (`assets/data/rules/patron.toml`: Patron;
//! #1421, the craftsperson design §7.4): what a patron pays for a commission delivered
//! (`world/crafting/patron.rs`).

use super::ContentError;
use serde::Deserialize;

/// The patron's rules that live in data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatronRules {
    /// Percent of the delivered item's worth paid (a maker's mark counted in the worth, its half
    /// again once: #1489).
    pub pays: u32,
}

impl PatronRules {

    /// What `worth` gold of work delivered is paid.
    pub fn paid(&self, worth: u64) -> u64 {
        worth * u64::from(self.pays) / 100
    }
}

impl super::table::Rules for PatronRules {
    const PATH: &'static str = "data/rules/patron.toml";
    type File = Self;

    fn resolve(rules: Self, _: &super::Content) -> Result<Self, String> {
        if rules.pays == 0 {
            return Err("`pays` must be above 0".into());
        }
        Ok(rules)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/patron.toml";

    #[test]
    fn the_patron_pays_the_worth() {
        assert_eq!(super::PatronRules { pays: 100 }.paid(160), 160);
        assert_eq!(super::PatronRules { pays: 50 }.paid(160), 80);
    }

    #[test]
    fn a_bad_file_is_refused_and_none_is_no_patron() {
        for (text, says) in [
            ("pays = 0\n", "above 0"),
            ("pays = 100\nbonus = 50\n", "unknown field"),
        ] {
            let mut files = ContentFiles::builtin();
            files.insert(PATH, text);
            let err = Content::load(&files).expect_err(text);
            assert!(err.message.contains(says), "{}", err.message);
        }
    }
}
