//! The walk's encounters (`docs/dev/creatures.md`): the roll of `encounter.rs`, made on the land,
//! asks nothing and says nothing. The party drawn sets out from `[coming]` `from` to `to` cells
//! from the player, out of their sight, and walks to where they are; sight, noise, and noticing
//! decide the rest.
//!
//! - **Who:** nobody new while a member of an earlier party of the entry is on loaded land.
//! - **Where from** ([`World::setting_out`]): the cell nearest the middle of the stretch ahead of
//!   the player, along their last step; so to another side where none ahead will do.
//! - **Where to:** each member's post ([`crate::world::Mind::post`]) is a cell at the player's
//!   place, where `ai.rs` walks a creature with nothing else to do. There it stays, on a short
//!   beat, as one that comes to a level does (`spawn.rs`).

use super::encounter::Party;
use super::encounter_area::{reachable, spots};
use crate::chunk::{Chunk, chunks_of};
use crate::content::{Coming, CreatureId, EncounterEntry, SURFACE, local_area_id};
use crate::geom::{Dir, Pos};
use crate::light::Area;
use crate::sight::LineOfSight;
use crate::world::creatures::ai::SEARCH_MARGIN;
use crate::world::{ActorId, World};
use ascmearc_floors::Rect;
use std::collections::BTreeSet;

impl World {
    /// The party of `entry` sets out for the player on the surface (module docs); nobody if
    /// nobody new does, or none can.
    pub(super) fn send_party(&mut self, entry: &EncounterEntry) {
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return;
        };
        self.forget_parties();
        let loaded = self.state.loaded(SURFACE);
        let about = |p: &Party| p.entry == entry.id && p.members.iter().any(|m| loaded.contains(m));
        if self.state.parties.iter().any(about) {
            return;
        }
        let Some(types) = self.roll_members(entry) else {
            return;
        };
        let (cells, posts) = self.setting_out(rules.coming, &types);
        let mut rng = self.encounters_rng().clone();
        let walkable = |p: Pos| self.state.current().is_walkable(&content, p);
        let beats: Vec<Vec<Dir>> = (posts.iter())
            .map(|&post| {
                let len = rng.range(4, 10);
                crate::mapgen::out_and_back(&mut rng, post, len, walkable).unwrap_or_default()
            })
            .collect();
        *self.encounters_rng() = rng;
        let mut members: Vec<ActorId> = Vec::new();
        for (((&creature, &from), &post), beat) in types.iter().zip(&cells).zip(&posts).zip(beats) {
            let id = self.make_member(entry, (creature, types[0]), from, beat);
            let member = self.state.actors.get_mut(&id).expect("just made");
            member.mind.post = Some(post);
            members.push(id);
        }
        if !members.is_empty() {
            let square = Chunk::of(self.player_pos());
            self.state.parties.push(Party {
                entry: entry.id.clone(),
                area: local_area_id(Pos::new(square.x, square.y)),
                members,
                met: false,
            });
        }
    }

    /// The cells a party of `types` sets out from and those it makes for, one of each a member as
    /// far as there is room, the lead's first (module docs). It sets out from open ground (under
    /// no roof, no one there) in a square where a roll is made, that the player does not see, nor
    /// would see by a light one of the party carries, and that a creature finds its way from on dry
    /// land. It makes for the player's own cell and those round it.
    fn setting_out(&mut self, coming: Coming, types: &[CreatureId]) -> (Vec<Pos>, Vec<Pos>) {
        let content = self.content.clone();
        let at = self.player_pos();
        let seen = self.computed_perception();
        let level = self.state.current();
        // As wide as the farthest cell and a step or two round what stands in the way.
        let (wide, high) = (level.width(), level.height());
        let Some(about) = Area::around([at], coming.to + 2, wide, high) else {
            return Default::default();
        };
        let ways = reachable(level, &content, at, about);
        let near = Rect::new(about.min.x, about.min.y, about.width(), about.height());
        let squares: BTreeSet<Chunk> = chunks_of(near)
            .filter(|&c| self.open(Pos::new(c.x, c.y)).is_some())
            .collect();
        let lit = types.iter().any(|&c| content.creature(c).light.is_some());
        let stops = level.sight_stops(&content, at, self.state.time);
        let line = LineOfSight::compute(at, coming.to, stops);
        let empty = |p: Pos| self.state.actor_at(SURFACE, p).is_none();
        let from = |p: Pos| {
            let far = p.chebyshev(at);
            (coming.from..=coming.to).contains(&far)
                && ways
                    .get(&p)
                    .is_some_and(|&steps| steps <= far + SEARCH_MARGIN)
                && squares.contains(&Chunk::of(p))
                && empty(p)
                && !level.roofed_at(&content, p)
                && !seen.sees_actors_at(p)
                && !(lit && line.contains(p))
        };
        let (dx, dy) = self.state.last_step.map_or((0, 0), Dir::delta);
        let ahead = (coming.from + coming.to) / 2;
        let mark = Pos::new(at.x + dx * ahead, at.y + dy * ahead);
        let lead =
            (ways.keys().copied().filter(|&p| from(p))).min_by_key(|&p| (p.chebyshev(mark), p));
        let round = |mark: Pos| std::iter::repeat_n(mark, types.len());
        let cells = lead.map_or_else(Vec::new, |lead| spots(round(lead), from, coming.to));
        let to = |p: Pos| p == at || (ways.contains_key(&p) && empty(p));
        (cells, spots(round(at), to, coming.to))
    }
}
