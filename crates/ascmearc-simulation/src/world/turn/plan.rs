//! What an actor does with one action, whoever it is: a [`Plan`] says what, and
//! [`World::carry_out`] does it for the actor it is given, at its price, by its rules, with its
//! events.
//!
//! Deciding ends in one. A creature's mind does (`creatures/ai.rs`); so does the player's
//! [`crate::action::Action`], which is what they asked for, once what only they are asked, told, or
//! refused in words is settled ([`World::player_acts`]). `Action` stays the player's: the text of
//! a replay, many steps under one key, the dev actions. The player plans a step, a blow, a shot, a
//! throw, a cast, a gaze, a breath, or an ability creatures use too here; what else they do is still
//! carried out beside `Action`.

use crate::ability::Ability;
use crate::action::{Event, Meal, ReadTarget};
use crate::content::{ActionKind, ClassActive, SignActive, SpellId};
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::world::combat::weapon_active::Aimed;
use crate::world::{ActorId, World};

/// What a throw throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Throws {
    /// One of the stack at this position in its pack.
    Carried(usize),
    /// What its type throws (`[creature.throw]`: a giant's boulder).
    Own,
}

/// What an actor does with one action (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Plan {
    /// Strike one beside it in melee, by its own way of striking (`combat/melee.rs`).
    Strike(ActorId),
    /// Shoot at a cell with the missile weapon and ammunition it has ready (`combat/shoot.rs`).
    Shoot(Pos),
    /// Throw something at a cell (`combat/hurl.rs`).
    Throw {
        what: Throws,
        at: Pos,
    },
    /// Call forth creatures of its side (`summon.rs`).
    Summon,
    /// Breathe at a cell: its body's own breath, or the one a `gift` of its talents gives
    /// (`breath.rs`).
    Breathe {
        gift: Option<SignActive>,
        at: Pos,
    },
    /// Look a hostile in the eye (`gaze.rs`).
    Gaze(ActorId),
    /// Blink to the side of the hostile on this cell, its path there blocked (`blink.rs`).
    Blink(Pos),
    /// Spin a web on this cell beside it (`spin.rs`).
    Spin(Pos),
    /// Swing at this cell beside it, where it heard someone and sees no one (`swing.rs`).
    Swing(Pos),
    /// Cast a spell of its own, for its mana, at a cell or on a stack it carries: its own cell
    /// for a spell on itself (`magic/cast.rs`).
    Cast {
        spell: SpellId,
        at: ReadTarget,
    },
    /// Use an ability, aimed so ([`World::use_ability`]).
    Use {
        ability: Ability,
        aim: Aimed,
    },
    /// Read the scroll at this position in its pack, at a cell or on a stack it carries
    /// (`magic/read.rs`).
    Read {
        item: usize,
        at: ReadTarget,
    },
    /// Use the wand or the rod at this position in its pack, at a cell (`magic/zap.rs`).
    Zap {
        item: usize,
        at: Pos,
    },
    /// Drink a potion it carries, or one at its feet (`health/potion.rs`).
    Drink(Meal),
    Step(Dir),
    Patrol,
    Wait,
}

impl World {
    /// Actor `id` does `plan`; returns its energy price.
    pub(in crate::world) fn carry_out(
        &mut self,
        id: ActorId,
        plan: Plan,
        events: &mut Vec<Event>,
    ) -> i64 {
        // The rest is still the creatures' own way of doing it (module docs).
        debug_assert!(
            id != self.state.player
                || matches!(
                    plan,
                    Plan::Step(_)
                        | Plan::Strike(_)
                        | Plan::Shoot(_)
                        | Plan::Throw { .. }
                        | Plan::Cast { .. }
                        | Plan::Gaze(_)
                        | Plan::Breathe { .. }
                        | Plan::Use { .. }
                        | Plan::Read { .. }
                        | Plan::Zap { .. }
                        | Plan::Drink(_)
                )
        );
        match plan {
            Plan::Strike(target) => self.strike(id, target, events),
            Plan::Shoot(at) => self.shoot(id, at, events),
            Plan::Throw { what, at } => self.throw_at(id, what, at, events),
            Plan::Summon => self.creature_summons(id, events),
            Plan::Breathe { gift, at } => self.breathe(id, gift, at, events),
            Plan::Gaze(target) => self.gaze_at(id, target, events),
            Plan::Blink(at) => self.creature_blinks(id, at, events),
            Plan::Spin(at) => self.creature_spins(id, at, events),
            Plan::Swing(_) => self.swings_at_air(id),
            Plan::Cast { spell, at } => self.cast_at(id, (spell, at), events),
            Plan::Use { ability, aim } => self.use_ability(id, ability, aim, events),
            Plan::Read { item, at } => self.read_scroll(id, item, at, events),
            Plan::Zap { item, at } => self.zaps(id, item, at, events),
            Plan::Drink(meal) => self.drink_potion(id, meal, events),
            Plan::Step(dir) => self.step_or_wait(id, dir, events).1,
            Plan::Patrol => self.patrol(id, events),
            Plan::Wait => self.price_of(id, ActionKind::Wait),
        }
    }

    /// Whether actor `by` may use `ability` `aim`ed so from where it stands, else why not: what
    /// [`Ability::fit`] does not know, the place. Of those anyone uses
    /// ([`Ability::purpose`]).
    pub(in crate::world) fn may_aim(
        &self,
        by: ActorId,
        ability: Ability,
        aim: Aimed,
    ) -> Result<(), Msg> {
        match (ability, aim) {
            (Ability::Weapon(_, id), _) => self.may_aim_so(by, id, aim),
            (Ability::Class(ClassActive::Charge), Aimed::Cell(at)) => {
                self.may_charge(by, at).map(|_| ())
            }
            (
                Ability::Class(ClassActive::Rage | ClassActive::WarCry) | Ability::Vigour,
                Aimed::Nothing,
            ) => Ok(()),
            (Ability::Intimidate, Aimed::Cell(at)) => self.may_threaten(by, at).map(|_| ()),
            _ => Err(msg::classes::NO_SUCH_ABILITY.into()),
        }
    }

    /// Actor `by` uses `ability`, `aim`ed so, its refusals behind it ([`World::may_aim`]).
    /// Returns the price; with nothing to use it on, it waits. A creature's is told in its place
    /// among the turn's events, and after it whatever was said meanwhile ([`Event::Told`]).
    fn use_ability(
        &mut self,
        by: ActorId,
        ability: Ability,
        aim: Aimed,
        events: &mut Vec<Event>,
    ) -> i64 {
        if by == self.state.player {
            return self.do_ability(by, ability, aim, events);
        }
        let at = self.state.actors[&by].pos;
        events.push(Event::Used { by, at, ability });
        let mut price = 0;
        let lines = self.aside(|w| price = w.do_ability(by, ability, aim, events));
        events.extend(lines.into_iter().map(|line| Event::Told { line, at }));
        price
    }

    /// [`World::use_ability`]'s work.
    fn do_ability(
        &mut self,
        by: ActorId,
        ability: Ability,
        aim: Aimed,
        events: &mut Vec<Event>,
    ) -> i64 {
        match (ability, aim) {
            (Ability::Weapon(_, id), _) => return self.technique(by, id, aim, events),
            (Ability::Class(ClassActive::Charge), Aimed::Cell(at)) => {
                if let Ok(rush) = self.may_charge(by, at) {
                    return self.charge(by, rush, events);
                }
            }
            (Ability::Class(active), Aimed::Nothing) => return self.class_deed(by, active, events),
            (Ability::Vigour, _) => return self.vigour(by, events),
            (Ability::Intimidate, Aimed::Cell(at)) => {
                if let Ok(foe) = self.may_threaten(by, at) {
                    return self.threaten(by, foe, events);
                }
            }
            _ => {}
        }
        self.price_of(by, ActionKind::Wait)
    }
}
