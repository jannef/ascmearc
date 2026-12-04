//! Sidestepping a known trap (#476): the player who steps onto a trap they know
//! of, of their own will (a move onto it, not a step they were turned into), may avoid it. It is
//! a check ([`crate::check`], #2582: the trap's difficulty counts, as for Sure step) of their
//! dodge plus `[avoid]`'s `bonus` in `data/traps.toml` ([`crate::content::TrapAvoid`]) and what
//! their skills give of [`Effect::Sidestep`] (Dodging, #2829) against the trap's `difficulty`. The dodge is the Dexterity and Dodge parts of their Defence
//! ([`World::trap_dodge`]), so worn armour and burden cap its Dexterity as they do in combat, and
//! whatever adds Dodge (the Dodge skill, talents, magic, the stance, statuses) adds here. Two
//! draws of the gameplay stream, only when a known trap lies there. An avoided trap stays as it
//! was (its charges too), the step costs what it costs, the player is told in words, and Dodge
//! training gets a use ([`Use::Dodge`], as for a dodged attack). A hidden trap, a door's trap
//! (opening the door sets it off, not the step), and creatures keep the rules of `trap.rs`.

use crate::action::Event;
use crate::check::check;
use crate::combat::Category;
use crate::content::TrapEffect;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::world::World;

impl World {
    /// The player's dodge against a known trap: the Dexterity and Dodge categories of their
    /// Defence.
    pub(crate) fn trap_dodge(&self) -> i32 {
        let defence = self.defence_of(self.state.player);
        defence.bonus(Category::Dexterity) + defence.bonus(Category::Dodge)
    }

    /// The modifier of the player's check against a known trap: their dodge
    /// ([`World::trap_dodge`]), what their skills give of [`Effect::Sidestep`], and `[avoid]`'s
    /// bonus.
    pub(crate) fn sidestep_modifier(&self) -> i32 {
        let skill = (self.state.player()).skill_effect(&self.content, Effect::Sidestep);
        (self.content.trap_avoid()).modifier(self.trap_dodge().saturating_add(skill))
    }

    /// The player has just stepped onto `at` of their own will: a trap they know of there may be
    /// avoided, else it goes off as any trap does ([`World::step_onto_trap`]). Returns the energy
    /// a pit's climb costs on top of the step.
    pub(in crate::world) fn step_willingly(&mut self, at: Pos, events: &mut Vec<Event>) -> i64 {
        if self.sidesteps(at) {
            self.warp_step(at, self.state.player, events);
            return 0;
        }
        self.step_onto_trap(at, self.state.player, events)
    }

    /// Whether the player avoids a known trap at `at` (module docs); says so if they do.
    fn sidesteps(&mut self, at: Pos) -> bool {
        let level = self.state.current();
        // Feet no trap springs under need no sidestep, nor its draw (`trapwise.rs`).
        if level.is_door(&self.content, at) || self.state.player().treads_over_traps(&self.content)
        {
            return false;
        }
        let Some(kind) = (level.traps.get(&at)).filter(|t| t.known).map(|t| t.kind) else {
            return false;
        };
        let def = self.content.trap(kind);
        let modifier = self.sidestep_modifier();
        let difficulty = i32::from(def.difficulty);
        if !check(&mut draw!(self, "sidestep/player"), modifier, difficulty) {
            return false;
        }
        let id = match def.effect {
            TrapEffect::Pit { .. } => msg::skills::STEP_OVER,
            _ => msg::skills::AVOID_TRAP,
        };
        self.say(Msg::new(id).role("trap", self.content.trap_phrase(kind)));
        if self.trains(Use::Dodge) {
            self.train(Use::Dodge);
        }
        true
    }
}
