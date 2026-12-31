//! The condition creature gear spawns in (`assets/data/gear_condition.toml`): the chances in
//! per mille that a piece is damaged, or Fine, Marvellous, or Masterwork, by default and by tribe
//! (a creature tag), and what damaged gear of each material group is called; and by item level
//! (`[[item_level]]`), the better make every source's arms and armour take at a higher
//! item level, and the more
//! often loot is set with a gem. The rule itself is
//! `crate::world::items::gear_condition`.

use super::{Content, ItemHarm};
use serde::Deserialize;
use std::collections::BTreeMap;

/// What the chances are out of.
pub const PER_MILLE: u32 = 1000;

/// The chances of one condition table, in per mille.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Odds {
    /// Damaged: its improvements gone and a point worse (`magic/worked.rs`).
    pub damaged: u16,
    /// One improvement.
    pub fine: u16,
    /// Two.
    pub marvellous: u16,
    /// Three.
    pub masterwork: u16,
}

impl Odds {
    /// The improvements a draw of `roll` (below [`PER_MILLE`]) gives, or `None` for damaged:
    /// `Some(0)` is as made.
    pub fn of(&self, roll: u32) -> Option<u8> {
        let bands = [self.damaged, self.fine, self.marvellous, self.masterwork];
        let mut below = 0;
        for (i, band) in bands.into_iter().enumerate() {
            below += u32::from(band);
            if roll < below {
                return (i > 0).then_some(i as u8);
            }
        }
        Some(0)
    }

    fn total(&self) -> u32 {
        u32::from(self.damaged) + self.improved()
    }

    /// The chances of an improvement, all three together.
    pub fn improved(&self) -> u32 {
        [self.fine, self.marvellous, self.masterwork]
            .into_iter()
            .map(u32::from)
            .sum()
    }

    /// These odds with `row`'s added to each improvement, damaged giving way to what they then
    /// leave of [`PER_MILLE`] (the loader keeps the improvements within it).
    pub fn with_row(&self, row: &ItemLevelRow) -> Odds {
        let fine = self.fine + row.fine;
        let marvellous = self.marvellous + row.marvellous;
        let masterwork = self.masterwork + row.masterwork;
        let improved = u32::from(fine) + u32::from(marvellous) + u32::from(masterwork);
        let room = u16::try_from(PER_MILLE.saturating_sub(improved)).unwrap_or(0);
        Odds {
            damaged: self.damaged.min(room),
            fine,
            marvellous,
            masterwork,
        }
    }
}

/// From an item level on, the better make and the gems of finds of a higher item
/// level: `fine`,
/// `marvellous`, and `masterwork` per mille added to every source's arms and armour (loot's own,
/// which is otherwise as made, and creature gear's tribe odds), `ornament` percent added to
/// loot's chance of a set gem (`gems.toml`'s `[[ornament]]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemLevelRow {
    /// The least item level the row is for (it holds up to the next row's).
    pub level: u8,
    #[serde(default)]
    pub fine: u16,
    #[serde(default)]
    pub marvellous: u16,
    #[serde(default)]
    pub masterwork: u16,
    /// Percent more of loot set with a gem, for the classes that are.
    #[serde(default)]
    pub ornament: u8,
}

impl ItemLevelRow {
    /// As odds: no damaged, the three improvements.
    pub fn odds(&self) -> Odds {
        Odds {
            damaged: 0,
            fine: self.fine,
            marvellous: self.marvellous,
            masterwork: self.masterwork,
        }
    }
}

/// One tribe's own odds.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TribeOdds {
    /// The creature tag that makes a creature of the tribe.
    #[serde(deserialize_with = "super::Ref::<super::TraitDef>::name")]
    pub tag: String,
    /// Its odds.
    #[serde(flatten)]
    pub odds: Odds,
}

/// The condition tables of creature gear.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GearConditions {
    /// The most improvements an item bears.
    pub most: u8,
    /// The odds of a creature of no listed tribe.
    pub default: Odds,
    /// The tribes, in file order: a creature takes the first whose tag it has.
    pub tribes: Vec<TribeOdds>,
    /// By material group, the kinds damaged gear of it may show (module `crate::gear_condition`
    /// says which one is taken); a group not listed is plainly "damaged".
    pub kinds: Vec<(String, Vec<ItemHarm>)>,
    /// By item level, ascending: what finds from each take besides ([`ItemLevelRow`]).
    pub item_level: Vec<ItemLevelRow>,
}

impl GearConditions {
    /// The odds of a creature: its first tribe's (`is` says whether it has a trait).
    pub fn odds(&self, is: impl Fn(&str) -> bool) -> Odds {
        (self.tribes.iter())
            .find(|t| is(&t.tag))
            .map_or(self.default, |t| t.odds)
    }

    /// The kinds damaged gear of material group `group` may show.
    pub fn kinds(&self, group: Option<&str>) -> &[ItemHarm] {
        (self.kinds.iter())
            .find(|(g, _)| Some(g.as_str()) == group)
            .map_or(&[], |(_, kinds)| kinds.as_slice())
    }

    /// What finds at item level `level` take besides: the last `[[item_level]]` row whose level it
    /// has reached, else nothing.
    pub fn at_item_level(&self, level: u8) -> ItemLevelRow {
        (self.item_level.iter())
            .rev()
            .find(|d| d.level <= level.max(1))
            .copied()
            .unwrap_or_default()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    most: u8,
    default: Odds,
    #[serde(default)]
    tribe: Vec<TribeOdds>,
    #[serde(default)]
    kinds: BTreeMap<String, Vec<ItemHarm>>,
    #[serde(default)]
    item_level: Vec<ItemLevelRow>,
}

impl super::table::Rules for GearConditions {
    const PATH: &'static str = "data/gear_condition.toml";
    type File = File;

    /// Parses `data/gear_condition.toml` against `content` (its materials and creatures loaded):
    /// [`GearConditions::checked`]'s checks, then every `[kinds]` key a material's `group`
    /// and every tribe's tag one a creature carries, so a misspelt `mettal` is an error,
    /// not a table that never matches.
    fn resolve(file: File, content: &Content) -> Result<Self, String> {
        let rules = Self::checked(file)?;
        for (group, _) in &rules.kinds {
            let known = (content.materials.iter()).any(|m| m.group.as_deref() == Some(group));
            if !known {
                return Err(format!("`[kinds]`: no material is of the group `{group}`"));
            }
        }
        Ok(rules)
    }
}

impl GearConditions {
    /// Parses the file alone: odds that add up to at most [`PER_MILLE`] (a roll out of it falls
    /// in one band), each tribe's tag once; `[[item_level]]` rows by rising level, each one's
    /// improvements with any table's within [`PER_MILLE`], its `ornament` at most 100.
    fn checked(parsed: File) -> Result<Self, String> {
        let check = |name: &str, odds: &Odds| {
            (odds.total() <= PER_MILLE)
                .then_some(())
                .ok_or_else(|| format!("`{name}`'s chances add up to more than {PER_MILLE}"))
        };
        check("default", &parsed.default)?;
        let mut tribes: Vec<TribeOdds> = Vec::new();
        for spec in parsed.tribe {
            check(&spec.tag, &spec.odds)?;
            if tribes.iter().any(|t| t.tag == spec.tag) {
                return Err(format!("tribe `{}` is listed twice", spec.tag));
            }
            tribes.push(spec);
        }
        let mut last = 0;
        for row in &parsed.item_level {
            let level = row.level;
            if level <= last {
                return Err(format!(
                    "`[[item_level]]` level {level} does not rise above the row before"
                ));
            }
            last = level;
            let most = (tribes.iter().map(|t| t.odds.improved()))
                .chain([parsed.default.improved()])
                .max()
                .unwrap_or(0);
            if most + row.odds().improved() > PER_MILLE {
                return Err(format!(
                    "`[[item_level]]` level {level}'s improvements with a table's add up to more \
                     than {PER_MILLE}"
                ));
            }
            if row.ornament > 100 {
                return Err(format!(
                    "`[[item_level]]` level {level}'s `ornament` is over 100"
                ));
            }
        }
        Ok(Self {
            most: parsed.most,
            default: parsed.default,
            tribes,
            kinds: parsed.kinds.into_iter().collect(),
            item_level: parsed.item_level,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::Rules as _;
    use crate::test_support::refused_by;

    #[test]
    fn a_roll_falls_in_its_band() {
        let odds = Odds {
            damaged: 300,
            fine: 40,
            marvellous: 8,
            masterwork: 2,
        };
        let of = |r| odds.of(r);
        assert_eq!(
            [of(0), of(299), of(300), of(339)],
            [None, None, Some(1), Some(1)]
        );
        assert_eq!(
            [of(340), of(347), of(348), of(349)],
            [Some(2), Some(2), Some(3), Some(3)]
        );
        assert_eq!((of(350), of(999)), (Some(0), Some(0)));
    }

    #[test]
    fn item_level_rows_rise_and_add_to_the_odds() {
        let text = "most = 3\n[default]\ndamaged = 900\nfine = 40\nmarvellous = 0\nmasterwork = 0\n\
                    [[item_level]]\nlevel = 4\nfine = 60\nornament = 2\n\
                    [[item_level]]\nlevel = 8\nfine = 100\nmarvellous = 50\n";
        let rules = GearConditions::read(text, &Default::default()).expect("parses");
        assert_eq!(rules.at_item_level(3), ItemLevelRow::default());
        assert_eq!(
            (rules.at_item_level(4).fine, rules.at_item_level(7).ornament),
            (60, 2)
        );
        assert_eq!(rules.at_item_level(99).marvellous, 50);
        let better = rules.default.with_row(&rules.at_item_level(8));
        // 190 improved: damaged gives way to the 810 left.
        assert_eq!(
            (better.damaged, better.fine, better.marvellous),
            (810, 140, 50)
        );
        refused_by(
            |text| GearConditions::read(text, &Default::default()),
            &[
                (
                    text.replace("level = 8", "level = 4"),
                    "does not rise above the row before",
                ),
                (
                    text.replace("marvellous = 50", "marvellous = 950"),
                    "add up to more than",
                ),
            ],
        );
    }
}
