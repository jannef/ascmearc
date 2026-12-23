//! Fire on the ground (`assets/data/rules/fire.toml`; docs/dev/world.md): the numbers every
//! burning cell shares. How long each terrain burns and how fast it spreads are its own, in its
//! `burn` table ([`super::Burn`]); the rule itself lives in `world/levels/fire.rs`.

use super::{DamageTypeDef, Ref};
use crate::dice::Dice;
use serde::Deserialize;

/// The rules of burning terrain that live in data.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireRules {
    /// The damage type that sets terrain alight, and that a burning cell does (fire).
    pub damage_type: Ref<DamageTypeDef>,
    /// The harm a burning cell does whoever starts a turn in it or steps into it.
    pub harm: Dice,
    /// What a burning cell adds to a creature's path through it, in steps' worth: it goes
    /// round where it can.
    pub avoid: u32,
    /// Presentation: the char a burnt-out cell leaves on each open cell beside it, before the
    /// jitter ([`crate::scorch::burn_out`]).
    pub soot: u32,
    /// Presentation: the char a feature burnt away to its ground leaves on its own cell.
    pub burnt: u32,
}

impl super::table::Rules for FireRules {
    const PATH: &'static str = "data/rules/fire.toml";
    type File = Self;

    fn resolve(f: Self, _: &super::Content) -> Result<Self, String> {
        if f.harm.min() < 0 {
            return Err("`harm` must never roll below 0".into());
        }
        let cap = u32::from(crate::blood::CAP);
        for (key, value) in [("soot", f.soot), ("burnt", f.burnt)] {
            if !(1..=cap).contains(&value) {
                return Err(format!("`{key}` must be from 1 to {cap}, not {value}"));
            }
        }
        Ok(f)
    }
}
