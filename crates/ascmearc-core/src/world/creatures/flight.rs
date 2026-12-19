//! Flying (#3450; docs/dev/creatures.md "Gimmicks"): a creature whose type `flies` (a bat, a
//! mote, a skull) keeps off the ground and the water, so no rule that needs a foot on them
//! reaches it. Each rule asks [`World::flies`] where it decides:
//!
//! - **Ice** never bears it, so never gives way under it ([`World::tread`], `ice.rs`), and a
//!   burst that breaks the ice under it leaves it where it was, over the water ([`World::shock`]).
//! - **Traps** on the floor never go off under it (`trap.rs`, `step_onto_trap`). An unstable
//!   room's warp is the room's, not a trap's: it still moves it.
//! - **Deep water** is open to its steps and paths as ground is ([`World::opens_to`],
//!   `swim.rs`): it never swims, and the water never quenches it (`after_tread`).
//! - **A step's price** is a plain step's off the overworld, whatever the terrain or the snow
//!   (`priced_step`, `world/turn/schedule.rs`): no wading, rough ground, or snow.
//! - **Its noise** is the same over every terrain: no splash, no soft grass
//!   (`crate::noise::plain_noise`).
//! - **Webs** never catch it ([`World::catchable`], `web.rs`).
//! - **Zones on the ground**: fire never burns it, slick ground never trips it, rime never
//!   chills it (`zone.rs`); a cloud (foul air, smoke, darkness) is in the air and takes it as
//!   anyone.
//! - **Fire on the ground** (burning terrain) never burns it, and it neither goes round fire nor
//!   steps out of it (`fire.rs`, [`World::fireproof`]).
//! - **Snow** keeps no mark of it (`snow.rs`).
//! - **A drive** (a knockback, a shove, a spell's push) carries it over ice, a trap, or deep
//!   water, none of which stops it short (`World::stops_at`, `weapon_active.rs`).
//! - **Electricity in water** never reaches it, and one struck over the water starts nothing
//!   in it (`world/magic/spell_arc.rs`).
//!
//! Left as they are: a door's or a chest's trap (sprung by hand, not by a foot), a spell's or a
//! breath's fire, and the brink (lava, open air, a river or lake on the map), still closed to
//! its steps.

use crate::world::{ActorId, World};

impl World {
    /// Whether actor `id` flies (its creature's `flies`): off the ground and the water.
    pub(in crate::world) fn flies(&self, id: ActorId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| self.content.creature(a.creature).flies)
    }
}
