//! Knock (#2801 §3): a
//! Transmutation spell anyone may learn (`data/spells/knock.toml`, `[spell.effect] unlock`), a
//! touch cast at the lock beside the caster (`use:knock:X,Y`), or read from its scroll; priced,
//! checked, and paid on the one cast path (`world/magic/cast.rs`). The lock of the locked door or
//! shut chest there springs open: the lock is gone ("The lock springs open with a click."),
//! nothing opens, and no trap springs; `open:DIR` then opens it as an unlocked one. At a mimic
//! the caster takes for a chest the spell finds it out, with no blow. Where nothing locked stands
//! (an unlocked door or chest, anything else) it is refused with no time and nothing spent, the
//! same line for each. It draws nothing at random but the cast's own check.

use crate::action::Event;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::world::magic::cast::Cast;
use crate::world::{ActorId, World};

impl World {
    /// Knock at `at` asks for a lock beside the player, or a mimic they take for a chest.
    pub(in crate::world) fn may_knock(&self, at: Pos) -> Result<(), Msg> {
        let here = self.player_pos();
        if at == here || here.chebyshev(at) > 1 {
            return Err(msg::magic::TOUCH_NEXT_TO_YOU.into());
        }
        let level = self.state.current();
        let lockable = (level.terrain.get(at)).is_some_and(|t| {
            let def = self.content.terrain(*t);
            def.is_closed_door() || def.is_shut_chest()
        });
        if self.taken_for_chest(at).is_some() || lockable && level.locks.contains_key(&at) {
            return Ok(());
        }
        Err(msg::fixtures::NO_LOCK_TO_SPRING.into())
    }

    /// The mimic on `at` the player takes for a chest.
    fn taken_for_chest(&self, at: Pos) -> Option<ActorId> {
        self.mimic_at(at).filter(|&m| !self.perception.shows(m))
    }

    /// Knock at `at`: the lock there springs open (module docs).
    pub(in crate::world) fn cast_knock(
        &mut self,
        cast: &Cast<'_>,
        at: Pos,
        events: &mut Vec<Event>,
    ) {
        self.sound_at(cast.def.look.noise, self.player_pos());
        // At a mimic the player takes for a chest, the spell finds it out (`mimic.rs`), and no
        // blow comes (it was no hand).
        if let Some(mimic) = self.taken_for_chest(at) {
            let knocked = crate::world::creatures::mimic::Reveal::Knocked;
            self.reveal_mimic(mimic, knocked, events);
        } else {
            self.state.current_mut().locks.remove(&at);
            self.say(msg::fixtures::LOCK_SPRINGS);
        }
        self.spell_landed(cast, self.state.player, true);
    }
}
