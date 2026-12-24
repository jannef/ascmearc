//! Seal gates, seal-stones, and levels where teleports fail (`content/seal.rs`).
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
//!   ([`crate::content::SealStone::struck`]), so a second blow does nothing. On a floor over
//!   several chunks of a world, a gate out of focus opens as it comes into it.
//! - **A mark of the run** (`content/seal_run.rs`): its stone's strike is kept for the run too
//!   ([`WorldState::seals_struck`](crate::world::WorldState::seals_struck)), and its gates
//!   elsewhere open as the player arrives on their level ([`World::open_struck_gates`],
//!   `travel.rs`), never as a level is made. A strike that opens nothing on the level is heard as
//!   from afar, the place unnamed.
//! - **`no_teleport`**: such a level lays the teleport anchor on everyone there
//!   (`world/magic/teleport.rs`).
//!
//! Nothing here draws at random.

use crate::action::Event;
use crate::content::{ActionKind, SealScope};
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::noise::Act;
use crate::world::{Spent, World};

impl World {
    /// The player, at `from`, walks into the seal gate or seal-stone at `to`: the gate opens
    /// from its inner side or says its sign, the stone is struck (module docs). `None` where
    /// neither stands.
    pub(in crate::world) fn bump_seal(
        &mut self,
        (from, to): (Pos, Pos),
        events: &mut Vec<Event>,
    ) -> Option<Spent> {
        let rules = self.content.seals();
        let (gate, gate_open, stone) = (rules.gate, rules.gate_open, rules.stone);
        let level = self.state.current();
        let terrain = *level.terrain.get(to)?;
        // A hostile incorporeal creature the player sees in it is struck instead, as in any
        // solid terrain (`travel.rs`).
        if let Some(other) = self.state.actor_at(level.id(), to)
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
            return Some(self.refuse(match seal {
                Some(g) => Msg::new(msg::fixtures::SEAL_GATE_HOLDS).role("mark", mark(&g.mark)),
                None => msg::fixtures::SEAL_GATE_HOLDS_BARE.into(),
            }));
        }
        if terrain != stone {
            return None;
        }
        let Some(seal) = (level.record_at(to).seals().stones.get(&to)).filter(|s| !s.struck) else {
            return Some(self.refuse(msg::fixtures::SEAL_STONE_SPENT));
        };
        let id = seal.mark.clone();
        let run = rules.mark(&id).is_some_and(|m| m.scope == SealScope::Run);
        let player = self.state.player;
        let price = self.price_of(player, ActionKind::OpenDoor);
        let place = level.record_at(to).id;
        let opens: Vec<Pos> = (level.records().filter(|r| r.id == place))
            .flat_map(|r| &r.seals().gates)
            .filter(|(p, g)| g.mark == id && level.terrain.get(**p) == Some(&gate))
            .filter(|(p, _)| level.in_focus(**p))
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

    /// On arrival on a level (`travel.rs`), and as chunks of a world come into focus (`anchor.rs`):
    /// each shut gate there whose mark of the run, or whose stone in the same place, has been
    /// struck opens, for good, with no word. A level is made from the seed alone, so one made
    /// before the strike and one made after are the same once entered.
    pub(in crate::world) fn open_struck_gates(&mut self) {
        let rules = self.content.seals();
        let (gate, gate_open) = (rules.gate, rules.gate_open);
        let level = self.state.current();
        // A world's are on the records of the chunks stamped with them.
        let struck = |place: &str, mark: &str| {
            let there = level.records().filter(|r| r.id == place);
            self.state.seals_struck.contains(mark)
                || (there.flat_map(|r| r.seals().stones.values()))
                    .any(|s| s.struck && s.mark == mark)
        };
        let opens: Vec<Pos> = (level.records())
            .flat_map(|r| r.seals().gates.iter().map(move |gate| (r, gate)))
            .filter(|(r, (p, g))| level.terrain.get(**p) == Some(&gate) && struck(&r.id, &g.mark))
            .map(|(_, (p, _))| *p)
            .collect();
        for p in opens {
            self.set_terrain(p, gate_open);
        }
    }
}

/// A mark by its sign's name: `seal_mark:<id>` ("hand").
fn mark(id: &str) -> Phrase {
    Phrase::id(format!("seal_mark:{id}"))
}
