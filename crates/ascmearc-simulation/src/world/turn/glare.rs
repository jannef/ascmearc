//! Light-blindness in the world (a race's `light_blind`, drow):
//! strong light on a light-blind actor's own cell dazzles it. [`LightBlind::dazzled_by`] is
//! the one rule; the perception reads it for how far the player sees
//! ([`crate::perception`]), [`sight::of`] for how far a creature does, [`World::glared`] for
//! anyone's attacks, and [`World::glare_news`] tells the player when it begins and ends.

use crate::combat::Profile;
use crate::content::LightBlind;
use crate::sight;
use crate::world::{ActorId, World};

impl World {
    /// What dazzles actor `id`, if strong light on its cell does: its people's [`LightBlind`],
    /// when the light there, as its eyes perceive it, reaches its glare.
    fn dazzles(&mut self, id: ActorId) -> Option<LightBlind> {
        let actor = self.state.actors.get(&id)?;
        // Never with a Nightside unique on (`nightside.rs`).
        let blind = actor.light_blind(&self.content)?;
        let vision = match id == self.state.player {
            true => self.state.base_vision(&self.content),
            false => self.content.creature(actor.creature).vision,
        };
        let eye = &self.content.vision_profiles()[vision];
        let light = sight::light(&self.state, &self.content, &mut self.lights, actor.pos, eye);
        blind.dazzled_by(light).then_some(blind)
    }

    /// `profile`, an attack actor `attacker` makes, as being dazzled leaves it: its people's
    /// `to_hit` worse while strong light dazzles it.
    pub(in crate::world) fn glared(&mut self, attacker: ActorId, mut profile: Profile) -> Profile {
        if let Some(blind) = self.dazzles(attacker) {
            profile.to_hit += blind.to_hit;
        }
        profile
    }

    /// Tells the player that strong light began or stopped dazzling them, if it did since the
    /// perception before (`before`); a note that does not stop a rest.
    pub(super) fn glare_news(&mut self, before: bool) {
        match (before, self.perception.dazzled()) {
            (false, true) => self.note(crate::msg::turn::DAZZLED),
            (true, false) => self.note(crate::msg::turn::ADJUSTED),
            _ => {}
        }
    }
}
