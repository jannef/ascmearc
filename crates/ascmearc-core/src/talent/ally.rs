//! The ally talents (#1495): what a talent does for the holder's allies:
//! Beast-bond's edge, the share of an ally's kill, the summon draw's bias, and Sic 'em. [`AllyEffect`] is the data (a talent's
//! `[[effect]]` of one of [`AllyEffect::KINDS`]), [`AllyMods`] the sum every rule reads
//! (`TalentMods::ally`). A new effect of the area is a variant here, its field and its arm in
//! [`AllyMods::add`] here, its wiki text in `xtask/src/wiki/talents/ally.rs`, and its one read.

use crate::content::{Content, StatusId};
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AllyEffect {
    /// What the holder's allies get (Beast-bond): to-hit on their attacks
    /// and Protection, read through their master (`world/allies/ally.rs`).
    AllyMod {
        #[serde(default)]
        to_hit: i32,
        #[serde(default)]
        protection: i32,
    },
    /// What an ally's kill pays the holder, in percent of their own kill (Beast-bond, Wild
    /// kinship; #2793): the highest held, never below `[xp] ally_percent` (`World::ally_share`).
    AllyShare { percent: u8 },
    /// The summon draw's bias (the owner's Q9 of #828): a creature of a summon spell's pool that
    /// carries `tag` is `weight` times as likely to come (0: it never comes while another may).
    SummonBias { tag: String, weight: u32 },
    /// The active Sic 'em (`world/allies/sic.rs`): the companion is set on a creature the player
    /// sees within `range`, and suffers `blows` degrees of `status`, one that makes its hits
    /// criticals (`auto_critical`; what it costs is the talent's `resource`).
    Sic {
        status: String,
        blows: u16,
        range: i32,
    },
}

impl AllyEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`AllyEffect`]).
    pub const KINDS: [&'static str; 4] = ["ally_mod", "ally_share", "sic", "summon_bias"];
}

/// What a talent gives the holder's allies: read where an ally strikes and
/// is struck (`world/allies/ally.rs`), through its master's mods.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllyMods {
    /// Added to every ally's attacks.
    pub to_hit: i32,
    /// Added to every ally's Protection.
    pub protection: i32,
    /// What an ally's kill pays, in percent of the holder's own kill, if a talent says (the
    /// highest held).
    pub share: Option<u8>,
    /// The summon draw's bias: a pool creature carrying the tag weighs this many times as much
    /// (`world/magic/summon_spell.rs`), in the order taken.
    pub summon_bias: Vec<(String, u32)>,
    /// The active Sic 'em, if it has it (`world/allies/sic.rs`).
    pub sic: Option<Sic>,
}

impl AllyMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: AllyEffect) {
        match effect {
            AllyEffect::AllyMod { to_hit, protection } => {
                self.to_hit += to_hit;
                self.protection += protection;
            }
            AllyEffect::AllyShare { percent } => {
                self.share = Some(self.share.map_or(percent, |p| p.max(percent)));
            }
            AllyEffect::SummonBias { tag, weight } => self.summon_bias.push((tag, weight)),
            AllyEffect::Sic {
                status,
                blows,
                range,
            } => {
                if let Some(status) = content.status_id(&status) {
                    self.sic = Some(Sic {
                        status,
                        blows,
                        range,
                    });
                }
            }
        }
    }
}

/// The active Sic 'em (`world/allies/sic.rs`): the companion is set on a
/// creature the player sees within `range`, suffering `blows` degrees of `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sic {
    pub status: StatusId,
    pub blows: u16,
    pub range: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ally_mod` has no summon fields: one in the data is refused at load (#3020).
    #[test]
    fn ally_mod_refuses_a_summon_field() {
        let loaded = toml::from_str::<AllyEffect>("kind = \"ally_mod\"\nmost = 1");
        assert!(loaded.is_err(), "loaded: {loaded:?}");
    }
}
