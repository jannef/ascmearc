//! The frenzy stance: one's own rage puts one in it and holds
//! them there, and nothing else ever does. [`settle`] is the one rule: an actor raging with its
//! own Rage (the status its Rage ability brings) is in the frenzy stance, and one in the
//! frenzy stance that is not raging so is put in the aggressive stance. The world settles the
//! stance wherever a status begins (`World::afflict`) or ends (`World::ended`, and the rising
//! that burns every status away). `World::set_stance` refuses the frenzy stance, and any change
//! while it holds. The player stays aggressive until they choose otherwise; a creature goes back to
//! neutral once the fight is over for it ([`Actor::forget_fight`]).

use crate::content::{CombatStance, Content};
use crate::world::{Actor, ActorId, World};

/// Whether `actor` rages with its own Rage: the status its Rage ability brings is on it.
/// Nobody without the ability ever is, whatever statuses they suffer.
pub(in crate::world) fn raging(actor: &Actor, content: &Content) -> bool {
    (actor.talent_mods(content).martial.rage_status(content)).is_some_and(|s| actor.effects.has(s))
}

/// Puts `actor`'s stance right by the rule (the module's doc): returns the stance it was in, if
/// it changed.
pub(super) fn settle(actor: &mut Actor, content: &Content) -> Option<CombatStance> {
    let was = actor.stance;
    actor.stance = match (raging(actor, content), was) {
        (true, _) => CombatStance::Frenzy,
        (false, CombatStance::Frenzy) => CombatStance::Aggressive,
        (false, other) => other,
    };
    (actor.stance != was).then_some(was)
}

impl World {
    /// Settles actor `id`'s stance ([`settle`]), telling the player of theirs (a note: said after
    /// the action's own messages, and it does not stop a rest).
    pub(in crate::world) fn settle_stance(&mut self, id: ActorId) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        if settle(actor, &self.content).is_none() || id != self.state.player {
            return;
        }
        // A note, said after the rage's own words.
        let text = match self.state.player().stance {
            CombatStance::Frenzy => crate::msg::combat::FRENZY,
            _ => crate::msg::combat::FRENZY_ENDS,
        };
        self.action.notes.push(text.into());
    }
}
