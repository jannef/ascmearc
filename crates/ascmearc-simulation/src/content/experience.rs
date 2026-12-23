//! Experience (`assets/data/experience.toml`): the player's level
//! thresholds (a curve written in kills of the player's own level, scaled by their race's
//! experience factor), the hit points and mana a level gives, what a kill is worth
//! at the player's level (classic World of Warcraft scaling), and the small rewards for discovery
//! (the first kill of a creature type, the first arrival on a level).

use super::{Content, DifficultyCurve, RaceDef};
use crate::character::Character;
use serde::Deserialize;
use std::ops::RangeInclusive;

/// The highest level a file may allow.
pub const MAX_LEVEL: u8 = 100;
/// The most XP a creature type may give.
pub const MAX_XP: u32 = 100_000;
/// The largest number a field of `[kills]`, `[discovery]`, or `[score]` may hold.
const MAX_PARAM: u32 = 100_000;
/// What a race's `experience` may be, in percent of the XP a level needs.
pub const FACTORS: RangeInclusive<u16> = 50..=200;
/// The most a character's factor can scale a threshold: the race's at its highest, 200 % (a
/// class has none). The curve's last threshold must fit a `u32` this many times over.
const MAX_SCALE: u64 = (*FACTORS.end() as u64).div_ceil(100);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExperienceFile {
    max_level: u8,
    hp_level: u8,
    #[serde(default)]
    mana_level: u8,
    bonus_percent: u32,
    bonus_levels: u8,
    kills: Kills,
    #[serde(default)]
    early: Early,
    #[serde(default)]
    discovery: Discovery,
    #[serde(default)]
    levels: Levels,
    #[serde(default)]
    spell: SpellXp,
    #[serde(default)]
    score: Score,
    zero_difference: Vec<Band>,
}

/// The early levels' discount (`[early]`, owner 2026-10-27): level 2 costs `percent[0]` percent of
/// its curve XP, level 3 `percent[1]`, and so on; the levels after the list cost 100 %.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Early {
    #[serde(default)]
    percent: Vec<u8>,
}

/// What levels bring besides hit points (`[levels]`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    /// Every this many levels (3: levels 3, 6, 9, ...) brings a talent pick; 0: never.
    #[serde(default)]
    pub talent_every: u8,
    /// Talent picks at creation for a character the player chose (a class may add more).
    #[serde(default)]
    pub creation_talents: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Band {
    from: u8,
    zd: u8,
}

/// The level curve in kills of the player's own level (`[kills]`): a level n (m = n − 1) costs
/// `plateau × m ÷ (m + ramp) + slope_per_100 ÷ 100 × m` such kills, each worth the
/// [`Guideline`] at that level.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Kills {
    /// What the first term ramps toward.
    pub plateau: u32,
    /// How many levels the first term takes to reach half its plateau.
    pub ramp: u32,
    /// The second term: hundredths of a kill more for each level.
    pub slope_per_100: u32,
    /// What a creature of a level is worth, which turns kills into XP.
    pub guideline: Guideline,
    /// What the whole curve is scaled by, exactly (owner: two thirds).
    pub scale: Scale,
}

/// An exact fraction `times ÷ over` the level curve is scaled by (`[kills] scale`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Scale {
    pub times: u32,
    pub over: u32,
}

/// The creature XP guideline: a creature of level n is worth about `per_level × n + base` XP.
/// The curve is written in kills of creatures on it; new creature data should follow it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Guideline {
    pub per_level: u32,
    pub base: u32,
}

impl Guideline {
    /// What a creature of `level` is worth by the guideline.
    pub fn xp(self, level: u8) -> u32 {
        self.per_level * u32::from(level) + self.base
    }
}

/// The rewards for discovery (`[discovery]`): neither draws anything at random.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Discovery {
    /// The player's first kill of a creature type gives this percent of the type's XP once more,
    /// whatever the levels.
    #[serde(default)]
    pub first_kill: u32,
    /// The player's first arrival on a level gives this times the level's danger (none
    /// without one; `World::discover_level`).
    #[serde(default)]
    pub arrival: u32,
}

/// A finished run's score (`[score]`; `perception/score.rs`): each term a milestone or a first,
/// none growing by repeating anything. Every number defaults to 0 (no table: every run scores 0).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Score {
    /// Per point of the highest danger of any place the player arrived on.
    #[serde(default)]
    pub danger: u32,
    /// The most danger that counts: an endless branch's rises without end.
    #[serde(default)]
    pub danger_cap: u32,
    /// Per level of each unique creature type whose death was credited to the player.
    #[serde(default)]
    pub unique: u32,
    /// Per level of each creature type (a family at its least level) whose first kill paid.
    #[serde(default)]
    pub first_kill: u32,
    /// Per quest done at least once.
    #[serde(default)]
    pub quest: u32,
}

/// The reward for learning a spell by one's own effort (`[spell]`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SpellXp {
    /// XP by the spell's difficulty (none without it).
    #[serde(default)]
    pub xp: Option<DifficultyCurve>,
}

/// A character's experience factor: their race's `experience`, in percent, which scales every
/// threshold (Angband's `expfact`); a class adds none. 100 % without a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Factor {
    pub race: u16,
}

impl Default for Factor {
    fn default() -> Self {
        Self { race: 100 }
    }
}

impl Factor {
    /// The factor of a race (100 % without one).
    pub fn new(race: Option<&RaceDef>) -> Self {
        Self {
            race: race.map_or(100, |r| r.experience),
        }
    }

    /// The factor of `character` (100 % without one).
    pub fn of(content: &Content, character: Option<&Character>) -> Self {
        Self::new(character.and_then(|c| c.table(content)))
    }

    /// `xp` scaled by the factor, rounded: `(xp × race + 50) ÷ 100`.
    pub fn scale(self, xp: u32) -> u32 {
        let scaled = (u64::from(xp) * u64::from(self.race) + 50) / 100;
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }

    /// The whole factor in percent: 140 for an elf.
    pub fn percent(self) -> u32 {
        u32::from(self.race)
    }
}

/// How fast levels come for a race's `experience`, as character creation tells it
/// in words: slowly from 115 %, quickly to 95 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Slow,
    Quick,
}

/// The [`Pace`] of a race's `experience`, none between 96 and 114 %.
pub fn pace(experience: u16) -> Option<Pace> {
    match experience {
        115.. => Some(Pace::Slow),
        ..=95 => Some(Pace::Quick),
        _ => None,
    }
}

/// The experience rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Experience {
    max_level: u8,
    hp_level: u8,
    mana_level: u8,
    bonus_percent: u32,
    bonus_levels: u8,
    kills: Kills,
    /// The early levels' discount in percent, from level 2 on; later levels pay 100 %.
    early: Vec<u8>,
    discovery: Discovery,
    levels: Levels,
    spell: SpellXp,
    score: Score,
    /// `(from player level, zero difference)`, ascending, the first from level 1.
    zero_difference: Vec<(u8, u8)>,
    /// The XP total needed to reach each level at a factor of 100 %: index 0 is level 1 (0),
    /// the last `max_level`.
    thresholds: Vec<u32>,
}

/// The percent of its curve level `n` costs: the `[early]` discount's, else 100.
fn early_percent(early: &[u8], n: u8) -> u128 {
    usize::from(n)
        .checked_sub(2)
        .and_then(|i| early.get(i))
        .map_or(100, |&p| u128::from(p))
}

/// The kills of the player's own level that level `n` (2 or more) costs, as an exact fraction
/// `(numerator, denominator)` in hundredths of a kill:
/// `(plateau × 100 × m + slope × m × (m + ramp)) × percent × times ÷ ((m + ramp) × 100 × over)`
/// with m = n − 1, percent the level's early discount (100 past it), and `times ÷ over` the
/// curve's `scale`.
fn kills_fraction(kills: &Kills, early: &[u8], n: u8) -> (u128, u128) {
    let m = u128::from(n.saturating_sub(1));
    let over = m + u128::from(kills.ramp);
    let numerator =
        u128::from(kills.plateau) * 100 * m + u128::from(kills.slope_per_100) * m * over;
    (
        numerator * early_percent(early, n) * u128::from(kills.scale.times),
        over.max(1) * 100 * u128::from(kills.scale.over),
    )
}

/// Rounds `numerator ÷ denominator` to the nearest whole number, halves up.
fn rounded(numerator: u128, denominator: u128) -> u128 {
    (2 * numerator + denominator) / (2 * denominator)
}

/// The XP level `n` (2 or more) costs at a factor of 100 %: its kills times the guideline at
/// `n`, rounded once, from the exact fraction (the early discount included).
fn level_xp(kills: &Kills, early: &[u8], n: u8) -> u128 {
    let (numerator, denominator) = kills_fraction(kills, early, n);
    let guideline = u128::from(kills.guideline.xp(n));
    rounded(numerator * guideline, denominator * 100)
}

impl Experience {
    /// The highest level there is.
    pub fn max_level(&self) -> u8 {
        self.max_level
    }

    /// The last level whose gain adds hit points.
    pub fn hp_level(&self) -> u8 {
        self.hp_level
    }

    /// The last level whose gain adds mana; 0 when the file says none.
    pub fn mana_level(&self) -> u8 {
        self.mana_level
    }

    /// How many levels above the player a monster's worth still grows, and by how many percent
    /// per level.
    pub fn bonus(&self) -> (u8, u32) {
        (self.bonus_levels, self.bonus_percent)
    }

    /// The bands of the zero difference: `(from player level, zero difference)`, ascending.
    pub fn bands(&self) -> &[(u8, u8)] {
        &self.zero_difference
    }

    /// The creature XP guideline the curve is written in.
    pub fn guideline(&self) -> Guideline {
        self.kills.guideline
    }

    /// The rewards for discovery.
    pub fn discovery(&self) -> Discovery {
        self.discovery
    }

    /// What a finished run's score counts (`[score]`).
    pub fn score(&self) -> Score {
        self.score
    }

    /// Every this many levels brings a talent pick; 0: never.
    pub fn talent_every(&self) -> u8 {
        self.levels.talent_every
    }

    /// The talent picks a character the player chose takes at creation, before the class's.
    pub fn creation_talents(&self) -> u8 {
        self.levels.creation_talents
    }

    /// The XP total needed to reach `level` at a factor of 100 % (0 for level 1 and below; the
    /// highest level's beyond it).
    pub fn threshold(&self, level: u8) -> u32 {
        let i = usize::from(level.saturating_sub(1));
        self.thresholds
            .get(i)
            .or(self.thresholds.last())
            .copied()
            .unwrap_or(0)
    }

    /// The XP total a character of `factor` needs to reach `level`.
    pub fn threshold_for(&self, level: u8, factor: Factor) -> u32 {
        factor.scale(self.threshold(level))
    }

    /// The XP level `level` itself costs at a factor of 100 % (0 for level 1).
    pub fn xp_for(&self, level: u8) -> u32 {
        self.threshold(level) - self.threshold(level.saturating_sub(1))
    }

    /// How many kills of creatures of the player's own level, each worth the guideline, level
    /// `level` costs (rounded; 0 for level 1).
    pub fn kills_for(&self, level: u8) -> u32 {
        if level < 2 {
            return 0;
        }
        let (numerator, denominator) = kills_fraction(&self.kills, &self.early, level);
        u32::try_from(rounded(numerator, denominator * 100)).unwrap_or(u32::MAX)
    }

    /// The level a character of `factor` with `xp` has reached, at most the curve's top: XP past
    /// it counts and buys nothing.
    pub fn level_for(&self, xp: u32, factor: Factor) -> u8 {
        (1..=self.max_level)
            .take_while(|&l| self.threshold_for(l, factor) <= xp)
            .last()
            .unwrap_or(1)
    }

    /// `xp` of a character of factor `from` as it stands at factor `to`: the same level, and the
    /// same share of the way to the next.
    pub fn carried(&self, xp: u32, from: Factor, to: Factor) -> u32 {
        let level = self.level_for(xp, from);
        let span = |factor| {
            let floor = self.threshold_for(level, factor);
            let next = self.threshold_for(level + 1, factor);
            (floor, u64::from((next - floor).max(1)))
        };
        let ((old, old_span), (new, new_span)) = (span(from), span(to));
        let share = u64::from(xp - old) * new_span / old_span;
        new.saturating_add(u32::try_from(share).unwrap_or(u32::MAX))
    }

    /// The "zero difference" for a player of `level`: a monster this many levels below (or more)
    /// gives nothing.
    pub fn zero_difference(&self, level: u8) -> u8 {
        (self.zero_difference.iter())
            .rev()
            .find(|(from, _)| *from <= level)
            .map_or(5, |&(_, zd)| zd)
    }

    /// What killing a monster of level `monster` worth `xp` gives a player of level `player`:
    /// more above, less below, nothing when grey, otherwise at least 1. A monster worth nothing
    /// gives nothing.
    pub fn kill_xp(&self, xp: u32, monster: u8, player: u8) -> u32 {
        if xp == 0 {
            return 0;
        }
        // In u64: a creature's hand-set `xp_percent` has no ceiling.
        let wide = u64::from(xp);
        let scaled = if monster >= player {
            let over = u64::from((monster - player).min(self.bonus_levels));
            (wide * (100 + u64::from(self.bonus_percent) * over) + 50) / 100
        } else {
            let below = u64::from(player - monster);
            let zd = u64::from(self.zero_difference(player));
            if below >= zd {
                return 0;
            }
            ((wide * (zd - below) + zd / 2) / zd).max(1)
        };
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }

    /// What the player's first kill of a creature type worth `xp` gives besides the kill's own
    /// XP: `first_kill` percent of it, rounded, unscaled by the levels.
    pub fn first_kill_xp(&self, xp: u32) -> u32 {
        let scaled = (u64::from(xp) * u64::from(self.discovery.first_kill) + 50) / 100;
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }

    /// What learning a spell of `difficulty` by study gives: `[spell] xp` at it, at least 0.
    pub fn spell_xp(&self, difficulty: u8) -> u32 {
        let xp = self.spell.xp.as_ref().map_or(0, |c| c.at(difficulty));
        u32::try_from(xp).unwrap_or(0)
    }

    /// What the player's first arrival on a level of danger `danger` gives: nothing at danger 0.
    pub fn arrival_xp(&self, danger: u32) -> u32 {
        self.discovery.arrival.saturating_mul(danger)
    }
}

impl super::table::Rules for Experience {
    const PATH: &'static str = "data/experience.toml";
    type File = ExperienceFile;

    fn resolve(p: ExperienceFile, _: &super::Content) -> Result<Self, String> {
        // Every character is at least level 1, on the curve.
        if p.max_level == 0 {
            return Err("max_level must be at least 1".into());
        }
        // Keeps the guideline's and the rewards' `u32` arithmetic from overflowing.
        let k = &p.kills;
        let params = [
            k.plateau,
            k.ramp,
            k.slope_per_100,
            k.guideline.per_level,
            k.guideline.base,
            k.scale.times,
            k.scale.over,
            p.discovery.first_kill,
            p.discovery.arrival,
            p.score.danger,
            p.score.danger_cap,
            p.score.unique,
            p.score.first_kill,
            p.score.quest,
        ];
        if params.iter().any(|&v| v > MAX_PARAM) {
            return Err(format!(
                "every number in [kills], [discovery], and [score] must be at most {MAX_PARAM}"
            ));
        }
        if k.scale.times == 0 || k.scale.over == 0 {
            return Err("[kills] scale's times and over must be at least 1".into());
        }
        // `Experience::zero_difference` reads the bands from the last.
        if (p.zero_difference.windows(2)).any(|pair| pair[1].from <= pair[0].from) {
            return Err("zero_difference `from` levels must ascend".into());
        }
        let early = p.early.percent;
        let mut thresholds = vec![0u32];
        let mut total: u128 = 0;
        for n in 2..=p.max_level {
            total += level_xp(&p.kills, &early, n);
            if total * u128::from(MAX_SCALE) > u128::from(u32::MAX) {
                return Err(format!(
                    "[kills] makes the XP for level {n} too large to count"
                ));
            }
            thresholds.push(u32::try_from(total).unwrap_or(u32::MAX));
        }
        Ok(Self {
            max_level: p.max_level,
            hp_level: p.hp_level,
            mana_level: p.mana_level,
            bonus_percent: p.bonus_percent,
            bonus_levels: p.bonus_levels,
            kills: p.kills,
            early,
            discovery: p.discovery,
            levels: p.levels,
            spell: p.spell,
            score: p.score,
            zero_difference: p.zero_difference.iter().map(|b| (b.from, b.zd)).collect(),
            thresholds,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::tests::refused_rules;
    use crate::test_support::{builtin, refused_by};

    /// A curve of round numbers: levels 2, 3, and 4 cost 7, 10, and 12 kills, worth 10, 15, and
    /// 20 XP each.
    const CURVE: &str = "max_level = 4\nhp_level = 4\nbonus_percent = 5\nbonus_levels = 4\n\
        zero_difference = [{ from = 1, zd = 5 }, { from = 10, zd = 8 }]\n\
        kills = { plateau = 12, ramp = 1, slope_per_100 = 100, \
        guideline = { per_level = 5, base = 0 }, scale = { times = 1, over = 1 } }\n";

    fn read(text: &str) -> Result<Experience, String> {
        use crate::content::table::Rules as _;
        Experience::read(text, &Default::default())
    }

    /// [`CURVE`] with `more` lines.
    fn curve(more: &str) -> Experience {
        read(&format!("{CURVE}{more}")).expect("valid")
    }

    #[test]
    fn a_level_costs_its_kills_worth_discounted_early_and_scaled() {
        let doubled = CURVE.replace("times = 1", "times = 2");
        for (x, kills, costs) in [
            (curve(""), [7, 10, 12], [70, 150, 240]),
            // Rounded once, from the exact kills: 3.5 of them, 35 XP.
            (
                curve("early.percent = [50, 80]"),
                [4, 8, 12],
                [35, 120, 240],
            ),
            (
                read(&doubled).expect("valid"),
                [14, 20, 24],
                [140, 300, 480],
            ),
        ] {
            assert_eq!([2, 3, 4].map(|l| x.kills_for(l)), kills);
            assert_eq!([2, 3, 4].map(|l| x.xp_for(l)), costs);
            let totals = [costs[0], costs[0] + costs[1], costs.iter().sum()];
            assert_eq!([2, 3, 4].map(|l| x.threshold(l)), totals);
            assert_eq!((x.kills_for(1), x.xp_for(1)), (0, 0));
            assert_eq!((x.threshold(0), x.threshold(1)), (0, 0));
            assert_eq!(x.threshold(5), x.threshold(4), "past the cap: the cap's");
        }
    }

    #[test]
    fn every_shipped_level_costs_more_than_the_last() {
        let content = builtin();
        let x = content.experience();
        for l in 3..=x.max_level() {
            assert!(x.xp_for(l) > x.xp_for(l - 1), "level {l}");
            assert!(x.kills_for(l) >= x.kills_for(l - 1), "level {l}");
        }
    }

    #[test]
    fn the_level_follows_the_characters_own_thresholds() {
        let x = curve("");
        // 70, 220, and 460 XP, times the race's factor, rounded.
        for (race, xp, level) in [
            (100, 0, 1),
            (100, 69, 1),
            (100, 70, 2),
            (100, 219, 2),
            (100, 220, 3),
            (100, 460, 4),
            (100, u32::MAX, 4),
            (140, 97, 1),
            (140, 98, 2),
            (95, 66, 1),
            (95, 67, 2),
        ] {
            let factor = Factor { race };
            assert_eq!(x.level_for(xp, factor), level, "{xp} XP at {race} %");
        }
    }

    #[test]
    fn pace_says_slow_and_quick_factors() {
        let (slow, quick) = (Some(Pace::Slow), Some(Pace::Quick));
        assert_eq!(
            [140, 115, 114, 100, 96, 95, 80].map(pace),
            [slow, slow, None, None, None, quick, quick]
        );
    }

    #[test]
    fn discoveries_pay_once_more() {
        let x =
            curve("discovery = { first_kill = 50, arrival = 5 }\nspell.xp = [[1, -5], [11, 45]]");
        assert_eq!([0, 10, 15].map(|xp| x.first_kill_xp(xp)), [0, 5, 8]);
        let arrivals = [0, 1, 4, u32::MAX].map(|danger| x.arrival_xp(danger));
        assert_eq!(arrivals, [0, 5, 20, u32::MAX]);
        assert_eq!([1, 6, 11].map(|d| x.spell_xp(d)), [0, 20, 45]);
        let none = curve("");
        assert_eq!(
            (
                none.first_kill_xp(15),
                none.arrival_xp(4),
                none.spell_xp(11)
            ),
            (0, 0, 0)
        );
    }

    #[test]
    fn a_kill_pays_by_the_levels_between() {
        let x = curve("");
        // The zero difference: 5 levels below, from level 10 on 8.
        for (xp, monster, player, pays, why) in [
            (40, 4, 4, 40, "even"),
            (40, 4, 5, 32, "one below: 4/5"),
            (40, 4, 8, 8, "four below"),
            (40, 4, 9, 0, "five below: grey"),
            (100, 10, 15, 38, "five below of eight"),
            (100, 10, 18, 0, "eight below of eight"),
            (100, 9, 10, 88, "one below, by the player's own level: 7/8"),
            (2, 4, 8, 1, "not grey: at least 1"),
            (100, 2, 1, 105, "one above"),
            (100, 5, 1, 120, "four above"),
            (100, 20, 1, 120, "no more above that"),
            (3, 5, 1, 4, "rounded"),
            (0, 5, 1, 0, "worth nothing"),
            (0, 1, 1, 0, "worth nothing"),
        ] {
            assert_eq!(x.kill_xp(xp, monster, player), pays, "{why}");
        }
    }

    #[test]
    fn creatures_follow_the_guideline() {
        // New creature data should be worth about the guideline's XP at its level: a creature
        // more than three times off it either way is a mistake, unless it is one of these
        // deliberate outliers (the vermin, worth less; the keepers, not meant to be fought).
        const OUTLIERS: &[&str] = &[
            "bat",
            "deep_gnome_trader",
            "deer",
            "duergar_trader",
            "shopkeeper",
        ];
        let content = builtin();
        let guideline = content.experience().guideline();
        for c in content.creature_defs().iter().filter(|c| c.xp > 0) {
            let by = guideline.xp(c.level);
            let off = c.xp * 3 < by || c.xp > by * 3;
            let listed = OUTLIERS.contains(&c.id.as_str());
            assert_eq!(
                off,
                listed,
                "{} (level {}, {} XP; the guideline says {by}): {}",
                c.id,
                c.level,
                c.xp,
                if off {
                    "more than three times off the guideline"
                } else {
                    "on the guideline now: take it off the outliers"
                }
            );
        }
    }

    #[test]
    fn bad_files_are_refused() {
        let (most, scale) = ("must be at most 100000", "scale's times and over must be");
        refused_rules::<Experience>(&[
            (
                "max_level = 60",
                "max_level = 0",
                "max_level must be at least 1",
            ),
            ("plateau = 213", "plateau = 100001", most),
            ("times = 2", "times = 0", scale),
            ("over = 3", "over = 0", scale),
            ("from = 8\n", "from = 1\n", "`from` levels must ascend"),
        ]);
    }

    /// A curve is refused when its top at the steepest factor, a race's 200 %, is past what the
    /// counter holds, and no sooner.
    #[test]
    fn a_curve_too_steep_to_count_is_refused() {
        let steep = |times: u32| {
            let text = CURVE.replace("per_level = 5", "per_level = 50000");
            text.replace("times = 1", &format!("times = {times}"))
        };
        let x = read(&steep(400)).expect("fits the steepest factor");
        let steepest = Factor {
            race: *FACTORS.end(),
        };
        assert_eq!(x.threshold(4), 1_840_000_000);
        assert_eq!(x.threshold_for(4, steepest), 3_680_000_000);
        assert_eq!(x.level_for(u32::MAX, steepest), 4);
        refused_by(read, &[(steep(500), "too large to count")]);
    }
}
