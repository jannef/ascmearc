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

impl World {
    /// Whether a step onto `to` on the current level is onto rough ground: off the overworld,
    /// onto terrain that slows and is not wading ([`World::wading_step`]).
    pub(in crate::world) fn rough_step(&self, to: &TerrainDef) -> bool {
        self.state.current().record.kind != LevelKind::Overworld
            && to.move_cost > 100
            && !self.wading_step(to)
    }

    /// The player stepped onto `onto` at `to`: rough ground, or snow that makes the step dearer
    /// off the overworld (`snow.rs`), may mark Balance.
    pub(in crate::world) fn train_rough_step(&mut self, onto: TerrainId, to: Pos) {
        let terrain = self.content.terrain(onto);
        let snowy =
            self.state.current().record.kind != LevelKind::Overworld && self.snow_step(to) > 0;
        if (self.rough_step(terrain) || snowy) && self.trains(Use::RoughStep) {
            self.train(Use::RoughStep);
        }
    }

    /// The `cost` percent status `status` puts on actor `id`'s actions: its data's, but
    /// Staggered's extra eased by the actor's Balance ([`Effect::SteadyEase`]), at most all of it.
    pub(in crate::world) fn status_cost(&self, id: ActorId, status: StatusId) -> u32 {
        let cost = self.content.status(status).cost;
        if cost <= 100 || self.content.ids().staggered != Some(status) {
            return cost;
        }
        let Some(actor) = self.state.actors.get(&id) else {
            return cost;
        };
        let ease = actor.skill_effect(&self.content, Effect::SteadyEase);
        let ease = u32::try_from(ease.clamp(0, 100)).unwrap_or(0);
        100 + (cost - 100) * (100 - ease) / 100
    }

    /// The player took an action Staggered.
    pub(in crate::world) fn train_staggered(&mut self) {
        if self.trains(Use::Staggered) {
            self.train(Use::Staggered);
        }
    }
}
