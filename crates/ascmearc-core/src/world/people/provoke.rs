//! What an attack of the player's does to the one it is aimed at, whatever it is made with
//! (#3249; `docs/dev/combat.md` "Who minds a blow"): [`World::provoke`], the one entry point
//! that every attack calls, hit or miss, and a kill too: a blow, a shot, a throw, a kick, a
//! bash, blind fury's (`World::resolve`), a spell's strike (`World::spell_strikes`), a spell's
//! shove (`spell_rule.rs`), a rod's bolt (`rod.rs`), and a foul cloud of theirs (`zone.rs`).
//!
//! In order:
//! - what the struck one is: a Parley's truce is broken (`parley.rs`), a quarrel's wizard
//!   decides against the player (`quarrel.rs`), an open shop's keeper is outraged (`shop.rs`),
//!   one of a court with `provoked` joins that faction (`court.rs`), and a Beast-friend's
//!   befriended kind is theirs to fight from now on (`beast_friend.rs`);
//! - one of a **town's folk** (its faction a town's, `data/towns/`'s `faction`) turns the town
//!   ([`World::outrage_town`]): never forgiven, said once;
//! - the player's own **ally** leaves their side (`Actors::set_ally`), said when seen; a
//!   charmed one's charm ends (`charm.rs`); a summoned one keeps its time as `Actor::risen`,
//!   departing then and leaving nothing;
//! - and any creature still not hostile to the player after all that (a deer, a hermit, the ally
//!   just gone) turns on them alone: it joins the faction marked `struck` in `data/factions/`
//!   (the outraged) as its `faction_override`, as a robbed shopkeeper or one who caught the
//!   player stealing does. Never a faction's stance: a group turns only as a town does.
//!
//! `resolve` and a foul cloud call it before the harm lands, the others once it is dealt. A
//! creature already hostile changes nothing; one that died of the blow can still turn its town,
//! and a summon leaves no corpse either way.
//! The order never changes how a kill is judged: one hostile only for the player's own deed
//! (joined the struck faction, or of a town they turned) is judged as it stood before
//! (`alignment.rs` `World::foe_of_itself`), so a peaceful one struck and then killed is still a
//! peaceful kill. A target dummy is struck in peace (`dummy.rs`). Nothing here draws.

use crate::content::Stance;
use crate::lang::Msg;
use crate::msg;
use crate::world::{ActorId, Ally, AllySource, World};

impl World {
    /// The player attacked actor `target`, by any means (see the module docs). Its own messages
    /// are said after the attack's.
    pub(in crate::world) fn provoke(&mut self, target: ActorId) {
        let player = self.state.player;
        let Some(struck) = self.actor_or_fallen(target).filter(|_| target != player) else {
            return;
        };
        // A target dummy is struck in peace (`dummy.rs`).
        if self.content.creature(struck.creature).training.is_some() {
            return;
        }
        let (faction, ally) = (
            struck.faction(&self.content),
            struck.master() == Some(player),
        );
        self.break_truce(player, target);
        self.wizard_attacked(target);
        self.shop_provoked(target);
        self.provoke_court(target);
        self.break_empathy(target);
        let content = self.content.clone();
        let town = (content.towns().iter())
            .find(|t| faction.is_some() && content.factions().id(&t.faction) == faction);
        if let Some(said) = town.and_then(|t| self.outrage_town(t)) {
            self.action.news.push(said);
        }
        let Some(pos) = self.state.actors.get(&target).map(|a| a.pos) else {
            return;
        };
        if ally {
            let who = self.phrase_of(target);
            // A charmed one is itself again, so it is judged by its own faction, not the player's.
            self.charm_ends(target, false);
            let was = self.state.actors.set_ally(&self.content, target, None);
            // A called one keeps its time: it departs then, and leaves nothing when it falls,
            // as a risen one serving no one does (`Actor::risen`).
            if let Some(Ally {
                source: AllySource::Summoned { .. },
                until: Some(until),
                ..
            }) = was
                && let Some(actor) = self.state.actors.get_mut(&target)
            {
                actor.rare_mut().risen = Some(until);
            }
            if self.perception.sees_actors_at(pos) {
                self.action
                    .news
                    .push(Msg::new(msg::allies::TURNS_ON_YOU).role("who", who));
            }
        }
        if self.stance(player, target) != Stance::Hostile
            && let Some(wronged) = content.factions().struck()
            && let Some(actor) = self.state.actors.get_mut(&target)
        {
            actor.turn_on_player(&content, wronged);
        }
    }
}
