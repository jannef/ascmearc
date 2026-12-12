//! Weapon skills in play: an actor's value and marks in every skill of
//! `data/weapon_skills.toml` ([`crate::content::WeaponSkillTable`]), and how they grow.
//!
//! - **Values** run 0 to [`MAX_VALUE`], the regular skills' scale (#2828): 100 is a master. A
//!   value's benefits are its curves' ([`WeaponSkillTable::benefit`]).
//! - **Held or not** (#2840): a skill at value 0 is not held; it does not exist for its owner
//!   (not listed, gives nothing). Its first mark adds it at value 1 ([`WeaponSkills::add_marks`]).
//! - **Marks** gather as the regular skills' do, on their scale (0 to 255, #3358): each use of
//!   a skill earns some ([`crate::content::MarkRules`], times the skill's `worth` at its value,
//!   [`WeaponSkillTable::worth`]), and a level-up roll spent on it ([`WeaponSkills::roll`],
//!   `World::roll_skill`) grows its value and spends half of them. Nothing rolls by itself. A skill's value comes only from its own rolls, starting values,
//!   talents, and the dev `weapon:` action: no skill raises another.
//!
//! Every actor has values (the player's from their race and class, a creature's from its type);
//! only the player trains. Values and marks are part of the world state (saved and hashed). The
//! player knows their own values and sees their marks as a bar; what a value gives stays hidden.

use crate::content::{WeaponSkillId, WeaponSkillTable};
use crate::dice::Dice;
use crate::rng::Rng;
use crate::skills::{Gain, RollRules};
pub use crate::skills::{MAX_VALUE, Trained};
use serde::{Deserialize, Serialize};

/// An actor's value and marks in every skill, by [`WeaponSkillId`]; a skill past the end is
/// not held (value 0, no marks). Serialized as the list, in skill order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WeaponSkills(Vec<Trained>);

impl WeaponSkills {
    /// Starting values: at least `value` in each skill given (the rest not held, no marks). The
    /// order does not matter.
    pub fn from_values(values: impl IntoIterator<Item = (WeaponSkillId, u16)>) -> Self {
        let mut skills = Self::default();
        for (id, value) in values {
            let entry = skills.entry(id);
            entry.value = entry.value.max(value.min(MAX_VALUE) as u8);
        }
        skills.0.truncate(
            (skills.0.iter())
                .rposition(|t| *t != Trained::default())
                .map_or(0, |i| i + 1),
        );
        skills
    }

    /// Whether no skill is held.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|t| *t == Trained::default())
    }

    /// The value and marks in skill `id`.
    pub fn get(&self, id: WeaponSkillId) -> Trained {
        self.0.get(usize::from(id.0)).copied().unwrap_or_default()
    }

    /// The value in skill `id`: 0 not held.
    pub fn value(&self, id: WeaponSkillId) -> u16 {
        u16::from(self.get(id).value)
    }

    /// Whether skill `id` is held (a value of 1 or more): listed, rolled on, and giving its
    /// benefits; one not held does not exist for its owner (#2840).
    pub fn holds(&self, id: WeaponSkillId) -> bool {
        self.value(id) > 0
    }

    /// Every skill with a value or marks, in skill order.
    pub fn trained(&self) -> impl Iterator<Item = (WeaponSkillId, Trained)> + '_ {
        (self.0.iter().enumerate())
            .filter(|(_, t)| **t != Trained::default())
            .map(|(i, t)| (WeaponSkillId(i as u8), *t))
    }

    fn entry(&mut self, id: WeaponSkillId) -> &mut Trained {
        let i = usize::from(id.0);
        if self.0.len() <= i {
            self.0.resize(i + 1, Trained::default());
        }
        &mut self.0[i]
    }

    /// Whether these values fit `table` (a save made with other content): no skill it does not
    /// have, no value past [`MAX_VALUE`], and no marks in one not held.
    pub fn is_valid_for(&self, table: &WeaponSkillTable) -> bool {
        self.trained()
            .all(|(id, t)| usize::from(id.0) < table.skills().len() && t.value > 0)
    }

    /// Skill `id` as `trained`, whatever it was (a test's or a restored run's).
    pub fn set(&mut self, id: WeaponSkillId, trained: Trained) {
        *self.entry(id) = trained;
    }

    /// Skill `id` reaches `value` (capped at [`MAX_VALUE`]), its marks starting again from 0.
    pub fn raise(&mut self, id: WeaponSkillId, value: u16) {
        let value = value.min(MAX_VALUE) as u8;
        self.set(id, Trained { value, marks: 0 });
    }

    /// Skill `id` raised to `value` if it holds less ([`WeaponSkills::raise`]: marks start
    /// again); a value held already is untouched (a floor, never a raise). Returns whether it
    /// rose (a talent's hand-out, Jack of all trades).
    pub fn raise_to(&mut self, id: WeaponSkillId, value: u16) -> bool {
        if self.value(id) >= value.min(MAX_VALUE) {
            return false;
        }
        self.raise(id, value);
        true
    }

    /// `marks` more in skill `id`, kept within 255 ([`Trained::add_marks`]); one not held is
    /// added at value 1 with them (#2840). They gather until a level-up roll spends them.
    pub fn add_marks(&mut self, id: WeaponSkillId, marks: u32) {
        let entry = self.entry(id);
        entry.value = entry.value.max(1);
        entry.add_marks(marks);
    }

    /// A roll of `rolled` on skill `id`, if held: the regular skills' growth
    /// ([`Trained::grow`]) by `gain` (the weapon table's). Returns the points gained, `None` if
    /// not held.
    pub fn roll(
        &mut self,
        id: WeaponSkillId,
        rolled: i32,
        gain: &Gain,
        rules: &RollRules,
    ) -> Option<u16> {
        if !self.holds(id) {
            return None;
        }
        Some(self.entry(id).grow(rolled, gain, rules))
    }
}

/// Starting values as data gives them: a fixed number or dice per skill (`{ long_blades = 20,
/// shield_bash = "1d11+9" }`), every result within 0 to [`MAX_VALUE`].
pub type ValueDice = Vec<(WeaponSkillId, Dice)>;

/// Rolls starting values from `rng`, in the order given (fixed numbers draw nothing); the same
/// skill twice adds up.
pub fn roll_values(
    values: &[(WeaponSkillId, Dice)],
    rng: &mut Rng,
    into: &mut Vec<(WeaponSkillId, i32)>,
) {
    for &(id, dice) in values {
        let rolled = dice.roll(rng);
        match into.iter_mut().find(|(s, _)| *s == id) {
            Some((_, value)) => *value += rolled,
            None => into.push((id, rolled)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    fn table() -> WeaponSkillTable {
        Content::builtin().expect("content").weapon_skills().clone()
    }

    fn id(table: &WeaponSkillTable, name: &str) -> WeaponSkillId {
        table.id(name).expect(name)
    }

    /// Skill scale (#2838): a weapon skill holds a value 0 to 255 (#3358).
    /// Its benefits are curves over value (#2839): long blades' to-hit rises by at most 1 from
    /// 30 to 40, so 37 reads what 30 does (its speed, a straight line since #2834, does not).
    #[test]
    fn long_blades_at_value_37_gives_rank_3s_to_hit() {
        let t = table();
        let long = id(&t, "long_blades");
        let skills = WeaponSkills::from_values([(long, 37)]);
        assert_eq!(skills.value(long), 37);
        let at = t.benefit(long, skills.value(long));
        assert_eq!(at.to_hit, t.benefit(long, 30).to_hit, "30's to-hit");
    }

    /// Skill scale slice 3 (#2840): a roll's result is divided by `gain`'s divisor at the value,
    /// rounded up: weapon skills from 70 to 89 add a quarter.
    #[test]
    fn a_roll_at_value_75_adds_a_quarter() {
        let t = table();
        let long = id(&t, "long_blades");
        assert_eq!(t.gain().divisor(75), 4);
        let mut skills = WeaponSkills::from_values([(long, 75)]);
        skills.set(
            long,
            Trained {
                value: 75,
                marks: 40,
            },
        );
        let rules = crate::skills::RollRules::default();
        assert_eq!(
            skills.roll(long, 9, t.gain(), &rules),
            Some(3),
            "9 / 4, rounded up"
        );
        assert_eq!(
            skills.get(long),
            Trained {
                value: 78,
                marks: 20
            }
        );
    }

    #[test]
    fn marks_gather_and_raise_only_their_own_skill() {
        let t = table();
        let (long, short, daggers) = (
            id(&t, "long_blades"),
            id(&t, "short_blades"),
            id(&t, "daggers"),
        );
        let mut skills = WeaponSkills::from_values([(long, 70)]);
        assert_eq!((skills.value(short), skills.value(daggers)), (0, 0));
        // Marks gather; a skill not held appears at 1 with them.
        skills.add_marks(short, 7);
        skills.add_marks(long, 200);
        assert_eq!(skills.get(short), Trained { value: 1, marks: 7 });
        assert_eq!(
            skills.get(long),
            Trained {
                value: 70,
                marks: 200
            }
        );
        // A roll on one spends its marks and raises it alone; none on a skill not held.
        let rules = crate::skills::RollRules::default();
        assert_eq!(skills.roll(long, 3, t.gain(), &rules), Some(1), "3 / 4");
        assert_eq!(skills.get(short), Trained { value: 1, marks: 7 });
        assert_eq!(skills.roll(daggers, 3, t.gain(), &rules), None);
        assert!(skills.raise_to(daggers, 40));
        assert!(!skills.raise_to(daggers, 30), "a floor, never a raise");
        assert_eq!(skills.trained().count(), 3);
    }

    #[test]
    fn starting_values_take_the_highest_and_validate() {
        let t = table();
        let (long, short) = (id(&t, "long_blades"), id(&t, "short_blades"));
        let skills = WeaponSkills::from_values([(short, 30), (long, 40)]);
        assert_eq!((skills.value(long), skills.value(short)), (40, 30));
        // Capped at the scale's top, 255 (#2828, #3358).
        let skills = WeaponSkills::from_values([(short, 10), (long, 1200), (short, 0)]);
        assert_eq!((skills.value(long), skills.value(short)), (255, 10));
        assert!(skills.is_valid_for(&t));
        assert!(WeaponSkills::default().is_empty());
        assert!(!skills.is_empty());
        let mut bad = WeaponSkills::default();
        *bad.entry(WeaponSkillId(200)) = Trained {
            value: 10,
            marks: 0,
        };
        assert!(!bad.is_valid_for(&t));
        let mut bad = WeaponSkills::default();
        *bad.entry(long) = Trained {
            value: 0,
            marks: 15,
        };
        assert!(!bad.is_valid_for(&t), "marks in a skill not held");
        let json =
            serde_json::to_string(&WeaponSkills::from_values([(short, 10)])).expect("serializes");
        assert!(
            json.starts_with('[') && json.contains("{\"value\":10,"),
            "{json}"
        );
    }
}
