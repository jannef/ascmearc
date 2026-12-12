//! Training: meaningful uses of the player's skills earn training marks,
//! which gather, up to 255, until a level-up roll spent on the skill drains them
//! (`world/character/skill_roll.rs`). The more marks, the bigger the roll's die; nothing rolls
//! by itself (#3358).
//!
//! A use ([`Use`]) is reported where it happens: a step within earshot of a creature
//! (`make_noise`), a sound that is news (`hear`), a dodged attack (`fight.rs`), an action under a
//! load that slows the player (`apply`), a journey on the overworld (`player_moves`). Each of the
//! player's trained skills with a mark rule for that use then gets a mark with the rule's chance,
//! drawn from the training stream ([`crate::rng::Rng::training`]); untrained skills get none.
//! Nothing is said: the player senses the marks only as the Skills screen's meter. A special
//! room may make a skill's marks come more often while the player is inside, or more than one
//! at a time (a scriptorium's two for Decipher script, `train` in `data/room_effects/`).
//!
//! Only the player trains: creatures, allies, and companions keep the skills their type gives
//! them, and grow none (no rule of theirs earns marks or spends a roll).

use crate::content::{StatUse, WeaponSkillId};
use crate::skills::{Effect, SkillId, Use};
use crate::world::World;

impl World {
    /// Whether any of the player's trained skills earns marks on `used`: when none does, a use
    /// need not even be looked for.
    pub(in crate::world) fn trains(&self, used: Use) -> bool {
        let content = &self.content;
        (self.state.player().skills.iter())
            .any(|(id, _)| content.skill(id).marks.iter().any(|m| m.on == used))
            || StatUse::of_skill(used).is_some_and(|s| self.trains_stat(s))
    }

    /// The player made a meaningful use `used` of their skills: each trained skill with a mark
    /// rule for it gets a mark with the rule's chance (one draw of the training stream per rule),
    /// scaled by the special rooms where they stand (a scriptorium's 200 for Decipher script
    /// gives two marks; `Here::train`).
    pub(in crate::world) fn train(&mut self, used: Use) {
        self.train_some(used, None);
    }

    /// [`World::train`] for skill `only` alone: a use that practises one skill of several that
    /// mark it (a salvage's check practises the profession that worked the material,
    /// `world/crafting/salvage.rs`).
    pub(in crate::world) fn train_skill(&mut self, used: Use, only: SkillId) {
        self.train_some(used, Some(only));
    }

    /// The marks a `percent` chance gives (#3358): each whole hundred a mark for certain, the
    /// rest a chance of one more, one draw of the training stream per hundred begun (a
    /// weapon blow's earned marks times its skill's `worth`, a regular skill's rule).
    pub(in crate::world) fn chance_marks(&mut self, mut percent: u32) -> u32 {
        let mut marks = 0;
        while percent > 0 {
            let step = percent.min(100);
            percent -= step;
            marks += u32::from(self.state.training.chance(step));
        }
        marks
    }

    /// `earned` marks of weapon skill `id` at `value` (`MarkRules::earned`, the stance's and the
    /// talents' after) on the one scale of marks (#3358): times its `worth` there, in percent
    /// ([`World::chance_marks`]).
    pub(in crate::world) fn worth_marks(
        &mut self,
        id: WeaponSkillId,
        value: u16,
        earned: u32,
    ) -> u32 {
        let worth = self.content.weapon_skills().worth(id, value);
        self.chance_marks(earned.saturating_mul(worth))
    }

    /// [`World::train`], for every trained skill or for `only`.
    fn train_some(&mut self, used: Use, only: Option<SkillId>) {
        self.mark_uses(used, only);
        if let Some(stat) = StatUse::of_skill(used) {
            self.train_stat(stat);
        }
    }

    /// The marks of [`World::train`] alone, no stat's: for skill `only`, or for every trained
    /// skill but the schools', whose marks count only for spells of their own school
    /// (`World::train_school`).
    pub(in crate::world) fn mark_uses(&mut self, used: Use, only: Option<SkillId>) {
        let content = self.content.clone();
        let (level, at) = (self.state.player().level, self.state.player().pos);
        let school =
            |id: SkillId| (content.skill(id).benefits.iter()).any(|b| b.effect == Effect::School);
        let trained: Vec<_> = (self.state.player().skills.iter())
            .map(|(id, _)| id)
            .filter(|&id| only.map_or(!school(id), |o| o == id))
            .collect();
        for id in trained {
            let def = content.skill(id);
            let room = self.effects_at(&level, at).train(id);
            for rule in def.marks.iter().filter(|m| m.on == used) {
                // A scriptorium's 200 for Decipher script: two marks per check.
                let chance = u32::from(rule.chance) * room / 100;
                for _ in 0..self.chance_marks(chance) {
                    self.mark_skill(id, 1);
                }
            }
        }
    }
}
