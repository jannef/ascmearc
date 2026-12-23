//! Balance on bad ground and after a stagger (Balance).
//!
//! - **Rough ground**: a step onto terrain that slows (`move_cost` over 100) but is not water,
//!   off the overworld (bush, reeds, rubble, ice), or into snow deep enough to slow
//!   (`world/levels/snow.rs`), pays less of what it adds by [`Effect::Footing`] (read in
//!   `World::step_price`) and marks [`Use::RoughStep`].
//! - **Staggered**: the status's extra cost is eased by [`Effect::SteadyEase`] (read in
//!   [`World::status_cost`]), and each action the player takes Staggered marks [`Use::Staggered`]
//!   (from `World::spend_actions`).

use crate::content::{LevelKind, StatusId, TerrainDef, TerrainId};
use crate::geom::Pos;
use crate::skills::{Effect, Use};
use crate::world::{ActorId, World};

/// `cost` percent with `ease` percent of what it asks above a plain action's 100 taken off, at
/// most all of it (rounded down).
fn eased(cost: u32, ease: i32) -> u32 {
    let keep = 100 - u32::try_from(ease.clamp(0, 100)).unwrap_or(0);
    cost.min(100) + cost.saturating_sub(100) * keep / 100
}

impl World {
    /// Whether a step onto `to` on the current level is onto rough ground: off the overworld,
    /// onto terrain that slows and is not wading ([`World::wading_step`]).
    pub(in crate::world) fn rough_step(&self, to: &TerrainDef) -> bool {
        self.state.current().kind() != LevelKind::Overworld
            && to.move_cost > 100
            && !self.wading_step(to)
    }

    /// The player stepped onto `onto` at `to`: rough ground, or snow that makes the step dearer
    /// off the overworld (`snow.rs`), may mark Balance.
    pub(in crate::world) fn train_rough_step(&mut self, onto: TerrainId, to: Pos) {
        let terrain = self.content.terrain(onto);
        let snowy = self.state.current().kind() != LevelKind::Overworld && self.snow_step(to) > 0;
        if (self.rough_step(terrain) || snowy) && self.trains(Use::RoughStep) {
            self.train(Use::RoughStep);
        }
    }

    /// The `cost` percent status `status` puts on actor `id`'s actions: its data's, but
    /// Staggered's extra eased by the actor's Balance ([`Effect::SteadyEase`]), at most all of it.
    pub(in crate::world) fn status_cost(&self, id: ActorId, status: StatusId) -> u32 {
        let cost = self.content.status(status).cost;
        match self.state.actors.get(&id) {
            Some(actor) if self.content.ids().staggered == Some(status) => {
                eased(cost, actor.skill_effect(&self.content, Effect::SteadyEase))
            }
            _ => cost,
        }
    }

    /// The player took an action Staggered.
    pub(in crate::world) fn train_staggered(&mut self) {
        if self.trains(Use::Staggered) {
            self.train(Use::Staggered);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_what_a_cost_asks_above_a_plain_action_is_eased() {
        for (cost, ease, left) in [
            (150, 0, 150),
            (150, 50, 125),
            (150, 75, 112),
            (150, 100, 100),
            (150, 130, 100),
            (150, -5, 150),
            (100, 50, 100),
            (80, 50, 80),
        ] {
            assert_eq!(super::eased(cost, ease), left, "{cost} eased by {ease} %");
        }
    }
}
