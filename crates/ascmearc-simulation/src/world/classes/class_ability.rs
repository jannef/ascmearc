//! The class actives in the world: what a class's level table gives
//! that is used from the abilities menu ([`crate::ability::Ability::Class`]) as [`Action::Use`]
//! (`use:rage`, `use:smite:E`): Rage, War cry (for rage, `world/classes/war_cry.rs`), Lay on hands (for all the mana held), Smite (for stamina, `world/classes/smite.rs`),
//! Roundhouse, Stunning strike, Quivering palm and Step of the wind (for stamina, `world/classes/ascetic.rs`; the last takes no time), the thief's
//! Lurk (`world/classes/thief.rs`; the warrior's Charge and the ranger's Sic 'em, aimed at a
//! creature, are [`Action::UseAt`]: `world/classes/charge.rs`, `world/allies/sic.rs`). The
//! abilities themselves are talents of the class tree, given as levels come (`world/classes/class.rs`)
//! and read through `Actor::talent_mods`. Each active refuses, taking no time, without the
//! ability, while its cooldown (or the rage and the exhaustion after it) lasts, and (an aimed
//! blow) with nobody hostile there, before anything is spent. Nothing here draws at random but
//! the blows themselves.
//!
//! A holy power (Lay on hands, Smite: a talent with `side =
//! "good"`) is held only while the player leans good by the sign of their alignment
//! ([`crate::content::TalentDef::held_for`]); otherwise it is not had, so `use:` refuses it free
//! (`may_use`). No faith is asked.
//!
//! [`Action::Use`]: crate::action::Action::Use
//! [`Action::UseAt`]: crate::action::Action::UseAt

use crate::ability::{Ability, Fit, Unavailable};
use crate::action::Event;
use crate::content::{ActionKind, ClassActive, data_line};
use crate::geom::{Dir, Pos};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::time::Duration;
use crate::world::combat::fight;
use crate::world::combat::weapon_active::Aimed;
use crate::world::turn::plan::Plan;
use crate::world::{ActorId, Spent, World};

impl World {
    /// `use:ID:X,Y` ([`crate::action::Action::UseAt`]): the player uses class active `active`
    /// at level cell `at`. Refused, taking no time, without it, while it is unavailable, or for
    /// one that aims at no cell.
    pub(in crate::world) fn use_class_at(
        &mut self,
        active: ClassActive,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> Spent {
        if !active.aims_cell() {
            let why = Msg::new(msg::classes::AIMS_AT_NO_PLACE);
            return self.refuse(why.role("id", Arg::id(active.id())));
        }
        if let Err(why) = self.may_use(Ability::Class(active)) {
            return self.refuse(why);
        }
        match active {
            ClassActive::Sic => self.sic(at, events),
            ClassActive::Charge => {
                let (player, ability) = (self.state.player, Ability::Class(active));
                let aim = Aimed::Cell(at);
                if let Err(why) = self.may_aim(player, ability, aim) {
                    return self.refuse(why);
                }
                Spent::Turn(self.carry_out(player, Plan::Use { ability, aim }, events))
            }
            _ => Spent::Nothing,
        }
    }

    /// `use:ID[:DIR]` ([`crate::action::Action::Use`]): the player uses class active `active`,
    /// aimed `dir` if it asks for a direction. Refused, taking no time, without it, while it is
    /// unavailable, and without a direction it asks for.
    pub(in crate::world) fn use_class(
        &mut self,
        active: ClassActive,
        dir: Option<Dir>,
        events: &mut Vec<Event>,
    ) -> Spent {
        if let Err(why) = self.may_use_toward(active, dir) {
            return self.refuse(why);
        }
        let ability = Ability::Class(active);
        if ability.purpose(&self.content).1.is_none() {
            let aim = Aimed::Nothing;
            return Spent::Turn(self.carry_out(
                self.state.player,
                Plan::Use { ability, aim },
                events,
            ));
        }
        // Its cost in an alternative resource, if it has one: what
        // `unavailable` checked is there to spend.
        let cost = crate::ability::class_cost(self.state.player(), &self.content, active);
        let blood = cost.map_or(0, |cost| {
            self.pay_class_cost(self.state.player, cost, events)
        });
        let done = match (active, dir) {
            (ClassActive::Rage, _) => self.rage(events),
            (ClassActive::LayOnHands, _) => self.lay_on_hands(events),
            (ClassActive::HolyWrath, _) => self.holy_wrath(events),
            (ClassActive::Roundhouse, _) => self.roundhouse(events),
            (ClassActive::StepOfTheWind, _) => self.wind_step(events),
            (ClassActive::Stillness, _) => self.stillness(events),
            (ClassActive::Cackle, _) => self.cackle(events),
            (ClassActive::Smite, Some(dir)) => self.smite(dir, events),
            (ClassActive::StunningStrike, Some(dir)) => self.stunning_strike(dir, events),
            (ClassActive::QuiveringPalm, Some(dir)) => self.quivering_palm(dir, events),
            (
                ClassActive::Smite | ClassActive::StunningStrike | ClassActive::QuiveringPalm,
                None,
            ) => Spent::Nothing,
            // Asked where above, or done above.
            (ClassActive::Sic | ClassActive::Charge | ClassActive::WarCry, _) => Spent::Nothing,
        };
        self.pay_in_blood(self.state.player, blood, events);
        done
    }

    /// Actor `by` does class active `active` where it stands and pays what it costs. Returns the
    /// price.
    pub(in crate::world) fn class_deed(
        &mut self,
        by: ActorId,
        active: ClassActive,
        events: &mut Vec<Event>,
    ) -> i64 {
        let cost = crate::ability::class_cost(&self.state.actors[&by], &self.content, active);
        let blood = cost.map_or(0, |cost| self.pay_class_cost(by, cost, events));
        let price = match active {
            ClassActive::WarCry => self.war_cry(by, events),
            _ => unreachable!("`{}` is still used by `use_class`", active.id()),
        };
        self.pay_in_blood(by, blood, events);
        price
    }

    /// Whether the player may use class active `active`, aimed `dir`, now; else why not, before
    /// anything is spent.
    fn may_use_toward(&self, active: ClassActive, dir: Option<Dir>) -> Result<(), Msg> {
        self.may_use(Ability::Class(active))?;
        // One aimed at a cell asks where (`use_class_at` uses it).
        if active.aims_cell() {
            return Err(msg::classes::ASK_WHERE.into());
        }
        if active.aimed() && dir.is_none() {
            return Err(msg::classes::WHICH_WAY.into());
        }
        match active {
            ClassActive::StepOfTheWind => self.may_wind_step()?,
            ClassActive::Roundhouse => self.may_roundhouse()?,
            _ => {}
        }
        // An aimed blow needs somebody hostile there, and one of the bare hand (Stunning strike,
        // Quivering palm) no weapon in hand.
        if let Some(dir) = dir.filter(|_| active.aimed()) {
            self.hostile_toward(self.state.player, dir)?;
        }
        if active.bare_handed() && self.state.player().weapon_item(&self.content).is_some() {
            return Err(msg::classes::HANDS_NOT_FREE.into());
        }
        Ok(())
    }

    /// Whether the player may use `ability` now: they have it, and it is available; else why not.
    pub(in crate::world) fn may_use(&self, ability: Ability) -> Result<(), Msg> {
        match ability.fit(self.state.player(), &self.content) {
            Fit::Ready => Ok(()),
            Fit::Blocked(why) => Err(self.unavailable_msg(why)),
            Fit::No => Err(msg::classes::NO_SUCH_ABILITY.into()),
        }
    }

    /// What the player is told when an ability they chose is unavailable for `why`.
    pub(in crate::world) fn unavailable_msg(&self, why: Unavailable) -> Msg {
        let content = &self.content;
        match why {
            Unavailable::While(status) => {
                Msg::new(msg::classes::STILL_STATUS).role("status", content.status_phrase(status))
            }
            Unavailable::NoMana => msg::classes::TOO_LITTLE_MANA.into(),
            // A pool with words of its own says them (Rage's "You have not the rage for it.").
            Unavailable::Short(resource) => {
                let def = content.resource(resource);
                match &def.lacking {
                    Some(_) => Msg::new(msg::classes::LACKING)
                        .role("words", Arg::said(data_line::lacking(&def.id))),
                    None => Msg::new(msg::classes::TOO_LITTLE_RESOURCE)
                        .role("name", content.resource_phrase(resource)),
                }
            }
            Unavailable::Still => msg::classes::MIND_ALREADY_STILL.into(),
            other => Msg::new(msg::classes::CANNOT_REASON).role("reason", other.reason(content)),
        }
    }

    /// Lay on hands: it spends all the mana the player holds (`may_use` refused it at
    /// none) and heals `heal_per_mana` hit points a point spent, by magic
    /// ([`World::heal_by_magic`]: bleeding stops). What would heal past the maximum becomes a
    /// shield for `shield_seconds` ([`World::grant_shield`]). Takes the time of a `cast`.
    fn lay_on_hands(&mut self, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let mods = self.state.player().talent_mods(&content);
        let Some(hands) = mods.faith.lay_on_hands else {
            return Spent::Nothing;
        };
        // All of it, past Frugal caster's cut: a spend of mana as any other ([`World::pay_mana`]).
        let spent = self.state.player().mana;
        if !self.pay_mana(player, spent) {
            return Spent::Nothing;
        }
        let back = i32::from(hands.heal_per_mana).saturating_mul(spent);
        let gained = self.heal_by_magic(player, back, events);
        // What would heal past the maximum becomes a shield for Lay on hands' own time.
        let until = self.state.time + Duration::seconds(u64::from(hands.shield_seconds));
        if !self.healing_wounds(player) {
            self.grant_shield(player, back - gained, until);
            self.say(msg::classes::WARMTH_FLOWS_FROM_HANDS);
        }
        Spent::Turn(self.price_of(player, ActionKind::Cast))
    }

    /// Quivering palm: a blow of the player's bare hand at the hostile in `dir`; a hit that
    /// does damage leaves it bleeding (the palm's degrees; `ascetic.rs::palm_blow`). Its stamina was
    /// spent by `use_class`, which refused (no time) with a weapon in hand or no hostile there.
    fn quivering_palm(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let Some(palm) = self
            .state
            .player()
            .talent_mods(&self.content)
            .martial
            .quivering_palm
        else {
            return Spent::Nothing;
        };
        self.palm_blow(dir, palm, None, events)
    }

    /// The hostiles beside actor `id`, clockwise from the north, each with whether the player
    /// sees it.
    pub(in crate::world) fn hostiles_beside(&self, id: ActorId) -> Vec<(ActorId, bool)> {
        let here = self.state.actors[&id].pos;
        let level = self.state.current().id();
        (Dir::ALL.iter())
            .filter_map(|&d| self.state.actor_at(level, here.step(d)))
            .filter(|a| self.may_strike(id, a.id))
            .map(|a| (a.id, self.perception.sees_actors_at(a.pos)))
            .collect()
    }

    /// The hostile in `dir` of actor `by` and whether the player sees it, else why none is struck
    /// there.
    pub(in crate::world) fn hostile_toward(
        &self,
        by: ActorId,
        dir: Dir,
    ) -> Result<(ActorId, bool), Msg> {
        self.foe_at(by, self.state.actors[&by].pos.step(dir))
    }

    /// The one at `at` whom actor `by` may strike and whether the player sees it, else why not.
    pub(in crate::world) fn foe_at(&self, by: ActorId, at: Pos) -> Result<(ActorId, bool), Msg> {
        let level = self.state.current().id();
        let Some(them) = self.state.actor_at(level, at) else {
            return Err(msg::combat::NOBODY_THERE.into());
        };
        let seen = self.perception.sees_actors_at(at);
        if self.may_strike(by, them.id) {
            return Ok((them.id, seen));
        }
        if !seen {
            return Err(msg::combat::IN_THE_WAY.into());
        }
        let who = fight::creature(self.content.creature(them.creature));
        Err(Msg::new(msg::combat::NO_QUARREL).role("target", who))
    }

    /// The player gets `back` hit points, never past their maximum (nor fewer than they have):
    /// a mundane heal (Vigour); a heal by magic is [`World::heal_by_magic`].
    pub(in crate::world) fn heal_player(&mut self, back: i32) {
        let max = self.state.player().max_hp();
        let me = self.player_mut();
        me.hp = (me.hp + back).min(max).max(me.hp);
    }
}
