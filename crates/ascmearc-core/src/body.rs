//! The player's body (docs/design/body-mass.md): a height rolled once from their race's dice
//! ([`crate::character::Character::height`]), a mass from that height by the race's shape and
//! their own Strength and Toughness ([`mass`]), and the pace at which it burns food ([`pace`]).
//! Mass is derived, never saved. The player sees words, never numbers ([`Looks`]).

use crate::character::Character;
use crate::content::{Bulk, Content, Looks as Bands, RaceDef};
use crate::stats::{Stat, Stats};

/// The thousandths of its race's average mass that Strength and Toughness together give a body:
/// `per_mille` for each point above or below the pivot, within `least` and `most`.
pub fn bulk(bulk: &Bulk, strength_toughness: i32) -> u32 {
    let off = strength_toughness - i32::from(bulk.pivot);
    let per_mille = 1000 + off * i32::from(bulk.per_mille);
    per_mille.clamp(i32::from(bulk.least), i32::from(bulk.most)) as u32
}

/// The mass in grams of a body `height` centimetres tall of `shape` (tenths of a kilogram per
/// square metre of height) at `bulk` thousandths ([`bulk`]).
pub fn mass(shape: u16, height: u16, bulk: u32) -> u64 {
    let height = u64::from(height);
    u64::from(shape) * height * height / 100 * u64::from(bulk) / 1000
}

/// Strength plus Toughness as the character's own scores stand: what training raised, never
/// what items, statuses, or stat damage do.
pub fn strength_toughness(stats: &Stats) -> i32 {
    i32::from(stats.score(Stat::Strength)) + i32::from(stats.score(Stat::Toughness))
}

/// The mass in grams of `character`'s true body, their scores `stats`: a creature type's
/// `weight` once they were changed into it for good; the player creature's for a race without a
/// body; else their race's shape at their height and bulk.
pub fn of(content: &Content, character: &Character, stats: &Stats) -> u64 {
    if let Some(species) = character.species {
        return u64::from(content.creature(species).weight);
    }
    match content.race(&character.spec.race).and_then(|r| r.body) {
        Some(body) if character.height > 0 => {
            let bulk = bulk(&content.races().bulk, strength_toughness(stats));
            mass(body.shape, character.height, bulk)
        }
        _ => reference(content),
    }
}

/// The average body of `race` (the wiki's, docs/design/body-mass.md §2): its mass in grams at
/// the middle of its height dice and at its typical Strength + Toughness, the average score
/// ([`crate::stats::AVERAGE`]) twice plus the race's adjustments, dice at their average (before
/// class and sign); `None` for a race without a body.
pub fn average(content: &Content, race: &RaceDef) -> Option<u64> {
    let body = race.body?;
    let twice = |d: crate::dice::Dice| d.min() + d.max();
    let height = u16::try_from(twice(body.height) / 2).ok()?;
    let average = i32::from(crate::stats::AVERAGE);
    // Twice the typical Strength + Toughness, so a half point counts.
    let twice_st =
        4 * average + twice(race.stats[Stat::Strength]) + twice(race.stats[Stat::Toughness]);
    let b = content.races().bulk;
    let per_mille = 1000 + (twice_st - 2 * i32::from(b.pivot)) * i32::from(b.per_mille) / 2;
    let bulk = per_mille.clamp(i32::from(b.least), i32::from(b.most)) as u32;
    Some(mass(body.shape, height, bulk))
}

/// The reference body's mass in grams, the player creature's `weight`: a body of it burns at a
/// pace of 100.
pub fn reference(content: &Content) -> u64 {
    content
        .ids()
        .player
        .map_or(0, |p| u64::from(content.creature(p).weight))
}

/// How fast a body of `mass` grams burns food at rest, in percent of one of `reference` grams:
/// 100 × (mass / reference)^¾, rounded to the nearest, at least 1. In integers (x^¾ = √(x·√x)),
/// so it is the same on every platform.
pub fn pace(mass: u64, reference: u64) -> u32 {
    const SCALE: u128 = 100_000_000;
    let x = u128::from(mass) * SCALE / u128::from(reference.max(1));
    // x^½ × 10⁴, then x^¾ × 10⁶.
    let root = x.isqrt();
    let three_quarters = (x * root).isqrt();
    let percent = (three_quarters * 100 + 500_000) / 1_000_000;
    u32::try_from(percent).unwrap_or(u32::MAX).max(1)
}

/// What the character screen says of a height against its race's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    VeryShort,
    Short,
    Middling,
    Tall,
    VeryTall,
}

/// What the character screen says of a build: Strength and Toughness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Slight,
    Slim,
    Middling,
    Sturdy,
    HeavySet,
    Massive,
}

/// The words said of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks {
    pub height: Height,
    pub build: Build,
}

impl Looks {
    /// The words for a body of `race`, `height` centimetres tall, of Strength plus Toughness
    /// `strength_toughness`, by `bands`: the height against the race's average (the middle of
    /// its dice); `None` for a race without a body.
    pub fn of(bands: &Bands, race: &RaceDef, height: u16, strength_toughness: i32) -> Option<Self> {
        let body = race.body?;
        // Percent of the average, without halves: height × 200 against percent × (min + max).
        let twice_mean = i64::from(body.height.min() + body.height.max());
        let at = |percent: u16| i64::from(percent) * twice_mean;
        let h = i64::from(height) * 200;
        let [very_short, short, tall, very_tall] = bands.height;
        let height = match h {
            h if h < at(very_short) => Height::VeryShort,
            h if h < at(short) => Height::Short,
            h if h <= at(tall) => Height::Middling,
            h if h <= at(very_tall) => Height::Tall,
            _ => Height::VeryTall,
        };
        let [slight, slim, middling, sturdy, heavy] = bands.build.map(i32::from);
        let build = match strength_toughness {
            s if s <= slight => Build::Slight,
            s if s <= slim => Build::Slim,
            s if s <= middling => Build::Middling,
            s if s <= sturdy => Build::Sturdy,
            s if s <= heavy => Build::HeavySet,
            _ => Build::Massive,
        };
        Some(Self { height, build })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BULK: Bulk = Bulk {
        pivot: 20,
        per_mille: 15,
        least: 850,
        most: 1400,
    };

    const BANDS: Bands = Bands {
        height: [92, 96, 104, 108],
        build: [14, 18, 21, 26, 36],
    };

    /// The words of a height go by percent of the race's average height (the middle of its
    /// dice), those of a build by Strength + Toughness, each band's edge in the lower word.
    #[test]
    fn looks_go_by_the_bands() {
        let content = Content::builtin().expect("content");
        let race = content.race("human").expect("human");
        let dice = race.body.expect("a body").height;
        let mean = u16::try_from((dice.min() + dice.max()) / 2).expect("a height");
        let at = |percent: u16| mean * percent / 100;
        let height = |h: u16| Looks::of(&BANDS, race, h, 20).expect("a body").height;
        assert_eq!(height(mean), Height::Middling);
        assert_eq!(height(at(90)), Height::VeryShort);
        assert_eq!(height(at(94)), Height::Short);
        assert_eq!(height(at(106)), Height::Tall);
        assert_eq!(height(at(110)), Height::VeryTall);
        let build = |st: i32| Looks::of(&BANDS, race, mean, st).expect("a body").build;
        let words = [
            (14, Build::Slight),
            (15, Build::Slim),
            (18, Build::Slim),
            (21, Build::Middling),
            (22, Build::Sturdy),
            (36, Build::HeavySet),
            (37, Build::Massive),
        ];
        for (st, word) in words {
            assert_eq!(build(st), word, "{st}");
        }
    }

    #[test]
    fn bulk_moves_by_each_point_within_its_bounds() {
        assert_eq!(bulk(&BULK, 20), 1000);
        assert_eq!(bulk(&BULK, 22), 1030);
        assert_eq!(bulk(&BULK, 18), 970);
        assert_eq!(bulk(&BULK, 0), 850, "the least");
        assert_eq!(bulk(&BULK, 80), 1400, "the most");
    }

    #[test]
    fn mass_is_shape_times_height_squared_times_bulk() {
        // 24.2 kg/m² × 1.7² m² = 69.938 kg.
        assert_eq!(mass(242, 170, 1000), 69_938);
        assert_eq!(mass(242, 170, 1030), 69_938 * 1030 / 1000);
    }

    #[test]
    fn pace_is_the_three_quarter_power_of_the_mass() {
        assert_eq!(pace(70_000, 70_000), 100);
        // 2^¾ = 1.6818, 16^¾ = 8, (1/16)^¾ = 0.125.
        assert_eq!(pace(140_000, 70_000), 168);
        assert_eq!(pace(1_120_000, 70_000), 800);
        assert_eq!(pace(4_375, 70_000), 13);
        assert_eq!(pace(0, 70_000), 1, "at least 1");
    }
}
