//! Ranks: a creature that comes from lesser to elder is one entry, and each `[[creature.rank]]` of
//! it a type of its own, made as the content loads (`lesser_fire_elemental`): the entry at the
//! rank's level, its numbers grown as the generated types' are ([`Numbers`]) and what else grows by
//! `data/creature_ranks.toml`, which says what each rank is whatever has it. An entry and its ranks
//! are a family ([`super::Family`]).

use super::animated::{Numbers, Ramp, grown_dice};
use super::creature::CreatureSpec;
use super::gaze::GazeSpec;
use super::light::LightPreset;
use super::parsed::{self, Parsed};
use super::status::OnHitSpec;
use super::table::{Ref, Table};
use super::{Content, ContentError, CreatureDef, CreatureRarity, SpellData, TraitDef};
use crate::color::Rgb;
use crate::dice::Dice;
use crate::skills::MAX_VALUE;
use crate::stats::Stat;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The ranks as content defines them (`data/creature_ranks.toml`).
#[derive(Debug, Default)]
pub struct Ranks {
    pub defs: Table<RankDef>,
    per_level: PerLevel,
}

/// What a rank is, whatever has it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RankDef {
    pub id: String,
    /// How it names a creature: "lesser {}".
    pub name: String,
    pub rarity: Ref<CreatureRarity>,
    #[serde(default)]
    pub loot: u8,
    /// The scores it has by its level, whatever the entry's.
    #[serde(default)]
    pub stats: BTreeMap<Stat, Ramp>,
}

super::table::record!(RankDef = "creature rank");

/// What a level more adds to an entry's own numbers, beside its scores, hit points, and dice.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PerLevel {
    defence: f64,
    protection: f64,
    burst_dice: f64,
    /// How far it throws, and casts or shoots.
    range: f64,
    skill: f64,
    mana: f64,
    /// Of the checks against its attacks' riders and its aura.
    difficulty: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RankFile {
    per_level: PerLevel,
    rank: Vec<RankDef>,
}

/// A rank an entry comes in, with what is its own there (data/creatures/README.toml).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RankSpec {
    id: Ref<RankDef>,
    /// Its name, in place of the rank's pattern.
    name: Option<String>,
    /// Its own, for one whose entry has such a line: the line names the creature.
    first_sight: Option<String>,
    level: u8,
    fg: Rgb,
    weight: u32,
    to_hit: i32,
    speed: Option<u32>,
    footsteps: Option<u16>,
    light: Option<Ref<LightPreset>>,
    glow: Option<f32>,
    burst_radius: Option<i32>,
    wall_defence: Option<i32>,
    shine: Option<f32>,
    facets: Option<u8>,
    loot: Option<u8>,
    protection: Option<i32>,
    /// Its own of the scores, over the rank's and the entry's grown.
    #[serde(default)]
    stats: BTreeMap<Stat, u8>,
    spells: Option<Vec<Ref<SpellData>>>,
    aura_severity: Option<u16>,
    gaze: Option<GazeSpec>,
    #[serde(default, deserialize_with = "Ref::<TraitDef>::names")]
    sheds: Vec<String>,
    #[serde(default)]
    on_hit: Vec<OnHitSpec>,
}

/// What a creature type of a rank is made of.
#[derive(Clone, Debug)]
pub struct Ranked {
    /// Its entry's id, by which its body's words are found.
    pub of: String,
    /// An index into [`Ranks::defs`].
    pub rank: usize,
    /// Whether its name is its own, not made of its entry's.
    pub named: bool,
}

/// Parses `data/creature_ranks.toml`.
pub(super) fn parse(file: &str, text: &str) -> Result<Ranks, ContentError> {
    let err = |m: String| ContentError::new(file, m);
    let parsed: RankFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    if let Some(def) = (parsed.rank.iter()).find(|r| r.name.matches("{}").count() != 1) {
        let m = "`name` holds the creature's own name once, as `{}`";
        return Err(err(format!("rank `{}`: {m}", def.id)));
    }
    Ok(Ranks {
        defs: Table::new(parsed.rank.into_iter().map(|def| (file, def)))?,
        per_level: parsed.per_level,
    })
}

/// The id of the type entry `of` makes at rank `rank`.
fn id(rank: &str, of: &str) -> String {
    format!("{rank}_{of}")
}

impl Table<CreatureDef> {
    /// Names the entries of `files` and their ranks, in the order [`Content::add_with_ranks`]
    /// gives them ([`Table::name_rows`]).
    pub(super) fn name_ranked(&mut self, files: &[Parsed]) -> Result<(), ContentError> {
        for file in files {
            for row in file.rows("creature") {
                let Some(entry) = parsed::text(row, "id") else {
                    continue;
                };
                self.name(file.path, entry)?;
                let ranks = row.get("rank").and_then(|r| r.get_ref().as_array());
                for rank in ranks.into_iter().flatten() {
                    if let Some(rank) = parsed::text(rank.get_ref(), "id") {
                        self.name(file.path, &id(rank, entry))?;
                    }
                }
            }
        }
        Ok(())
    }
}

impl Content {
    /// The ranks (`data/creature_ranks.toml`).
    pub fn ranks(&self) -> &Table<RankDef> {
        &self.ranks.defs
    }

    /// The creature types whose body has words of its own: a rank's is told with its entry's
    /// ([`CreatureDef::words`]).
    pub(super) fn worded_creatures(&self) -> impl Iterator<Item = &CreatureDef> {
        (self.creature_defs().iter()).filter(|def| def.ranked.is_none())
    }

    /// Adds `entry`, of file `path`, to `specs`, and its ranks after it.
    pub(super) fn add_with_ranks<'a>(
        &self,
        path: &'a str,
        mut entry: CreatureSpec,
        specs: &mut Vec<(&'a str, CreatureSpec)>,
    ) -> Result<(), ContentError> {
        let ranks = std::mem::take(&mut entry.rank);
        if !ranks.is_empty() {
            entry.family = Some(entry.id.clone());
        }
        let at = specs.len();
        specs.push((path, entry));
        for rank in ranks {
            let of = &specs[at].1;
            let made = (self.ranked(of, rank))
                .map_err(|m| ContentError::new(path, format!("creature `{}`: rank: {m}", of.id)))?;
            specs.push((path, made));
        }
        Ok(())
    }

    /// `entry` as it is at `rank`.
    fn ranked(&self, entry: &CreatureSpec, rank: RankSpec) -> Result<CreatureSpec, String> {
        let def = &self.ranks.defs[rank.id.id()];
        let per_level = self.ranks.per_level;
        let (from, to) = (entry.level, rank.level);
        let grown = |number: i32, per_level: f64| {
            let more = per_level * (f64::from(to) - f64::from(from));
            (f64::from(number) + more).round().max(0.0) as i32
        };
        let dice = |dice: Dice| grown_dice(dice, from, to);
        if entry.first_sight.is_some() && rank.first_sight.is_none() {
            let m = "`first_sight` is needed, as its entry's names the entry";
            return Err(format!("`{}`: {m}", def.id));
        }
        let mut spec = entry.clone();
        spec.first_sight = rank.first_sight;
        spec.ranked = Some(Ranked {
            of: entry.id.clone(),
            rank: rank.id.id(),
            named: rank.name.is_some(),
        });
        spec.id = id(&def.id, &entry.id);
        spec.name = (rank.name).unwrap_or_else(|| def.name.replace("{}", &entry.name));
        spec.plural = None;
        // What it is, not what it learnt: its entry's people take the callings.
        spec.callings.clear();
        (spec.level, spec.xp) = (to, self.experience().guideline().xp(to));
        (spec.rarity, spec.loot) = (Some(def.rarity), rank.loot.unwrap_or(def.loot));
        (spec.fg, spec.weight) = (rank.fg, rank.weight);
        spec.speed = rank.speed.unwrap_or(spec.speed);
        spec.footsteps = rank.footsteps.unwrap_or(spec.footsteps);
        spec.light = rank.light.or(spec.light);
        spec.glow = rank.glow.unwrap_or(spec.glow);
        spec.shine = rank.shine.unwrap_or(spec.shine);
        spec.facets = rank.facets.unwrap_or(spec.facets);
        spec.wall_defence = rank.wall_defence.unwrap_or(spec.wall_defence);
        spec.traits.retain(|t| !rank.sheds.contains(t));
        let [was, now] = [from, to].map(|level| Numbers::of(level, &BTreeMap::new(), 1.0, 0).stats);
        for (stat, score) in &mut spec.stats {
            *score = (*score + now[stat]).saturating_sub(was[stat]);
        }
        let of_rank = def.stats.iter().map(|(&stat, by)| (stat, by.at(to) as u8));
        spec.stats.extend(of_rank);
        spec.stats.extend(rank.stats);
        let share = f64::from(to) / f64::from(from);
        spec.base_hp = (f64::from(entry.base_hp) * share).round() as u16;
        for attack in spec.attack.iter_mut().flat_map(|a| &mut a.0) {
            attack.damage = dice(attack.damage)?;
            attack.to_hit = rank.to_hit;
            // The rank's own of a thing its entry causes too is instead of it.
            (attack.on_hit).retain(|had| !rank.on_hit.iter().any(|own| own.causes_what(had)));
            for rider in &mut attack.on_hit {
                rider.difficulty = rider.difficulty.map(|d| grown(d, per_level.difficulty));
            }
            attack.on_hit.extend(rank.on_hit.iter().cloned());
        }
        if let Some(aura) = &mut spec.aura {
            aura.difficulty = aura.difficulty.map(|d| grown(d, per_level.difficulty));
            aura.severity = rank.aura_severity.or(aura.severity);
        }
        spec.gaze = rank.gaze.or(spec.gaze);
        for value in spec.skills.values_mut() {
            *value = grown((*value).into(), per_level.skill).min(MAX_VALUE.into()) as u16;
        }
        if spec.mana > 0 {
            spec.mana = grown(spec.mana.into(), per_level.mana) as u16;
        }
        spec.range = spec.range.map(|range| grown(range, per_level.range));
        spec.spells = rank.spells.unwrap_or(spec.spells);
        if let Some(throw) = &mut spec.throw {
            throw.damage = throw.damage.map(dice).transpose()?;
            throw.range = grown(throw.range, per_level.range);
        }
        if let Some(burst) = &mut spec.burst {
            let count = burst.damage.count().cast_signed();
            let count = grown(count, per_level.burst_dice).cast_unsigned();
            burst.damage = Dice::of(count, burst.damage.sides());
            burst.radius = rank.burst_radius.unwrap_or(burst.radius);
        }
        if let Some(hide) = &mut spec.natural {
            hide.defence = grown(hide.defence, per_level.defence);
            if hide.protection > 0 {
                hide.protection = grown(hide.protection, per_level.protection);
            }
            hide.protection = rank.protection.unwrap_or(hide.protection);
        }
        Ok(spec)
    }
}

#[cfg(test)]
#[path = "rank_tests.rs"]
mod tests;
