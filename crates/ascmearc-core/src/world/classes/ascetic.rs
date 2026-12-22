//! The ascetic's tricks (Ki removed): class
//! actives of the ascetic's table, used from the abilities menu as [`Action::Use`] and paid in
//! stamina by `class_ability.rs::use_class`, which also refuses them (no time, nothing spent) before
//! the spend. Each trick is its own section below.
//!
//! - **Roundhouse** (`use:roundhouse`, level 18, for two stamina and one kick's price): a kick
//!   ([`World::player_kicks`], the kick's profile, `Actor::kick`) at every hostile beside the
//!   player, one each, clockwise from the north ([`World::hostiles_beside`]'s order, so the
//!   same every time). Neutral and peaceful creatures beside them are left alone. Any grip will
//!   do: a kick is a kick whatever the hands hold. Refused, no time and no stamina, with nobody
//!   hostile beside them.
//! - **Step of the wind** (`use:step_of_the_wind`, level 6, for a point of stamina): a degree of its
//!   status (Light-footed) on the player, **taking no time**: the next action they take, whatever
//!   it is, costs half its price and ends it. Refused, no time and no stamina, while they are
//!   Light-footed already (one degree is the most it holds), and by `may_use_class` with no stamina.
//!   The talent's passive half (Fleet's quicker steps, unarmoured and shieldless) is a
//!   `step_percent` read in `schedule.rs`.
//! - **Stunning strike** and the palm blow it shares with Quivering palm (below).
//! - **Diamond soul's catch** (level 40, a point of stamina spent by itself; no action): a missile
//!   that would hit the bare-handed ascetic misses and falls at their feet
//!   ([`World::caught_missile`], from `resolve` and `trap_strikes`).
//!
//! [`Action::Use`]: crate::action::Action::Use

use crate::action::{AttackKind, Event};
use crate::combat::Blow;
use crate::content::{ActionKind, Content, ResourceCost, Role, TrapId};
use crate::geom::Dir;
use crate::lang::{MessageId, Msg, Phrase};
use crate::msg;
use crate::talent::PalmBlow;
use crate::world::combat::fight;
use crate::world::combat::melee::{Leaves, MeleeAttack, MeleeBlow};
use crate::world::combat::powers::{CombatPower, Moments, Situation, Ways};
use crate::world::{Actor, ActorId, AttackSkills, Spent, World};

// --- Roundhouse -------------------------------------------------------------------------

impl World {
    /// Roundhouse's refusal before its stamina is spent: nobody hostile stands beside the player.
    pub(super) fn may_roundhouse(&self) -> Result<(), Msg> {
        match self.hostiles_beside().is_empty() {
            true => Err(msg::classes::NOBODY_BESIDE_TO_KICK.into()),
            false => Ok(()),
        }
    }

    /// Roundhouse: a kick at every hostile beside the player, clockwise from the north, each
    /// with what the end of an attack brings (`player_kicks`), for the price of one kick; its stamina
    /// was spent by `use_class`. One felled or moved off before its turn is skipped; the kicks
    /// stop if the player falls.
    pub(super) fn roundhouse(&mut self, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let unarmed = self.content.weapon_skills().of_role(Role::Unarmed);
        let price = self.attack_price(player, ActionKind::Kick, None, AttackSkills::only(unarmed));
        self.exert(crate::content::Activity::Fight);
        for (target, seen) in self.hostiles_beside() {
            if self.state.death.is_some() {
                break;
            }
            let here = self.player_pos();
            let Some(at) = self.state.actors.get(&target).map(|a| a.pos) else {
                continue;
            };
            let Some(dir) = Dir::from_delta(at.x - here.x, at.y - here.y) else {
                continue;
            };
            self.player_kicks(target, dir, seen, events);
        }
        Spent::Turn(price)
    }
}

// --- Step of the wind --------------------------------------------------------------------

impl World {
    /// Step of the wind's refusal before its stamina is spent: the player is Light-footed already.
    pub(super) fn may_wind_step(&self) -> Result<(), Msg> {
        let me = self.state.player();
        match me.talent_mods(&self.content).martial.wind_step {
            Some(status) if me.effects.has(status) => {
                Err(msg::classes::ALREADY_LIGHT_ON_FEET.into())
            }
            _ => Ok(()),
        }
    }

    /// Step of the wind: a degree of its status on the player, taking no time; its stamina was spent
    /// by `use_class`. The status is no fresh one of an action under way (as one given during a
    /// priced action is, `status.rs`): this took no time, so the player's next action eases it.
    pub(super) fn wind_step(&mut self, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let Some(status) = self
            .state
            .player()
            .talent_mods(&self.content)
            .martial
            .wind_step
        else {
            return Spent::Nothing;
        };
        self.afflict(player, status, 1, Some(player), events);
        self.fresh.retain(|&(a, s)| (a, s) != (player, status));
        Spent::NoTime
    }
}

// --- Diamond soul's catch ----------------------------------------------------------------

/// Diamond soul's catch, with what it costs.
#[derive(Debug)]
pub(in crate::world) struct Catch(ResourceCost);

impl Catch {
    /// `actor`'s, if its talents have it.
    pub(in crate::world) fn of(actor: &Actor, content: &Content) -> Option<Self> {
        actor.talent_mods(content).martial.catch_missiles.map(Self)
    }
}

impl CombatPower for Catch {
    fn when(&self) -> Moments {
        Moments::AVERT
    }

    fn how(&self) -> Ways {
        Ways::MISSILE
    }

    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        // Negated for nothing (`negate.rs`), it needs no catching.
        if !on.blow.is_some_and(|b| b.strike.is_hit()) {
            return;
        }
        let noun = on.made.with.map_or_else(
            || fight::word("missile"),
            |o| Phrase::id(format!("object:{}", world.content.object(o).id)),
        );
        if world.caught_missile(on.owner, self, noun, events) {
            on.blow = Some(Blow::missed(None));
        }
    }
}

impl World {
    /// Diamond soul's catch: a missile (a shot or a throw, `resolve`; a trap's, `trap_strikes`)
    /// that hit actor `target` is caught by its `catch`, if it holds no weapon and no
    /// shield, and holds its cost (a point of stamina), which is spent by itself. The
    /// hit is then a miss, the missile's flight ends on the target's cell, where it falls
    /// (`caught`), and the player is told after the attack's own words: "You pluck the arrow
    /// from the air." (`noun`, what flew). Returns whether it was caught. No draw.
    fn caught_missile(
        &mut self,
        target: ActorId,
        &Catch(cost): &Catch,
        noun: Phrase,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(me) = self.state.actors.get(&target) else {
            return false;
        };
        if me.weapon_item(&self.content).is_some() || me.shield_item(&self.content).is_some() {
            return false;
        }
        if !self.spend_resource(target, cost.resource, cost.amount, events) {
            return false;
        }
        self.blow.caught = true;
        if target == self.state.player {
            (self.action.news).push(Msg::new(msg::classes::PLUCK_FROM_AIR).role("missile", noun));
        }
        true
    }

    /// `blow`, trap `trap`'s at actor `target`, a missile if it `flew`, as it stands once
    /// Diamond soul's catch has had its say (`trap_strikes`'s one line): a hit caught is a
    /// plain miss.
    pub(in crate::world) fn caught_trap_shot(
        &mut self,
        trap: TrapId,
        target: ActorId,
        flew: bool,
        blow: Blow,
        events: &mut Vec<Event>,
    ) -> Blow {
        if !flew || !blow.strike.is_hit() {
            return blow;
        }
        let me = self.state.actors.get(&target);
        let Some(catch) = me.and_then(|me| Catch::of(me, &self.content)) else {
            return blow;
        };
        let noun = self.content.trap_noun_phrase(trap);
        if self.caught_missile(target, &catch, noun, events) {
            return Blow::missed(None);
        }
        blow
    }
}

// --- Stunning strike and the palm blow ---------------------------------------------------

impl World {
    /// Stunning strike (`use:stunning_strike:E`): a blow of the player's bare hand at the
    /// hostile in `dir`; a hit that does damage leaves it Stunned (flat-footed, its next action
    /// slowed; `world/combat/surprise.rs`), "You stun the kobold." Its stamina was spent by `use_class`,
    /// which refused (no time) with a weapon in hand or no hostile there.
    pub(super) fn stunning_strike(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let Some(strike) = self
            .state
            .player()
            .talent_mods(&self.content)
            .martial
            .stunning_strike
        else {
            return Spent::Nothing;
        };
        self.palm_blow(dir, strike, Some(msg::classes::STUN), events)
    }

    /// The palm blow, Stunning strike's and Quivering palm's one body: a blow of the player's
    /// bare hand at the hostile in `dir`, at the price of a melee attack (the unarmed skill's
    /// and the style's speed counted); a hit that does damage leaves the target `palm`'s
    /// degrees of its status. With a `took` line (its `who` the target), the player is told
    /// when the status took hold on one they see ("You stun the kobold."), before whatever
    /// answers the blow.
    pub(super) fn palm_blow(
        &mut self,
        dir: Dir,
        palm: PalmBlow,
        took_line: Option<MessageId>,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let (target, seen) = match self.hostile_toward(dir) {
            Ok(found) => found,
            Err(why) => return self.refuse(why),
        };
        let me = self.state.player();
        let melee = me.attack_skills(&content, AttackKind::Melee, None);
        let price = self.attack_price(player, ActionKind::Melee, None, melee);
        let profile = me.melee(&content);
        let attack = MeleeAttack {
            leaves: Leaves::Palm(palm, took_line),
            ..MeleeAttack::single(
                player,
                target,
                seen,
                MeleeBlow::of(me, None, profile, &content),
            )
        };
        self.melee_attack(attack, events);
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(price)
    }

    /// What a palm's `blow` leaves on `target`, if it wounded one that lives: the status, and the
    /// line that tells of it ([`World::palm_blow`]).
    pub(in crate::world) fn palm_lands(
        &mut self,
        target: ActorId,
        blow: Option<Blow>,
        (palm, took_line): (PalmBlow, Option<MessageId>),
        events: &mut Vec<Event>,
    ) {
        let wounded = blow.is_some_and(|b| b.damage > 0);
        if !wounded || !self.state.actors.contains_key(&target) {
            return;
        }
        let player = self.state.player;
        self.afflict(target, palm.status, palm.severity, Some(player), events);
        let took = (self.state.actors.get(&target))
            .filter(|a| a.effects.has(palm.status))
            .filter(|a| self.perception.sees_actors_at(a.pos))
            .map(|a| fight::creature(self.content.creature(a.creature)));
        if let (Some(line), Some(who)) = (took_line, took) {
            self.say(Msg::new(line).role("who", who));
        }
    }
}

// --- Stillness ---------------------------------------------------------------------------

impl World {
    /// Stillness (`use:stillness`, Still mind's active at level 25): every status of its list
    /// the player suffers ends at once, as if cured ([`World::ended`]: each says its `end`
    /// words), **taking no time**, so the player acts this turn, held fast or stunned no longer.
    /// Its stamina was spent by `use_class`; nothing to end refused it before that
    /// ([`crate::ability::Unavailable::Still`]: "Your mind is already still."). Draws nothing.
    pub(super) fn stillness(&mut self, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let content = self.content.clone();
        let Some(ends) = self
            .state
            .player()
            .talent_mods(&content)
            .martial
            .stillness
            .clone()
        else {
            return Spent::Nothing;
        };
        self.say(msg::classes::STILL_YOUR_MIND);
        let me = self.player_mut();
        let ended: Vec<crate::status::Effect> = (ends.iter())
            .filter_map(|&status| me.effects.get(status).copied())
            .collect();
        for e in &ended {
            me.edit(&content).effects.remove(e.status);
        }
        self.ended(player, &ended, events);
        Spent::NoTime
    }
}
