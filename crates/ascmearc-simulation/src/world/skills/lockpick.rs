//! Picking locks (the Pick lock ability, the Open lock skill's use).
//!
//! - **Who**: an actor trained in a skill with the `pick` effect (Open lock, `data/skills/`),
//!   [`crate::skills::Skills::trains_effect`]: the abilities menu lists Pick lock for them
//!   ([`crate::ability::Ability::PickLock`]). Anyone else is told "You do not know how to pick
//!   locks." and no time passes.
//! - **A try** at the locked closed door in a direction is a check ([`crate::check`]): 2d12 plus
//!   the picker's Dexterity modifier (of the effective score) plus what Open lock
//!   gives ([`Effect::Pick`]) against the lock's difficulty ([`World::lock_difficulty`]). It takes
//!   the `pick_lock` action whatever comes of it, may earn Open lock a training mark
//!   ([`Use::Pick`]), and makes no noise of its own.
//! - **Picked**, the lock is gone and the door swings open in the same action, as a key opens
//!   it ([`World::swing_open`]: its noise, and a trap on the door going off at the picker), on top
//!   of the try's time (`open_door`); both are priced before the check, since a trap may kill.
//!   **Failed**, the lock holds: "You fail to pick the lock." Nothing is remembered of a failed
//!   try, so the next may succeed (no limit on trying again).
//! - A shut chest's lock is picked the same way: picked, the chest opens as a
//!   key opens it ([`World::lift_lid`]), on top of the try's time (`open_chest`).
//! - A closed door without a lock, or anything else, is refused and takes no time: "That door is
//!   not locked." (as `o` would find out at once), "There is no lock there."

use crate::action::Event;
use crate::check::check;
use crate::content::ActionKind;
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::{Spent, World};

impl World {
    /// The player tries to pick the lock of the closed door in `dir`. Returns what it cost.
    pub(in crate::world) fn pick_lock(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let me = self.state.player();
        if !crate::ability::Ability::PickLock.had_by(me, &content) {
            return self.refuse(msg::skills::PICK_UNTRAINED);
        }
        let modifier =
            me.check_modifier(&content, Stat::Dexterity) + me.skill_effect(&content, Effect::Pick);
        let at = self.player_pos().step(dir);
        // A shop's glass case (`shoplift.rs`).
        if self.filled_case(at) {
            return self.steal_good(at);
        }
        // What they take for a chest is a mimic (`mimic.rs`).
        if let Some(spent) = self.touch_chest(at, events) {
            return spent;
        }
        let level = self.state.current();
        let def = (level.terrain.get(at)).map(|t| content.terrain(*t));
        // A shut chest's lock is picked as a door's.
        let chest = def.is_some_and(|d| d.is_shut_chest());
        if !def.is_some_and(|d| d.is_closed_door()) && !chest {
            return self.refuse(msg::skills::NO_LOCK);
        }
        if !level.locks.contains_key(&at) {
            match chest {
                true => self.say(
                    Msg::new(msg::skills::CHEST_NOT_LOCKED).role("chest", self.chest_phrase(at)),
                ),
                false => self.say(msg::skills::DOOR_NOT_LOCKED),
            }
            return Spent::Nothing;
        }
        let difficulty = self.lock_difficulty(at);
        let player = self.state.player;
        let try_price = self.price_of(player, ActionKind::PickLock);
        let opens = if chest {
            ActionKind::OpenChest
        } else {
            ActionKind::OpenDoor
        };
        let open_price = self.price_of(player, opens);
        let picked = check(&mut draw!(self, "lockpick/player"), modifier, difficulty);
        if self.trains(Use::Pick) {
            self.train(Use::Pick);
        }
        if !picked {
            self.say(msg::skills::PICK_FAILED);
            return Spent::Turn(try_price);
        }
        self.state.current_mut().locks.remove(&at);
        if chest {
            let chest = self.chest_phrase(at);
            self.say(Msg::new(msg::skills::PICKED_CHEST).role("chest", chest));
            self.open_lid(at, events);
            return Spent::Turn(try_price + open_price);
        }
        self.say(msg::skills::PICKED_DOOR);
        self.swing_open(player, at, events);
        Spent::Turn(try_price + open_price)
    }

    /// How hard the lock at `at` on the current level is to pick: its own
    /// difficulty ([`crate::door::Lock::difficulty`]), plus on a dungeon branch its
    /// `locks_danger_percent` of the floor's danger. 0 where there is no lock.
    pub(super) fn lock_difficulty(&self, at: Pos) -> i32 {
        let Some(lock) = self.state.current().locks.get(&at) else {
            return 0;
        };
        let here = self.place_at(at);
        let danger = self.content.floor_danger(here, self.player_level());
        let harder =
            (self.content.branch_level(here)).map_or(0, |(def, depth)| def.locks_at(depth, danger));
        i32::from(lock.difficulty()).saturating_add(harder)
    }
}
