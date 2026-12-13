//! Leaving the campaign: the run ends by an ending, as by death (docs/dev/campaign.md
//! "Endings"). The rows are data (`content/ending.rs`); here they are met and taken:
//! [`World::ending_here`] (the rows met where the player stands, best first, which the
//! perception offers as `departure`), `Action::Depart` (ends the run with the best), and
//! [`World::run_over`], the one test of whether the run still goes on. Leaving tells the
//! epilogue (`World::tell_epilogue`, docs/dev/background.md "The epilogue"), saved on the ending.

use crate::chunk::Chunk;
use crate::content::{EndingDef, SURFACE};
use crate::geom::Pos;
use crate::lang::Arg;
use crate::msg;
use crate::time::GameTime;
use crate::world::{Spent, World};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

/// How the player's run ended when they left by an ending: shaped like
/// [`crate::world::Death`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ending {
    /// The turn it happened in.
    pub turn: u64,
    pub time: GameTime,
    /// Where: the level's name as the game says it (`PerceptionView::level_name`).
    pub place: Arg,
    /// The ending row taken ([`crate::content::Content::ending`]).
    pub id: String,
    /// The epilogue told as the run ended, by ids (`crate::background::tell_epilogue`); empty
    /// without a character or epilogue chapters.
    #[serde(default)]
    pub told: Vec<crate::background::Told>,
}

impl World {
    /// How the run ended, once the player has left by an ending: no action is taken after that.
    pub fn ending(&self) -> Option<&Ending> {
        self.state.ending.as_ref()
    }

    /// Whether the run is over, by death or by an ending: every action is refused, nothing is
    /// saved again.
    pub fn run_over(&self) -> bool {
        self.state.death.is_some() || self.state.ending.is_some()
    }

    /// The ending rows of the run's campaign at the player's cell whose conditions all hold,
    /// the highest `rank` first (rows of one rank in table order).
    pub fn ending_here(&self) -> Vec<&EndingDef> {
        let level = &self.state.current_level;
        let at = self.player_pos();
        let mut met: Vec<&EndingDef> = (self.content.endings().iter())
            .filter(|e| e.campaign == self.state.campaign)
            .filter(|e| (e.level == *level && e.pos == at) || self.on_walk_at(e, at))
            .filter(|e| self.ending_met(e))
            .collect();
        met.sort_by_key(|e| Reverse(e.rank));
        met
    }

    /// Whether the player, at `at`, stands at ending `e`'s place on the walk
    /// (docs/design/continuous-world.md §9.6): a row at a named place of the campaign's map is
    /// met on the surface where the place's square lays it (the pass's west end, `mapgen/fill.rs`).
    fn on_walk_at(&self, e: &EndingDef, at: Pos) -> bool {
        if self.state.current_level != SURFACE || Chunk::of(at) != Chunk::new(e.pos.x, e.pos.y) {
            return false;
        }
        let map = self.content.overworld_of(&self.state.campaign);
        map.is_some_and(|m| m.id == e.level)
            && (self.state.current().place(&self.content, at)).is_some_and(|p| p.name == e.at)
    }

    /// Whether ending `e`'s conditions hold: the unique it names carried (in the pack or worn),
    /// the creatures it names slain, and those it names alive.
    fn ending_met(&self, e: &EndingDef) -> bool {
        let slain = self.state.quests.slain_set();
        let carries = (e.carries.as_deref()).is_none_or(|id| {
            (self.state.player().inventory.iter())
                .any(|s| s.magic().and_then(|m| m.unique.as_deref()) == Some(id))
        });
        carries
            && e.slain.iter().all(|c| slain.contains(c))
            && !e.lives.iter().any(|c| slain.contains(c))
    }

    /// `Action::Depart`: the run ends with the best ending met at the player's cell, there and
    /// then (no time passes, no creature acts after it), and its epilogue told. Refused, taking no
    /// time, where no row's place is the player's cell, or while their load keeps them from moving
    /// (as stairs are).
    pub(in crate::world) fn depart(&mut self) -> Spent {
        let Some(id) = self.ending_here().first().map(|e| e.id.clone()) else {
            self.say(msg::levels::NO_WAY_UP);
            return Spent::Nothing;
        };
        if !self.can_move() {
            return Spent::Nothing;
        }
        let told = self.tell_epilogue(&id);
        self.state.ending = Some(Ending {
            turn: self.state.turn,
            time: self.state.time,
            place: Arg::from(self.state.current().record.name),
            id,
            told,
        });
        Spent::NoTime
    }
}
