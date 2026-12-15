//! A creature's torch as it dies (#3490): a creature whose type has a `torch` (a kobold's,
//! `data/creatures/README.toml`) drops it burning, as that object, on its cell or an open one
//! beside it (walkable, no closed door, no deep water), one draw of the gameplay stream
//! (`torch`). There it is a fire like a burning arrow's (`shoot.rs`): it gives the object's
//! `light` until it has burned `burns` seconds, then it is gone ([`World::burn_out`]). Only on
//! the current level, where fires burn.

use crate::geom::Pos;
use crate::object::Stack;
use crate::rng::draw;
use crate::world::{Actor, World};

impl World {
    /// `actor`, dying, drops its torch burning (module docs).
    pub(in crate::world) fn drop_torch(&mut self, actor: &Actor) {
        let Some(torch) = self.content.creature(actor.creature).gear.torch else {
            return;
        };
        if actor.level != self.state.current_level {
            return;
        }
        let (level, content, at) = (self.state.current(), &self.content, actor.pos);
        let cells: Vec<Pos> = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| Pos::new(at.x + dx, at.y + dy)))
            .filter(|&p| level.is_walkable(content, p) && !level.is_closed_door(content, p))
            .filter(|&p| (level.terrain_at(p)).is_some_and(|t| !content.terrain(t).swim))
            .collect();
        if cells.is_empty() {
            return;
        }
        let p = cells[draw!(self, "torch").index(cells.len())];
        self.come_down(p, Stack::one(torch));
    }
}
