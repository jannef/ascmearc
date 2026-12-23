//! Involuntary rage (`assets/data/rules/rage.toml`; the rage design §4): the numbers of
//! the big hit and the Willpower check against it. The rule itself lives in
//! `world/classes/rage.rs` (`World::rage_provoked`).

use serde::Deserialize;

/// The numbers of involuntary rage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RageRules {
    /// A harm by another that takes at least 1/`big_share` of one's maximum hit points is a big
    /// hit.
    pub big_share: i32,
    /// What the Willpower check (2d12 + the modifier) must reach to keep from raging.
    pub difficulty: i32,
}

impl RageRules {
    /// Whether losing `damage` of `max` hit points is a big hit: at least 1/`big_share` of it.
    pub fn big(&self, damage: i32, max: i32) -> bool {
        i64::from(damage) * i64::from(self.big_share) >= i64::from(max)
    }
}

impl super::table::Rules for RageRules {
    const PATH: &'static str = "data/rules/rage.toml";
    type File = Self;

    fn resolve(parsed: Self, _: &super::Content) -> Result<Self, String> {
        if parsed.big_share < 1 {
            return Err("`big_share` must be at least 1".to_string());
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::RageRules;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn a_share_below_one_is_refused() {
        let share = "`big_share` must be at least 1";
        refused_rules::<RageRules>(&[("big_share = 3", "big_share = 0", share)]);
    }
}
