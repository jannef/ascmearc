//! Shops restocking as the player gains levels (`assets/data/rules/restock.toml`; the
//! rules in play are `world/people/restock.rs`): how many stacks of goods go and come at each
//! level gained, and the item level the new goods are made at.
//!
//! The quality is counted in hundredths of an item level ([`RestockRules::item_level`]): 100 (item
//! level 1), plus `per_level` for each level the player has beyond the first, plus `danger`
//! percent of the level's own item level (its danger) for a shop in no town, plus the town's
//! bonus (its `[town.restock]`, `content/town.rs`), of which the player's stake with the
//! business partner gives `invest.step` for each `invest.per` gold, at most `invest.most`.

use super::affix::MAX_ITEM_LEVEL;
use serde::Deserialize;

/// What restocking is, from data.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestockRules {
    /// How many stacks of goods go at each level gained, least and most.
    pub gone: (u8, u8),
    /// How many new stacks come, least and most (as many as the free floor holds).
    pub come: (u8, u8),
    /// Hundredths of an item level for each player level beyond the first.
    pub per_level: u32,
    /// Percent of the level's item level that a shop in no town adds.
    pub danger: u32,
    /// The player's stake: `step` hundredths for each `per` gold, at most `most`.
    pub invest: InvestScale,
}

/// How the player's stake raises a town's restocking ([`RestockRules::invest`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvestScale {
    pub per: u32,
    pub step: u32,
    pub most: u32,
}

impl RestockRules {
    /// The bonus a stake of `gold` gives, in hundredths of an item level.
    pub fn invest_bonus(&self, gold: u32) -> u32 {
        let InvestScale { per, step, most } = self.invest;
        (gold / per).saturating_mul(step).min(most)
    }

    /// The item level goods are made at for a player of level `player` on a level of item level
    /// `danger` (0 in a town), with the town's `bonus` in hundredths: see the module docs.
    pub fn item_level(&self, player: u8, danger: u8, bonus: u32) -> u8 {
        let hundredths = 100
            + self.per_level * u32::from(player.saturating_sub(1))
            + self.danger * u32::from(danger)
            + bonus;
        u8::try_from(hundredths / 100)
            .unwrap_or(MAX_ITEM_LEVEL)
            .clamp(1, MAX_ITEM_LEVEL)
    }
}

impl super::table::Rules for RestockRules {
    const PATH: &'static str = "data/rules/restock.toml";
    type File = Self;

    fn resolve(parsed: Self, _: &super::Content) -> Result<Self, String> {
        if parsed.gone.0 > parsed.gone.1 || parsed.come.0 > parsed.come.1 {
            return Err("`gone` and `come` are [least, most]".to_string());
        }
        if parsed.invest.per == 0 {
            return Err("`invest.per` must be above 0".to_string());
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::RestockRules;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn the_quality_climbs_with_the_player_the_danger_and_the_bonus() {
        let rules = RestockRules {
            per_level: 60,
            danger: 50,
            ..crate::test_support::builtin().restock().clone()
        };
        assert_eq!(rules.item_level(1, 0, 0), 1);
        assert_eq!(
            rules.item_level(2, 0, 0),
            1,
            "a share of a level is dropped"
        );
        assert_eq!(rules.item_level(21, 0, 0), 13);
        assert_eq!(rules.item_level(21, 10, 0), 18);
        assert_eq!(rules.item_level(21, 10, 200), 20);
        assert_eq!(
            rules.item_level(255, 255, 0),
            crate::content::MAX_ITEM_LEVEL
        );
    }

    #[test]
    fn a_stake_raises_it_by_steps_up_to_a_cap() {
        let content = crate::test_support::builtin();
        let rules = content.restock();
        assert_eq!(rules.invest_bonus(0), 0);
        assert_eq!(rules.invest_bonus(rules.invest.per - 1), 0);
        assert_eq!(rules.invest_bonus(rules.invest.per), rules.invest.step);
        assert_eq!(rules.invest_bonus(u32::MAX), rules.invest.most);
    }

    #[test]
    fn bad_ranges_are_refused() {
        refused_rules::<RestockRules>(&[
            (
                "gone = [",
                "gone = [99, 1] # [",
                "`gone` and `come` are [least",
            ),
            (
                "come = [",
                "come = [99, 1] # [",
                "`gone` and `come` are [least",
            ),
            ("per = 1000", "per = 0", "`invest.per`"),
        ]);
    }
}
