//! Creatures about on some dates of the year only (a type's `season`: the star boys of Holtwīc).
//! One is made with its place whatever the date; out of its season it is off the map, kept in
//! [`WorldState::off_season`](crate::world::WorldState) as a frozen one is, and comes back when its
//! season does, as it was but for every status the player put on it (a mark, a grip). Its home is
//! where it was made (its key), however far off it was led. So one slain or raised never comes
//! back, and one wronged comes back wronged.
//!
//! [`World::keep_seasons`] runs before the player looks. Nobody comes or goes under the player's
//! eyes: one they saw at their last look, or that would come into their line of sight, dark or
//! lit, waits until they look away or hours pass at once (a rest). An ally stays until it is
//! nobody's.

use crate::content::Dates;
use crate::fov::reveals;
use crate::perception::VIEW_RADIUS;
use crate::time::{Duration, GameTime};
use crate::world::levels::encounter_area::nearest;
use crate::world::{Actor, ActorId, World};

/// Looks this near each other are one watch.
const WATCH: Duration = Duration::minutes(1);

impl World {
    /// Takes those of the player's level whose season is over off the map, and puts back those
    /// whose season has come (module docs). `last_look`: when the player last looked round this
    /// level, `None` as they come to it.
    pub(in crate::world) fn keep_seasons(&mut self, last_look: Option<GameTime>) {
        let now = self.state.time;
        let watching = last_look.is_some_and(|then| now.since(then) < WATCH);
        let season = |a: &Actor| self.content.creature(a.creature).season;
        let over = |dates: Dates| !dates.hold(now);
        let going: Vec<ActorId> = (self.state.actors)
            .of(&self.state.in_focus(&self.state.current_level))
            .filter(|a| season(a).is_some_and(over) && a.master().is_none())
            .filter(|a| !(watching && self.perception.shows(a.id)))
            .map(|a| a.id)
            .collect();
        for id in going {
            let mut actor = self.state.actors.remove(&id).expect("in focus");
            if let Some((level, pos)) = actor.key.made_at() {
                (actor.level, actor.pos) = (level, pos);
            }
            let player = Some(self.state.player);
            let held: Vec<_> = (actor.effects.iter().filter(|e| e.by == player))
                .map(|e| e.status)
                .collect();
            for status in held {
                actor.edit(&self.content).effects.remove(status);
            }
            actor.mind = Default::default();
            actor.heard.clear();
            actor.frozen_at.get_or_insert(now);
            self.state.off_season.push(actor);
        }
        for mut actor in std::mem::take(&mut self.state.off_season) {
            let level = self.state.current();
            let free = |p| {
                level.in_focus(p)
                    && level.is_walkable(&self.content, p)
                    && self.state.actor_at(level.id(), p).is_none()
            };
            let comes = !season(&actor).is_some_and(over)
                && actor.level == *level.id()
                && level.in_focus(actor.pos);
            let watched = |p| {
                let from = self.perception().viewer();
                let stops = level.sight_stops(&self.content, from, now);
                watching && reveals(from, VIEW_RADIUS, stops, p)
            };
            let at = (comes.then(|| nearest(actor.pos, free, level.focus_reach()))).flatten();
            let Some(at) = at.filter(|&p| !watched(p)) else {
                self.state.off_season.push(actor);
                continue;
            };
            if at != actor.pos {
                actor.mind.post = Some(actor.pos);
                actor.pos = at;
            }
            if let Some(since) = actor.frozen_at.take() {
                actor.shift(now.since(since));
            }
            // What is derived of it is never saved.
            actor.rebuild(&self.content);
            self.state.actors.insert(actor.id, actor);
        }
    }
}
