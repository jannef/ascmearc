//! Praying at an old altar, the dead gods' gamble (the design's §7.3): [`Action::Pray`] on or
//! beside one, the Faith group's Pray (`world/faith/altar.rs` sends it here for an old altar to
//! anyone whose faith is not of its side; anywhere else it is the prayer). Open to everyone, a
//! faith or none.
//!
//! - **Time**: the table's `seconds`, in turns of the `pray` action ([`World::keep_at`], the
//!   rest's machinery; the last cut short to end on time): a creature coming into view, a message, or a blow stops it, and a broken
//!   prayer gives nothing and never spends the altar ("Your prayer is broken."), but the time is
//!   spent.
//! - **The answer**: one outcome drawn from the table by its kinds' weights, and its hooks
//!   (`outcome.rs`; the great ones `boons.rs`). No deed: a dead god asks nothing. Then, unless the altar is gone (it blew apart), one draw of the table's `exhaust`: the altar is spent, its
//!   cell the table's `spent` terrain and its own light gone ("The altar's glow gutters and
//!   dies."). Nothing else is saved: the terrain says it is spent, the record keeps its side.
//!
//! Every draw is from the gameplay stream.
//!
//! [`Action::Pray`]: crate::action::Action::Pray

use crate::action::Event;
use crate::content::ActionKind;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::time::Duration;
use crate::world::turn::rest::Ended;
use crate::world::{Spent, World};

/// A prayer under way: the altar's cell and how long it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Prayer {
    altar: Pos,
    seconds: u32,
}

impl World {
    /// The player begins to pray at the old altar on `altar`; refused, taking no time, where its
    /// terrain offers no table.
    pub(in crate::world) fn start_prayer(&mut self, altar: Pos) -> Spent {
        let terrain = self.state.current().terrain_at(altar);
        let Some((_, table)) = terrain.and_then(|t| self.content.offer_at(t)) else {
            return Spent::Nothing;
        };
        let seconds = table.seconds;
        self.say(msg::fixtures::PRAY);
        Spent::Pray(Prayer { altar, seconds })
    }

    /// Prays turn after turn until the prayer is done or something breaks it (module docs): its
    /// last turn cut short to end exactly when its time is up, whatever the player's speed, as
    /// a rest's is.
    pub(in crate::world) fn pray(&mut self, prayer: Prayer, events: &mut Vec<Event>) {
        let until = self.state.time + Duration::seconds(u64::from(prayer.seconds));
        let turn = self.price_of(self.state.player, ActionKind::Pray);
        let ended = self.keep_at(
            events,
            |w| w.state.time < until,
            |w, _| turn.min(w.price_until(until)),
        );
        match ended {
            Ended::Died => {}
            _ if self.state.time >= until => {
                self.end_seen(events, |w, e| w.prayer_answered(prayer.altar, e));
            }
            Ended::Came(came) => {
                let came = self.came_msg(came);
                self.say(Msg::new(msg::fixtures::PRAYER_BROKEN_BY).role("came", came));
            }
            Ended::Said | Ended::Done => self.say(msg::fixtures::PRAYER_BROKEN),
        }
    }

    /// The prayer at the altar on `altar` is done: the outcome, and perhaps the altar spent
    /// (module docs).
    fn prayer_answered(&mut self, altar: Pos, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let terrain = self.state.current().terrain_at(altar);
        let Some((_, table)) = terrain.and_then(|t| content.offer_at(t)) else {
            self.say(msg::fixtures::PRAYER_UNHEARD);
            return;
        };
        self.train_stat(crate::content::StatUse::Prayed);
        if let Some(outcome) = self.draw_outcome(table, table.kinds) {
            self.befall(outcome, altar, events);
        }
        // Blown apart (or otherwise changed), nothing is left to spend.
        if self.state.current().terrain_at(altar) != terrain || self.state.death.is_some() {
            return;
        }
        if let Some(spent) = table.spent
            && table.exhaust > 0
            && draw!(self, "pray/exhaust/{},{}", altar.x, altar.y).chance(u32::from(table.exhaust))
        {
            self.state.current_mut().lights.remove(&altar);
            self.set_terrain(altar, spent);
            self.say(msg::fixtures::ALTAR_GUTTERS);
        }
    }
}
