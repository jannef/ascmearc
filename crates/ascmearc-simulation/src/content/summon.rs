//! A creature type's summoning: `[creature.summon]`, the enemy-only
//! ability to call forth creatures of its side. The rules are `world/creatures/summon.rs`.
//!
//! The pool ([`Summon::pool`]) is a list of creature ids (`creatures`; one with its templates too,
//! `wolf+skeleton`), or every type a tag draws where the run is ([`Content::drawn_by`]) within a
//! level window (`tag`, `levels`), uniques and the summoner itself left out, or both, each as
//! likely. A list may name the summoner's own type: a breeder, whose `most` is the cap. `mana` may
//! be left out, for a summoning that costs none (its cooldown is limit enough). It is checked once
//! every creature type is known ([`resolve`]): a shared summoner may call only shared types, a
//! campaign's its own and shared ones. The cooldown is a status (as every ability limit is,
//! `ability.rs`): [`STATUS`], given `ceil(cooldown / eases)` degrees.

use super::campaign::ours;
use super::creature::CreatureDef;
use super::status::StatusId;
use super::table::Ref;
use super::{Content, CreatureId, FactionId};
use crate::dice::Dice;
use serde::Deserialize;

/// The cooldown status a summoning gives (`data/status/`).
pub const STATUS: &str = "summoning";

/// A summoning as written: `[creature.summon]` (`data/creatures/README.toml` has the fields).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SummonSpec {
    /// Ids, for the templated types have none yet as the creature files are read.
    #[serde(default)]
    pub creatures: Vec<String>,
    pub tag: Option<String>,
    pub levels: Option<[u8; 2]>,
    pub count: Dice,
    pub cooldown: u32,
    pub mana: Option<i32>,
    pub range: Option<i32>,
    pub spread: Option<i32>,
    pub most: Option<u8>,
    #[serde(default = "summons")]
    pub verb: String,
    /// The faction the summoned fight for; none: the summoner's.
    pub faction: Option<Ref<super::FactionDef>>,
}

fn summons() -> String {
    "summons".into()
}

/// A creature type's summoning, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summon {
    /// The types it names, each as likely (one may stand twice, and is then twice as likely).
    creatures: Vec<CreatureId>,
    /// The tag it calls besides, and the lowest and highest level of what comes by it.
    tag: Option<(String, [u8; 2])>,
    /// How many come at once (at least 1).
    pub count: Dice,
    /// Seconds before it summons again.
    pub cooldown: u32,
    /// The cooldown status, and the degrees of it a summoning gives.
    pub status: StatusId,
    pub degrees: u16,
    /// What a summoning costs in mana (0: none, and the summoner needs none).
    pub mana: i32,
    /// It summons only at a hostile it sees within this many cells.
    pub range: i32,
    /// How far from it the summoned appear (Chebyshev).
    pub spread: i32,
    /// How many of its summoned may live at once.
    pub most: u8,
    /// What it does, in the message: "calls forth".
    pub verb: String,
    /// The faction the summoned come in (a gate's fiends `loosed`) while the summoner is
    /// of its type's faction; `None`, or a summoner set on another side: the summoner's.
    pub faction: Option<FactionId>,
}

/// Whether summoner `def`'s file may name `other`: shared types, and its own campaign's.
fn may_call(def: &CreatureDef, other: &CreatureDef) -> bool {
    ours(other.campaign.as_deref(), def.campaign.as_deref())
}

impl Summon {
    /// What may come to its summoner, of type `def`, in a run of campaign `campaign`.
    pub fn pool(
        &self,
        content: &Content,
        def: &CreatureDef,
        campaign: Option<&str>,
    ) -> Vec<CreatureId> {
        let tagged = self.tag.iter().flat_map(|(tag, [lo, hi])| {
            content.drawn_by(tag, campaign).filter(move |&c| {
                let other = content.creature(c);
                let fits = !other.unique && (*lo..=*hi).contains(&other.level);
                fits && other.id != def.id && may_call(def, other)
            })
        });
        tagged.chain(self.creatures.iter().copied()).collect()
    }
}

impl SummonSpec {
    /// Checks the pool's form before the other creature types are known: `creatures`, `tag`, or
    /// both, and `levels` with `tag` only.
    pub(super) fn check(&self) -> Result<(), String> {
        match (&self.tag, self.levels) {
            (None, None) if self.creatures.is_empty() => {
                Err("summon: needs `creatures` or `tag`".into())
            }
            (Some(_), None) => Err("summon: `tag` needs `levels = [lowest, highest]`".into()),
            (None, Some(_)) => Err("summon: `levels` goes with `tag`".into()),
            _ => Ok(()),
        }
    }
}

/// Resolves creature type `def`'s summoning `spec` against every creature type: its pool and its
/// cooldown status's degrees.
pub(super) fn resolve(
    content: &Content,
    def: &CreatureDef,
    spec: &SummonSpec,
) -> Result<Summon, String> {
    let mut creatures: Vec<CreatureId> = Vec::new();
    for name in &spec.creatures {
        let c = (content.creature_id(name))
            .ok_or_else(|| format!("summon: unknown creature `{name}`"))?;
        let other = content.creature(c);
        if !may_call(def, other) {
            return Err(format!(
                "summon: creature `{name}` is campaign `{}`'s",
                other.campaign.as_deref().unwrap_or_default()
            ));
        }
        // Its own type is a breeder's (G5c); never the player.
        if name == "player" {
            return Err(format!("summon: `{name}` cannot be summoned"));
        }
        creatures.push(c);
    }
    let faction = spec.faction.map(Ref::id);
    let mana = spec.mana.unwrap_or(0);
    let status = (content.status_id(STATUS))
        .ok_or_else(|| format!("summon: needs the `{STATUS}` status in data/status/"))?;
    let status_def = content.status(status);
    let eases = (status_def.eases)
        .filter(|_| status_def.tick.is_none())
        .ok_or_else(|| format!("summon: the `{STATUS}` status must ease and never tick"))?;
    let degrees = spec.cooldown.div_ceil(eases);
    let degrees = (u16::try_from(degrees).ok())
        .filter(|&d| d <= status_def.max)
        .ok_or_else(|| {
            format!(
                "summon: a cooldown of {} s is more than the `{STATUS}` status lasts",
                spec.cooldown
            )
        })?;
    let summon = Summon {
        creatures,
        tag: spec.tag.clone().zip(spec.levels),
        count: spec.count,
        cooldown: spec.cooldown,
        status,
        degrees,
        mana,
        range: spec.range.unwrap_or(8),
        spread: spec.spread.unwrap_or(2),
        most: spec.most.unwrap_or(6),
        verb: spec.verb.clone(),
        faction,
    };
    if summon
        .pool(content, def, def.campaign.as_deref())
        .is_empty()
    {
        return Err("summon: no creature fits the pool".into());
    }
    Ok(summon)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(text: &str) -> Result<(), String> {
        let spec: SummonSpec = super::super::table::tests::in_builtin(|| toml::from_str(text))
            .map_err(|e| e.to_string())?;
        spec.check()
    }

    #[test]
    fn a_pool_of_ids_a_tag_with_levels_or_both() {
        assert!(spec("creatures = [\"imp\"]\ncount = \"1d3\"\ncooldown = 30\nmana = 8").is_ok());
        assert!(
            spec("tag = \"devil\"\nlevels = [5, 20]\ncount = \"2\"\ncooldown = 30\nmana = 8")
                .is_ok()
        );
        let both =
            "creatures = [\"imp\"]\ntag = \"devil\"\nlevels = [1, 2]\ncount = \"1\"\ncooldown = 30";
        assert!(spec(both).is_ok());
    }

    #[test]
    fn refusals() {
        for (text, says) in [
            (
                "count = \"1d3\"\ncooldown = 30\nmana = 8",
                "`creatures` or `tag`",
            ),
            (
                "tag = \"devil\"\ncount = \"1d3\"\ncooldown = 30\nmana = 8",
                "needs `levels",
            ),
            (
                "creatures = [\"imp\"]\nlevels = [1, 2]\ncount = \"1d3\"\ncooldown = 30\nmana = 8",
                "goes with `tag`",
            ),
        ] {
            let err = spec(text).expect_err(text);
            assert!(err.contains(says), "{text}: {err}");
        }
    }
}
