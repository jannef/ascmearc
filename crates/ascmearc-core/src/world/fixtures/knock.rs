//! Knock (#3110; docs/design/class-wizard.md §3, first docs/design/chests-and-treasure.md §9): a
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
use crate::msg;
use crate::world::World;
use crate::world::magic::cast::Cast;

impl World {
    /// Knock cast at `at`: the lock there springs open (module docs). Whether it went off
    /// (`false`: refused, said, nothing spent).
    pub(in crate::world) fn cast_knock(
        &mut self,
        cast: &Cast<'_>,
        at: Option<Pos>,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(at) = at else {
            return false;
        };
        let here = self.player_pos();
        if at == here || here.chebyshev(at) > 1 {
            self.say(msg::magic::TOUCH_NEXT_TO_YOU);
            return false;
        }
        // At a mimic the player takes for a chest, the spell finds it out (`mimic.rs`): the cast
        // is paid, and no blow comes (it was no hand).
        if let Some(mimic) = self.mimic_at(at).filter(|&m| !self.perception.shows(m)) {
            if self.pay_cast(cast) {
                self.say_cast_message(cast.def);
                self.sound_at(cast.def.look.noise, here);
                let knocked = crate::world::creatures::mimic::Reveal::Knocked;
                self.reveal_mimic(mimic, knocked, events);
                self.spell_landed(cast, self.state.player, true);
            }
            return true;
        }
        let level = self.state.current();
        let lockable = (level.terrain.get(at)).is_some_and(|t| {
            let def = self.content.terrain(*t);
            def.is_closed_door() || def.is_shut_chest()
        });
        if !lockable || !level.locks.contains_key(&at) {
            self.say(msg::fixtures::NO_LOCK_TO_SPRING);
            return false;
        }
        if !self.pay_cast(cast) {
            return true;
        }
        self.say_cast_message(cast.def);
        self.sound_at(cast.def.look.noise, here);
        self.state.current_mut().locks.remove(&at);
        self.say(msg::fixtures::LOCK_SPRINGS);
        self.spell_landed(cast, self.state.player, true);
        true
    }
}
