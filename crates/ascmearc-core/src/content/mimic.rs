//! Mimics (docs/dev/creatures.md): `data/mimics.toml`, a generated family of creature
//! types, one a level, `mimic_<L>` (`mimic_1` … `mimic_60`), each an ordinary creature type every
//! rule reads as it reads a kobold. A mimic's level is the floor's item level, as a chest's; its
//! band (the last whose `from` it reaches) names it and matches the chest bands
//! (`data/chests.toml`), whose `hold` gives its slam's chance to hold. Its numbers are the
//! roster's formulas for a brute ([`Numbers::of`]). Generation draws nothing, so the ids, their
//! order, and the fingerprint are the same on every load.

use super::animated::Numbers;
use super::creature::{BodyKind, CreatureSpec, Hide};
use super::status::OnHitSpec;
use super::table::Ref;
use super::{Content, ContentError, ContentFiles, CreatureId};
use crate::stats::Stat;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The family file.
pub(super) const RULES: &str = "data/mimics.toml";

/// The prefix of a member's id (`mimic_7`).
pub const ID_PREFIX: &str = "mimic_";

/// The mimics as content defines them (`data/mimics.toml`).
#[derive(Clone, Debug, Default)]
pub struct Mimics {
    /// The family's id (`mimic`): what quests and first kills know every member by.
    pub family: String,
    /// The levels of its members, least and most; `[0, 0]`: no family.
    pub levels: [u8; 2],
    /// What it adds to the base stats.
    pub stats: BTreeMap<Stat, i32>,
    /// The factor on `base_hp` (2.5 × L × it).
    pub hp_factor: f64,
    /// Steps along the dice ladder from the curve's nearest.
    pub dice_steps: i32,
    /// Its hide's name, given from the level its Protection comes (the body rule's hide).
    pub hide: String,
    /// The fields every member shares (`[creature]`), each member's own still empty.
    pub(super) creature: CreatureSpec,
    /// The name bands, least first.
    pub bands: Vec<MimicBand>,
}

/// What a band's members are called and like.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MimicBand {
    pub id: String,
    pub name: String,
    /// The least level of the band: the matching chest band's.
    pub from: u8,
    /// Its colour (`"#rrggbb"`): its chest band's, so the disguise holds once revealed.
    pub fg: String,
    /// What a member weighs, in grams.
    pub weight: u32,
}

/// What makes a creature type a mimic (`CreatureDef::mimic`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MimicDef {
    /// The family's first type (`mimic_1`).
    pub family: CreatureId,
    /// Its place in the family, 0 for the first (its level less the family's least).
    pub member: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FamilyFile {
    family: FamilySpec,
    creature: toml::Table,
    band: Vec<MimicBand>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FamilySpec {
    id: String,
    levels: [u8; 2],
    #[serde(default)]
    stats: BTreeMap<Stat, i32>,
    hp_factor: f64,
    #[serde(default)]
    dice_steps: i32,
    hide: String,
}

/// The fields a member's own numbers write: `[creature]` may not set them.
const OWN: &[&str] = &[
    "id", "name", "fg", "weight", "stats", "base_hp", "level", "xp", "natural", "plural",
];

impl Mimics {
    /// Reads and checks `data/mimics.toml` against the chest bands (loaded before).
    pub(super) fn parse(files: &ContentFiles, content: &Content) -> Result<Self, ContentError> {
        let text = files.get(RULES)?;
        let err = |m: String| ContentError::new(RULES, m);
        let file: FamilyFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if let Some(key) = OWN.iter().find(|k| file.creature.contains_key(**k)) {
            return Err(err(format!(
                "[creature]: `{key}` is each member's own, not the family's"
            )));
        }
        let creature = Self::shared(file.creature).map_err(|m| err(format!("[creature]: {m}")))?;
        // A member's band indexes the chest bands too ([`Mimics::member`]).
        let chests = &content.chests().bands;
        if file.band.len() != chests.len() {
            return Err(err(format!(
                "{} bands, but data/chests.toml has {}: a mimic's band is its chest's",
                file.band.len(),
                chests.len()
            )));
        }
        Ok(Self {
            family: file.family.id,
            levels: file.family.levels,
            stats: file.family.stats,
            hp_factor: file.family.hp_factor,
            dice_steps: file.family.dice_steps,
            hide: file.family.hide,
            creature,
            bands: file.band,
        })
    }

    /// The fields `[creature]` gives every member, read as a creature file: each member's own
    /// (`OWN`, and the slam's damage) are written over by [`Mimics::member`], so they parse
    /// empty here.
    fn shared(mut table: toml::Table) -> Result<CreatureSpec, String> {
        let Some(toml::Value::Table(attack)) = table.get_mut("attack") else {
            return Err("needs an `attack` table".into());
        };
        attack.entry("damage").or_insert_with(|| "1d2".into());
        for (key, value) in [("id", ""), ("name", ""), ("fg", "#000000")] {
            table.insert(key.into(), value.into());
        }
        table.insert("weight".into(), 0.into());
        toml::Value::Table(table)
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())
    }

    /// Whether there is a family.
    pub fn is_empty(&self) -> bool {
        self.levels[0] == 0
    }

    /// The band of a member of `level`: the last whose `from` it reaches (the first below
    /// them all).
    pub fn band_index(&self, level: u8) -> Option<usize> {
        if self.bands.is_empty() {
            return None;
        }
        Some(
            self.bands
                .iter()
                .rposition(|b| b.from <= level)
                .unwrap_or(0),
        )
    }

    /// The numbers of the member of `level` (the roster's formulas).
    pub fn numbers(&self, level: u8) -> Numbers {
        Numbers::of(level, &self.stats, self.hp_factor, self.dice_steps)
    }

    /// The Protection of a member of `level`: the body rule's hide (`data/rules/tuning.toml`
    /// `[body.hide]`).
    pub fn protection(content: &Content, level: u8) -> i32 {
        content.tuning().body.protection(BodyKind::Hide, level)
    }

    /// The difficulty of a member's hold: a drain's, 12 + L ÷ 5.
    pub fn grip(level: u8) -> i32 {
        12 + i32::from(level) / 5
    }

    /// The family's id with its first member's (`mimic`, `mimic_1`), if there is a family.
    /// The ids [`Mimics::specs`] gives, each with its file, and the family's id with its first
    /// member's: from the file alone, for the creatures' first pass.
    pub(super) fn names(files: &ContentFiles) -> Result<super::animated::Names<'_>, ContentError> {
        let table: toml::Table = (toml::from_str(files.get(RULES)?))
            .map_err(|e| ContentError::new(RULES, e.to_string()))?;
        let family = table.get("family");
        let levels = (family
            .and_then(|f| f.get("levels"))
            .and_then(toml::Value::as_array))
        .map(|l| {
            l.iter()
                .filter_map(toml::Value::as_integer)
                .collect::<Vec<_>>()
        });
        let (Some(&[from, to]), Some(id)) = (
            levels.as_deref(),
            family
                .and_then(|f| f.get("id"))
                .and_then(toml::Value::as_str),
        ) else {
            return Ok(Default::default());
        };
        if from == 0 {
            return Ok(Default::default());
        }
        let ids = (from..=to)
            .map(|level| (RULES, format!("{ID_PREFIX}{level}")))
            .collect();
        Ok((ids, vec![(id.to_string(), format!("{ID_PREFIX}{from}"))]))
    }

    /// The creature types the family generates, least first.
    pub(super) fn specs(&self, content: &Content) -> Result<Vec<CreatureSpec>, ContentError> {
        if self.is_empty() {
            return Ok(Vec::new());
        }
        (self.levels[0]..=self.levels[1])
            .map(|level| {
                self.member(level, content)
                    .map_err(|m| ContentError::new(RULES, format!("mimic at {level}: {m}")))
            })
            .collect()
    }

    /// The type of the member of `level`: `mimic_<level>`.
    fn member(&self, level: u8, content: &Content) -> Result<CreatureSpec, String> {
        let band = self.band_index(level).ok_or("no bands")?;
        let (named, chest) = (&self.bands[band], &content.chests().bands[band]);
        let numbers = self.numbers(level);
        let mut spec = self.creature.clone();
        spec.id = format!("{ID_PREFIX}{level}");
        spec.name.clone_from(&named.name);
        spec.fg = named.fg.parse()?;
        spec.weight = named.weight;
        spec.stats = numbers.stats;
        spec.base_hp = numbers.base_hp;
        spec.level = level;
        spec.xp = content.experience().guideline().xp(level);
        let protection = Self::protection(content, level);
        if protection > 0 {
            spec.natural = Some(Hide {
                defence: 0,
                protection,
                name: self.hide.clone(),
                body: BodyKind::Hide,
            });
        }
        // The slam: the level's dice, sticky with the band's chance.
        let slam = (spec.attack.as_mut())
            .and_then(|a| a.0.first_mut())
            .ok_or("[creature] needs an `attack` table")?;
        slam.damage = numbers.dice.parse()?;
        if chest.hold > 0 {
            let held = (content.status_id("held")).ok_or("a sticky mimic needs a `held` status")?;
            slam.on_hit = vec![OnHitSpec {
                status: Some(Ref::of(held)),
                chance: chest.hold,
                difficulty: Some(Self::grip(level)),
                ..OnHitSpec::default()
            }];
        }
        spec.mimic = Some(MimicDef {
            family: CreatureId(0),
            member: level - self.levels[0],
        });
        Ok(spec)
    }
}

impl Content {
    /// The mimics (`data/mimics.toml`).
    pub fn mimics(&self) -> &Mimics {
        &self.mimics
    }

    /// The mimic of `level`: the family's member of that level, the top member for a level
    /// beyond the family's, the least for one below; `None` without mimics.
    pub fn mimic_at(&self, level: u8) -> Option<CreatureId> {
        let m = &self.mimics;
        if m.is_empty() {
            return None;
        }
        let first = self.creature_id(&format!("{ID_PREFIX}{}", m.levels[0]))?;
        let member = level.clamp(m.levels[0], m.levels[1]) - m.levels[0];
        Some(CreatureId(first.0 + u16::from(member)))
    }

    /// Whether creature type `creature` is a mimic.
    pub fn is_mimic(&self, creature: CreatureId) -> bool {
        self.creature(creature).mimic.is_some()
    }
}

// Tests: `content/mimic_roster_tests.rs`.
