//! Skill affinities (the owner, #4019): how easily a class (`data/classes/`), a race
//! (`data/races.toml`), and a birth sign's animal and element (`data/horoscope.toml`) learn each
//! skill, weapon skill, and style, as `affinity = { stealth = 2, melee = -1 }`. A character's
//! add up ([`crate::world::affinity`]), and the sum moves how fast a skill's value halves its marks
//! at a level-up roll ([`crate::skills::RollRules::counted`]): their one effect. Nothing is trained
//! by one.

use super::{Content, SpellId, WeaponSkillDef, WeaponSkillId};
use crate::skills::{Effect, SkillId};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// A skill a roll is made on: a regular skill, a weapon skill or style, or a spell
/// known, the one path of all three ([`crate::world::skill_roll`], `World::roll_skill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillRef {
    Skill(SkillId),
    Weapon(WeaponSkillId),
    Spell(SpellId),
}

/// What a character's affinity for a skill is held within, whatever it adds up to.
pub const AFFINITY: RangeInclusive<i32> = -4..=6;

/// What an affinity is for: one skill, or a group of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Learnt {
    Skill(SkillId),
    Weapon(WeaponSkillId),
    Group(AffinityGroup),
}

/// A group of skills an affinity may name; it adds to those of the skills in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffinityGroup {
    /// Every skill, weapon skill, and style.
    All,
    /// The weapons held in a hand, bare hands, and shield bashing.
    Melee,
    /// Launchers and throwing.
    Missile,
    Armour,
    /// The fighting styles, but not the caster styles.
    Styles,
    /// The schools of magic.
    Schools,
}

impl AffinityGroup {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Melee,
        Self::Missile,
        Self::Armour,
        Self::Styles,
        Self::Schools,
    ];

    /// Its id in the data.
    pub fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Melee => "melee",
            Self::Missile => "missile",
            Self::Armour => "armour",
            Self::Styles => "styles",
            Self::Schools => "schools",
        }
    }

    fn holds_weapon(self, def: &WeaponSkillDef) -> bool {
        use super::Role;
        match self {
            Self::All => true,
            Self::Melee => matches!(def.role, Role::Melee | Role::Unarmed | Role::ShieldBash),
            Self::Missile => matches!(def.role, Role::Launcher | Role::Thrown),
            Self::Armour => def.role == Role::Armour,
            Self::Styles => def.style.as_ref().is_some_and(|s| !s.casts()),
            Self::Schools => false,
        }
    }
}

/// The affinities one class, race, or part of a sign has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Affinities(Vec<(Learnt, i32)>);

impl Affinities {
    /// `spec` with its names known in `content` and its numbers within [`AFFINITY`], the best
    /// learnt first.
    pub(super) fn resolve(spec: &BTreeMap<String, i32>, content: &Content) -> Result<Self, String> {
        let mut rows = Vec::with_capacity(spec.len());
        for (name, &value) in spec {
            let learnt = (content.skill_id(name).map(Learnt::Skill))
                .or_else(|| content.weapon_skills.id(name).map(Learnt::Weapon))
                .or_else(|| {
                    let group = AffinityGroup::ALL.into_iter().find(|g| g.id() == name);
                    group.map(Learnt::Group)
                })
                .ok_or_else(|| format!("affinity: unknown skill `{name}`"))?;
            if value == 0 || !AFFINITY.contains(&value) {
                return Err(format!(
                    "affinity: {name} {value} is not within {} to {}, or is 0",
                    AFFINITY.start(),
                    AFFINITY.end()
                ));
            }
            rows.push((learnt, value));
        }
        rows.sort_by_key(|&(_, value)| std::cmp::Reverse(value));
        Ok(Self(rows))
    }

    /// Each row as the data gives it, the best learnt first.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (Learnt, i32)> + '_ {
        self.0.iter().copied()
    }

    /// The affinity for `skill`: its own row and those of the groups it is in. A spell takes
    /// its school's.
    pub fn of(&self, content: &Content, skill: SkillRef) -> i32 {
        let skill = match skill {
            SkillRef::Spell(id) => match content.skill_id(content.spell(id).school.id()) {
                Some(school) => SkillRef::Skill(school),
                None => return 0,
            },
            other => other,
        };
        let covers = |learnt: Learnt| match (learnt, skill) {
            (Learnt::Skill(id), SkillRef::Skill(of)) => id == of,
            (Learnt::Weapon(id), SkillRef::Weapon(of)) => id == of,
            (Learnt::Group(group), SkillRef::Weapon(of)) => {
                group.holds_weapon(content.weapon_skills().skill(of))
            }
            (Learnt::Group(group), SkillRef::Skill(of)) => match group {
                AffinityGroup::All => true,
                AffinityGroup::Schools => {
                    let benefits = &content.skill(of).benefits;
                    benefits.iter().any(|b| b.effect == Effect::School)
                }
                _ => false,
            },
            _ => false,
        };
        self.iter()
            .filter(|&(l, _)| covers(l))
            .map(|(_, v)| v)
            .sum()
    }
}
