//! Seal gates, seal-stones, and levels where teleports fail (docs/design/level-generators.md
//! §5.1, §5.2; `content/seal.rs`).
//!
//! - **A gate** (`seal_gate`) is a grille: seen through, never opened by a hand, a kick, a pick,
//!   Knock, or digging (it is no door and has no `hardness`, so those refuse it as any wall). The
//!   player walking into it from the front is told its sign ("It bears the sign of the hand.")
//!   and spends nothing. **From its inner side it opens to anyone**: a bump from a cell across
//!   the gate's line on its `inner` side ([`crate::content::SealGate::from_inside`]) swings it
//!   open for good (`seal_gate_open`), priced as opening a door. So whoever is set down past a
//!   gate (a fall, a way up from below) can always walk out to the `<`.
//! - **A stone** (`seal_stone`) is struck by walking into it, for good: every shut gate of its
//!   mark on the level opens there and then, and the strike is kept on the stone
//!   ([`crate::content::SealStone::struck`]), so a second blow does nothing.
//! - **A mark of the run** (`content/seal_run.rs`): its stone's strike is kept for the run too
//!   ([`WorldState::seals_struck`]), and its gates elsewhere open as the player arrives on their
//!   level ([`World::open_struck_gates`], `travel.rs`), never as a level is made. A strike that
//!   opens nothing on the level is heard as from afar, the place unnamed.
//! - **`no_teleport`**: on such a level every teleport fails and says so, the check made in the
//!   one function the random ones call ([`World::teleport`]: a trap, a potion of blinking, a
//!   spell's or a lesson's mishap, a feature's outcome, a warp, a rod) and by the two that land
//!   by their own rule (the Blink spell, a miscast's swap). A creature's blink (`blink.rs`), a
//!   hop to its target's side, is no teleport and is left alone. The player is told on arrival
//!   ([`arrive_line`]).
//!
//! Nothing here draws at random.

use crate::action::Event;
use crate::content::{ActionKind, SealScope};
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::noise::Act;
use crate::world::{ActorId, Spent, World, WorldState};

impl World {
    /// The player, at `from`, walks into the seal gate or seal-stone at `to`: the gate opens
    /// from its inner side or says its sign, the stone is struck (module docs). `None` where
    /// neither stands.
    pub(in crate::world) fn bump_seal(
        &mut self,
        (from, to): (Pos, Pos),
        events: &mut Vec<Event>,
    ) -> Option<Spent> {
        let rules = self.content.seals()?;
        let (gate, gate_open, stone) = (rules.gate, rules.gate_open, rules.stone);
        let level = self.state.current();
        let terrain = *level.terrain.get(to)?;
        // A hostile incorporeal creature the player sees in it is struck instead, as in any
        // solid terrain (`travel.rs`).
        if let Some(other) = self.state.actor_at(&level.record.id, to)
            && self.perception.sees_actors_at(to)
            && self.may_strike(self.state.player, other.id)
        {
            return None;
        }
        if terrain == gate {
            // On the record of the place it is in: a chunk's, where its square was stamped.
            let seal = level.record_at(to).seals().gates.get(&to).cloned();
            if seal.as_ref().is_some_and(|g| g.from_inside(to, from)) {
                let player = self.state.player;
                let price = self.price_of(player, ActionKind::OpenDoor);
                self.make_noise(player, Act::OpenDoor(to));
                self.set_terrain(to, gate_open);
                events.push(Event::DoorOpened { pos: to });
                self.say(msg::fixtures::SEAL_GATE_OPENS);
                return Some(Spent::Turn(price));
            }
            self.say(match seal {
                Some(g) => Msg::new(msg::fixtures::SEAL_GATE_HOLDS).role("mark", mark(&g.mark)),
                None => msg::fixtures::SEAL_GATE_HOLDS_BARE.into(),
            });
            return Some(Spent::Nothing);
        }
        if terrain != stone {
            return None;
        }
        let Some(seal) = (level.record_at(to).seals().stones.get(&to)).filter(|s| !s.struck) else {
            self.say(msg::fixtures::SEAL_STONE_SPENT);
            return Some(Spent::Nothing);
        };
        let id = seal.mark.clone();
        let run = rules.mark(&id).is_some_and(|m| m.scope == SealScope::Run);
        let player = self.state.player;
        let price = self.price_of(player, ActionKind::OpenDoor);
        let opens: Vec<Pos> = (level.record_at(to).seals().gates.iter())
            .filter(|(p, g)| g.mark == id && level.terrain.get(**p) == Some(&gate))
            .map(|(p, _)| *p)
            .collect();
        let seals = self.state.current_mut().record_at_mut(to).seals_mut();
        if let Some(s) = seals.stones.get_mut(&to) {
            s.struck = true;
        }
        // Nothing opens here: a mark of the run's gates stand elsewhere, heard from afar.
        let far = run && opens.is_empty();
        for p in opens {
            self.set_terrain(p, gate_open);
            events.push(Event::DoorOpened { pos: p });
        }
        self.make_noise(player, Act::OpenDoor(to));
        let line = match far {
            true => msg::fixtures::SEAL_STONE_FAR,
            false => msg::fixtures::SEAL_STONE_STRUCK,
        };
        self.say(Msg::new(line).role("mark", mark(&id)));
        if run {
            self.state.seals_struck.insert(id);
        }
        Some(Spent::Turn(price))
    }

    /// On arrival on a level (`travel.rs`): each shut gate there whose mark of the run has been
    /// struck opens, for good, with no word. A level is made from the seed alone, so one made
    /// before the strike and one made after are the same once entered.
    pub(in crate::world) fn open_struck_gates(&mut self) {
        let Some(rules) = self.content.seals() else {
            return;
        };
        let (gate, gate_open) = (rules.gate, rules.gate_open);
        let level = self.state.current();
        // A world's are on the records of the chunks stamped with them.
        let records = std::iter::once(&level.record).chain(level.chunks.values());
        let opens: Vec<Pos> = (records.flat_map(|r| r.seals().gates.iter()))
            .filter(|(p, g)| {
                level.terrain.get(**p) == Some(&gate) && self.state.seals_struck.contains(&g.mark)
            })
            .map(|(p, _)| *p)
            .collect();
        for p in opens {
            self.set_terrain(p, gate_open);
        }
    }

    /// Whether teleports fail on the current level (`no_teleport`): if so, a teleport of
    /// `victim` fails, said for the player or for a creature the player sees there.
    pub(in crate::world) fn teleport_barred(&mut self, victim: ActorId) -> bool {
        if !self.state.current().record.no_teleport {
            return false;
        }
        let Some(actor) = self.state.actors.get(&victim) else {
            return true;
        };
        if victim == self.state.player {
            self.say(msg::fixtures::TELEPORT_FAILS);
        } else if self.perception.sees_actors_at(actor.pos) {
            let who = self.called_phrase(actor);
            self.say(Msg::new(msg::fixtures::TELEPORT_FAILS_WHO).role("who", who));
        }
        true
    }
}

/// A mark by its sign's name: `seal_mark:<id>` ("hand").
fn mark(id: &str) -> Phrase {
    Phrase::id(format!("seal_mark:{id}"))
}

/// The line said as the player arrives on a level where teleports fail; `None` elsewhere.
pub(in crate::world) fn arrive_line(state: &WorldState) -> Option<Msg> {
    state
        .current()
        .record
        .no_teleport
        .then(|| msg::fixtures::NO_TELEPORT_HERE.into())
}
