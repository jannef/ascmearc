//! Armour skills (the spell components design §7): Light armour and Heavy armour, rows of
//! `data/weapon_skills.toml` with `role = "armour"`, held, marked, and rolled as the weapon skills
//! are (`World::mark_weapon`). Every piece of armour names one (`armour_skill`).
//!
//! - **Marks** (the player's alone; creatures never train): every attack aimed at the player
//!   ([`World::armour_struck`]: a blow, a shot, a throw, a spell that rolls to hit) marks each
//!   armour skill of which a piece is worn, once, `attempt` and `hit` more when it hits, scaled
//!   by the attacker's level; every spell with a gesture the player casts paid in mana
//!   ([`World::armour_gestured`]) marks each skill of which a worn piece hinders it, `attempt`
//!   only, the spell's difficulty less `[marks] spell_from` read as the opponent's level.
//! - **The shield's style**: an attack the player's shield stopped marks the style with a shield
//!   they fight in (Sword and Board, Two Shields) as a hit of theirs does.
//! - **What a value gives** ([`Actor::armour_max_dex`], [`Actor::armour_protection`]): its
//!   `max_dex` on the Dexterity cap of each worn piece that names it, and its `protection` while
//!   the body armour worn names it.
//!
//! Nothing is drawn here.

use crate::combat::{Category, Strike};
use crate::content::{ActionKind, Component, Content, Grip, ObjectDef, SpellData, WeaponSkillId};
use crate::world::{Actor, ActorId, World};

impl Actor {
    /// The armour skills of what it wears and holds, each once, in table order; with `hindering`
    /// only those of pieces that hinder casting (`[somatic]`).
    fn armour_skills_worn(&self, content: &Content, hindering: bool) -> Vec<WeaponSkillId> {
        let somatic = content.spell_rules().somatic.as_ref();
        let mut skills: Vec<WeaponSkillId> = (self.equipment().items())
            .filter_map(|(_, item)| self.inventory.get(item))
            .map(|stack| content.object(stack.object))
            .filter(|def| !hindering || somatic.is_some_and(|s| s.hinders(def)))
            .filter_map(|def| def.armour_skill)
            .collect();
        skills.sort_unstable();
        skills.dedup();
        skills
    }

    /// What its armour skill adds to the Dexterity cap of worn piece `def` (its skill's
    /// `max_dex`; 0 for a piece that names none).
    pub fn armour_max_dex(&self, content: &Content, def: &ObjectDef) -> i32 {
        def.armour_skill
            .map_or(0, |id| i32::from(self.benefit(content, Some(id)).max_dex))
    }

    /// The Protection its armour skill gives: the `protection` of the skill its body armour
    /// (what it wears in a body armour slot) names.
    pub fn armour_protection(&self, content: &Content) -> i32 {
        (self.equipment().items())
            .filter(|&(slot, _)| content.slot(slot).action == ActionKind::BodyArmor)
            .filter_map(|(_, item)| self.inventory.get(item))
            .filter_map(|stack| content.object(stack.object).armour_skill)
            .map(|id| self.benefit(content, Some(id)).protection)
            .max()
            .unwrap_or(0)
    }
}

impl World {
    /// An attack by `attacker` at `target` (a blow, a shot, a throw, a spell that rolls to hit)
    /// came to `strike`: when the target is the player, each armour skill of which they wear a
    /// piece earns its marks, once, an attempt and a hit when it hit, weighed by the attacker's
    /// level; and when their shield stopped it, the style it guards in earns a hit's.
    pub(in crate::world) fn armour_struck(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        strike: Strike,
    ) {
        if target != self.state.player || attacker == target {
            return;
        }
        let content = self.content.clone();
        let level = u32::from(self.level_of(attacker));
        for skill in self.state.player().armour_skills_worn(&content, false) {
            self.practise(skill, strike.is_hit(), level);
        }
        let by = Some(Category::Shield);
        if strike == (Strike::Missed { by }) {
            for style in self.state.player().styles_in_use(&content) {
                let def = content.weapon_skills().skill(style).style.as_ref();
                let grip = def.and_then(|s| s.grip);
                if matches!(grip, Some(Grip::WeaponAndShield | Grip::TwoShields)) {
                    self.practise(style, true, level);
                }
            }
        }
    }

    /// The player cast `spell`, paid in mana: a spell with a gesture marks each armour skill of
    /// which a worn piece hinders it, an attempt weighed by the spell's difficulty less
    /// `[marks] spell_from`.
    pub(in crate::world) fn armour_gestured(&mut self, spell: &SpellData) {
        if !spell.components.contains(&Component::Somatic) {
            return;
        }
        let content = self.content.clone();
        let Some(rules) = content.weapon_skills().marks() else {
            return;
        };
        let level = rules.spell_level(spell.difficulty);
        for skill in self.state.player().armour_skills_worn(&content, true) {
            self.practise(skill, false, level);
        }
    }
}
