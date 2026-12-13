//! Holy wrath, the Mynster's gift (the priest and paladin design §4, #3123): a toggle, its
//! talent's `holy_wrath { dice, stamina, mana, status }`.
//!
//! - **On** ([`World::holy_wrath`], `use:holy_wrath`): the player suffers its status (Holy wrath),
//!   for a wait's time; refused, free, without a turn's stamina and mana (`ability.rs`,
//!   `wrath_short`). **Used again**, it ends, taking no time.
//! - **Its price** ([`upkeep`], from `World::live`): each tick of the status (a base turn) takes
//!   its stamina and its mana; when either cannot be paid, the status ends, said.
//! - **While on**: a melee attack on a hostile beside the player, with another hostile beside,
//!   strikes them all, clockwise from the one attacked ([`World::wrath_around`], Whirl's loop,
//!   `World::strike_around`), and its die falls on the unholy (`World::holy_wrathed`, `smite.rs`).

use crate::action::Event;
use crate::content::{ActionKind, Content};
use crate::status::Effect;
use crate::world::{Actor, ActorId, Spent, World};

impl World {
    /// Holy wrath used: on, for a wait's time, or, while it is on, off again for no time.
    pub(super) fn holy_wrath(&mut self, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let Some(wrath) = self
            .state
            .player()
            .talent_mods(&self.content)
            .faith
            .holy_wrath
        else {
            return Spent::Nothing;
        };
        if let Some(&on) = self.state.player().effects.get(wrath.status) {
            self.edit_player().effects.remove(wrath.status);
            self.ended(player, &[on], events);
            return Spent::NoTime;
        }
        self.afflict(player, wrath.status, 1, Some(player), events);
        Spent::Turn(self.price_of(player, ActionKind::Wait))
    }

    /// The hostiles beside the player that a melee attack on `target` strikes, when Holy wrath is
    /// on and `target` is one of two or more of them; `None` for an ordinary attack.
    pub(in crate::world) fn wrath_around(&self, target: ActorId) -> Option<Vec<(ActorId, bool)>> {
        let me = self.state.player();
        let wrath = me.talent_mods(&self.content).faith.holy_wrath?;
        if !me.effects.has(wrath.status) || !held(&self.content, me) {
            return None;
        }
        let around = self.hostiles_beside();
        (around.len() > 1 && around.iter().any(|&(id, _)| id == target)).then_some(around)
    }
}

/// `turns` ticks of Holy wrath's status passed for `actor`: each takes its stamina and mana. When
/// one cannot be paid, nothing more is taken and the status ends: removed, and returned for its
/// end to be said.
pub(in crate::world) fn upkeep(actor: &mut Actor, content: &Content, turns: u64) -> Option<Effect> {
    let wrath = actor.talent_mods(content).faith.holy_wrath?;
    // Dormant (its holder no longer leans good), it is gone from the menu, so nothing could end
    // it: it ends at its next turn.
    if turns > 0 && !held(content, actor) {
        let on = actor.effects.get(wrath.status).copied();
        actor.edit(content).effects.remove(wrath.status);
        return on;
    }
    let stamina = content.everyone_resource();
    for _ in 0..turns {
        let held = (stamina.and_then(|s| actor.rare().resources.get(s))).map_or(0, |p| p.value);
        if held < wrath.stamina || actor.mana < wrath.mana {
            let on = actor.effects.get(wrath.status).copied();
            actor.edit(content).effects.remove(wrath.status);
            return on;
        }
        if let Some(pool) =
            stamina.and_then(|s| actor.rare_held_mut().and_then(|r| r.resources.get_mut(s)))
        {
            pool.value -= wrath.stamina;
        }
        actor.mana -= wrath.mana;
    }
    None
}

/// Whether `actor` holds Holy wrath for the side it leans to (`side = "good"`), not dormant.
fn held(content: &Content, actor: &Actor) -> bool {
    super::smite::holds_good_passive(content, actor, super::smite::is_holy_wrath)
}
