//! Charmed allies (the spell types design §7 entry 34; `docs/dev/creatures.md`
//! "Allies"): a hex with `[spell.effect] charm` (Beguile) makes the creature it falls on the
//! player's ally for a while, against its own band, and then it is itself again where it stands.
//!
//! - **The cast** ([`World::cast_charm`], the `charm` arm of `cast.rs::cast_hex`): the target is
//!   a hex's (`hex_target`: one the player sees within the spell's range, hostile to them). No
//!   check and no level limit. Refused, with no time and no mana, on a unique or an npc, an
//!   animated thing, a creature with no mind (`Content::has_mind`, or a risen
//!   berserk), one already an ally, without `allies.toml`, and at the cap of `[allies] most`.
//! - **The ally**: [`Ally`] with [`AllySource::Charmed`]`{ spell, faction }`: the spell, for its
//!   words, and the `faction_override` it had (saved: the variant is the save change), `until` now + the cast's degrees in minutes,
//!   following. Its `faction_override` becomes the player's faction, so every reader of stances
//!   takes it for the player's (its band turns on it), and it is an ally by every rule of
//!   `ally.rs`: orders, the kill credit, the friendly mark, the dumps. Its `Mind` is left as it
//!   was. It keeps its gear and leaves its corpse, as the creature it is.
//! - **The end** ([`World::charm_ends`]): when `until` passes (`allies_lapse`, through
//!   `ally_departs`), and when the player leaves its level (`ally.rs::follow_along`: it never
//!   comes along and never joins the retinue, the owner's Q12), the `faction_override` is put
//!   back and `ally` cleared: hostile again where it stands, said when the player sees it. What it
//!   summoned while charmed (`summon.rs`: a summon takes its summoner's faction) goes back with it. Leaving,
//!   it is said nothing (the player is gone). Hostile stair followers are chosen before the player
//!   leaves (`travel.rs::take_stairs`), while it is still an ally, so it is never taken along.
//!
//! Nothing here draws from any stream.

use super::ally::{Ally, AllySource, Order};
use crate::content::{SpellCharm, data_line};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::time::Duration;
use crate::world::magic::cast::Cast;
use crate::world::{ActorId, World};

impl World {
    /// A charm hex at `at` (the module docs). Returns whether the action took its time.
    pub(in crate::world) fn cast_charm(
        &mut self,
        cast: &Cast<'_>,
        charm: &SpellCharm,
        at: Pos,
    ) -> bool {
        let Some(rules) = self.content.allies().cloned() else {
            self.say(msg::allies::NOTHING_ANSWERS);
            return false;
        };
        let level = self.state.current_level.clone();
        let seen = (self.state.actor_at(&level, at))
            .filter(|_| self.perception.sees_actors_at(at))
            .map(|a| a.id);
        if let Some(id) = seen
            && self.master_of(id).is_some()
        {
            let who = self.called_phrase(&self.state.actors[&id]);
            self.say(Msg::new(msg::allies::ALREADY_AT_SIDE).role("who", who));
            return false;
        }
        let Some(target) = self.hex_target(at, cast.reach.range.unwrap_or(1)) else {
            return false;
        };
        if let Some(line) = self.uncharmable(target) {
            self.say(line);
            return false;
        }
        let player = self.state.player;
        if self.allies_here(player).len() >= usize::from(rules.most) {
            self.say(msg::allies::LEAD_NO_MORE);
            return false;
        }
        if !self.pay_cast(cast) {
            return true;
        }
        let minutes = u64::from(cast.degrees.unwrap_or(charm.minutes).max(1));
        let until = self.state.time + Duration::minutes(minutes);
        let faction = self.state.player().faction(&self.content);
        if let Some(actor) = self.state.actors.get_mut(&target) {
            let source = AllySource::Charmed {
                spell: cast.spell,
                faction: actor.rare().faction_override,
            };
            actor.rare_mut().faction_override = faction;
            let ally = Ally {
                master: player,
                source,
                order: Order::Follow,
                retinue: false,
                until: Some(until),
                rooted: false,
            };
            self.state
                .actors
                .set_ally(&self.content, target, Some(ally));
        }
        let who = self.called_phrase(&self.state.actors[&target]);
        let words = (self.content.spell_of(cast.spell)).map(|s| data_line::charm(&s.id, false));
        if let Some(words) = words {
            self.say(
                Msg::new(msg::allies::CHARM_TAKES)
                    .role("who", who)
                    .role("message", Arg::said(words)),
            );
        }
        self.spell_landed(cast, target, true);
        true
    }

    /// Why creature `id` cannot be charmed, as the player is told; `None` when it can.
    fn uncharmable(&self, id: ActorId) -> Option<Msg> {
        let actor = &self.state.actors[&id];
        let def = self.content.creature(actor.creature);
        let who = self.called_phrase(actor);
        if def.unique || actor.rare().npc.is_some() {
            return Some(Msg::new(msg::allies::NO_ONES_FOOL).role("who", who));
        }
        let mindless = actor.rare().risen.is_some() || !self.content.has_mind(actor.creature);
        mindless.then(|| Msg::new(msg::allies::NO_MIND_TO_CHARM).role("who", who))
    }

    /// Charmed creature `id`'s charm ends (the module docs): its faction is put back and it is
    /// no one's ally, where it stands; said when the player sees it and `told`.
    pub(in crate::world) fn charm_ends(&mut self, id: ActorId, told: bool) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let Some(AllySource::Charmed { spell, faction }) =
            actor.rare().ally.as_ref().map(|a| a.source.clone())
        else {
            return;
        };
        actor.rare_mut().faction_override = faction;
        let pos = actor.pos;
        self.state.actors.set_ally(&self.content, id, None);
        // What it summoned while charmed took the player's side with it, and goes back with it.
        let content = self.content.clone();
        let theirs = self.state.actors[&id].faction(&content);
        let mine = self.state.player().faction(&content);
        // The whole map: its summoned by its id, wherever they are (§6.1).
        for summoned in self.state.actors.values_mut() {
            if summoned.rare().summoner == Some(id) && summoned.faction(&content) == mine {
                let own = content.creature(summoned.creature).faction;
                summoned.rare_mut().faction_override = theirs.filter(|&f| Some(f) != own);
            }
        }
        // The spell is the charm's while the run's content is (saves are pinned to the version).
        let ends = (self.content.spell_of(spell))
            .filter(|s| s.effect.charm.is_some())
            .map(|s| data_line::charm(&s.id, true));
        if told
            && self.perception.sees_actors_at(pos)
            && let Some(ends) = ends
        {
            let who = self.called_phrase(&self.state.actors[&id]);
            self.say(
                Msg::new(msg::allies::CHARM_ENDS)
                    .role("who", who)
                    .role("ends", Arg::said(ends)),
            );
        }
    }
}
