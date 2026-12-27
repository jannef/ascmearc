//! The scroll of restoration (the priest design §11): a read with no
//! spell behind it ([`Reading::Cleanse`](crate::content::Reading::Cleanse)). Read on oneself, it
//! mends every point of stat damage (`mends`) and gives back every point drains took
//! (`restores`), as a temple's mending does, free, wherever the reader is; a disease showing
//! does not stop it (the temple's "Be cured first." is advice, not a rule here: the disease may
//! damage the stat again). It also ends every status `cured_by` [`RESTORATION`] (Stiffening, a
//! basilisk's gaze turning the reader to stone; the end line is said). With nothing of these to
//! mend or end it is refused, takes no time, and
//! keeps the scroll, as a cure with nothing to cure is. Otherwise, once made out (`decipher.rs`,
//! as a spell of level 0), the scroll is used up (Scroll savant's chance keeps it, and the read trains its stat, through `use_up`), said read (which
//! identifies its type), and each stat that comes back is named: "You feel your strength
//! return." No stream is drawn but the check's and Scroll savant's, and nothing new is saved.
//!
//! The cleanse itself ([`World::restore`]) is shared with the potion of restoration (kind
//! `restore`, `world/health/potion.rs`), which mends and restores both.

use crate::action::Event;
use crate::content::Cleansing;
use crate::lang::Msg;
use crate::msg;
use crate::stats::Stat;
use crate::world::{ActorId, World};

/// The means the scroll of restoration cures by (`cured_by`): Stiffening's.
pub const RESTORATION: &str = "restoration";

impl World {
    /// Whether `cleansing` would do anything for actor `id`: stat damage to mend, drained points
    /// to give back, or a status `restoration` cures.
    pub(in crate::world) fn needs_cleansing(&self, id: ActorId, cleansing: Cleansing) -> bool {
        !self.cured_by(id, RESTORATION).is_empty() || !self.cleansed_stats(id, cleansing).is_empty()
    }

    /// The stats `cleansing` would bring back for actor `id`, in stat order.
    fn cleansed_stats(&self, id: ActorId, cleansing: Cleansing) -> Vec<Stat> {
        let me = &self.state.actors[&id];
        (Stat::ALL.into_iter())
            .filter(|&stat| {
                (cleansing.mends && me.rare().damage.get(stat) > 0)
                    || (cleansing.restores && me.rare().drained[stat] > 0)
            })
            .collect()
    }

    /// The one cleanse (the scroll of restoration's read and the potion of restoration's
    /// draught): every point of stat damage mended (`mends`), every drained point back
    /// (`restores`), and every status `restoration` cures ended (Stiffening, its end line
    /// said); each stat that comes back to the player is named. Draws nothing. Returns whether anything was
    /// done.
    pub(in crate::world) fn restore(
        &mut self,
        id: ActorId,
        cleansing: Cleansing,
        events: &mut Vec<Event>,
    ) -> bool {
        let back = self.cleansed_stats(id, cleansing);
        if cleansing.mends
            && let Some(actor) = self.state.actors.get_mut(&id)
        {
            actor.edit(&self.content).rare().damage.mend_all();
        }
        if cleansing.restores {
            self.restore_drained(id);
        }
        let cured = self.cure(id, RESTORATION, events);
        let own = id == self.state.player;
        for stat in back.iter().filter(|_| own) {
            self.say(Msg::new(msg::magic::FEEL_STAT_RETURN).role("stat", stat.name()));
        }
        cured || !back.is_empty()
    }
}
