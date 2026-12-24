//! Stealing (`assets/data/rules/steal.toml`): what becomes of a creature that
//! catches the player stealing from it.
//!
//! The rule itself lives in `world/skills/steal.rs`: who can steal (anyone trained in a skill with the
//! `steal` benefit, `data/skills/`), from whom (a creature next to them that is not hostile),
//! the contest (their Dexterity and Steal against its Willpower), and what is
//! taken. A creature that catches them joins the faction named here and turns on them; a
//! shopkeeper is outraged as a robbed one is (`data/shops.toml`'s `outraged`).

use super::{FactionDef, Ref};
use serde::Deserialize;

/// The rules of stealing that live in data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StealRules {
    /// The faction a creature that catches the player stealing joins (its `faction_override`):
    /// by custom one hostile to the player, so it turns on them.
    pub caught: Ref<FactionDef>,
    pub shop: ShopTheft,
}

/// How a shopkeeper with the player in sight notices a theft, and the thief carrying the goods
/// past them (`world/people/shoplift.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopTheft {
    display: i32,
    case: i32,
    keeper: i32,
    step: i32,
    /// How hard the lock of a glass case is to pick.
    pub lock: i32,
}

/// What a keeper may catch the player at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theft {
    /// Taking a good off the floor.
    Display,
    /// Taking one out of a glass case.
    Case,
    /// Reaching into the keeper's pack.
    Keeper,
    /// A step in the shop with its stolen goods.
    Step,
}

impl ShopTheft {
    /// What the keeper's roll must reach to notice `theft` by a thief as hard to notice as
    /// `hidden` (noticing's base and passive) whose Steal skill gives `hand`; it counts for
    /// taking a thing, not for walking out with it.
    pub fn needed(self, theft: Theft, hidden: i32, hand: i32) -> i32 {
        hidden
            + match theft {
                Theft::Display => self.display + hand,
                Theft::Case => self.case + hand,
                Theft::Keeper => self.keeper + hand,
                Theft::Step => self.step,
            }
    }
}

super::table::rules!(StealRules, "data/rules/steal.toml");

#[cfg(test)]
mod tests {
    use super::StealRules;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn an_unknown_faction_is_refused() {
        let unknown = "unknown faction `nobody`";
        refused_rules::<StealRules>(&[("\"outraged\"", "\"nobody\"", unknown)]);
    }
}
