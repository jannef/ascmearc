//! Allies (`assets/data/allies.toml`): the constants of the ally core. An ally is a creature on the
//! player's side; the
//! rules live in `world/allies/ally.rs`.

use serde::Deserialize;

/// The numbers of the ally core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllyRules {
    /// A following ally stays within this many cells of its master.
    pub heel: i32,
    /// Farther than this from its master, a following ally breaks off a fight and heels.
    pub leash: i32,
    /// Allies within this many cells (Chebyshev) of the player come along to another level.
    pub comes_along: i32,
    /// A holding ally fights only what comes within this many cells of its post.
    pub stay_reach: i32,
    /// A set-on ally fights what is within this many cells of the cell it was sent to.
    pub hunt_reach: i32,
    /// An order's loudness, where the player stands.
    pub order_noise: u16,
    /// The player's allies on one level, at most, whatever made them.
    pub most: u8,
    /// What an ally's kill pays its master, in percent of the master's own kill.
    pub ally_percent: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AllyFile {
    follow: Follow,
    stay: Reach,
    hunt: Reach,
    orders: Orders,
    allies: Most,
    xp: Xp,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Follow {
    heel: i32,
    leash: i32,
    comes_along: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reach {
    reach: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Orders {
    noise: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Most {
    most: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Xp {
    ally_percent: u8,
}

impl super::table::Rules for AllyRules {
    const PATH: &'static str = "data/allies.toml";
    type File = AllyFile;

    fn resolve(parsed: AllyFile, _: &super::Content) -> Result<Self, String> {
        Ok(AllyRules {
            heel: parsed.follow.heel,
            leash: parsed.follow.leash,
            comes_along: parsed.follow.comes_along,
            stay_reach: parsed.stay.reach,
            hunt_reach: parsed.hunt.reach,
            order_noise: parsed.orders.noise,
            most: parsed.allies.most,
            ally_percent: parsed.xp.ally_percent,
        })
    }
}
