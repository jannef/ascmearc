//! A spell's table: what a known spell gains as its caster's value in it grows,
//! written in the spell's own file as `[spell.ranks]`, one entry a point with what reaching that
//! point **adds** (the `spells/README.toml`). Entry `"N"` is the point at value **10·N** (2 to
//! 10: values 20 to 100); value 10, a spell as learned, has nothing. The entries are cumulative,
//! and each field runs straight between neighbouring points, its whole points only (rounded toward
//! nothing), and stays level from value 100 on: [`Ranks::at_value`], one [`SpellMods`]. A spell
//! with no table gains nothing from its value. Only an own cast reads it
//! (`world/magic/spell_value.rs`): a scroll or a wand casts at value 10.
//!
//! An entry is checked as it loads, like a ladder: only what the spell could read (a roll's
//! fields on a spell that rolls, reach on a spell with one, a radius on a burst, degrees on a
//! status or a summon, to-hit and threat on a spell that rolls to hit), and never empty. Nothing
//! bounds how much an entry adds (the spell scaling design, decision 16).

use super::SpellMods;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The last entry's key: the table's point at value 100, where it levels.
const LAST_POINT: u8 = 10;

/// How many points of value one entry's key stands for: `"N"` is the point at value 10·N.
const POINT_VALUE: u8 = 10;

/// One point's entry as a spell file writes it: each field what reaching the point adds (the
/// README), every one optional.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RankSpec {
    /// Faces rerolled: a die showing this or less is drawn once more.
    pub reroll: u32,
    /// Every die this many sides bigger.
    pub sides: u32,
    /// This many dice more.
    pub dice: u32,
    /// Added to the roll.
    pub bonus: i32,
    /// Cells farther on a range or a length.
    pub cells: i32,
    /// Cells wider on a burst's radius.
    pub radius: i32,
    /// Degrees longer a buff or a hex, minutes longer a summon.
    pub degrees: i32,
    /// Percent off the mana.
    pub mana_off: i32,
    /// Percent off the casting time.
    pub time_off: i32,
    /// Added to the attack roll.
    pub to_hit: i32,
    /// The threat range this much wider: a natural roll this far below 22 threatens a critical.
    pub threat: i32,
}

impl RankSpec {
    /// Whether it adds anything.
    fn is_empty(&self) -> bool {
        *self == RankSpec::default()
    }

    /// What it adds, as the hooks read it.
    fn mods(&self) -> SpellMods {
        SpellMods {
            reroll: self.reroll,
            sides: self.sides,
            dice: self.dice,
            bonus: self.bonus,
            cells: self.cells,
            radius_cells: self.radius,
            degrees: self.degrees,
            cost: -self.mana_off,
            time: -self.time_off,
            to_hit: self.to_hit,
            threat: self.threat,
            ..SpellMods::default()
        }
    }
}

/// Which dimensions a spell has, what its table's entries are checked against (its ladders' bases
/// and whether it rolls to hit).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct RankBases {
    /// It rolls something: harm, healing, or a summon's count.
    pub(super) roll: bool,
    /// It has a range or a length.
    pub(super) reach: bool,
    /// It is a burst.
    pub(super) radius: bool,
    /// It lays a status or calls for minutes.
    pub(super) degrees: bool,
    /// It rolls to hit.
    pub(super) to_hit: bool,
}

/// A spell's table: what each point from 2 (value 20) adds, in order. Empty for a spell whose
/// value gives nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ranks {
    steps: Vec<(u8, SpellMods)>,
}

impl Ranks {
    /// Whether no point adds anything.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Each point that adds something (its key: value ÷ 10), with what reaching it adds, the
    /// lowest first.
    pub fn steps(&self) -> &[(u8, SpellMods)] {
        &self.steps
    }

    /// Everything a cast at `value` has gained (module docs): the entries of the points at or
    /// below it, summed, and of the next point the share `value` has come toward it, each field
    /// its whole points only; level from value 100 ([`LAST_POINT`]).
    pub fn at_value(&self, value: u8) -> SpellMods {
        let top = LAST_POINT * POINT_VALUE;
        let value = value.min(top);
        let (point, part) = (value / POINT_VALUE, value % POINT_VALUE);
        let mut sum = SpellMods::default();
        for (key, mods) in &self.steps {
            if *key <= point {
                sum.add(mods);
            } else if *key == point + 1 && part > 0 {
                sum.add(&share(mods, i32::from(part), i32::from(POINT_VALUE)));
            }
        }
        sum
    }

    /// `[spell.ranks]` as written (`"2" = { ... }`), checked against `bases` (module docs).
    pub(super) fn parse(
        table: BTreeMap<String, RankSpec>,
        bases: RankBases,
    ) -> Result<Self, String> {
        let mut steps = Vec::with_capacity(table.len());
        for (key, spec) in table {
            let point: u8 = (key.parse().ok())
                .filter(|r| (2..=LAST_POINT).contains(r))
                .ok_or_else(|| {
                    format!("ranks: `{key}` is no point: the points are 2 to {LAST_POINT}")
                })?;
            if spec.is_empty() {
                return Err(format!("ranks: point {point} adds nothing"));
            }
            let needs = |given: bool, has: bool, what: &str, why: &str| {
                if given && !has {
                    Err(format!("ranks: point {point}: `{what}` is for {why}"))
                } else {
                    Ok(())
                }
            };
            let rolls = spec.reroll > 0 || spec.sides > 0 || spec.dice > 0 || spec.bonus != 0;
            needs(
                rolls,
                bases.roll,
                "reroll, sides, dice, bonus",
                "a spell that rolls (a `damage`, a `heal`, or a `summon`)",
            )?;
            needs(
                spec.cells != 0,
                bases.reach,
                "cells",
                "a spell with a `range` or a `length`",
            )?;
            needs(spec.radius != 0, bases.radius, "radius", "a `burst`")?;
            needs(
                spec.degrees != 0,
                bases.degrees,
                "degrees",
                "a spell with a status or a summon's minutes",
            )?;
            needs(
                spec.to_hit != 0 || spec.threat != 0,
                bases.to_hit,
                "to_hit, threat",
                "a spell that rolls to hit (an `attack` or `touch` damage spell)",
            )?;
            steps.push((point, spec.mods()));
        }
        steps.sort_by_key(|(point, _)| *point);
        Ok(Ranks { steps })
    }
}

/// `num`/`den` of the table fields of `mods` (what a share of the way to a point gives), each
/// field's whole points only, rounded toward nothing.
fn share(mods: &SpellMods, num: i32, den: i32) -> SpellMods {
    let of = |n: i32| n * num / den;
    let of_u = |n: u32| u32::try_from(of(i32::try_from(n).unwrap_or(i32::MAX))).unwrap_or(0);
    SpellMods {
        reroll: of_u(mods.reroll),
        sides: of_u(mods.sides),
        dice: of_u(mods.dice),
        bonus: of(mods.bonus),
        cells: of(mods.cells),
        radius_cells: of(mods.radius_cells),
        degrees: of(mods.degrees),
        cost: of(mods.cost),
        time: of(mods.time),
        to_hit: of(mods.to_hit),
        threat: of(mods.threat),
        ..SpellMods::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> BTreeMap<String, RankSpec> {
        toml::from_str(text).expect("a table")
    }

    const ALL: RankBases = RankBases {
        roll: true,
        reach: true,
        radius: true,
        degrees: true,
        to_hit: true,
    };

    #[test]
    fn the_points_are_cumulative_and_in_order() {
        let ranks = Ranks::parse(
            table("5 = { cells = 1 }\n2 = { bonus = 1 }\n9 = { dice = 1, mana_off = 10 }\n"),
            ALL,
        )
        .expect("parses");
        let steps: Vec<u8> = ranks.steps().iter().map(|(r, _)| *r).collect();
        assert_eq!(steps, vec![2, 5, 9]);
        assert_eq!(ranks.at_value(10), SpellMods::default());
        assert_eq!(ranks.at_value(40).bonus, 1);
        assert_eq!(ranks.at_value(40).cells, 0);
        let ninety = ranks.at_value(90);
        assert_eq!(
            (ninety.bonus, ninety.cells, ninety.dice, ninety.cost),
            (1, 1, 1, -10)
        );
        assert_eq!(ranks.at_value(100), ninety);
    }

    #[test]
    fn between_points_each_field_runs_straight_in_whole_points() {
        let ranks = Ranks::parse(
            table("2 = { bonus = 3, mana_off = 10 }\n3 = { dice = 1, cells = 5, degrees = 9 }\n"),
            ALL,
        )
        .expect("parses");
        // Value 15 is half way to the point at 20: half of each field, toward nothing.
        let fifteen = ranks.at_value(15);
        assert_eq!((fifteen.bonus, fifteen.cost), (1, -5));
        // Value 27: the point at 20 whole, and seven tenths of the way to 30.
        let at = ranks.at_value(27);
        assert_eq!((at.bonus, at.cost, at.dice, at.cells), (3, -10, 0, 3));
        assert_eq!(at.degrees, 6);
        assert_eq!(ranks.at_value(9), SpellMods::default(), "below 10: nothing");
    }

    /// No spell's table adds degrees its status cannot hold, for a caster at the base severity.
    #[test]
    fn no_degree_a_table_adds_is_lost_to_the_statuss_most() {
        let content = crate::test_support::builtin();
        let mut laid = 0;
        for spell in content.spells() {
            let Some((status, base)) = spell.effect.laid() else {
                continue;
            };
            let added = spell.ranks.at_value(LAST_POINT * POINT_VALUE).degrees;
            let most = i32::from(content.status(status).max);
            assert!(i32::from(base) + added <= most, "{}: past {most}", spell.id);
            laid += usize::from(added > 0);
        }
        assert!(laid > 0, "some spell's table adds degrees");
    }

    #[test]
    fn the_table_is_level_from_value_100() {
        let ranks = Ranks::parse(table("10 = { bonus = 4 }"), ALL).expect("parses");
        assert_eq!(ranks.at_value(95).bonus, 2);
        assert_eq!(ranks.at_value(100).bonus, 4);
        assert_eq!(ranks.at_value(255), ranks.at_value(100));
    }

    #[test]
    fn a_point_outside_two_to_ten_or_empty_is_refused() {
        for (text, why) in [
            ("1 = { bonus = 1 }", "no point"),
            ("11 = { bonus = 1 }", "no point"),
            ("two = { bonus = 1 }", "no point"),
            ("3 = { }", "adds nothing"),
        ] {
            let err = Ranks::parse(table(text), ALL).expect_err(text);
            assert!(err.contains(why), "{text}: {err}");
        }
    }

    #[test]
    fn a_field_the_spell_could_never_read_is_refused() {
        let none = RankBases::default();
        for (text, what) in [
            ("2 = { bonus = 1 }", "bonus"),
            ("2 = { cells = 1 }", "cells"),
            ("2 = { radius = 1 }", "radius"),
            ("2 = { degrees = 1 }", "degrees"),
            ("2 = { to_hit = 1 }", "to_hit"),
            ("2 = { threat = 1 }", "threat"),
        ] {
            let err = Ranks::parse(table(text), none).expect_err(text);
            assert!(err.contains(what), "{text}: {err}");
        }
        // Mana and time are every spell's.
        let ranks = Ranks::parse(table("2 = { mana_off = 10, time_off = 25 }"), none);
        let mods = ranks.expect("parses").at_value(20);
        assert_eq!((mods.cost, mods.time), (-10, -25));
    }
}
