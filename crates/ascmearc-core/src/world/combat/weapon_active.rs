//! Active weapon abilities in the world (the combat
//! progression design §4.5, §4.6, §6; #564): what a rank teaches that the player uses from the
//! abilities menu (`Ability::Weapon`), as `use:lunge:E` ([`crate::action::Action::Act`]) or
//! `use:shield_wall`, `use:piercing_shot:12,5` ([`crate::action::Action::Cast`] of an id that is
//! no spell's: resolved after the spells).
//!
//! **Refusals first, then the costs.** An active is refused, taking no time and spending
//! nothing, without the ability, for a triggered one, while what the player holds is not for it
//! ([`Actor::holds_for`]: a weapon of its skill, its style's grip),
//! short of stamina, while a status blocks the action it is, without the aim it asks, and by its
//! own refusals (nobody hostile there, no room to lunge, nothing to shoot). Then it pays both its
//! costs ([`World::pay_active`]): its stamina through `World::spend_resource` (less Armour-breaker's
//! discount and what of Ease takes off, [`Actor::weapon_stamina`], at least
//! 1), and its time: the price
//! of the action it is (`attack_price` for a blow, so weapon speed, style, stance, and statuses
//! count; `shot_price` for a shot; `wait` for a buff), priced before it is made, times its
//! `percent` ([`World::active_price`]: Practised technique's cut, never below half the action).
//!
//! **What its blow or shot does beyond a plain one** is set on its profile (a sure critical,
//! Protection ignored, the dice twice, a sweep's to-hit), or, where the profile cannot carry it,
//! on the transient [`Technique`] read where the attack is resolved (False lead's Defence categories,
//! `fight.rs::resolve`; Piercing shot's flight, `shoot.rs::fly`) and cleared after it. Creatures
//! use no actives. Deciding never draws: the blows draw as any blow does.

use super::knockback::Knock;
use crate::ability::Ability;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile, Target};
use crate::content::Effect as ItemEffect;
use crate::content::Trap;
use crate::content::{
    ActionKind, ActiveAim, Categories, Content, STAMINA, StatusId, Trait, WeaponAbilityId,
    WeaponDoes, percent_of,
};
use crate::dice::{Dice, Roll};
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::world::{Actor, ActorId, AttackSkills, Spent, World};

/// Why one driven back was not moved ([`World::drive_step`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stopped {
    /// It holds its ground: rooted, planted, or gone (or the run is over).
    Held,
    /// A body or something solid is in the way (a wall, a closed door, a fixture, the level's
    /// edge): what a knockback slams it into.
    Hard,
    /// A trap, ice, or a brink (deep water, lava, open air: `TerrainDef::is_soft_stop`).
    Soft,
}

/// The penetration an `ignore_protection` blow or shot has: more than any Protection, so none
/// of it soaks (and no soak is drawn).
pub(in crate::world) const ALL_PROTECTION: i32 = 1_000;

/// The player's weapon active under way (not saved): what its attack does beyond a plain one
/// that its profile cannot carry, read where the attack is resolved, cleared after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::world) struct Technique {
    /// The Defence categories the next attack the player makes is rolled without (False lead): taken
    /// by that attack.
    pub(super) ignores: Categories,
    /// The next shot the player looses flies on past the first it hits (Piercing shot): taken
    /// by that shot.
    pub(super) pierce: bool,
}

/// What a weapon active was aimed at, as the action text gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Aimed {
    Nothing,
    Dir(Dir),
    Cell(Pos),
}

impl Actor {
    /// Whether what it holds now is for weapon active `id`: the
    /// abilities its attack of that kind brings (a blow's weapon skill and style, a shot's) teach
    /// it.
    pub(crate) fn holds_for(&self, content: &Content, id: WeaponAbilityId) -> bool {
        let ability = content.weapon_ability(id);
        let Some(active) = ability.active else {
            return false;
        };
        let kind = match active.action {
            ActionKind::Shoot => AttackKind::Ranged,
            _ => AttackKind::Melee,
        };
        let skills = self.attack_skills(content, kind, None);
        self.abilities_through(content, skills).contains(&id)
    }

    /// The stamina weapon active `id` costs it: its own, less its talents' discounts
    /// (Armour-breaker's for Sunder and Gap shot) and what it
    /// wears takes off every active (of Ease's `active_stamina`, global: whatever piece holds
    /// it), at least 1.
    pub(crate) fn weapon_stamina(&self, content: &Content, id: WeaponAbilityId) -> u16 {
        let own = content
            .weapon_ability(id)
            .active
            .map_or(0, |a| i32::from(a.stamina));
        let worn = content.resource_id(STAMINA).map_or(0, |stamina| {
            (self.mods()).resource(ItemEffect::ActiveStamina, stamina)
        });
        if self.rare().talents.is_empty() && worn == 0 {
            return u16::try_from(own).unwrap_or(0);
        }
        let talents = self.talent_mods(content);
        let named: i32 = (talents.offence.ability_stamina.iter())
            .filter(|(a, _)| *a == id)
            .map(|(_, v)| v)
            .sum();
        u16::try_from((own - named - worn).max(1)).unwrap_or(1)
    }
}

impl World {
    /// `use:ID[:DIR|:X,Y]` of weapon active `name` (module docs), aimed `aim`. Refused, taking
    /// no time, as the module docs say.
    pub(in crate::world) fn use_weapon(
        &mut self,
        name: &str,
        aim: Aimed,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let me = self.state.player();
        let known = (content.weapon_ability_id(name))
            .and_then(|id| (me.weapon_abilities(&content).into_iter()).find(|&(_, a)| a == id));
        let Some((skill, id)) = known else {
            self.say(msg::combat::NO_ABILITY);
            return Spent::Nothing;
        };
        let def = content.weapon_ability(id);
        let Some(active) = def.active else {
            self.say(msg::combat::FIRES_BY_ITSELF);
            return Spent::Nothing;
        };
        if let Some(why) = Ability::Weapon(skill, id).unavailable(me, &content) {
            self.say(Msg::new(msg::combat::REASON).role("reason", why.reason(&content)));
            return Spent::Nothing;
        }
        let effect = def.effect;
        match (active.aim, aim) {
            (ActiveAim::Direction, Aimed::Dir(dir)) => self.active_blow(id, effect, dir, events),
            (ActiveAim::Cell, Aimed::Cell(at)) => self.active_shot(id, effect, at, events),
            // A sweep may start where it is aimed; a buff asks nothing.
            (ActiveAim::Nothing, Aimed::Nothing | Aimed::Dir(_)) => {
                let from = match aim {
                    Aimed::Dir(dir) => dir,
                    _ => Dir::N,
                };
                match effect {
                    WeaponDoes::Sweep { to_hit } => self.sweep(id, from, to_hit, events),
                    WeaponDoes::Buff { status, severity } => {
                        self.active_buff(id, status, severity, events)
                    }
                    _ => Spent::Nothing,
                }
            }
            (ActiveAim::Direction, _) => {
                self.say(msg::combat::WHICH_WAY);
                Spent::Nothing
            }
            (ActiveAim::Cell, _) => {
                self.say(msg::combat::WHERE);
                Spent::Nothing
            }
            (ActiveAim::Nothing, Aimed::Cell(_)) => {
                self.say(msg::combat::AIMED_AT_NOTHING);
                Spent::Nothing
            }
        }
    }

    /// The player pays weapon active `id`'s stamina (and its cooldown, if it has one), its
    /// refusals behind it.
    fn pay_active(&mut self, id: WeaponAbilityId, events: &mut Vec<Event>) {
        let player = self.state.player;
        let cost = self.state.player().weapon_stamina(&self.content, id);
        if let Some(stamina) = self.content.resource_id(STAMINA) {
            self.spend_resource(player, stamina, cost, events);
            self.train_stat(crate::content::StatUse::Exerted);
        }
        if let Some(cooldown) = self
            .content
            .weapon_ability(id)
            .active
            .and_then(|a| a.cooldown)
        {
            self.afflict(player, cooldown, 1, None, events);
        }
    }

    /// The time weapon active `id` takes the player when the action it is costs `base`: its
    /// `percent` of it, cut by Practised technique (never below half), at least 1.
    pub(super) fn active_price(&self, id: WeaponAbilityId, base: i64) -> i64 {
        let percent = self
            .content
            .weapon_ability(id)
            .active
            .map_or(100, |a| a.percent);
        let me = self.state.player();
        let cut = if me.rare().talents.is_empty() {
            0
        } else {
            me.talent_mods(&self.content).offence.weapon_energy_percent
        };
        let least = i64::from(self.content.tuning().weapon_active.least_percent);
        let percent = (i64::from(percent) * i64::from((100 + cut).max(0)) / 100).max(least);
        percent_of(base, u32::try_from(percent).unwrap_or(u32::MAX))
    }

    /// A weapon active's blow at the hostile in `dir`: Vital strike, Sunder, False lead, Mighty swing,
    /// Hip throw (with what is held), Shield rush (a bash), and Lunge (reaching on). Refused (no
    /// time, nothing spent) with nobody hostile there.
    fn active_blow(
        &mut self,
        id: WeaponAbilityId,
        effect: WeaponDoes,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        if let WeaponDoes::Knockback { bash: true, .. } = effect {
            return self.rush(id, effect, dir, events);
        }
        let (target, seen, beside) = match effect {
            WeaponDoes::ReachBlow { reach } => match self.reach_toward(dir, reach) {
                Some(found) => found,
                None => return Spent::Nothing,
            },
            _ => match self.hostile_toward(dir) {
                Some((target, seen)) => (target, seen, true),
                None => return Spent::Nothing,
            },
        };
        let me = self.state.player();
        let melee = me.attack_skills(&content, AttackKind::Melee, None);
        let with = me.weapon_item(&content);
        let base = self.attack_price(player, ActionKind::Melee, with, melee);
        let mut profile = me.melee(&content);
        match effect {
            WeaponDoes::SureCritical => profile.sure_critical = true,
            WeaponDoes::IgnoreProtection => profile.penetration = ALL_PROTECTION,
            WeaponDoes::DoubleDice { to_hit } => {
                profile.damage = twice(profile.damage);
                profile.to_hit += to_hit;
            }
            WeaponDoes::IgnoreDefence { categories } => self.action.technique.ignores = categories,
            _ => {}
        }
        self.pay_active(id, events);
        // A sure critical on a thing without vitals is one less, and may come to ×1 (`ambush.rs`).
        let plain = self.no_vital_spot_for(target, profile.crit);
        let blow = self.player_blow_with(target, seen, profile, events);
        if effect == WeaponDoes::SureCritical {
            self.no_vital_spot(plain, blow);
        }
        self.action.technique = Technique::default();
        // A blow over a pace between brings no free blows of the end of an attack: the foe
        // stands too far to riposte, and nobody beside to cleave on to.
        if beside {
            self.after_attack(player, target, super::free_blow::parried(blow), events);
        }
        if let Some(knock) = Knock::of(effect) {
            self.knock_back(target, dir, blow, knock, events);
        }
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(self.active_price(id, base))
    }

    /// Shield rush: a bash with the shield held at the hostile in `dir`, driving it back.
    /// Refused (no time) without a shield to bash with or nobody hostile there.
    fn rush(
        &mut self,
        id: WeaponAbilityId,
        effect: WeaponDoes,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let Some((shield, profile)) = self.state.player().bash(&content) else {
            self.say(msg::combat::NO_SHIELD_TO_BASH);
            return Spent::Nothing;
        };
        let Some((target, seen)) = self.hostile_toward(dir) else {
            return Spent::Nothing;
        };
        let me = self.state.player();
        let skills = me.attack_skills(&content, AttackKind::Melee, Some(shield));
        let with = me.shield_item(&content);
        let base = self.attack_price(player, ActionKind::Melee, with, skills);
        self.pay_active(id, events);
        let blow = self.strike_with(target, seen, (Some(shield), profile, skills), events);
        self.after_attack(player, target, super::free_blow::parried(blow), events);
        if let Some(knock) = Knock::of(effect) {
            self.knock_back(target, dir, blow, knock, events);
        }
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(self.active_price(id, base))
    }

    /// The player strikes `target` in melee with `profile` made `with` the shield, the off
    /// hand's weapon, or not, drawing on `skills`, said as such a blow is.
    fn strike_with(
        &mut self,
        target: ActorId,
        seen: bool,
        (with, profile, skills): (Option<crate::content::ObjectId>, Profile, AttackSkills),
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let words = move |me: &Actor, content: &Content, damage| {
            super::fight::Words::of(me, AttackKind::Melee, with, damage, content)
        };
        self.player_strikes(
            target,
            seen,
            (with, profile, skills),
            (&words, true),
            events,
        )
    }

    /// Lunge's target: the first one along `dir` from the player within `reach` cells, the cells
    /// before it empty of actors and passable; with whether it is seen and stands beside them.
    /// `None` (said) when there is nobody there, the way is blocked, or the first one met is no
    /// foe.
    fn reach_toward(&mut self, dir: Dir, reach: u8) -> Option<(ActorId, bool, bool)> {
        let mut cell = self.player_pos();
        for pace in 1..=reach {
            cell = cell.step(dir);
            let level = self.state.current();
            if (self.state.actor_at(&level.record.id, cell)).is_some() {
                return if pace == 1 {
                    self.hostile_toward(dir).map(|(t, seen)| (t, seen, true))
                } else {
                    self.hostile_at(cell).map(|(t, seen)| (t, seen, false))
                };
            }
            // A lunge is no step: nothing is sprung on the way, but it needs room.
            if !level.is_walkable(&self.content, cell) {
                self.say(msg::combat::NO_ROOM_TO_LUNGE);
                return None;
            }
        }
        self.say(msg::combat::NOBODY_THERE);
        None
    }

    /// The hostile at `cell` and whether the player sees it; `None` (said) when the one there
    /// is no foe.
    fn hostile_at(&mut self, cell: Pos) -> Option<(ActorId, bool)> {
        let level = &self.state.current().record.id;
        let (target, creature) = (self.state.actor_at(level, cell)).map(|a| (a.id, a.creature))?;
        let seen = self.perception.sees_actors_at(cell);
        if !self.may_strike(self.state.player, target) {
            self.say(if seen {
                let them = super::fight::creature(self.content.creature(creature));
                Msg::new(msg::combat::NO_QUARREL).role("target", them)
            } else {
                msg::combat::IN_THE_WAY.into()
            });
            return None;
        }
        Some((target, seen))
    }

    /// `target` moves a cell along `dir`, if that cell is free (walkable, no trap, no ice, nobody
    /// there; no draw): where it was, if it moved. Into a wall or another it
    /// stays where it is.
    pub(in crate::world) fn drive_back(
        &mut self,
        target: ActorId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Option<Pos> {
        self.drive_step(target, dir, events).ok()
    }

    /// [`World::drive_back`], with why it was not moved when it was not.
    pub(super) fn drive_step(
        &mut self,
        target: ActorId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Result<Pos, Stopped> {
        if self.state.death.is_some() {
            return Err(Stopped::Held);
        }
        let from = (self.state.actors.get(&target)).ok_or(Stopped::Held)?.pos;
        // A rooted one is never driven (`rooted.rs`), nor one planted (`plant.rs`).
        if self.has_trait(target, Trait::Rooted) {
            return Err(Stopped::Held);
        }
        if self.stands_fast(target) {
            if target == self.state.player {
                self.say(msg::uniques::STAND_FAST);
            }
            return Err(Stopped::Held);
        }
        let to = from.step(dir);
        if let Some(why) = self.stops_at(target, to, |_| true) {
            return Err(why);
        }
        self.move_actor(target, to);
        events.push(Event::ActorMoved {
            actor: target,
            from,
            to,
        });
        Ok(from)
    }

    /// What stops actor `who`'s drive (or a trample, `trample.rs`) at `to` on the current level,
    /// if anything: a body or anything solid stops it hard (a wall, a closed door, a fixture, the
    /// level's edge); deep water, lava, or open air stops it at the brink, as ice does, and a
    /// trap there that `trap_stops`. The weightless are stopped by no ice or trap, the
    /// airborne by no deep water either.
    pub(super) fn stops_at(
        &self,
        who: ActorId,
        to: Pos,
        trap_stops: impl Fn(&Trap) -> bool,
    ) -> Option<Stopped> {
        let level = self.state.current();
        if self.state.actor_at(&level.record.id, to).is_some() {
            return Some(Stopped::Hard);
        }
        let flies = self.has_trait(who, Trait::Airborne);
        let Some(def) = (level.terrain.get(to)).map(|t| self.content.terrain(*t)) else {
            return Some(Stopped::Hard);
        };
        if !def.walkable && !(flies && def.swim) {
            return Some(if def.is_soft_stop() {
                Stopped::Soft
            } else {
                Stopped::Hard
            });
        }
        if self.has_trait(who, Trait::Weightless) {
            return None;
        }
        if level.traps.get(&to).is_some_and(trap_stops) || level.ice_at(to).is_some() {
            return Some(Stopped::Soft);
        }
        None
    }

    /// Whirl and Staff sweep: a blow at every hostile beside the player, clockwise from `from`,
    /// each at `to_hit`, with each the free blows the end of an attack brings; with a weapon in
    /// each hand the blades take turns. Refused (no time) with no hostile beside them.
    fn sweep(
        &mut self,
        id: WeaponAbilityId,
        from: Dir,
        to_hit: i32,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let around = self.hostiles_beside();
        if around.is_empty() {
            self.say(msg::combat::NOBODY_BESIDE_YOU);
            return Spent::Nothing;
        }
        let me = self.state.player();
        let melee = me.attack_skills(&content, AttackKind::Melee, None);
        let with = me.weapon_item(&content);
        let base = self.attack_price(player, ActionKind::Melee, with, melee);
        self.pay_active(id, events);
        self.strike_around(around, from, to_hit, events);
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(self.active_price(id, base))
    }

    /// A blow at each of `around` (hostiles beside the player, as [`World::hostiles_beside`]
    /// lists them), clockwise from `from`, each at `to_hit` more, with each the free blows the
    /// end of an attack brings; with a weapon in each hand the blades take turns. Whirl's and
    /// Staff sweep's loop ([`World::sweep`]), and a melee attack's while Holy wrath is on
    /// (`world/classes/holy_wrath.rs`). Prices and spends nothing.
    pub(in crate::world) fn strike_around(
        &mut self,
        mut around: Vec<(ActorId, bool)>,
        from: Dir,
        to_hit: i32,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let player = self.state.player;
        // Clockwise from `from`: the list is clockwise from the north.
        let here = self.player_pos();
        let turn = |pos: Pos| {
            let at = Dir::from_delta(pos.x - here.x, pos.y - here.y);
            let i = Dir::ALL.iter().position(|&d| Some(d) == at).unwrap_or(0);
            let start = Dir::ALL.iter().position(|&d| d == from).unwrap_or(0);
            (i + Dir::ALL.len() - start) % Dir::ALL.len()
        };
        around.sort_by_key(|&(t, _)| self.state.actors.get(&t).map_or(0, |a| turn(a.pos)));
        let melee = (self.state.player()).attack_skills(&content, AttackKind::Melee, None);
        for (i, (target, seen)) in around.into_iter().enumerate() {
            if self.state.death.is_some() {
                break;
            }
            // Gone, or left behind by a trample step (`trample.rs`).
            let me = self.state.player();
            let (here, level) = (me.pos, me.level);
            if !(self.state.actors.get(&target))
                .is_some_and(|a| a.level == level && a.pos.chebyshev(here) == 1)
            {
                continue;
            }
            let me = self.state.player();
            let off = (i % 2 == 1).then(|| me.off_hand_blow(&content)).flatten();
            let blow = match off {
                Some((blade, mut profile)) => {
                    profile.to_hit += to_hit;
                    let skills = me.attack_skills(&content, AttackKind::Melee, Some(blade));
                    self.strike_with(target, seen, (Some(blade), profile, skills), events)
                }
                None => {
                    let mut profile = me.melee(&content);
                    profile.to_hit += to_hit;
                    self.strike_with(target, seen, (None, profile, melee), events)
                }
            };
            self.after_attack(player, target, super::free_blow::parried(blow), events);
        }
    }

    /// A weapon active's shot at `at` with the missile weapon and ammunition the player has
    /// ready: Piercing shot (flying on past the first it hits), Gap shot (unsoaked), Volley (its
    /// `shots` one after another, each a shot as `fire` looses it, for the time of one; it stops
    /// early when the ammunition runs out or the player falls). Refused (no time) as a shot is:
    /// on the overworld, with nothing to shoot, out of range.
    fn active_shot(
        &mut self,
        id: WeaponAbilityId,
        effect: WeaponDoes,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        if !self.can_loose_here() {
            return Spent::Nothing;
        }
        let me = self.state.player();
        let (Some((launcher, _)), Some(mut profile)) = (me.launcher(&content), me.ranged(&content))
        else {
            self.say(msg::combat::NOTHING_READY_TO_SHOOT);
            return Spent::Nothing;
        };
        let Some(item) = me.ammunition_item(&content) else {
            self.say(msg::combat::NOTHING_READY_TO_SHOOT);
            return Spent::Nothing;
        };
        let range = me.launcher_range(&content).unwrap_or(1);
        if !self.may_loose(item) || !self.within_reach(at, range, crate::msg::combat::AIM_SHOOT) {
            return Spent::Nothing;
        }
        if effect == WeaponDoes::IgnoreProtection {
            profile.penetration = ALL_PROTECTION;
        }
        let base = self.shot_price(player, launcher);
        self.pay_active(id, events);
        self.action.technique.pierce = effect == WeaponDoes::PierceShot;
        let shots = match effect {
            WeaponDoes::Volley { shots } => {
                self.say(msg::combat::LOOSE_A_VOLLEY);
                shots
            }
            _ => 1,
        };
        let mut next = Some((item, profile));
        for _ in 0..shots {
            let Some((item, profile)) = next.take() else {
                break;
            };
            let loose = super::shoot::Loose {
                kind: AttackKind::Ranged,
                item,
                profile,
                range,
            };
            self.player_looses(at, loose, events);
            if self.state.death.is_some() {
                break;
            }
            // The next shot is drawn and readied as a plain one is.
            let me = self.state.player();
            next = (me.ammunition_item(&content)).zip(me.ranged(&content));
        }
        self.action.technique = Technique::default();
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(self.active_price(id, base))
    }

    /// Shield wall: `status` (`severity` degrees) on the player, for its percent of its action
    /// (`hold_back`).
    fn active_buff(
        &mut self,
        id: WeaponAbilityId,
        status: StatusId,
        severity: u16,
        events: &mut Vec<Event>,
    ) -> Spent {
        let player = self.state.player;
        let action =
            (self.content.weapon_ability(id).active).map_or(ActionKind::Wait, |a| a.action);
        let base = self.price_of(player, action);
        self.pay_active(id, events);
        self.afflict(player, status, severity, Some(player), events);
        Spent::Turn(self.active_price(id, base))
    }

    /// The side of a target the player's attack strikes, without the Defence categories False lead
    /// ignores (each positive bonus there taken away), which this attack takes: the one place
    /// [`Technique::ignores`] is read (`fight.rs::resolve`).
    pub(super) fn misled(&mut self, attacker: ActorId, target: Target) -> Target {
        if attacker != self.state.player || self.action.technique.ignores == Categories::default() {
            return target;
        }
        let ignores = std::mem::take(&mut self.action.technique.ignores);
        target.without(ignores.iter())
    }

    /// Whether the shot `shooter` looses flies on past the first it hits (Piercing shot): the one
    /// place [`Technique::pierce`] is read (`shoot.rs::fly`), which this shot takes.
    pub(super) fn pierces(&mut self, shooter: ActorId) -> bool {
        shooter == self.state.player && std::mem::take(&mut self.action.technique.pierce)
    }
}

/// `dice` rolled twice: twice the dice, the bonus once (Mighty swing).
fn twice(dice: Roll) -> Roll {
    dice.more(dice.groups().first().map_or(0, Dice::count))
}
