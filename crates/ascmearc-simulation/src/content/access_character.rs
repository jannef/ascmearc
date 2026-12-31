//! Content's accessors for characters: races, names, classes, skills, talents,
//! experience, the horoscope, and weapon skills.

use super::{
    ClassActive, ClassDef, CombatStance, Content, CreatureDef, Flavour, Horoscope, Lucky, Names,
    ProfaneTable, RaceDef, Races, Sign, SignActive, SkillDef, SkillGroup, SpellData, SpellId,
    StanceDef, TalentBook, TalentDef, TalentEffect, WeaponAbility, WeaponAbilityId, WeaponSkillId,
};
use crate::dice::Dice;
use crate::skills::Ladder;
use crate::skills::RollRules;
use crate::skills::SkillId;
use crate::talent::{AllyEffect, MartialEffect};

impl Content {
    /// What combat stance `stance` does.
    pub fn stance_def(&self, stance: CombatStance) -> &StanceDef {
        self.stances.get(stance)
    }

    /// The races of `data/races.toml`, in the order offered.
    pub fn races(&self) -> &Races {
        &self.races
    }

    /// The race with id `id`.
    pub fn race(&self, id: &str) -> Option<&RaceDef> {
        self.races.list.named(id)
    }

    /// The names offered to new characters, by race (`data/names.toml`).
    pub fn names(&self) -> &Names {
        &self.names
    }

    /// The classes of `data/classes/`, in the order offered (none without the files).
    pub fn classes(&self) -> &[ClassDef] {
        &self.classes
    }

    /// The class with id `id`.
    pub fn class(&self, id: &str) -> Option<&ClassDef> {
        self.classes.iter().find(|c| c.id == id)
    }

    /// The callings of `data/callings/`: in a class's shape, what a creature is by trade (an
    /// archer, an officer). A template of the calling layer ([`super::Changes::class`]) or
    /// its own entry gives one to a creature type; no player is offered one.
    pub fn callings(&self) -> &[ClassDef] {
        &self.callings
    }

    /// The calling creature type `def` rises by, if it has one; the mindless dead forgot theirs.
    pub fn calling_of(&self, def: &CreatureDef) -> Option<&ClassDef> {
        (self.callings.named(def.class.as_ref()?)).filter(|_| {
            !(def.traits.has(super::Trait::Mindless) && def.traits.has(super::Trait::Undead))
        })
    }

    /// The level creature type `def` has before its calling's: where one starts, to rise to the
    /// type's own ([`crate::world::Actor::grow_to`]).
    pub fn born_level(&self, def: &CreatureDef) -> u8 {
        (def.layered.as_ref()).map_or(def.level, |l| self.creature(l.base).level)
    }

    /// The classes character creation offers a character of race `race`, in the order offered:
    /// none hidden or refused to them; none for an unknown race.
    pub fn classes_offered(&self, race: &str) -> Vec<&ClassDef> {
        let Some(race) = self.race(race) else {
            return Vec::new();
        };
        (self.classes.iter())
            .filter(|c| c.offered_to(race))
            .collect()
    }

    /// The birth sign's gift that is active `active`: the talent of the stars tree with its
    /// effect (its name and description are the abilities menu's).
    pub fn sign_active(&self, active: SignActive) -> Option<&TalentDef> {
        (self.talents.iter())
            .map(|(_, def)| def)
            .find(|def| def.effects.iter().any(|e| e.sign_active() == Some(active)))
    }

    /// The class ability that is active `active`: the talent of the class tree with its effect
    /// (shared by the classes that have it; its name and description are the menu's). Where
    /// several talents carry it (Rage and the Howl's stages of it), the one of its id.
    pub fn class_active(&self, active: ClassActive) -> Option<&TalentDef> {
        let carries = |def: &&TalentDef| def.effects.iter().any(|e| e.active() == Some(active));
        let mut carriers = (self.talents.iter()).map(|(_, def)| def).filter(carries);
        let first = carriers.next()?;
        Some(
            (std::iter::once(first).chain(carriers))
                .find(|d| d.id == active.id())
                .unwrap_or(first),
        )
    }

    /// What the warrior's Charge costs (`world/classes/charge.rs`), as its talent says: the stamina
    /// every charge costs, and what the first cell moved costs on top (the second twice that, the
    /// third three times, and so on: `charge.rs::charge_price`).
    pub fn charge_cost(&self) -> Option<(u16, u16)> {
        let def = self.class_active(ClassActive::Charge)?;
        let per_cell = def.effects.iter().find_map(|e| match e {
            TalentEffect::Martial(MartialEffect::Charge { per_cell }) => Some(*per_cell),
            _ => None,
        })?;
        Some((def.resource.map_or(0, |r| r.amount), per_cell))
    }

    /// How far Sic 'em reaches (`world/allies/sic.rs`), as its talent says.
    pub fn sic_range(&self) -> Option<i32> {
        (self.class_active(ClassActive::Sic)?.effects.iter()).find_map(|e| match e {
            TalentEffect::Ally(AllyEffect::Sic { range, .. }) => Some(*range),
            _ => None,
        })
    }

    /// The spell `spell` names in `data/spells/`, whoever has it (a class ability, or study);
    /// `None` without its file.
    pub fn spell_of(&self, spell: SpellId) -> Option<&SpellData> {
        self.spells.get(usize::from(spell.0))
    }

    /// The skills of `data/skills/`, in file order (by [`SkillId`]; none without the file).
    pub fn skills(&self) -> &[SkillDef] {
        &self.skills.list
    }

    pub fn skill(&self, id: SkillId) -> &SkillDef {
        &self.skills.list[usize::from(id.0)]
    }

    /// The headings the screens list the skills under, in order (`[[group]]`).
    pub fn skill_groups(&self) -> &[SkillGroup] {
        &self.skills.groups
    }

    /// The skill with data id `name`.
    pub fn skill_id(&self, name: &str) -> Option<SkillId> {
        self.skills.id(name)
    }

    /// Every skill, with its id, in file order.
    pub fn skill_ids(&self) -> impl Iterator<Item = (SkillId, &SkillDef)> {
        (0u8..).zip(&self.skills.list).map(|(i, s)| (SkillId(i), s))
    }

    /// The weapon abilities a value of `value` in weapon skill or style `skill` teaches, in path
    /// order: a lookup, no draw.
    pub fn weapon_abilities_for(
        &self,
        skill: WeaponSkillId,
        value: u16,
    ) -> impl Iterator<Item = (WeaponAbilityId, &WeaponAbility)> {
        (self.weapon_abilities.iter().enumerate())
            .filter(move |(_, a)| value >= a.value && a.skills.contains(&skill))
            .map(|(i, a)| (WeaponAbilityId(i as u16), a))
    }

    /// The talents (`data/talents/`, its trees and systems too): none without
    /// the files.
    pub fn talents(&self) -> &TalentBook {
        &self.talents
    }

    /// The profane gifts (`data/profane/`): none without the files or the talents.
    pub fn profane(&self) -> &ProfaneTable {
        &self.profane
    }

    /// The templates (`data/templates/`): none without the files or the talents.
    pub fn templates(&self) -> &super::TemplateTable {
        &self.templates
    }

    /// The skill ladder: the die a level-up roll throws by the skill's marks (`[ladder]` in
    /// `data/skills.toml`).
    pub fn ladder(&self) -> &Ladder {
        &self.skills.ladder
    }

    /// The skill rolls' rules: Intelligence's extra rolls, the marks a roll spends, the marks a value takes
    /// (`[rolls]` in `data/skills.toml`).
    pub fn skill_rolls(&self) -> &RollRules {
        &self.skills.rolls
    }

    /// Grants (a race's or a class's `skills`) as data gives them, in skill order; none past the
    /// cap ([`RollRules::check_start`]).
    pub(crate) fn skill_grants(
        &self,
        mut data: Vec<(SkillId, Dice)>,
    ) -> Result<Vec<(SkillId, Dice)>, String> {
        self.check_skill_start(data.iter().copied())?;
        data.sort_by_key(|&(id, _)| id);
        Ok(data)
    }

    /// Refuses skills given (`given`) whose dice may roll past the cap
    /// ([`RollRules::check_start`]).
    pub(super) fn check_skill_start(
        &self,
        given: impl IntoIterator<Item = (SkillId, Dice)>,
    ) -> Result<(), String> {
        let named = given
            .into_iter()
            .map(|(id, dice)| (self.skill(id).id.as_str(), dice));
        self.skill_rolls().check_start(named)
    }

    /// The horoscope of `data/horoscope.toml`.
    pub fn horoscope(&self) -> &Horoscope {
        &self.horoscope
    }

    /// The horoscope's calendar and moon flavour (`[flavour]`), if it has the table.
    pub fn flavour(&self) -> Option<&Flavour> {
        self.horoscope.flavour.as_ref()
    }

    /// The cells a full moon adds at `time` to the reaches of a birth sign's gifts: the flavour's
    /// `full_moon_reach` while one is up, else 0. The one read.
    pub fn full_moon_reach(&self, time: crate::time::GameTime) -> i32 {
        self.flavour().map_or(0, |f| f.reach_at(time, &self.sky))
    }

    /// The lucky day of those born under `sign` on `born`, if it is
    /// one.
    pub fn lucky(&self, sign: &Sign, born: &crate::character::BirthDate) -> Option<&Lucky> {
        self.horoscope().lucky(sign, born.day)
    }
}
