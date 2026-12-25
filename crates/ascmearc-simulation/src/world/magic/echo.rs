//! Echo (a bargain of the old altars): each spell the player casts goes off twice, the second time
//! at a target of its own choosing, them among it.
//!
//! - **Which casts**: their own, paid in mana and not fizzled, whatever the first came to. Not a
//!   scroll, a wand, or a power, nor a miscast's second cast; and never one aimed at an object, a
//!   corpse, or a lock.
//! - **Whom**: one draw among the caster and everyone they see within the spell's range in a clear
//!   line, friend or foe. A spell on oneself, and one about the caster, has no choice to make; one
//!   that does nothing to its caster (Gale, Beguile) never chooses them, and with no one else there
//!   goes off once.
//! - **What**: the spell as it was cast, already paid for, with no check, marks, or miscast of its
//!   own ([`Cast::echo`]). On the caster, a heal heals them, and a zone or webs are laid about them;
//!   anything else turns on them as a full backfire does (`backfire.rs`). A death by it is put
//!   down to the spell.
//!
//! Determinism: the choice is `echo/player`; the rest draws as the spell does. No saved state.

use super::cast::Cast;
use crate::action::{Event, ReadTarget};
use crate::content::{Shape, SpellPurpose};
use crate::fov::radius2;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::world::{ActorId, Cause, World};

impl World {
    /// The player's own `cast` has gone off: once more, if they echo (module docs).
    pub(super) fn echo_cast(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let (content, def) = (self.content.clone(), cast.def);
        let me = self.state.player();
        if !me.talent_mods(&content).magic.echoes
            || self.state.death.is_some()
            || def.aims_item()
            || def.aims_corpse()
            || def.effect.unlock
        {
            return;
        }
        let echo = Cast::echo(me, &content, (cast.spell, def));
        if !def.aimed() {
            self.say(msg::magic::SPELL_ECHOES);
            self.perform(&echo, ReadTarget::Cell(self.player_pos()), events);
            return;
        }
        let (player, here) = (me.id, me.pos);
        let range = match def.shape {
            Shape::Touch => 1,
            _ => echo.reach.range.unwrap_or(1),
        };
        let near = self.state.in_focus(&self.state.current_level);
        // A wind and a charm go off by their own code (`World::perform`), and never on the caster.
        let outward = def.effect.push.is_some() || def.effect.charm.is_some();
        let mut whom: Vec<ActorId> = (!outward).then_some(player).into_iter().collect();
        whom.extend(
            (self.state.actors.of(&near))
                .filter(|a| a.id != player && a.pos.dist2(here) <= radius2(range))
                .filter(|a| self.perception.sees_actors_at(a.pos))
                .filter(|a| self.clear_shot(here, a.pos, player, a.id))
                .map(|a| a.id),
        );
        if whom.is_empty() {
            return;
        }
        let on = whom[draw!(self, "echo/player").below(whom.len() as u32) as usize];
        let (at, who) = match on == player {
            true => (here, self.you()),
            false => {
                let them = &self.state.actors[&on];
                (them.pos, self.called_phrase(them))
            }
        };
        self.say(Msg::new(msg::magic::SPELL_ECHOES_AT).role("who", who));
        // On its caster, a heal, a hex's zone, and its webs do there what they do anywhere.
        let turns = match def.kind {
            SpellPurpose::Heal => false,
            SpellPurpose::Hex => def.effect.zone.is_none() && !def.effect.web,
            _ => true,
        };
        if on == player && turns {
            self.miscast_backfire(player, &echo, true, events);
        } else if outward {
            self.perform(&echo, ReadTarget::Cell(at), events);
        } else {
            self.spell_goes_off(&echo, (here, at), events);
        }
        self.died_undealt(Cause::Spell(cast.spell));
    }
}
