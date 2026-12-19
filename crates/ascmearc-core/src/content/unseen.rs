//! The unseen (docs/design/monster-dread.md §5.10, §5.11; docs/dev/creatures.md "The unseen"):
//! how a creature type keeps out of the player's sight. `shadowy` (unseen in the dark) and
//! `invisible` (never seen: the invisible stalker) are traits; `[creature.fades]` is a fading
//! it gives itself on a cooldown (the duergar, the imp, the quasit, the will-o'-wisp). The
//! rules are `world/creatures/unseen.rs`.
//!
//! The fading's cooldown is a status (as every ability limit is, `ability.rs`):
//! [`SPENT`], given `ceil(cooldown / eases)` degrees, as a breath's (`breath.rs`). What it
//! gives is [`STATUS`], the Invisible status, which grants `invisible`.

use crate::content::Trait;
use super::{Content, Trait};
use super::status::StatusId;
use serde::Deserialize;

/// The status a fading gives (`data/status/`): Invisible.
pub const STATUS: &str = "invisible";
/// The cooldown status a fading gives (`data/status/`).
pub const SPENT: &str = "invisibility";

/// `[creature.fades]` (`data/creatures/README.toml` has the fields).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FadeSpec {
    pub cooldown: u32,
}

/// A fading from sight on a cooldown, resolved: a creature type's `[creature.fades]`, or the
/// duergar's racial Invisibility (the `fade` talent effect, `talent/stealth.rs`): one rule for
/// both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fading {
    /// Seconds before it fades again, from the fading.
    pub cooldown: u32,
    /// The Invisible status it gives itself.
    pub status: StatusId,
    /// The cooldown status, and the degrees of it a fading gives.
    pub spent: StatusId,
    pub degrees: u16,
}

/// A fading with a cooldown of `cooldown` seconds, resolved against `content` (its statuses
/// already loaded): the [`STATUS`] it gives, and `ceil(cooldown / eases)` degrees of [`SPENT`].
pub(crate) fn fading(content: &Content, cooldown: u32) -> Result<Fading, String> {
    let status = (content.status_id(STATUS))
        .filter(|&s| content.status(s).grants.has(Trait::Invisible))
        .ok_or_else(|| format!("fades: needs the `{STATUS}` status, which grants `invisible`"))?;
    let spent = (content.status_id(SPENT))
        .ok_or_else(|| format!("fades: needs the `{SPENT}` status in data/status/"))?;
    let spent_def = content.status(spent);
    let eases = (spent_def.eases)
        .filter(|_| spent_def.tick.is_none())
        .ok_or_else(|| format!("fades: the `{SPENT}` status must ease and never tick"))?;
    let degrees = (u16::try_from(cooldown.div_ceil(eases)).ok())
        .filter(|&d| d <= spent_def.max)
        .ok_or_else(|| {
            format!("fades: a cooldown of {cooldown} s is more than the `{SPENT}` status lasts")
        })?;
    Ok(Fading {
        cooldown,
        status,
        spent,
        degrees,
    })
}
