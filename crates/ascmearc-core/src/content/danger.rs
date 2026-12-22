//! Danger levels and what comes to a level over time: the data of a
//! dungeon branch (`data/dungeons.toml`) or a hand-made level that says how dangerous it is and
//! which creatures live there.
//!
//! ```toml
//! danger = 4                            # or { base = 4, per_depth = 1, player = { percent = 100, from = 1, max = 20 } }
//! population = ["rat", "kobold"]        # the types that live there (a branch's default: `creatures`)
//! population_count = { per_1000 = 35, least = 25, most = 80 }   # or a number: 40
//! stray = 5                             # percent of draws from the generic creature list
//! stray_pool = "populations"            # strays only from the campaign's populations (default "all")
//! above_danger = 5                      # percent of draws made 1 danger higher, then more
//! deeper = 5                            # percent, again and again, of 1 deeper still
//! dread_one_in = 100                    # one draw in this many is among the dread types
//! spawn = { every = "2m", chance = 60, cap = 40 }
//! ```
//!
//! The danger is never stored: [`DangerRule::at`] computes it from the depth and, for a
//! player-scaled area, the player's level. A level without these fields has danger 0 and nothing
//! comes there. The rules that use it are `world/creatures/spawn.rs`.
//!
//! The five odds of a draw ([`Odds`]) default to `data/dungeons.toml`'s `[defaults]` table
//! (required once any area has a danger); a branch or a level may give each of its own. The
//! generic creature list strays come from is [`Spawning::generic`], filled once everything is
//! loaded (`Content::fill_generic`): by default every type of the campaign that may stray
//! ([`StrayPool::All`]), or only what lives in its populations ([`StrayPool::Populations`]).

use super::creature::{CreatureDef, CreatureId};
use super::experience::MAX_LEVEL;
use super::table::Ref;
use crate::time::Duration;
use serde::Deserialize;

/// The highest danger a level may have.
pub const MAX_DANGER: u8 = 99;
/// The default population: creatures per 1000 walkable cells, at least, at most.
pub const POPULATION: Count = Count::PerCells {
    per_1000: 35,
    least: 25,
    most: 80,
};
/// One draw in this many is made among the dread types unless `[defaults]` says otherwise
/// (`dread_one_in`; owner, 2026-11-06: "let's increase the default to 1-in-100").
pub const DREAD_ONE_IN: u16 = 100;
/// The default time between two attempts to bring a creature.
pub const EVERY: Duration = Duration::minutes(2);
/// The default chance in percent that an attempt brings one.
pub const CHANCE: u8 = 60;
/// Types this far below the danger and further are never drawn.
pub const TOO_WEAK: u8 = 8;

/// How dangerous the levels of an area are: `base + (depth - 1) × per_depth`, plus, for a
/// player-scaled area, its [`PlayerScale`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DangerRule {
    pub base: u8,
    pub per_depth: u8,
    pub player: Option<PlayerScale>,
}

/// An area that grows with the player (ADOM's puppy cave): `percent` of each player level past
/// `from` is added, up to `max` in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerScale {
    pub percent: u16,
    pub from: u8,
    pub max: u8,
}

impl DangerRule {
    /// The danger of level `depth` (1 for a hand-made level) for a player of `player_level`.
    pub fn at(&self, depth: u32, player_level: u8) -> u8 {
        let below = depth.saturating_sub(1);
        let fixed =
            u32::from(self.base).saturating_add(below.saturating_mul(self.per_depth.into()));
        let danger = match self.player {
            None => fixed,
            Some(scale) => {
                let past = u32::from(player_level.saturating_sub(scale.from));
                let more = past * u32::from(scale.percent) / 100;
                fixed.saturating_add(more).min(scale.max.into())
            }
        };
        u8::try_from(danger.min(MAX_DANGER.into())).unwrap_or(MAX_DANGER)
    }

    /// Every danger level `depth` may stand at, over the player's levels where it grows with them.
    pub fn dangers(self, depth: u32) -> impl Iterator<Item = u8> {
        let top = if self.scales() { MAX_LEVEL } else { 1 };
        (1..=top).map(move |level| self.at(depth, level))
    }

    /// The danger of floor `depth` as it keeps rising, with no cap: an endless branch's
    /// (`Content::floor_danger`), which draws at [`DangerRule::at`] of a floor no deeper than its
    /// roster reaches. Whatever reads a floor's number reads this.
    pub fn rising(&self, depth: u32) -> u32 {
        let below = depth.saturating_sub(1);
        u32::from(self.base).saturating_add(below.saturating_mul(self.per_depth.into()))
    }

    /// The deepest floor whose danger is still at most `danger`.
    pub fn deepest_at(&self, danger: u8) -> u32 {
        match self.per_depth {
            0 => u32::MAX,
            per => 1 + u32::from(danger.saturating_sub(self.base)) / u32::from(per),
        }
    }

    /// Whether the danger depends on the player's level.
    pub fn scales(&self) -> bool {
        self.player.is_some()
    }
}

/// How many creatures a level's population is: a number, or a count by its walkable cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Fixed(u32),
    PerCells {
        per_1000: u32,
        least: u32,
        most: u32,
    },
}

impl Count {
    /// The population of a level with `walkable` walkable cells.
    pub fn for_cells(self, walkable: u32) -> u32 {
        match self {
            Count::Fixed(n) => n,
            Count::PerCells {
                per_1000,
                least,
                most,
            } => (walkable.saturating_mul(per_1000) / 1000).clamp(least, most),
        }
    }
}

/// The odds of a draw's departures from an area's own folk at its danger: `data/dungeons.toml`'s
/// `[defaults]`, each overridable by a branch or a level (and
/// `dread_one_in` by a branch's depths, `[[dungeon.levels]]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Odds {
    /// Percent of draws made from the generic creature list instead of the population.
    pub stray: u8,
    /// Percent of draws made out of depth, above the floor's danger: one danger higher, then
    /// perhaps more.
    pub above_danger: u8,
    /// Percent, again and again, that an out-of-depth draw goes one danger deeper still, with
    /// no cap.
    pub deeper: u8,
    /// One draw in this many is made among the dread types ([`draw`]); the rest among the
    /// others. 0 (never in data, which gives 1 or more): no roll, the flag ignored (a vault's
    /// monster pool, which places what it places).
    #[serde(default = "dread_one_in")]
    pub dread_one_in: u16,
    /// The weight, in percent of its own, of a type not hostile to the player by default (the
    /// neutral animals) in a draw of a floor's population or of a timed spawn
    /// ([`super::Content::draw_candidates`]); 100 (the default without the field) leaves them
    /// as they are, 0 draws none.
    #[serde(default = "super::de::n_u8::<100>")]
    pub neutral: u8,
}

fn dread_one_in() -> u16 {
    DREAD_ONE_IN
}

impl Odds {
    /// These odds with no dread roll: every type drawn by its weight alone, flag or not.
    pub fn without_dread(self) -> Self {
        Self {
            dread_one_in: 0,
            ..self
        }
    }
}

/// Where an area's strays come from: `stray_pool` in its file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrayPool {
    /// Every type its campaign (or none) knows that may stray: hostile to the player, not
    /// unique, no animated object, not marked `stray = false`; and everything the campaign's
    /// populations name, uniques left out.
    #[default]
    All,
    /// Only the types the campaign's populations name, uniques left out (the guild's lairs,
    /// whose folk are a design's table).
    Populations,
}

/// What lives on the levels of an area and how it comes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawning {
    /// The creature types that live there, sorted by id (each draw goes by
    /// [`weight`]).
    pub population: Vec<CreatureId>,
    /// The generic creature list strays come from, sorted by id, as [`Spawning::pool`] says
    /// (filled once everything is loaded, `Content::fill_generic`).
    pub generic: Vec<CreatureId>,
    /// Where its strays come from.
    pub pool: StrayPool,
    /// How many creatures a level holds: the cap the spawns refill toward, unless `cap` says.
    pub count: Count,
    /// The odds of strays and out-of-depth draws.
    pub odds: Odds,
    /// Game time between two attempts while the player is on the level.
    pub every: Duration,
    /// Percent that an attempt brings a creature.
    pub chance: u8,
    /// The most hostile creatures a level holds before attempts stop; `None`: its count.
    pub cap: Option<u32>,
}

impl Spawning {
    /// The most creatures hostile to the player a level of `walkable` walkable cells may hold
    /// before an attempt is skipped.
    pub fn cap_for(&self, walkable: u32) -> u32 {
        self.cap.unwrap_or_else(|| self.count.for_cells(walkable))
    }
}

/// The weight a type's level gives it in a draw at `danger`: 4 at the
/// danger or one below, 2 two or three below, 1 down to [`TOO_WEAK`] below, else 0 (above the
/// danger too; out-of-depth draws are made at a higher danger instead).
pub fn level_weight(level: u8, danger: u8) -> u32 {
    if level > danger {
        return 0;
    }
    match danger - level {
        0 | 1 => 4,
        2 | 3 => 2,
        d if d <= TOO_WEAK => 1,
        _ => 0,
    }
}

/// The weight of a type of `level` and rarity `factor` (percent of a common type's,
/// [`super::CreatureRarity::factor`]) in a draw at `danger`: its [`level_weight`] times the
/// factor.
pub fn weight(level: u8, factor: u16, danger: u8) -> u32 {
    level_weight(level, danger) * u32::from(factor)
}

/// A type that may be drawn: its id, its levels, its rarity's factor, and whether it is dread
/// (`dread = true`). An ordinary type's levels are its own level twice; a family's
/// (`animated_blade`) are its range, its id its first member's, the others numbered after it in a
/// row.
pub type Candidate = (CreatureId, (u8, u8), u16, bool);

/// The level candidate levels `(from, to)` stand at in a draw at `danger`: the danger, kept
/// within them.
fn level_at((from, to): (u8, u8), danger: u8) -> u8 {
    danger.clamp(from, to)
}

/// The type a candidate drawn at `danger` gives: a family's member of the level it stands at.
pub fn member((c, levels, _, _): Candidate, danger: u8) -> CreatureId {
    CreatureId(c.0 + u16::from(level_at(levels, danger) - levels.0))
}

/// Whether `candidate` weighs anything in a draw at `danger` (out-of-depth draws aside).
pub fn weighs((_, levels, factor, _): Candidate, danger: u8) -> bool {
    weight(level_at(levels, danger), factor, danger) > 0
}

/// Whether a draw at `danger` by `odds` may give `candidate`, out-of-depth draws included.
pub fn comes(candidate: Candidate, danger: u8, odds: &Odds) -> bool {
    let deepest = match (odds.above_danger, odds.deeper) {
        (0, _) => danger,
        (_, 0) => danger.saturating_add(1),
        _ => u8::MAX,
    };
    danger > 0 && (danger..=deepest).any(|at| weighs(candidate, at))
}

/// Which candidates a draw may pick: all of them (no dread roll), or only the dread types, or
/// only the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Among {
    All,
    Dread(bool),
}

impl Among {
    fn admits(self, &(_, _, _, dread): &Candidate) -> bool {
        match self {
            Among::All => true,
            Among::Dread(want) => dread == want,
        }
    }
}

/// Picks a type among `candidates` that `among` admits at `danger` by [`weight`] (a family's at
/// the level it stands at there, [`member`] its pick), uniform among types of one weight (one
/// `below(total)` of `rng`); `None` if none weighs anything there.
fn pick(
    rng: &mut crate::rng::Rng,
    candidates: &[Candidate],
    danger: u8,
    among: Among,
) -> Option<CreatureId> {
    let weigh = |c: &Candidate| match among.admits(c) {
        true => weight(level_at(c.1, danger), c.2, danger),
        false => 0,
    };
    rng.weighted(candidates, weigh).map(|c| member(*c, danger))
}

/// The danger an out-of-depth draw at `danger` is made at: one deeper, then with `deeper` %
/// one deeper still, again and again until the chance misses, with no cap. Dangers end
/// at `u8::MAX`, where the steps stop: at most 254 rolls, however sure each one.
fn deeper(rng: &mut crate::rng::Rng, danger: u8, odds: &Odds) -> u8 {
    let mut at = danger.saturating_add(1);
    while at < u8::MAX && rng.chance(odds.deeper.into()) {
        at += 1;
    }
    at
}

/// Draws a type at `danger`: from `own` (the population), or with
/// `odds.stray` % from `generic` (the generic creature list), both sorted by type, by
/// [`weight`]. With `odds.above_danger` % the draw is made deeper ([`deeper`]); where the own
/// folk weigh nothing at that depth (all too weak for it), the generic list is drawn there
/// instead. A draw that finds nothing that deep is made at the danger itself, and a stray that
/// finds nothing there comes from the own folk.
///
/// First of all, one draw in `odds.dread_one_in` is a dread draw: it is made among the dread types
/// alone (`dread = true`), each at its own weight, and
/// any other draw among the other types alone. Where the side rolled finds nothing (no dread type
/// weighs anything here, or only dread types do), the same draw is made among the other side.
/// `dread_one_in` 0 rolls nothing and draws among every type.
///
/// The rolls, in order: dread (unless 0), stray, out of depth, each step deeper, then one
/// `below` per pick that finds something. `None` at danger 0 or if nothing may be drawn.
pub fn draw(
    rng: &mut crate::rng::Rng,
    own: &[Candidate],
    generic: &[Candidate],
    danger: u8,
    odds: &Odds,
) -> Option<CreatureId> {
    if danger == 0 {
        return None;
    }
    let dread = (odds.dread_one_in > 0).then(|| rng.below(odds.dread_one_in.into()) == 0);
    let stray = rng.chance(odds.stray.into());
    let at = (rng.chance(odds.above_danger.into())).then(|| deeper(rng, danger, odds));
    let first = if stray { generic } else { own };
    let draw_among = |rng: &mut crate::rng::Rng, among: Among| {
        if let Some(at) = at
            && let Some(found) =
                pick(rng, first, at, among).or_else(|| pick(rng, generic, at, among))
        {
            return Some(found);
        }
        pick(rng, first, danger, among).or_else(|| pick(rng, own, danger, among))
    };
    match dread {
        None => draw_among(rng, Among::All),
        Some(dread) => {
            draw_among(rng, Among::Dread(dread)).or_else(|| draw_among(rng, Among::Dread(!dread)))
        }
    }
}

/// `danger = 4` or `danger = { base = 4, per_depth = 1, player = { ... } }`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum DangerSpec {
    Base(u8),
    Table(DangerTable),
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DangerTable {
    #[serde(default)]
    base: u8,
    per_depth: Option<u8>,
    player: Option<PlayerScale>,
}

/// `population_count = 40` or `population_count = { per_1000 = 35, least = 25, most = 80 }`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum CountSpec {
    Fixed(u32),
    PerCells(PerCellsSpec),
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PerCellsSpec {
    per_1000: u32,
    least: u32,
    most: u32,
}

/// `spawn = { every = "2m", chance = 60, cap = 40 }`, each optional.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SpawnSpec {
    every: Option<String>,
    chance: Option<u8>,
    cap: Option<u32>,
}

impl SpawnSpec {
    /// `self`'s fields where given, else `under`'s (a row's table over the template's).
    pub(super) fn over(&self, under: &Self) -> Self {
        Self {
            every: self.every.clone().or_else(|| under.every.clone()),
            chance: self.chance.or(under.chance),
            cap: self.cap.or(under.cap),
        }
    }
}

/// The danger fields of a branch or a level file, as written.
#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct SpawningSpec {
    pub(super) danger: Option<DangerSpec>,
    pub(super) population: Option<Vec<Ref<CreatureDef>>>,
    pub(super) population_count: Option<CountSpec>,
    #[serde(flatten)]
    pub(super) odds: OddsSpec,
    pub(super) stray_pool: Option<StrayPool>,
    pub(super) spawn: Option<SpawnSpec>,
}

/// A branch's or a level's own odds ([`Odds`]), each as written; `None`: the default's.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(super) struct OddsSpec {
    pub(super) stray: Option<u8>,
    pub(super) above_danger: Option<u8>,
    pub(super) deeper: Option<u8>,
    pub(super) dread_one_in: Option<u16>,
    pub(super) neutral: Option<u8>,
}

impl OddsSpec {
    fn given(&self) -> bool {
        self.stray.is_some()
            || self.above_danger.is_some()
            || self.deeper.is_some()
            || self.dread_one_in.is_some()
            || self.neutral.is_some()
    }

    /// The odds: each given field, else `defaults`'.
    fn resolve(self, defaults: Odds) -> Odds {
        Odds {
            stray: self.stray.unwrap_or(defaults.stray),
            above_danger: self.above_danger.unwrap_or(defaults.above_danger),
            deeper: self.deeper.unwrap_or(defaults.deeper),
            dread_one_in: self.dread_one_in.unwrap_or(defaults.dread_one_in),
            neutral: self.neutral.unwrap_or(defaults.neutral),
        }
    }
}

/// `data/dungeons.toml`'s `[defaults]`: the odds every area with a danger has unless it gives
/// its own. Any other key of a dungeons file is ignored here (the branches read it).
#[derive(Debug, Default, Deserialize)]
pub(super) struct DefaultsFile {
    defaults: Option<Odds>,
}

impl DefaultsFile {
    /// The default odds of `text` (`data/dungeons.toml`); `None` without `[defaults]`.
    pub(super) fn parse(text: &str) -> Result<Option<Odds>, String> {
        let file: DefaultsFile = toml::from_str(text).map_err(|e| e.to_string())?;
        Ok(file.defaults)
    }
}

impl DangerSpec {
    /// The rule; `per_depth` defaults to `default_per_depth` (1 on a branch, 0 on a level, which
    /// may not give one).
    pub(super) fn resolve(self, default_per_depth: u8, branch: bool) -> Result<DangerRule, String> {
        let rule = match self {
            DangerSpec::Base(base) => DangerRule {
                base,
                per_depth: default_per_depth,
                player: None,
            },
            DangerSpec::Table(t) => {
                if !branch && t.per_depth.is_some() {
                    return Err("`danger.per_depth` is for dungeon branches only".into());
                }
                DangerRule {
                    base: t.base,
                    per_depth: t.per_depth.unwrap_or(default_per_depth),
                    player: t.player,
                }
            }
        };
        Ok(rule)
    }
}

impl SpawningSpec {
    /// The danger rule and what lives there, or `None` without a `danger` (then no other field
    /// may be given). `default_population` is what lives there without a `population` (a
    /// branch's patrols); `defaults` are the odds of `data/dungeons.toml`'s `[defaults]`,
    /// required with a `danger`.
    pub(super) fn resolve(
        self,
        branch: bool,
        default_population: &[CreatureId],
        defaults: Option<Odds>,
    ) -> Result<Option<(DangerRule, Spawning)>, String> {
        let Some(danger) = self.danger else {
            let given = self.population.is_some()
                || self.population_count.is_some()
                || self.odds.given()
                || self.stray_pool.is_some()
                || self.spawn.is_some();
            if given {
                return Err(
                    "`population`, `population_count`, `stray`, `stray_pool`, `above_danger`, \
                            `deeper`, `dread_one_in`, `neutral`, and `spawn` need a \
                            `danger`"
                        .into(),
                );
            }
            return Ok(None);
        };
        let Some(defaults) = defaults else {
            return Err("a `danger` needs the `[defaults]` odds of data/dungeons.toml".into());
        };
        let rule = danger.resolve(u8::from(branch), branch)?;
        let mut population = match &self.population {
            Some(names) => names.iter().map(|c| c.id()).collect(),
            None => default_population.to_vec(),
        };
        population.sort();
        population.dedup();
        if population.is_empty() {
            return Err("a `danger` needs a `population` (the creatures that live there)".into());
        }
        let count = match self.population_count {
            None => POPULATION,
            Some(CountSpec::Fixed(n)) => Count::Fixed(n),
            Some(CountSpec::PerCells(PerCellsSpec {
                per_1000,
                least,
                most,
            })) => {
                // The count is clamped to the range: never empty.
                if least > most {
                    return Err("`population_count`: least is at most most".into());
                }
                Count::PerCells {
                    per_1000,
                    least,
                    most,
                }
            }
        };
        let odds = self.odds.resolve(defaults);
        let spawn = self.spawn.unwrap_or_default();
        let every = match &spawn.every {
            Some(text) => text.parse::<Duration>()?,
            None => EVERY,
        };
        // A spawn comes at every full multiple of it on the clock.
        if every.as_seconds() == 0 {
            return Err("`spawn.every` is more than no time".into());
        }
        let chance = spawn.chance.unwrap_or(CHANCE);
        Ok(Some((
            rule,
            Spawning {
                population,
                generic: Vec::new(),
                pool: self.stray_pool.unwrap_or_default(),
                count,
                odds,
                every,
                chance,
                cap: spawn.cap,
            },
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    /// The defaults of `data/dungeons.toml`.
    const ODDS: Odds = Odds {
        stray: 5,
        above_danger: 5,
        deeper: 5,
        dread_one_in: DREAD_ONE_IN,
        neutral: 10,
    };

    /// Every draw one deeper, never more.
    const ONE_DEEPER: Odds = Odds {
        stray: 0,
        above_danger: 100,
        deeper: 0,
        dread_one_in: 0,
        neutral: 100,
    };

    /// No strays and no out-of-depth draws.
    const PLAIN: Odds = Odds {
        stray: 0,
        above_danger: 0,
        deeper: 0,
        dread_one_in: 0,
        neutral: 100,
    };

    /// The spawning `text` gives, its creatures the built-in content's, with `defaults`.
    fn rule_with(
        text: &str,
        defaults: Option<Odds>,
    ) -> Result<Option<(DangerRule, Spawning)>, String> {
        let content = crate::test_support::builtin();
        let spec: SpawningSpec = super::super::table::scope(|| {
            super::super::table::tests::named(content.creature_defs());
            toml::from_str(text).map_err(|e| e.to_string())
        })?;
        spec.resolve(true, &[], defaults)
    }

    fn rule(text: &str) -> Result<Option<(DangerRule, Spawning)>, String> {
        rule_with(text, Some(ODDS))
    }

    #[test]
    fn the_shipped_file_has_defaults_and_none_without_them() {
        let text = include_str!("../../../../assets/data/dungeons.toml");
        assert!(DefaultsFile::parse(text).unwrap().is_some());
        assert_eq!(DefaultsFile::parse("").unwrap(), None);
    }

    #[test]
    fn an_area_may_give_its_own_odds() {
        let (_, s) =
            rule("danger = 2\npopulation = [\"rat\"]\nstray = 0\ndeeper = 3\nneutral = 20\n")
                .unwrap()
                .unwrap();
        assert_eq!(
            s.odds,
            Odds {
                stray: 0,
                deeper: 3,
                neutral: 20,
                ..ODDS
            }
        );
        // Without the defaults a danger is refused.
        assert!(rule_with("danger = 2\npopulation = [\"rat\"]\n", None).is_err());
    }

    #[test]
    fn a_branch_floor_is_base_plus_depth_times_per_depth() {
        let (r, s) = rule("danger = 4\npopulation = [\"rat\", \"kobold\", \"rat\"]\n")
            .unwrap()
            .unwrap();
        assert_eq!((r.at(1, 1), r.at(3, 30)), (4, 6));
        // Sorted by id, once each; the defaults.
        let id = |name| {
            crate::test_support::builtin()
                .creature_id(name)
                .expect(name)
        };
        let mut both = vec![id("rat"), id("kobold")];
        both.sort();
        assert_eq!(s.population, both);
        assert_eq!((s.every, s.chance, s.odds, s.cap), (EVERY, 60, ODDS, None));
        let (r, _) = rule("danger = { base = 2, per_depth = 3 }\npopulation = [\"rat\"]\n")
            .unwrap()
            .unwrap();
        assert_eq!(r.at(4, 1), 11);
    }

    #[test]
    fn a_player_scaled_area_grows_with_the_player_up_to_its_ceiling() {
        let text = "danger = { base = 1, per_depth = 0, player = { percent = 50, from = 3, max = \
                    6 } }\npopulation = [\"rat\"]\n";
        let (r, _) = rule(text).unwrap().unwrap();
        assert!(r.scales());
        // Level 3 and below count nothing; then half a danger a level, rounded down.
        assert_eq!(
            (r.at(1, 1), r.at(1, 3), r.at(1, 5), r.at(1, 8)),
            (1, 1, 2, 3)
        );
        assert_eq!(r.at(1, 60), 6);
    }

    #[test]
    fn counts_go_by_walkable_cells_within_bounds() {
        assert_eq!(POPULATION.for_cells(1100), 38);
        assert_eq!(POPULATION.for_cells(100), 25);
        assert_eq!(POPULATION.for_cells(3600), 80);
        assert_eq!(Count::Fixed(7).for_cells(5000), 7);
        let (_, s) = rule(
            "danger = 1\npopulation = [\"rat\"]\npopulation_count = 12\n\
                           spawn = { every = \"1h\", chance = 100, cap = 3 }\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            (s.cap_for(9999), s.every, s.chance),
            (3, Duration::hours(1), 100)
        );
    }

    #[test]
    fn bad_danger_fields_are_refused() {
        assert_eq!(rule("").unwrap(), None);
        for bad in [
            "population = [\"rat\"]\n",
            "spawn = { chance = 5 }\n",
            "danger = 1\n",
            "danger = 1\npopulation = [\"dragon\"]\n",
            "stray = 5\n",
            "neutral = 10\n",
            "danger = 1\npopulation = [\"rat\"]\nspawn = { every = \"0s\" }\n",
            "danger = 1\npopulation = [\"rat\"]\npopulation_count = { per_1000 = 5, least = \
             9, most = 3 }\n",
        ] {
            assert!(rule(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn weights_favour_the_danger_and_drop_the_weak_and_the_deep() {
        let at = |l| level_weight(l, 10);
        assert_eq!(
            [at(11), at(10), at(9), at(8), at(7), at(6), at(2), at(1)],
            [0, 4, 4, 2, 2, 1, 1, 0]
        );
    }

    /// A draw comes at the danger, one deeper with no `deeper`, and as deep as it likes with it.
    #[test]
    fn a_type_comes_as_deep_as_the_odds_reach() {
        let at = |level, odds: &Odds| comes((CreatureId(1), (level, level), 100, false), 10, odds);
        let deepest = |odds| (1..=99).filter(|&l| at(l, odds)).max();
        assert_eq!(
            [&PLAIN, &ONE_DEEPER, &ODDS].map(deepest),
            [Some(10), Some(11), Some(99)]
        );
        assert!(at(2, &ODDS) && !at(1, &ODDS), "too weak");
    }

    /// A stream whose draw after `skip` draws of a hundred (the dread, stray, out-of-depth, and
    /// deeper rolls before a pick) comes to `draw` of `total`, the pick's.
    fn picking(skip: usize, total: u32, draw: u32) -> Rng {
        crate::test_support::rigged_stream("pick", |r| {
            (0..skip).for_each(|_| _ = r.below(100));
            r.below(total) == draw
        })
    }

    /// No draw is more than `TOO_WEAK` below the danger (an invariant of each draw). How often
    /// a draw goes out of depth is a balance probe (`cargo xtask balance --only danger`).
    #[test]
    fn no_draw_is_more_than_too_weak_below_the_danger() {
        let kinds: Vec<Candidate> = (1..=40)
            .map(|l| (CreatureId(l.into()), (l, l), 100, false))
            .collect();
        let mut rng = Rng::stream(7, "test");
        for _ in 0..500 {
            let c = draw(&mut rng, &kinds, &[], 10, &ODDS).expect("a draw");
            let level = kinds[usize::from(c.0) - 1].1.0;
            assert!(level >= 10 - TOO_WEAK, "{level}");
        }
    }

    /// Nothing within reach: nothing is drawn.
    #[test]
    fn nothing_within_reach_draws_nothing() {
        let far = [(CreatureId(0), (30, 30), 100, false)];
        assert_eq!(
            draw(&mut Rng::stream(7, "test"), &far, &[], 3, &PLAIN),
            None
        );
    }

    /// Nothing is drawn at danger 0.
    #[test]
    fn nothing_is_drawn_at_danger_0() {
        let kinds = [(CreatureId(1), (1, 1), 100, false)];
        assert_eq!(
            draw(&mut Rng::stream(7, "test"), &kinds, &kinds, 0, &ODDS),
            None
        );
    }

    /// The own folk and a generic list that share nothing, so a stray shows.
    const OWN: [Candidate; 1] = [(CreatureId(1), (5, 5), 100, false)];
    const GENERIC: [Candidate; 1] = [(CreatureId(2), (5, 5), 100, false)];

    /// A draw is a stray on a stray roll under the odds' `stray`, and of the own folk on one of
    /// it. How often strays come with the shipped odds is a balance probe (`cargo xtask balance
    /// --only danger_stray`).
    #[test]
    fn a_draw_is_a_stray_on_a_roll_under_the_stray_chance() {
        let odds = Odds {
            above_danger: 0,
            ..ODDS.without_dread()
        };
        let on = |roll| {
            let mut rng = crate::test_support::drawing("stray", &[(100, roll)]);
            draw(&mut rng, &OWN, &GENERIC, 5, &odds)
        };
        assert_eq!(on(u32::from(odds.stray) - 1), Some(CreatureId(2)));
        assert_eq!(on(u32::from(odds.stray)), Some(CreatureId(1)));
    }

    /// A place with `stray = 0` never has one: not even the lowest roll.
    #[test]
    fn a_place_with_no_stray_chance_never_has_one() {
        let mut rng = crate::test_support::drawing("stray", &[(100, 0)]);
        assert_eq!(
            draw(&mut rng, &OWN, &GENERIC, 5, &PLAIN),
            Some(CreatureId(1))
        );
    }

    /// A stray that finds nothing of the danger comes from the own folk.
    #[test]
    fn a_stray_that_finds_nothing_comes_from_the_own_folk() {
        let far = [(CreatureId(2), (30, 30), 100, false)];
        let always = Odds {
            stray: 100,
            ..PLAIN
        };
        let mut rng = Rng::stream(3, "test");
        assert_eq!(draw(&mut rng, &OWN, &far, 5, &always), Some(CreatureId(1)));
    }

    /// An out-of-depth draw goes one deeper, and one more for each deeper roll under `deeper`,
    /// until one is not.
    #[test]
    fn an_out_of_depth_draw_goes_one_deeper_for_each_roll_under_deeper() {
        let under = u32::from(ODDS.deeper) - 1;
        let at = |rolls: &[(u32, u32)]| {
            deeper(
                &mut crate::test_support::drawing("deeper", rolls),
                10,
                &ODDS,
            )
        };
        assert_eq!(at(&[(100, under + 1)]), 11);
        assert_eq!(at(&[(100, under), (100, under + 1)]), 12);
        assert_eq!(at(&[(100, under), (100, under), (100, under + 1)]), 13);
    }

    /// No cap, and still bounded: a sure explosion stops at the last danger.
    #[test]
    fn a_sure_explosion_stops_at_the_last_danger() {
        let sure = Odds {
            deeper: 100,
            ..ODDS
        };
        let mut rng = Rng::stream(9, "test");
        assert_eq!(deeper(&mut rng, 1, &sure), 255);
        assert_eq!(deeper(&mut rng, 250, &sure), 255);
        assert_eq!(deeper(&mut rng, 255, &sure), 255);
    }

    #[test]
    fn a_population_too_weak_for_the_depth_falls_back_to_the_generic_list() {
        let own = [(CreatureId(1), (5, 5), 100, false)];
        let generic = [
            (CreatureId(2), (14, 14), 100, false),
            (CreatureId(3), (30, 30), 100, false),
        ];
        let mut rng = Rng::stream(4, "test");
        // One deeper: the own type of level 5 still weighs at 6, so it is drawn.
        let one = ONE_DEEPER;
        assert!((0..500).all(|_| draw(&mut rng, &own, &generic, 5, &one) == Some(CreatureId(1))));
        // At 13, one deeper is 14: level 5 is too weak to weigh, so the generic list is drawn.
        assert!((0..500).all(|_| draw(&mut rng, &own, &generic, 13, &one) == Some(CreatureId(2))));
        // Nothing anywhere that deep: the draw is made at the danger.
        let bare = [(CreatureId(3), (30, 30), 100, false)];
        assert_eq!(draw(&mut rng, &own, &bare, 13, &one), Some(CreatureId(1)));
    }

    /// A family (`animated_blade`, levels 5 to 20, numbered from 10).
    const BLADES: Candidate = (CreatureId(10), (5, 20), 100, false);

    /// At the danger a family weighs as its member there: as much as a type of that level.
    #[test]
    fn a_family_weighs_as_its_member_at_the_danger() {
        assert_eq!(weight(level_at(BLADES.1, 15), 100, 15), weight(15, 100, 15));
    }

    /// Beside a kobold of the danger, the family is picked on the draws past the kobold's
    /// weight, and gives its member of that level (the 15th blade).
    #[test]
    fn a_family_is_picked_by_its_weight_and_gives_its_member_at_the_danger() {
        let kobold: Candidate = (CreatureId(1), (15, 15), 100, false);
        let w = weight(15, 100, 15);
        let on = |d| {
            draw(
                &mut picking(2, 2 * w, d),
                &[kobold, BLADES],
                &[],
                15,
                &PLAIN,
            )
        };
        assert_eq!(on(w - 1), Some(CreatureId(1)));
        assert_eq!(on(w), Some(CreatureId(20)));
        assert_eq!(on(2 * w - 1), Some(CreatureId(20)));
    }

    /// Below its least level a family weighs nothing.
    #[test]
    fn below_its_least_level_a_family_weighs_nothing() {
        assert_eq!(
            draw(&mut Rng::stream(3, "test"), &[BLADES], &[], 3, &PLAIN),
            None
        );
        assert_eq!(member(BLADES, 3), CreatureId(10));
    }

    /// Above its most it weighs as its last member, fading.
    #[test]
    fn above_its_most_a_family_weighs_as_its_last_member_fading() {
        let at = |danger| draw(&mut Rng::stream(3, "test"), &[BLADES], &[], danger, &PLAIN);
        assert_eq!(at(26), Some(CreatureId(25)));
        assert_eq!(at(30), None);
        assert_eq!(weight(level_at((5, 20), 30), 100, 30), 0);
    }

    /// Out of depth: one deeper, the member one level up.
    #[test]
    fn out_of_depth_a_family_gives_its_member_one_level_up() {
        let mut rng = Rng::stream(3, "test");
        assert_eq!(
            draw(&mut rng, &[BLADES], &[], 9, &ONE_DEEPER),
            Some(CreatureId(15))
        );
    }

    /// Out of depth past its most: its last member.
    #[test]
    fn out_of_depth_past_its_most_a_family_gives_its_last_member() {
        let mut rng = Rng::stream(3, "test");
        assert_eq!(
            draw(&mut rng, &[BLADES], &[], 20, &ONE_DEEPER),
            Some(CreatureId(25))
        );
    }

    #[test]
    fn a_rarity_multiplies_the_level_weight() {
        assert_eq!(weight(10, 100, 10), 400);
        assert_eq!(weight(10, 10, 10), 40);
        assert_eq!(weight(5, 25, 10), 25);
        assert_eq!(weight(11, 100, 10), 0);
    }

    /// A rare type (a quarter of the weight) beside a common one of its level is picked on the
    /// draws of its own smaller band only.
    #[test]
    fn a_rare_type_is_picked_on_its_smaller_band() {
        let kinds = [
            (CreatureId(1), (4, 4), 100, false),
            (CreatureId(2), (4, 4), 25, false),
        ];
        let (common, rare) = (weight(4, 100, 4), weight(4, 25, 4));
        let on = |d| draw(&mut picking(2, common + rare, d), &kinds, &[], 4, &PLAIN);
        assert_eq!(on(common - 1), Some(CreatureId(1)));
        assert_eq!(on(common), Some(CreatureId(2)));
        assert_eq!(on(common + rare - 1), Some(CreatureId(2)));
    }

    /// An out-of-depth draw weighs rarity too, at the deeper danger: a common type two below the
    /// danger, and one deeper a common and a very rare one, each on its band there.
    #[test]
    fn an_out_of_depth_draw_weighs_rarity_at_the_deeper_danger() {
        let kinds = [
            (CreatureId(1), (3, 3), 100, false),
            (CreatureId(2), (5, 5), 100, false),
            (CreatureId(3), (5, 5), 10, false),
        ];
        let bands = [weight(3, 100, 5), weight(5, 100, 5), weight(5, 10, 5)];
        let total: u32 = bands.iter().sum();
        // The stray, out-of-depth, and one deeper roll, then the pick.
        let on = |d| draw(&mut picking(3, total, d), &kinds, &[], 4, &ONE_DEEPER);
        assert_eq!(on(bands[0] - 1), Some(CreatureId(1)));
        assert_eq!(on(bands[0]), Some(CreatureId(2)));
        assert_eq!(on(bands[0] + bands[1]), Some(CreatureId(3)));
        assert_eq!(on(total - 1), Some(CreatureId(3)));
    }

    /// Two plain types and two dread ones, all at the danger: the dread at rarity 100 and 10.
    fn with_dread() -> [Candidate; 4] {
        [
            (CreatureId(1), (5, 5), 100, false),
            (CreatureId(2), (5, 5), 100, false),
            (CreatureId(3), (5, 5), 100, true),
            (CreatureId(4), (5, 5), 10, true),
        ]
    }

    /// One dread roll of 0 in `dread_one_in` draws among the dread types alone, each by its own
    /// weight; any other among the rest, alike. How often dread types come with the shipped odds
    /// is a balance probe (`cargo xtask balance --only danger_dread`).
    #[test]
    fn a_dread_roll_of_0_draws_among_the_dread_types_alone() {
        let own = with_dread();
        let odds = Odds {
            dread_one_in: 10,
            ..PLAIN
        };
        let (big, small) = (weight(5, 100, 5), weight(5, 10, 5));
        let on = |dread: u32, d: u32, total: u32| {
            let mut rng = crate::test_support::rigged_stream("dread", |r| {
                // The dread roll, the stray and out-of-depth rolls, then the pick.
                r.below(10) == dread && {
                    r.below(100);
                    r.below(100);
                    r.below(total) == d
                }
            });
            draw(&mut rng, &own, &own, 5, &odds)
        };
        assert_eq!(on(0, big - 1, big + small), Some(CreatureId(3)));
        assert_eq!(on(0, big, big + small), Some(CreatureId(4)));
        assert_eq!(on(1, big - 1, 2 * big), Some(CreatureId(1)));
        assert_eq!(on(9, big, 2 * big), Some(CreatureId(2)));
    }

    #[test]
    fn a_dread_hit_with_no_dread_type_draws_the_ordinary_way_and_back() {
        let plain = [(CreatureId(1), (5, 5), 100, false)];
        let dread = [(CreatureId(3), (5, 5), 100, true)];
        // Every draw dread, none there: the plain type.
        let always = Odds {
            dread_one_in: 1,
            ..PLAIN
        };
        let mut rng = Rng::stream(6, "test");
        assert!(
            (0..200).all(|_| draw(&mut rng, &plain, &plain, 5, &always) == Some(CreatureId(1)))
        );
        // A dread type too deep for the danger weighs nothing: the plain type again.
        let deep = [plain[0], (CreatureId(3), (30, 30), 100, true)];
        assert!((0..200).all(|_| draw(&mut rng, &deep, &deep, 5, &always) == Some(CreatureId(1))));
        // No dread roll hits, only dread types: they come all the same.
        let never = Odds {
            dread_one_in: u16::MAX,
            ..PLAIN
        };
        assert!((0..200).all(|_| draw(&mut rng, &dread, &dread, 5, &never) == Some(CreatureId(3))));
    }

    #[test]
    fn a_dread_draw_takes_a_stray_from_the_generic_list() {
        // The own folk have no dread type; the generic list has: a stray brings it.
        let own = [(CreatureId(1), (5, 5), 100, false)];
        let generic = [own[0], (CreatureId(3), (5, 5), 100, true)];
        let odds = Odds {
            stray: 100,
            dread_one_in: 1,
            ..PLAIN
        };
        let mut rng = Rng::stream(7, "test");
        assert!((0..200).all(|_| draw(&mut rng, &own, &generic, 5, &odds) == Some(CreatureId(3))));
    }

    /// With no dread roll the flag is not read: the dread types are picked on their bands among
    /// all.
    #[test]
    fn with_no_dread_roll_the_flag_is_not_read() {
        let own = with_dread();
        let none = PLAIN.without_dread();
        let (big, small) = (weight(5, 100, 5), weight(5, 10, 5));
        let total = 3 * big + small;
        let on = |d| draw(&mut picking(2, total, d), &own, &own, 5, &none);
        assert_eq!(on(2 * big - 1), Some(CreatureId(2)));
        assert_eq!(on(2 * big), Some(CreatureId(3)));
        assert_eq!(on(3 * big), Some(CreatureId(4)));
    }

    #[test]
    fn the_dread_roll_is_the_same_with_the_same_stream() {
        let own = with_dread();
        let odds = Odds {
            dread_one_in: 3,
            ..ODDS
        };
        let run = |seed| {
            let mut rng = Rng::stream(seed, "test");
            (0..500)
                .map(|_| draw(&mut rng, &own, &own, 5, &odds))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(9), run(9));
        assert_ne!(run(9), run(10));
    }

    #[test]
    fn dread_one_in_is_read_and_defaulted() {
        let (_, s) = rule("danger = 2\npopulation = [\"rat\"]\ndread_one_in = 7\n")
            .unwrap()
            .unwrap();
        assert_eq!(s.odds.dread_one_in, 7);
        let (_, s) = rule("danger = 2\npopulation = [\"rat\"]\n")
            .unwrap()
            .unwrap();
        assert_eq!(s.odds.dread_one_in, DREAD_ONE_IN, "the default's");
        assert!(rule("dread_one_in = 7\n").is_err(), "needs a danger");
    }
}
