//! Food rotting in the world (the stages are [`crate::rot`]).
//!
//! - **In a pack** (the player's and creatures'): food rots away at its exact moment as the
//!   carrier lives through the time ([`World::rot_pack`], called by `World::live` in
//!   `status.rs`, which ends a step at [`until_rots`]), so it makes no difference how the time is
//!   cut up. The player is told ("Your loaf of bread has rotted away."), which does not stop a
//!   rest; the equipment follows the letters. A quest's object never rots away from the player's
//!   pack (`untakeable.rs`): it stays, rotten. Creatures on other levels are frozen, as with
//!   everything else; their food goes as they first live through time again.
//! - **In piles**: decided from the age alone, so nothing needs doing until it matters: food
//!   that has rotted away leaves the piles of the level the player is on as perception runs
//!   ([`World::rot_away`], like burnt-out fires), and those of another level when the player
//!   arrives there. A quest's object stays there too, rotten, to be picked up again.

use crate::action::Positions;
use crate::content::ObjectId;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::rot::{self, Stage};
use crate::time::GameTime;
use crate::world::items::untakeable::untakeable_from;
use crate::world::{ActorId, World};
use std::collections::BTreeSet;

impl World {
    /// How `stack` is by its age now: `None` for anything that is no food (or without hunger).
    pub(crate) fn stage(&self, stack: &Stack) -> Option<Stage> {
        rot::stage(&self.content, stack, self.state.time)
    }

    /// Food that has rotted away by `now` leaves actor `id`'s pack, the equipment following the
    /// positions; the player is told of each ("Your loaf of bread has rotted away.", logged without
    /// stopping a rest).
    pub(in crate::world) fn rot_pack(&mut self, id: ActorId, now: GameTime) {
        let content = &self.content;
        let state = &mut *self.state;
        let kept = untakeable_from(&state.quests, state.player, id);
        let Some(actor) = state.actors.get_mut(&id) else {
            return;
        };
        // Whether it has rotted away first: the quests' objects are asked only then.
        let gone = |s: &Stack| {
            rot::stage(content, s, now) == Some(Stage::Gone) && !kept.contains(&s.object)
        };
        let rotted = Positions::of(
            (actor.inventory.iter().enumerate()).filter_map(|(i, s)| gone(s).then_some(i)),
        );
        if rotted.is_empty() {
            return;
        }
        let told: Vec<Msg> = (rotted.iter())
            .map(|i| {
                let stack = &actor.inventory[i];
                let what = Phrase::id(format!("object:{}", content.object(stack.object).id));
                (Msg::new(msg::health::ROTTED_AWAY).role("what", what))
                    .role("count", i64::from(stack.count))
            })
            .collect();
        let mut i = 0;
        actor.inventory.retain(|_| {
            let keep = !rotted.contains(i);
            i += 1;
            keep
        });
        actor.equipment.after_removal(&rotted);
        if id == self.state.player {
            for text in told {
                self.note(text);
            }
        }
    }

    /// Food that has rotted away leaves the piles of the level the player is on, but a quest's
    /// object (`untakeable.rs`): dropped, it stays, rotten, to be picked up again. Checked as
    /// perception runs; food lying elsewhere goes when the player comes there.
    pub(in crate::world) fn rot_away(&mut self) {
        let content = self.content.clone();
        let now = self.state.time;
        if content.hunger().is_none() {
            return;
        }
        let state = &mut *self.state;
        let kept = state.quests.protected();
        let gone = |s: &Stack| {
            rot::stage(&content, s, now) == Some(Stage::Gone) && !kept.contains(&s.object)
        };
        let level =
            (state.levels.get_mut(&state.current_level)).expect("current level is instantiated");
        // A pile in a frozen chunk of a world rots on as it thaws (`world/turn/freeze.rs`).
        let cells: Vec<_> = (level.objects.iter())
            .filter(|(p, pile)| level.in_focus(**p) && pile.iter().any(gone))
            .map(|(p, _)| *p)
            .collect();
        for p in cells {
            let pile: Vec<Stack> = (level.objects_at(p).iter())
                .filter(|s| !gone(s))
                .cloned()
                .collect();
            level.set_pile(p, pile);
        }
    }
}

/// How long from `now`, in seconds, until the first food in `inventory` rots away (0 when some
/// already has), but the objects `kept` (`untakeable.rs::untakeable_from`); `None` when none will.
pub(in crate::world) fn until_rots(
    inventory: &[Stack],
    content: &crate::content::Content,
    now: GameTime,
    kept: &BTreeSet<ObjectId>,
) -> Option<u64> {
    // When it rots away first: the quests' objects are asked only of food that does.
    (inventory.iter())
        .filter_map(|s| rot::gone_at(content, s).filter(|_| !kept.contains(&s.object)))
        .map(|at| at.since(now).as_seconds())
        .min()
}
