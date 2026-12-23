//! The schools as skills (the spell difficulty design §7): one regular skill per school of magic,
//! the skill whose id is the school's (`data/skills/evocation.toml`; the loader keeps the
//! `school` benefit to those, `content/skill.rs`).
//!
//! - **What it gives** ([`Actor::school_bonus`]): its [`Effect::School`] points, on the learn
//!   check (`learn.rs::study_odds`) and the cast check ([`Actor::cast_bonus`],
//!   `miscast.rs`) of its own school's spells, and nothing else. Affixes and talents that raise
//!   the skill count, as for every skill.
//! - **Trained only**: like every regular skill, one the actor is not trained in gives nothing
//!   and takes no marks. It comes from a class's or a race's starting dice, or a background.
//! - **Marks** ([`World::train_school`]): its `cast` and `study` marks count only for spells of
//!   its school: a cast paid in mana that did not fizzle (`cast.rs`), a grimoire read to its end
//!   (`learn.rs`). Every other report of a use passes it by (`train.rs`).

use crate::content::{Content, School};
use crate::skills::{Effect, Use};
use crate::world::{Actor, World};

impl Actor {
    /// What its skill of `school` adds to the learn and cast checks of that school's spells
    /// (module docs): its [`Effect::School`] points at its value with what affixes and talents
    /// add; 0 without such a skill in the content, or untrained and unraised.
    pub fn school_bonus(&self, content: &Content, school: School) -> i32 {
        (content.skill_id(school.id()))
            .map_or(0, |id| self.skill_effect_of(content, id, Effect::School))
    }
}

impl World {
    /// The player made use `used` of a spell of `school` (module docs): the school's skill, if
    /// trained, takes its marks for it. Nothing else trains.
    pub(in crate::world) fn train_school(&mut self, used: Use, school: School) {
        if let Some(id) = self.content.skill_id(school.id()) {
            self.mark_uses(used, Some(id));
        }
    }
}
