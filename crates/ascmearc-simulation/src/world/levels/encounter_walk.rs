//! The walk's encounters (`docs/dev/creatures.md`): the roll of `encounter.rs`, made on the land,
//! asks nothing and says nothing. The party drawn sets out from `[coming]` `from` to `to` cells
//! from the player, out of their sight, and walks to where they are; sight, noise, and noticing
//! decide the rest.
//!
//! - **Who:** as on the map (`encounter_party.rs`), but nobody while a member of an earlier party of
//!   the entry is on loaded land.
//! - **Where from** ([`World::setting_out`]): the cell nearest the middle of the stretch ahead of
//!   the player, along their last step; so to another side where none ahead will do.
//! - **Where to:** each member's post ([`crate::world::Mind::post`]) is a cell at the player's
//!   place, where `ai.rs` walks a creature with nothing else to do. There it stays, on a short
//!   beat, as one that comes to a level does (`spawn.rs`).
//! - **How long:** whoever of it means the player no harm goes back to where the lead set out from
//!   once `[coming]` `leaves_after` is over ([`World::moves_on`]), and stays there. It stops on
//!   the way where it is no nearer the player than that place is, so it never walks up to a player
//!   who camps there. Speaking with one keeps it another while ([`World::lingers`]).

use super::encounter::Party;
use super::encounter_area::{reachable, spots};
use crate::chunk::{Chunk, chunks_of};
use crate::content::{Coming, CreatureId, EncounterEntry, SURFACE, Stance};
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
        let loaded = self.state.loaded(SURFACE);
        let about = |p: &Party| {
            p.entry == entry.id && p.left(&self.state.actors).any(|a| loaded.contains(&a.id))
        };
        if self.state.parties.iter().any(about) {
            return;
        }
        let square = Chunk::of(self.player_pos());
        let square = Pos::new(square.x, square.y);
        let Some((known, new)) = self.comers(entry, square) else {
            return;
        };
        let types: Vec<CreatureId> = (known.iter())
            .map(|id| self.state.actors[id].creature)
            .chain(new.iter().copied())
            .collect();
        let (cells, posts) = self.setting_out(rules.coming, &types);
        let mut rng = self.encounters_rng().clone();
        let walkable = |p: Pos| self.state.current().is_walkable(&content, p);
        let beats: Vec<Vec<Dir>> = (posts.iter())
            .map(|&post| crate::mapgen::route_from(&mut rng, post, walkable))
            .collect();
        *self.encounters_rng() = rng;
        let from = cells.first().copied();
        let places = cells.into_iter().zip(beats);
        let members = self.bring_party(entry, square, (&known, &new), places);
        if let Some(party) = self.party_at(entry, &members) {
            let at = self.state.time + rules.coming.stay();
            self.state.parties[party].leaves = from.map(|from| (from, at));
        }
        for (id, post) in members.into_iter().zip(posts) {
            let member = self.state.actors.get_mut(&id).expect("it came");
            member.mind.post = Some(post);
        }
    }

    /// Where actor `id` goes now that its party's visit is over (module docs); `None` for one that
    /// stays, follows a master, or is hostile to the player.
    pub(in crate::world) fn leaving(&self, id: ActorId) -> Option<Pos> {
        let state = &self.state;
        let party = state.parties.iter().find(|p| p.members.contains(&id))?;
        let (to, at) = party.leaves?;
        let me = &state.actors[&id];
        (at <= state.time
            && me.level == SURFACE
            && me.master().is_none()
            && self.stance(id, state.player) != Stance::Hostile)
            .then_some(to)
    }

    /// Creature `id`, about to act, makes for the place it leaves for, if it is
    /// [`World::leaving`]: its post, whatever its post was (the player may lie on that, and it
    /// would wait beside them). Its beat is over.
    pub(in crate::world) fn moves_on(&mut self, id: ActorId) {
        let Some(to) = self.leaving(id) else {
            return;
        };
        let player = self.player_pos();
        let me = self.state.actors.get_mut(&id).expect("it acts");
        // Beside it will do: the whole party goes there.
        let goes = me.pos.chebyshev(to) > 1 && me.pos.chebyshev(player) < to.chebyshev(player);
        me.mind.post = goes.then_some(to);
        me.patrol = None;
    }

    /// The player speaks with creature `id`: if its party would go on its way, it stands and
    /// listens, and the party stays another while.
    pub(in crate::world) fn lingers(&mut self, id: ActorId) {
        let Some(rules) = self.content.meetings() else {
            return;
        };
        let state = &mut *self.state;
        let party = state.parties.iter_mut().find(|p| p.members.contains(&id));
        if let Some((_, at)) = party.and_then(|p| p.leaves.as_mut()) {
            *at = state.time + rules.coming.stay();
            let me = state.actors.get_mut(&id).expect("it speaks");
            me.mind.post = None;
            me.patrol = None;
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
