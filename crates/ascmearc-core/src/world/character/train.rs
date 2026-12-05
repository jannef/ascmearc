//! Training: meaningful uses of the player's skills earn training marks,
//! which gather until a skill roll spends them (`world/character/skill_roll.rs`): a level-up's, or the
//! automatic one when they reach `[rolls] auto_at`. The more marks, the bigger the roll's die.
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
//! Only the player trains for now; creatures keep the skills their type gives them.

use crate::content::StatUse;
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
        let (level, at) = (self.state.player().level.clone(), self.state.player().pos);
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
                // Each whole hundred is a mark for certain and the rest a chance of one more
                // (a scriptorium's 200 for Decipher script: two marks per check).
                let mut chance = u32::from(rule.chance) * room / 100;
                while chance > 0 {
                    let step = chance.min(100);
                    chance -= step;
                    if !self.state.training.chance(step) {
                        continue;
                    }
                    self.mark_skill(id, 1);
                }
            }
        }
    }
}
