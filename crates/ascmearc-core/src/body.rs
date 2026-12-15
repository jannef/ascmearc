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
    let player = content.ids().player.map_or(0, |p| content.creature(p).weight);
    if let Some(species) = character.species {
        return u64::from(content.creature(species).weight);
    }
    match content.race(&character.spec.race).and_then(|r| r.body) {
        Some(body) if character.height > 0 => {
            let bulk = bulk(&content.races().bulk, strength_toughness(stats));
            mass(body.shape, character.height, bulk)
        }
        _ => u64::from(player),
    }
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
