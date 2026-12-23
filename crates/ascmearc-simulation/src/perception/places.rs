//! The places the player knows, to go to one ([`PerceptionView::places`], the client's `.` menu)
//! by the way they know there ([`PerceptionView::way_to`], `world/turn/run_to.rs`).

use super::{PerceptionView, SeenActor};
use crate::geom::{Dir, Pos};
use crate::world::{Ground, terrain_at, way_to};
use ascmearc_floors::search::{pieces, walks};

/// A place worth going to, as the player knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destination {
    pub at: Pos,
    /// Whether it is only the edge of what they know: ground with the unknown beside it.
    pub edge: bool,
}

impl PerceptionView<'_> {
    /// The steps of the shortest way the player knows to `to`, or beside it where something
    /// stands on it: the way [`crate::Action::RunTo`] takes. None where they are there; `None`
    /// when they know no way.
    pub fn way_to(&self, to: Pos) -> Option<Vec<Dir>> {
        way_to(self, to)
    }

    /// The places the player knows, nearest first by the walk there, those they know no safe
    /// walk to last: stairs and ways out, things lying about, shut chests, altars and whatever
    /// else offers something, shops, people, shut doors, and the edges of what they know. A shop
    /// is one place, its nearest cell, and its goods are none; so is each unbroken stretch of
    /// edge. On the surface, only those of the square the player stands in.
    pub fn places(&self) -> Vec<Destination> {
        let (at, ground, focus) = (self.viewer(), Ground::of(self), self.focus());
        let on_foot = |p: Pos| p == at || (ground.steps(p).is_some() && ground.danger(p).is_none());
        let local = |p: Pos| Pos::new(p.x - focus.min.x, p.y - focus.min.y);
        let level = |p: Pos| Pos::new(p.x + focus.min.x, p.y + focus.min.y);
        let (width, height) = (focus.width(), focus.height());
        let walks = walks(width, height, [local(at)], |p| on_foot(level(p)));
        let walk = |p: Pos| walks.get(local(p)).copied().unwrap_or(u32::MAX);
        // What stands on a place is walked up to, not onto.
        let far = |p: Pos| {
            let beside = (Dir::ALL.iter()).map(|&d| walk(p.step(d)).saturating_add(1));
            let steps = beside.chain([walk(p)]).min();
            (steps, p.dist2(at), p.y, p.x)
        };

        let area = self.level.place_area(at);
        let mut places: Vec<Destination> = (area.cells())
            .filter(|&p| p != at && self.is_place(p))
            .map(|at| Destination { at, edge: false })
            .collect();
        let nearest = |inside: &dyn Fn(Pos) -> bool| -> Vec<Pos> {
            (pieces(width, height, |p| inside(level(p)), &Dir::ALL).into_iter())
                .filter_map(|piece| piece.into_iter().map(level).min_by_key(|&p| far(p)))
                .filter(|&p| p != at)
                .collect()
        };
        let shops = nearest(&|p| area.contains(p) && self.shop_at(p).is_some());
        let edges =
            nearest(&|p| area.contains(p) && walk(p) != u32::MAX && self.beside_the_unknown(p));
        for (cells, edge) in [(shops, false), (edges, true)] {
            for at in cells {
                if places.iter().all(|place| place.at != at) {
                    places.push(Destination { at, edge });
                }
            }
        }
        places.sort_by_key(|place| far(place.at));
        places
    }

    /// Whether something at `p`, as the player knows the cell, is worth going to by itself.
    fn is_place(&self, p: Pos) -> bool {
        let Some(t) = terrain_at(self, p) else {
            return false;
        };
        let def = self.content.terrain(t);
        let person = |a: &SeenActor| a.dialogue.is_some() && !a.ally && !self.may_strike(a);
        def.stairs.is_some()
            || def.is_closed_door()
            || def.is_shut_chest()
            || self.leads_to(p).is_some()
            || self.offer_at(p).is_some()
            || (!self.objects(p).is_empty() && self.shop_at(p).is_none())
            || self.actor_at(p).is_some_and(person)
    }

    /// Whether a cell of the level beside `p` is one the player knows nothing of.
    fn beside_the_unknown(&self, p: Pos) -> bool {
        let inside = |q: Pos| (0..self.width()).contains(&q.x) && (0..self.height()).contains(&q.y);
        (Dir::ALL.into_iter())
            .map(|d| p.step(d))
            .any(|q| inside(q) && terrain_at(self, q).is_none())
    }
}
