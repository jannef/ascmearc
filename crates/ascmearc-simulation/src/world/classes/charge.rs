//! Charge: a class active aimed at a hostile its user sees, the player's by
//! [`crate::action::Action::UseAt`] (`use:charge:12,5`), a creature's by its choice
//! (`world/creatures/technique.rs`), one piece of code for both ([`World::use_ability`]). The
//! charger rushes along the straight line to it ([`Pos::line_between`], the line a missile flies)
//! and ends in the last cell before it, then strikes it once, as a step into it would
//! ([`World::attack`]: the off hand's blow, a cleave, a riposte follow as ever).
//!
//! - **The way**: every cell between must be open ground, decided before anything moves:
//!   walkable terrain that is no deep water, no ice, no place the charger shuns, no trap the
//!   player knows of when it is theirs, and nobody the charger sees. Anything
//!   else refuses the charge, taking no time and spending nothing, and so does a target beside
//!   them already (no cell to gain), one they do not see, one not hostile, the overworld, deep water, or a load too heavy to move under.
//! - **Unseen in the way**: someone the charger does not see on the line stops the charge short
//!   in the cell before them ("You run into something!"; a creature bumps into them, `swing.rs`);
//!   the cells moved are paid, and no blow is struck. A trap unknown to them that goes off
//!   under them stops it there too, and so does a web that catches them.
//! - **Each step enters its cell** as a step does ([`World::enter_cell`], `enter.rs`):
//!   the noise, a shop entered or left, a zone's work, a marsh's wade and its disease, the marks
//!   of a rough step or a deep wade, stairs, a feature, and what lies there told, a trap unknown
//!   to them going off.
//! - **No free blows**: the steps never call [`World::step_away`] or [`World::step_up`], so
//!   nobody passed or left gets an opportunist's blow, a gatekeeper's, a brace, or a
//!   point-blank shot.
//! - **Cost**: its talent's `resource` (1 stamina) and, for the cells moved, `per_cell` for the
//!   first, twice that for the second, three times for the third, and so on (1, 2, 3, ...;
//!   [`charge_price`]), all spent as the charge begins; refused while the charger holds less than
//!   the whole distance costs (an Oath pays the rest: `oath_paid.rs`).
//!   **Time**: the steps' (each priced as the step onto its terrain is); the blow comes free,
//!   with the player's exertion.
//! - **The onset** (Onrǣs'; `onset.rs`): worn, the charge costs nothing (so it reaches as
//!   far as the wearer sees a foe on an open way), its steps are as loud as the power says, and
//!   its blow, if it hits, drives the foe back.
//!
//! - **Whirling charge** (the warrior's level-50 talent, `whirling_charge`): after each step,
//!   every hostile beside the cell just entered takes a free blow ([`Free::Cleave`]'s kind: no
//!   time, no stamina, no exertion, the mark untouched), clockwise from the north, each at most
//!   once a charge; the one charged at is never struck on the way, only by the charge's own
//!   blow at its end. One that falls does not stop the charge.
//!
//! Nothing is drawn deciding; the trap and the blows draw as theirs always do.

use crate::ability::{class_cost, class_short};
use crate::action::Event;
use crate::burden;
use crate::content::{ActionKind, ClassActive, LevelKind, ResourceCost};
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::world::combat::free_blow::{Free, FreeBlow};
use crate::world::creatures::swing::unseen_by;
use crate::world::levels::enter::Entry;
use crate::world::levels::ice::Footing;
use crate::world::{Actor, ActorId, World};

/// What a charge of `cells` cells costs: `base`, and `per_cell` times 1 for the first cell, 2
/// for the second, 3 for the third, and so on, so `base + per_cell * cells * (cells + 1)
/// / 2`.
pub(crate) fn charge_price(base: u16, per_cell: u16, cells: u16) -> u16 {
    let steps = u32::from(cells) * (u32::from(cells) + 1) / 2;
    let total = u32::from(base) + u32::from(per_cell) * steps;
    u16::try_from(total).unwrap_or(u16::MAX)
}

/// A charge that may be made: at whom, along which cells, and what it costs.
pub(in crate::world) struct Rush {
    target: ActorId,
    path: Vec<Pos>,
    price: Option<ResourceCost>,
}

impl World {
    /// Actor `by` charges as `rush` says (the module docs). Returns the price.
    pub(in crate::world) fn charge(
        &mut self,
        by: ActorId,
        rush: Rush,
        events: &mut Vec<Event>,
    ) -> i64 {
        let blood = (rush.price).map_or(0, |cost| self.pay_class_cost(by, cost, events));
        let time = self.charge_along(by, rush.target, rush.path, events);
        self.pay_in_blood(by, blood, events);
        time
    }

    /// The charge itself, paid for: along `path`, then the blow at `target` (the module docs).
    fn charge_along(
        &mut self,
        by: ActorId,
        target: ActorId,
        path: Vec<Pos>,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let player = by == self.state.player;
        if player {
            self.say(msg::classes::CHARGE);
        }
        let me = &self.state.actors[&by];
        let onset = me.onset(&content);
        let whirling = me.talent_mods(&content).martial.whirling_charge;
        let mut from = me.pos;
        let mut struck = Vec::new();
        let mut time = 0;
        for to in path {
            let level = self.state.current().id();
            if self.state.actor_at(level, to).is_some() {
                if player {
                    self.say(msg::classes::RUN_INTO_SOMETHING);
                } else {
                    self.bump_into(by, to, events);
                }
                return time.max(self.price_of(by, ActionKind::Step));
            }
            let price = self.step_price_at(by, to, false);
            // The way holds no ice and no deep water: plain footing (`may_charge`).
            let entry = Entry {
                from,
                to,
                footing: Footing::Plain,
                fleeing: false,
                noise: onset.map_or(100, |o| o.noise),
                price,
                willing: true,
                swap: None,
            };
            let before = events.len();
            let climb = self.enter_cell(by, entry, events);
            time += price + climb;
            let sprung = (events[before..].iter())
                .any(|e| matches!(e, Event::TrapSprung { victim, .. } if *victim == by));
            if sprung || !self.stands(by) {
                return time;
            }
            let me = &self.state.actors[&by];
            if me.pos != to || me.effects.blocking(&content, ActionKind::Step).is_some() {
                return time;
            }
            if whirling {
                self.whirl(by, target, &mut struck, events);
                if !self.stands(by) {
                    return time;
                }
            }
            from = to;
        }
        if self.stands(target) {
            let blow = self.attack(by, target, events);
            if let Some(onset) = onset.filter(|_| blow.is_some_and(|b| b.strike.is_hit())) {
                self.onset_drives(by, target, onset.knockback, events);
            }
            if player {
                self.exert(crate::content::Activity::Fight);
            }
        }
        time
    }

    /// Whirling charge (the module docs): a free blow of actor `by` at every hostile beside it but
    /// `target` and those in `struck`, clockwise from the north; each struck joins `struck`.
    fn whirl(
        &mut self,
        by: ActorId,
        target: ActorId,
        struck: &mut Vec<ActorId>,
        events: &mut Vec<Event>,
    ) {
        for dir in Dir::ALL {
            if !self.stands(by) {
                return;
            }
            let me = &self.state.actors[&by];
            let level = self.state.current().id();
            let Some(foe) = (self.state.actor_at(level, me.pos.step(dir))).map(|a| a.id) else {
                continue;
            };
            if foe == target || struck.contains(&foe) || !self.may_strike(by, foe) {
                continue;
            }
            struck.push(foe);
            let blow = FreeBlow {
                by,
                at: foe,
                kind: Free::Cleave,
                with: None,
                profile: me.melee(&self.content),
            };
            self.strike_free(blow, events);
        }
    }

    /// The charge actor `by` may make at `at` (the module docs), else why not; its talent is asked
    /// before (`Ability::fit`).
    pub(in crate::world) fn may_charge(&self, by: ActorId, at: Pos) -> Result<Rush, Msg> {
        let content = &self.content;
        let me = &self.state.actors[&by];
        let level = self.state.current();
        if level.kind() == LevelKind::Overworld {
            return Err(msg::classes::CANNOT_CHARGE_ON_OVERWORLD.into());
        }
        if self.afloat_in(by) {
            return Err(msg::classes::CANNOT_CHARGE_WHILE_SWIMMING.into());
        }
        if !self.load_of(by).penalty().can_move() {
            return Err(burden::MOVE_REFUSED.into());
        }
        let player = by == self.state.player;
        let sees = |a: &Actor| match player {
            true => self.perception.sees_actors_at(a.pos),
            false => !unseen_by(&self.state, content, me, a),
        };
        let target = (self.state.actor_at(level.id(), at))
            .filter(|a| a.id != by && sees(a) && !a.effects.hides(content))
            .map(|a| a.id);
        let Some(target) = target else {
            return Err(msg::classes::NOBODY_THERE_TO_CHARGE.into());
        };
        if !self.may_strike(by, target) {
            return Err(msg::classes::NO_QUARREL_THERE.into());
        }
        let path: Vec<Pos> = me.pos.line_between(at).collect();
        if path.is_empty() {
            return Err(msg::classes::BESIDE_IT_ALREADY.into());
        }
        let shuns = self.shuns(by);
        let blocked = path.iter().any(|&cell| {
            let open = level.terrain.get(cell).is_some_and(|&t| {
                let def = content.terrain(t);
                def.walkable && !def.swim
            });
            let trap = player && level.traps.get(&cell).is_some_and(|t| t.known);
            let seen = self.state.actor_at(level.id(), cell).is_some_and(sees);
            !open || level.ice_at(cell).is_some() || shuns(cell) || trap || seen
        });
        if blocked {
            return Err(msg::classes::STANDS_IN_WAY_OF_CHARGE.into());
        }
        let per_cell = (me.talent_mods(content).martial.charge).unwrap_or_default();
        let cells = u16::try_from(path.len()).unwrap_or(u16::MAX);
        let price = class_cost(me, content, ClassActive::Charge).map(|base| ResourceCost {
            amount: charge_price(base.amount, per_cell, cells),
            ..base
        });
        if price.is_some_and(|cost| class_short(me, content, cost).is_some()) {
            return Err(msg::classes::SHORT_OF_BREATH_FOR_CHARGE.into());
        }
        Ok(Rush {
            target,
            path,
            price,
        })
    }
}
