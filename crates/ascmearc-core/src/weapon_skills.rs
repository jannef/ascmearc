//! Weapon skills in play: an actor's value and marks in every skill of
//! `data/weapon_skills.toml` ([`crate::content::WeaponSkillTable`]), and how they grow.
//!
//! - **Values** run 0 to [`MAX_VALUE`], the regular skills' scale (#2828): 100 is a master, and
//!   what was rank r is value 10·r ([`STEP`]). A value's benefits are its step's
//!   ([`WeaponSkillTable::benefit`]).
//! - **Marks**: each use of a skill earns marks ([`crate::content::MarkRules`]); when they reach
//!   what the curve asks for the next step, the skill gains it, [`STEP`] more
//!   ([`WeaponSkills::train`]), and the marks left over count toward the one after. A skill's
//!   value comes only from its own training, starting values, talents, and the dev `weapon:`
//!   action: no skill raises another.
//!
//! Every actor has values (the player's from their race and class, a creature's from its type);
//! only the player trains. Values and marks are part of the world state (saved and hashed). The
//! player knows their own values and sees their marks as a bar; what a value gives stays hidden.

use crate::content::{STEP, WeaponSkillId, WeaponSkillTable};
use crate::dice::Dice;
use crate::rng::Rng;
pub use crate::skills::{MAX_VALUE, Trained};
use serde::{Deserialize, Serialize};

/// An actor's value and marks in every skill, by [`WeaponSkillId`]; a skill past the end is
/// untrained (value 0, no marks). Serialized as the list, in skill order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WeaponSkills(Vec<Trained>);

impl WeaponSkills {
    /// Starting values: at least `value` in each skill given (the rest untrained, no marks). The
    /// order does not matter.
    pub fn from_values(values: impl IntoIterator<Item = (WeaponSkillId, u16)>) -> Self {
        let mut skills = Self::default();
        for (id, value) in values {
            let entry = skills.entry(id);
            entry.value = entry.value.max(value.min(MAX_VALUE));
        }
        skills.0.truncate(
            (skills.0.iter())
                .rposition(|t| *t != Trained::default())
                .map_or(0, |i| i + 1),
        );
        skills
    }

    /// Whether every skill is untrained.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|t| *t == Trained::default())
    }

    /// The value and marks in skill `id`.
    pub fn get(&self, id: WeaponSkillId) -> Trained {
        self.0.get(usize::from(id.0)).copied().unwrap_or_default()
    }

    /// The value in skill `id`: 0 untrained.
    pub fn value(&self, id: WeaponSkillId) -> u16 {
        self.get(id).value
    }

    /// Whether skill `id` of `table` is listed for its owner: always, unless it is `hidden`
    /// (Two Shields), which shows from its first marks (or a value).
    pub fn shows(&self, table: &WeaponSkillTable, id: WeaponSkillId) -> bool {
        !table.skill(id).hidden || self.get(id) != Trained::default()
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
    /// have, no value past [`MAX_VALUE`], and no more marks than the next step asks for.
    pub fn is_valid_for(&self, table: &WeaponSkillTable) -> bool {
        self.trained().all(|(id, t)| {
            usize::from(id.0) < table.skills().len()
                && t.value <= MAX_VALUE
                && table
                    .need(id, t.value)
                    .map_or(t.marks == 0, |need| t.marks < need)
        })
    }

    /// Skill `id` reaches `value` (capped at [`MAX_VALUE`]), its marks starting again from 0.
    pub fn raise(&mut self, id: WeaponSkillId, value: u16) {
        *self.entry(id) = Trained {
            value: value.min(MAX_VALUE),
            marks: 0,
        };
    }

    /// Skill `id` raised to `value` if it holds less ([`WeaponSkills::raise`]: marks start
    /// again); a value held already is untouched (a floor, never a raise). Returns whether it
    /// rose (a talent's hand-out, Travelled hands).
    pub fn raise_to(&mut self, id: WeaponSkillId, value: u16) -> bool {
        if self.value(id) >= value.min(MAX_VALUE) {
            return false;
        }
        self.raise(id, value);
        true
    }

    /// `marks` more in skill `id`. When they reach what the next step asks for, it gains
    /// [`STEP`] and the marks left over count toward the one after (one step at a time).
    /// Returns whether it rose; never past the last step of its curve.
    pub fn train(&mut self, table: &WeaponSkillTable, id: WeaponSkillId, marks: u32) -> bool {
        let now = self.get(id);
        let Some(need) = table.need(id, now.value) else {
            return false;
        };
        let total = now.marks.saturating_add(marks);
        if total < need {
            self.entry(id).marks = total;
            return false;
        }
        let value = now.value + STEP;
        self.raise(id, value);
        let next = table.need(id, value).unwrap_or(1);
        self.entry(id).marks = (total - need).min(next - 1);
        true
    }

    /// `marks` more in skill `id`, never a step: they stop one short of what the next step asks
    /// for (a background story's); none past the last step.
    pub fn add_marks(&mut self, table: &WeaponSkillTable, id: WeaponSkillId, marks: u32) {
        let now = self.get(id);
        if let Some(need) = table.need(id, now.value) {
            self.entry(id).marks = now.marks.saturating_add(marks).min(need.saturating_sub(1));
        }
    }

    /// How far skill `id` is toward its next step: the marks it has and the marks it needs;
    /// `None` past the last step.
    pub fn progress(&self, table: &WeaponSkillTable, id: WeaponSkillId) -> Option<(u32, u32)> {
        let now = self.get(id);
        table.need(id, now.value).map(|need| (now.marks, need))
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

    /// Skill scale (#2838): a weapon skill holds a value 0 to 999, old rank r being value 10·r.
    /// Its benefits are curves over value (#2839): long blades' lists rise by at most 1 from 30
    /// to 40, so 37 reads what 30 does.
    #[test]
    fn long_blades_at_value_37_gives_rank_3s_to_hit() {
        let t = table();
        let long = id(&t, "long_blades");
        let skills = WeaponSkills::from_values([(long, 37)]);
        assert_eq!(skills.value(long), 37);
        let at = t.benefit(long, skills.value(long));
        assert_eq!(at, t.benefit(long, 30), "30's benefits");
        assert_eq!(
            (at.to_hit, at.damage),
            (2, 1),
            "rank 3's, not rank 4's damage 2"
        );
    }

    #[test]
    fn marks_gain_steps_along_the_curve() {
        let t = table();
        let long = id(&t, "long_blades");
        let mut skills = WeaponSkills::default();
        assert!(!skills.train(&t, long, 14));
        assert_eq!(
            skills.get(long),
            Trained {
                value: 0,
                marks: 14
            }
        );
        assert_eq!(skills.progress(&t, long), Some((14, 15)));
        // The 15th mark gains value 10; three left over count toward 20 (45).
        assert!(skills.train(&t, long, 4));
        assert_eq!(
            skills.get(long),
            Trained {
                value: 10,
                marks: 3
            }
        );
        assert_eq!(skills.progress(&t, long), Some((3, 45)));
        // One step at a time: a flood of marks stops short of the step after.
        skills.train(&t, long, 10_000);
        assert_eq!(
            skills.get(long),
            Trained {
                value: 20,
                marks: 189
            }
        );
        // Value 100 is the last step: no more marks.
        let mut master = WeaponSkills::from_values([(long, 100)]);
        assert!(!master.train(&t, long, 1_000_000));
        assert_eq!(
            master.get(long),
            Trained {
                value: 100,
                marks: 0
            }
        );
        assert_eq!(master.progress(&t, long), None);
        // Missile weapons need fewer marks.
        let bows = id(&t, "bows");
        assert!(t.need(bows, 0) < t.need(long, 0));
    }

    #[test]
    fn a_step_raises_only_its_own_skill() {
        let t = table();
        let (long, short, daggers) = (
            id(&t, "long_blades"),
            id(&t, "short_blades"),
            id(&t, "daggers"),
        );
        let mut skills = WeaponSkills::from_values([(long, 70)]);
        assert_eq!((skills.value(short), skills.value(daggers)), (0, 0));
        skills.train(&t, short, 7);
        let need = t.need(long, 70).expect("a next step");
        assert!(skills.train(&t, long, need));
        assert_eq!(skills.value(long), 80);
        assert_eq!(skills.get(short), Trained { value: 0, marks: 7 });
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
        // Capped at the scale's top, 999 (#2828: what was rank 10, the cap before).
        let skills = WeaponSkills::from_values([(short, 10), (long, 1200), (short, 0)]);
        assert_eq!((skills.value(long), skills.value(short)), (999, 10));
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
        assert!(!bad.is_valid_for(&t), "15 marks would have been value 10");
        let json =
            serde_json::to_string(&WeaponSkills::from_values([(short, 10)])).expect("serializes");
        assert!(
            json.starts_with('[') && json.contains("{\"value\":10}"),
            "{json}"
        );
    }
}
