//! The familiar's data (`assets/data/familiars.toml`; `docs/dev/familiar.md`): the familiar
//! spells' tiers and the beasts each calls, the hex its touch lays, the names, and how each kind
//! arrives. The rules live in `world/allies/familiar.rs` and `world/magic/familiar_spell.rs`; the
//! kept beasts' growth is `companions.toml`'s, the ally core's constants `allies.toml`. The file
//! is optional: without it no familiar can be made, and nothing here is read.

use super::race_beasts;
use super::{Content, ContentError, CreatureId, SpellId, SpellPurpose};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The numbers of the familiar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamiliarRules {
    /// The familiar spells' tiers, tier 1 first (`[[tier]]`).
    pub tiers: Vec<FamiliarTier>,
    /// The hex spell whose status a familiar's blow lays (`kind = "hex"`, with a status).
    pub touch: SpellId,
    /// How far its nose reaches for a master with Familiar's senses, at the least.
    pub nose: i32,
    /// The grades each rung of its spell lifts a familiar above its master's (`rung_grade`), for
    /// the first `graded_rungs` rungs ([`FamiliarRules::lift`]).
    pub rung_grade: u8,
    pub graded_rungs: u8,
    /// What a familiar may be called.
    pub names: Vec<String>,
    /// How each kind arrives ("winds about your ankles"), by creature.
    pub arrives: Vec<(CreatureId, String)>,
}

/// What a familiar spell of one tier calls (`[[tier]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamiliarTier {
    /// The beasts by race, by race id, in the races' order.
    pub by_race: Vec<(String, Vec<CreatureId>)>,
}

impl FamiliarTier {
    /// The beasts a caster of race `race` may call, if the tier has a list for it.
    pub fn list_of(&self, race: &str) -> Option<&[CreatureId]> {
        (self.by_race.iter())
            .find(|(r, _)| r == race)
            .map(|(_, list)| list.as_slice())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    names: Vec<String>,
    touch: String,
    nose: i32,
    rung_grade: u8,
    graded_rungs: u8,
    #[serde(default)]
    tier: Vec<TierSpec>,
    arrives: BTreeMap<String, String>,
}

/// A `[[tier]]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TierSpec {
    by_race: BTreeMap<String, Vec<String>>,
}

impl FamiliarRules {
    /// Tier `tier` (from 1), if the file has it.
    pub fn tier(&self, tier: u8) -> Option<&FamiliarTier> {
        self.tiers.get(usize::from(tier).checked_sub(1)?)
    }

    /// The grades a familiar called at its spell's rung `rung` stands above the grade its
    /// master's level gives: `rung_grade` for each rung up to `graded_rungs`.
    pub fn lift(&self, rung: usize) -> u8 {
        let rungs = u8::try_from(rung).unwrap_or(u8::MAX).min(self.graded_rungs);
        rungs.saturating_mul(self.rung_grade)
    }

    /// Every beast a familiar spell may call, each once, tier by tier in file order.
    pub fn every_kind(&self) -> Vec<CreatureId> {
        let mut out: Vec<CreatureId> = Vec::new();
        let lists = self.tiers.iter().flat_map(|t| t.by_race.iter());
        for id in lists.flat_map(|(_, list)| list.iter()) {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        out
    }

    /// How a familiar of type `creature` arrives ("winds about your ankles").
    pub fn arrives(&self, creature: CreatureId) -> Option<&str> {
        (self.arrives.iter())
            .find(|(c, _)| *c == creature)
            .map(|(_, line)| line.as_str())
    }

    /// Parses `data/familiars.toml` once the creatures, the races, and the spells are known:
    /// each tier's lists as [`race_beasts::by_race`] checks them, every familiar spell's tier
    /// one of the file's, `touch` a hex spell that lays a status (the touch lays it), the names
    /// not empty (the draw indexes them), and the `arrives` lines naming known creatures.
    pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut tiers = Vec::new();
        for (at, tier) in file.tier.iter().enumerate() {
            let table = format!("tier.{}.by_race", at + 1);
            let by_race = race_beasts::by_race(path, &table, &tier.by_race, content)?;
            tiers.push(FamiliarTier { by_race });
        }
        if let Some(spell) = (content.spells().iter()).find(|s| {
            s.effect
                .familiar
                .is_some_and(|t| usize::from(t) > tiers.len())
        }) {
            return Err(err(format!(
                "spell `{}` calls a familiar of a tier the file has not",
                spell.id
            )));
        }
        let touch = (content.spell_id(&file.touch))
            .filter(|&s| {
                let spell = content.spell(s);
                spell.kind == SpellPurpose::Hex && spell.effect.status.is_some()
            })
            .ok_or_else(|| {
                err(format!(
                    "`touch`: `{}` is no hex spell that lays a status",
                    file.touch
                ))
            })?;
        let names = race_beasts::names(path, file.names)?;
        let mut arrives = Vec::new();
        for (name, line) in &file.arrives {
            let id = (content.creature_id(name))
                .ok_or_else(|| err(format!("`arrives`: unknown creature `{name}`")))?;
            arrives.push((id, line.clone()));
        }
        Ok(FamiliarRules {
            tiers,
            touch,
            nose: file.nose,
            rung_grade: file.rung_grade,
            graded_rungs: file.graded_rungs,
            names,
            arrives,
        })
    }
}

impl super::RulesFile for FamiliarRules {
    const PATH: &'static str = "data/familiars.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Content, ContentFiles};

    const FAMILIARS: &str = include_str!("../../../../assets/data/familiars.toml");

    fn familiars(edit: impl Fn(&str) -> String) -> Result<Content, String> {
        let mut files = ContentFiles::builtin();
        files.insert("data/familiars.toml", &edit(FAMILIARS));
        Content::load(&files).map_err(|e| e.message)
    }

    #[test]
    fn the_shipped_file_loads_and_every_race_has_a_first_tier_list() {
        let content = crate::test_support::builtin();
        let rules = content.familiars().expect("familiars.toml");
        let first = rules.tier(1).expect("tier 1");
        for race in &content.races().list {
            let list = first
                .list_of(&race.id)
                .unwrap_or_else(|| panic!("{}", race.id));
            assert!(!list.is_empty(), "{}", race.id);
        }
    }

    #[test]
    fn the_lift_stops_at_the_last_graded_rung() {
        let content = crate::test_support::builtin();
        let rules = content.familiars().expect("familiars.toml");
        let last = usize::from(rules.graded_rungs);
        assert!(rules.lift(1) > rules.lift(0));
        assert_eq!(rules.lift(last + 1), rules.lift(last));
    }

    #[test]
    fn the_file_is_checked() {
        let err = |r: Result<Content, String>| r.expect_err("refused");
        assert!(
            err(familiars(|t| t.replace(
                "human = [\"cat\", \"toad\", \"hare\"]",
                "human = [\"nothing\"]"
            )))
            .contains("`tier.1.by_race.human`: unknown creature"),
        );
        assert!(
            err(familiars(
                |t| t.replace("dwarf = [\"toad\", \"raven\"]", "dwarf = []")
            ))
            .contains("lists at least one"),
        );
        assert!(
            err(familiars(|t| t.replace("ratfolk = ", "elvish = ")))
                .contains("unknown race `elvish`"),
        );
        assert!(
            err(familiars(|t| t.replace(
                "touch = \"evil_eye\"",
                "touch = \"magic_missile\""
            )))
            .contains("no hex spell"),
        );
        // A familiar spell of a tier the file lacks.
        let first = FAMILIARS.find("[[tier]]").expect("a tier");
        let end = FAMILIARS.find("[arrives]").expect("the arrivals");
        let none = |t: &str| format!("{}{}", &t[..first], &t[end..]);
        assert!(err(familiars(none)).contains("calls a familiar of a tier"));
        // Without the file, no familiar at all, and nothing else minds.
        let mut files = ContentFiles::builtin();
        files.remove("data/familiars.toml");
        let content = Content::load(&files).expect("loads without");
        assert!(content.familiars().is_none());
    }
}
