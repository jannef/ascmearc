//! The craftsperson's patron (`assets/data/rules/patron.toml`: Patron):
//! what a patron pays for a commission delivered
//! (`world/crafting/patron.rs`).

use serde::Deserialize;

/// The patron's rules that live in data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatronRules {
    /// Percent of the delivered item's worth paid (a maker's mark counted in the worth, its half
    /// again once).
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
    use super::PatronRules;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn the_patron_pays_the_worth() {
        assert_eq!(PatronRules { pays: 100 }.paid(160), 160);
        assert_eq!(PatronRules { pays: 50 }.paid(160), 80);
    }

    #[test]
    fn a_patron_who_pays_nothing_is_refused() {
        refused_rules::<PatronRules>(&[("pays = 100", "pays = 0", "`pays` must be above 0")]);
    }
}
