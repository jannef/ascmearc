//! The familiar's data (`assets/data/familiars.toml`; `docs/dev/creatures.md`): the familiar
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
    /// How far its nose reaches for a master who shares its senses, at the least.
    pub nose: i32,
    /// The grades each rung of its spell lifts a familiar above its master's (`rung_grade`), for
    /// the first `graded_rungs` rungs ([`FamiliarRules::lift`]).
    pub rung_grade: u8,
    pub graded_rungs: u8,
    /// The template a familiar called at a rung above the graded ones takes, by its caster's
    /// lean (`[template]`; [`FamiliarRules::template`]).
    pub templates: FamiliarTemplates,
    /// What a familiar may be called.
    pub names: Vec<String>,
    /// How each kind arrives ("winds about your ankles"), by creature.
    pub arrives: Vec<(CreatureId, String)>,
}

/// What a familiar spell of one tier calls (`[[tier]]`), and the powers it adds to the tiers
/// below it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamiliarTier {
    /// The beasts by race, by race id, in the races' order (empty when the tier has one list).
    pub by_race: Vec<(String, Vec<CreatureId>)>,
    /// The beasts of every caster, when the tier has no lists by race (`list`).
    pub list: Vec<CreatureId>,
    /// What it adds (`senses`, `bite`, `tithe`).
    pub adds: FamiliarPowers,
}

/// What a familiar of a tier brings its master (`FamiliarRules::powers`): each tier adds its own
/// to the tiers' below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FamiliarPowers {
    /// Its master sees through its eyes and smells through its nose (`perception/seeing.rs`).
    pub senses: bool,
    /// Its blow does this much more to a creature under a hex of its master's (0: nothing).
    pub bite: i32,
    /// While it lives, a creature dying under its master's hex pays her its level over this in
    /// mana, at least 1 (`world/magic/malison.rs`).
    pub tithe: Option<u8>,
}

/// The templates of the top rung (`[template]`), by template id: `good`'s for a caster who leans
/// good, `evil`'s for one who leans evil.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamiliarTemplates {
    pub good: Option<String>,
    pub evil: Option<String>,
}

impl FamiliarTier {
    /// The beasts a caster of race `race` may call, if the tier has a list for it: its race's,
    /// or the tier's one list.
    pub fn list_of(&self, race: &str) -> Option<&[CreatureId]> {
        if self.by_race.is_empty() {
            return Some(self.list.as_slice()).filter(|l| !l.is_empty());
        }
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
    template: FamiliarTemplates,
    #[serde(default)]
    tier: Vec<TierSpec>,
    arrives: BTreeMap<String, String>,
}

/// A `[[tier]]` as written: `by_race` or `list`, and what it adds.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TierSpec {
    #[serde(default)]
    by_race: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    list: Vec<String>,
    #[serde(default)]
    senses: bool,
    #[serde(default)]
    bite: i32,
    tithe: Option<u8>,
}

impl FamiliarRules {
    /// Tier `tier` (from 1), if the file has it.
    pub fn tier(&self, tier: u8) -> Option<&FamiliarTier> {
        self.tiers.get(usize::from(tier).checked_sub(1)?)
    }

    /// What a familiar of tier `tier` brings its master: the powers of its tier and every tier
    /// below it, a higher tier's number over a lower's.
    pub fn powers(&self, tier: u8) -> FamiliarPowers {
        let mut out = FamiliarPowers::default();
        for t in self.tiers.iter().take(usize::from(tier)) {
            out.senses |= t.adds.senses;
            if t.adds.bite > 0 {
                out.bite = t.adds.bite;
            }
            if t.adds.tithe.is_some() {
                out.tithe = t.adds.tithe;
            }
        }
        out
    }

    /// The grades a familiar called at its spell's rung `rung` stands above the grade its
    /// master's level gives: `rung_grade` for each rung up to `graded_rungs`.
    pub fn lift(&self, rung: usize) -> u8 {
        let rungs = u8::try_from(rung).unwrap_or(u8::MAX).min(self.graded_rungs);
        rungs.saturating_mul(self.rung_grade)
    }

    /// The template a familiar called at its spell's rung `rung` takes, for a caster who leans
    /// `good` (a score of 1 or more) or `evil` (−1 or less): none below the rung above the
    /// graded ones, and none for a caster who leans both ways or neither.
    pub fn template(&self, rung: usize, good: bool, evil: bool) -> Option<&str> {
        if rung <= usize::from(self.graded_rungs) {
            return None;
        }
        match (good, evil) {
            (true, false) => self.templates.good.as_deref(),
            (false, true) => self.templates.evil.as_deref(),
            _ => None,
        }
    }

    /// Every beast a familiar spell may call, each once, tier by tier in file order.
    pub fn every_kind(&self) -> Vec<CreatureId> {
        let mut out: Vec<CreatureId> = Vec::new();
        let lists =
            (self.tiers.iter()).flat_map(|t| t.by_race.iter().map(|(_, l)| l).chain([&t.list]));
        for id in lists.flatten() {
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
    /// each tier's lists by race as [`race_beasts::by_race`] checks them, or its one list of
    /// known creatures (one or the other, not empty), its `bite` not below 0 and its `tithe` not
    /// 0, every familiar spell's tier
    /// one of the file's, `touch` a hex spell that lays a status (the touch lays it), the names
    /// not empty (the draw indexes them), and the `arrives` lines naming known creatures.
    pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut tiers = Vec::new();
        for (at, tier) in file.tier.iter().enumerate() {
            let at = at + 1;
            if tier.by_race.is_empty() == tier.list.is_empty() {
                return Err(err(format!("tier {at}: `by_race` or `list`, one of them")));
            }
            if tier.bite < 0 || tier.tithe == Some(0) {
                return Err(err(format!(
                    "tier {at}: `bite` is at least 0, `tithe` at least 1"
                )));
            }
            let table = format!("tier.{at}.by_race");
            let by_race = race_beasts::by_race(path, &table, &tier.by_race, content)?;
            let place = format!("`tier.{at}.list`");
            let list = (tier.list.iter())
                .map(|n| race_beasts::beast(path, content, &place, n))
                .collect::<Result<Vec<_>, _>>()?;
            let adds = FamiliarPowers {
                senses: tier.senses,
                bite: tier.bite,
                tithe: tier.tithe,
            };
            tiers.push(FamiliarTier {
                by_race,
                list,
                adds,
            });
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
        for id in [&file.template.good, &file.template.evil]
            .into_iter()
            .flatten()
        {
            let template = (content.talents().id(id)).and_then(|t| content.templates().template(t));
            if template.is_none() {
                return Err(err(format!("`template`: `{id}` is no template")));
            }
        }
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
            templates: file.template,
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
