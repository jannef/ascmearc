//! The AI on the heard square (docs/dev/creatures.md "The unseen"):
//! what a creature does at the cell it goes to look into, and on its way there.
//!
//! - **The unseen** ([`unseen_by`]): an actor hostile to a creature that the creature does not
//!   see for its being invisible to it, or for its not having noticed it (`notice.rs`). Sight
//!   aside: a cheap test, asked where the AI must not learn more than it knows.
//! - **The swing** ([`World::swing_at`], from `ai.rs::go_look`): beside the cell it placed a
//!   noise on (`Mind::noise`, its hearing check's guess) that stands open to it, it attacks the
//!   cell in melee, whether or not anyone is there. One unseen by it there takes the blow (at the
//!   `[unseen]` `to_hit` when it is invisible to it, `World::at_the_unseen`), and the cell stays
//!   its square. No one: the blow strikes empty air ([`Plan::Swing`], [`World::swings_at_air`]):
//!   an attack's time and an attack's noise (which may wake or draw others), the square spent
//!   (`Mind::noise` cleared), said "The kobold swings at empty air." where the player sees the
//!   creature. At the cell it last saw one on (`Mind::last_seen`) it strikes only at one unseen
//!   there. A cell where it sees someone is looked into from beside it: nothing to swing at.
//! - **The bump** ([`World::bump_into`], from `step.rs`): a step into a cell where
//!   one unseen by it stands spends the step and moves nothing; both notice each other (by
//!   `notice.rs`'s sets, the player's only of a hostile), and it knows the cell (`Mind::noise`,
//!   newest knowledge: `Mind::last_seen` goes), so its next action, beside it, is a swing at it.
//!   Said "Something bumps into you." to the player bumped ("The kobold bumps into you." where they
//!   see it), and "The kobold bumps into something." where the player sees it bump into another.
//! - **Paths ignore the unseen** (`ai.rs::route`): an actor unseen by the creature is no obstacle
//!   to its paths, so it never routes around one (that would tell it the cell); it bumps into it.

use crate::action::{AttackKind, Event, Stumble};
use crate::content::Content;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::world::combat::notice;
use crate::world::creatures::unseen::invisible_to;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, ActorKind, World, WorldState};

/// Whether creature `me` does not see `other`, a hostile to it, for its being invisible to it or
/// unnoticed by it (the module docs). Never the player's: their eyes are the perception's.
pub(crate) fn unseen_by(state: &WorldState, content: &Content, me: &Actor, other: &Actor) -> bool {
    me.kind == ActorKind::Creature
        && me.id != other.id
        && notice::hostile(state, content, me, other)
        && (invisible_to(me, other) || !notice::knows(state, content, me, other))
}

impl World {
    /// Whether actor `by` makes out `them`, one its eyes have found: the player by their
    /// perception, a creature unless it is [`unseen_by`] it. Of a creature it asks no line of
    /// sight: who chooses the deed has it (`technique.rs`, from `ai.rs::look_for_hostile`).
    pub(in crate::world) fn makes_out(&self, by: ActorId, them: &Actor) -> bool {
        if by == self.state.player {
            return self.perception.sees_actors_at(them.pos);
        }
        !unseen_by(&self.state, &self.content, &self.state.actors[&by], them)
    }

    /// Creature `id`, gone to look at cell `spot` (`ai.rs::go_look`), `heard` there or last seen
    /// there: its blow at the cell, if it is beside it (the module docs).
    pub(in crate::world) fn swing_at(&self, id: ActorId, spot: Pos, heard: bool) -> Option<Plan> {
        let me = self.state.actors.get(&id)?;
        if me.pos.chebyshev(spot) != 1 {
            return None;
        }
        match self.state.actor_at(&self.state.current_level, spot) {
            Some(them) if unseen_by(&self.state, &self.content, me, them) => {
                Some(Plan::Strike(them.id))
            }
            Some(_) => None,
            None => {
                let open = (self.state.current().terrain.get(spot))
                    .is_some_and(|t| self.open_to(id, self.content.terrain(*t)));
                (heard && open).then_some(Plan::Swing(spot))
            }
        }
    }

    /// Creature `id` swings at empty air (the module docs): its noise, told where the player
    /// sees it. Returns its price, a blow's.
    pub(in crate::world) fn swings_at_air(&mut self, id: ActorId) -> i64 {
        let price = self.blow_price(id);
        if self.perception.shows(id) {
            let who = self.called_phrase(&self.state.actors[&id]);
            self.say(Msg::new(msg::creatures::SWINGS_AT_AIR).role("who", who));
        }
        self.make_noise(id, Act::Attack(AttackKind::Melee));
        price
    }

    /// Creature `id` steps onto `to`, where one unseen by it may stand (the module docs): if so,
    /// it bumps into it; returns the step's price, spent. `None` when no one unseen stands there.
    pub(in crate::world) fn bump_into(
        &mut self,
        id: ActorId,
        to: Pos,
        events: &mut Vec<Event>,
    ) -> Option<i64> {
        let (state, content) = (&self.state, &self.content);
        let me = state.actors.get(&id)?;
        let them = state.actor_at(&state.current_level, to)?;
        if !unseen_by(state, content, me, them) {
            return None;
        }
        let (them, their_key, my_key, at) = (them.id, them.key, me.key, me.pos);
        let price = self.step_price_at(id, to, false);
        let shown = self.perception.shows(id);
        let turn = self.state.turn;
        let rules = notice::rules(&self.content).is_some();
        let back = {
            let (state, content) = (&self.state, &self.content);
            rules
                && (them != state.player
                    || notice::hostile(state, content, &state.actors[&them], &state.actors[&id]))
        };
        if let Some(me) = self.state.actors.get_mut(&id) {
            if rules {
                me.noticed.insert(their_key, turn);
            }
            me.mind.noise = Some(to);
            me.mind.last_seen = None;
        }
        if back && let Some(other) = self.state.actors.get_mut(&them) {
            other.noticed.insert(my_key, turn);
        }
        // Noticed by its bump alone, it is "something" (`World::sees_doer`).
        if them == self.state.player && !shown {
            self.struck_unnoticed.push(id);
        }
        events.push(Event::Stumbled {
            actor: id,
            at,
            over: Stumble::Into(them),
        });
        Some(price)
    }
}
