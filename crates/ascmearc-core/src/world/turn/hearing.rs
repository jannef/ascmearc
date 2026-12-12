//! The noise an action makes (the loudness and its reach are [`crate::noise`]) and the hearing
//! check (`docs/dev/hearing.md` "The hearing check"; the design, `docs/design/stealth.md` §5):
//! made where the action happens, heard at once by everyone it reaches.
//!
//! - **Who listens**: everyone a noise arrives at ([`noise::hearers`]: loudness left above 0
//!   where it stands, not deaf), but its maker, and an awake creature for a calm sound (a step,
//!   a door, a voice) made by a creature not hostile to it ([`World::pays_no_heed`], #3272).
//! - **Seen**: a listener that sees who made the noise (made where its maker stands or beside
//!   it: a step, a door, a blow; the player by their perception, a creature by
//!   `World::sees_now`, never asleep) hears it as it was, loud, with no check.
//! - **The check**: anyone else rolls 2d12 + its Willpower modifier + Listen
//!   ([`crate::world::Actor::listen`]; the door's `keener` for a sound that comes by the door the
//!   player listens at) against `[notice] base` + the noise's passive ([`passive`]), one keyed
//!   draw pair `hear/<listener>/<maker or cell>`. No automatic results. Failed, it hears nothing.
//! - **The stage** is the margin (`[heard]`): faint, clear, or loud ([`crate::noise::Volume`]).
//!   **The pick**: one keyed draw `guess/<listener>/<turn>`, even odds among the cells the stage
//!   allows ([`noise::guess_cells`]) but its own and one where it sees someone standing; what it
//!   keeps ([`Heard`]) is that cell. So the snapshot is a function of the state.
//! - Without `[notice]` and `[heard]` (fixtures), whoever a noise arrives at hears it loud.
//!
//! `world/mod.rs` has nothing of it; the actions call these where they happen.

use crate::check;
use crate::combat;
use crate::content::{HeardRules, NoticeRules};
use crate::geom::Pos;
use crate::noise::{self, Act, Heard, Noise, Reached, SoundKind, Volume};
use crate::skills::Use;
use crate::stats::Stat;
use crate::world::combat::notice;
use crate::world::{ActorId, World};

impl World {
    /// The noise of `act` by `actor` on the current level (under its burden and its skills),
    /// heard by those it reaches.
    pub(in crate::world) fn make_noise(&mut self, actor: ActorId, act: Act) {
        self.make_noise_at(actor, act, 100);
    }

    /// The noise of `actor` stepping onto `to` (it has just moved), `fleeing` or not
    /// ([`World::flees`]): a stance may quieten a flight.
    pub(in crate::world) fn make_step_noise(&mut self, actor: ActorId, to: Pos, fleeing: bool) {
        let percent = match self.state.actors.get(&actor) {
            Some(a) if fleeing => {
                self.content
                    .stance_def(a.fought_as(&self.content))
                    .flee_noise
            }
            _ => 100,
        };
        self.make_noise_at(actor, Act::Step(to), percent);
        // A step builds a unique's momentum (`gather.rs`).
        self.note_step(actor);
    }

    /// [`World::make_noise`] with the noise's loudness scaled to `percent`. A step of the
    /// player's that a creature's hearing check missed trains Stealth.
    pub(in crate::world) fn make_noise_at(&mut self, actor: ActorId, act: Act, percent: u32) {
        let (state, content) = (&self.state, &self.content);
        let Some(a) = state.actors.get(&actor) else {
            return;
        };
        let burden = state.load(content, a).penalty();
        let made = noise::noise(content, state.current(), a, burden, act);
        let made = made.map(|mut n| {
            n.loudness = u16::try_from(u32::from(n.loudness) * percent / 100).unwrap_or(u16::MAX);
            n
        });
        let Some(made) = made.filter(|n| n.loudness > 0) else {
            return;
        };
        let missed = self.spread_noise(made);
        let stepped = actor == self.state.player && matches!(act, Act::Step(_));
        if missed && stepped && self.trains(Use::Sneak) {
            self.train(Use::Sneak);
        }
    }

    /// `noise` is heard on the current level (module docs): everyone it reaches who sees its
    /// maker, or makes the hearing check, keeps it in their [`crate::world::Actor::heard`]
    /// list, and the sleepers who hear it at their den's stage wake (`den.rs`). Whether a
    /// creature's check missed it.
    pub(in crate::world) fn spread_noise(&mut self, noise: Noise) -> bool {
        let reached = noise::hearers(&self.state, &self.content, noise);
        let mut woken = Vec::new();
        let mut missed = false;
        for r in reached {
            if self.pays_no_heed(r.id, noise) {
                continue;
            }
            let Some(heard) = self.hears(r, noise) else {
                missed |= r.id != self.state.player;
                continue;
            };
            if let Some(actor) = self.state.actors.get_mut(&r.id) {
                actor.heard.push(heard);
            }
            if self.wakes_to(r.id, heard.volume) {
                woken.push(r.id);
            }
        }
        for id in woken {
            self.wake(id);
        }
        missed
    }

    /// Whether listener `id` pays no heed to `noise` (#3272, `docs/design/creature-hearing.md`):
    /// it is an awake creature, and the noise is a calm one (`SoundKind::calm`) made by a creature
    /// not hostile to it. The player and sleepers listen to everything, and everyone to the
    /// player's noises.
    fn pays_no_heed(&self, id: ActorId, noise: Noise) -> bool {
        let player = self.state.player;
        if id == player || !noise.kind.calm() {
            return false;
        }
        let Some(maker) = noise.maker.filter(|&m| m != player) else {
            return false;
        };
        let (Some(me), Some(them)) = (self.state.actors.get(&id), self.state.actors.get(&maker))
        else {
            return false;
        };
        !self.asleep(id) && !notice::hostile(&self.state, &self.content, me, them)
    }

    /// What listener `r.id` makes of `noise`, which reached it (module docs): `None` if its
    /// hearing check failed.
    fn hears(&mut self, r: Reached, noise: Noise) -> Option<Heard> {
        let exact = |volume, seen| Heard {
            kind: noise.kind,
            at: noise.at,
            source: noise.at,
            loudness: r.loudness,
            volume,
            seen,
        };
        if self.sees_maker(r.id, noise) {
            return Some(exact(Volume::Loud, true));
        }
        let Some(heard) = self.content.surprise().and_then(|s| s.heard) else {
            return Some(exact(Volume::Loud, false));
        };
        let (modifier, needed) = self.hearing_odds(r, noise)?;
        let maker = noise.maker.map_or_else(
            || format!("{},{}", noise.at.x, noise.at.y),
            |m| self.state.actors.key(m).to_string(),
        );
        let key = self.state.actors.key(r.id).to_string();
        let mut rng = crate::rng::draw!(self, "hear/{}/{}", key, maker);
        let margin = check::margin(combat::roll_natural(&mut rng), modifier, needed);
        if margin < 0 {
            return None;
        }
        let volume = heard.stage(margin);
        let at = self.guess(r.id, noise.at, volume);
        Some(Heard {
            at,
            ..exact(volume, false)
        })
    }

    /// Listener `r.id`'s hearing check for `noise` (module docs): its modifier (Willpower,
    /// Listen, the door's `keener`) and the number needed (`[notice] base` + the passive).
    /// `None` without the rules, or for the deaf.
    pub(in crate::world) fn hearing_odds(&self, r: Reached, noise: Noise) -> Option<(i32, i32)> {
        let surprise = self.content.surprise();
        let (rules, heard) = (surprise?.notice?, surprise?.heard?);
        let me = self.state.actors.get(&r.id)?;
        let listen = me.listen(&self.content)?;
        let door = if r.by_door {
            self.state.listening.map_or(0, |l| l.keener)
        } else {
            0
        };
        let modifier = me.effective_stats(&self.content).modifier(Stat::Willpower) + listen + door;
        Some((
            modifier,
            rules.base + self.passive(&rules, &heard, r, noise),
        ))
    }

    /// Whether listener `id` sees who made `noise`: it was made where its maker stands or beside
    /// it, and the player perceives the maker, or the creature (awake) sees it now.
    fn sees_maker(&mut self, id: ActorId, noise: Noise) -> bool {
        let Some(maker) = noise.maker else {
            return false;
        };
        let near = (self.state.actors.get(&maker)).is_some_and(|m| m.pos.chebyshev(noise.at) <= 1);
        if !near {
            return false;
        }
        self.sees_standing(id, maker)
    }

    /// Whether listener `id` sees actor `other` where it stands: the player by their
    /// perception, a creature (awake) by its sight and its noticing.
    fn sees_standing(&mut self, id: ActorId, other: ActorId) -> bool {
        if id == self.state.player {
            return self.perception.shows(other);
        }
        !self.asleep(id) && self.sees_now(id, other)
    }

    /// The noise's passive against listener `r.id` (the design's §5.1): its maker's Dexterity
    /// modifier, and its Quiet on a step or a door; the distance in the cells the sound
    /// travelled (`(loudness at the source − at the listener) / 10`, noticing's scale); the
    /// loudness term; and a busy listener.
    fn passive(&self, rules: &NoticeRules, heard: &HeardRules, r: Reached, noise: Noise) -> i32 {
        let content = &self.content;
        let maker = noise.maker.and_then(|m| self.state.actors.get(&m));
        let quiet = matches!(
            noise.kind,
            SoundKind::Footsteps | SoundKind::DoorOpened | SoundKind::DoorClosed
        );
        let mover = maker.map_or(0, |m| {
            m.effective_stats(content).modifier(Stat::Dexterity)
                + if quiet { m.quiet(content) } else { 0 }
        });
        let cells = i32::from(noise.loudness.saturating_sub(r.loudness) / noise::STEP_LOSS);
        let busy = (self.state.actors.get(&r.id))
            .is_some_and(|me| notice::busy(&self.state, content, rules, me, maker.map(|m| m.key)));
        mover
            + rules.distance(cells, false)
            + heard.loudness(i32::from(noise.loudness))
            + if busy { rules.busy } else { 0 }
    }

    /// The cell listener `id` places a sound made at `at` and heard at stage `volume` on: one
    /// keyed draw, even odds among [`noise::guess_cells`] but its own cell and a cell where it
    /// sees someone standing (never one that merely looks empty); `at` if none is left.
    pub(in crate::world) fn guess(&mut self, id: ActorId, at: Pos, volume: Volume) -> Pos {
        let Some(me) = self.state.actors.get(&id) else {
            return at;
        };
        let (here, level) = (me.pos, me.level);
        let cells = noise::guess_cells(self.state.current(), &self.content, at, volume);
        let near = self.state.in_focus(&level);
        let standing: Vec<(ActorId, Pos)> = (self.state.actors.of(&near))
            .filter(|a| a.id != id && cells.contains(&a.pos))
            .map(|a| (a.id, a.pos))
            .collect();
        let mut seen = Vec::new();
        for (other, p) in standing {
            if self.sees_standing(id, other) {
                seen.push(p);
            }
        }
        let cells: Vec<Pos> = (cells.into_iter())
            .filter(|&p| p != here && !seen.contains(&p))
            .collect();
        match cells.len() {
            0 => at,
            1 => cells[0],
            n => {
                let key = self.state.actors.key(id).to_string();
                let turn = self.state.turn;
                cells[crate::rng::draw!(self, "guess/{}/{}", key, turn).index(n)]
            }
        }
    }
}
