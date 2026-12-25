//! Active weapon abilities in the world (the combat
//! progression design §4.5, §4.6, §6): what a rank teaches that one uses by choice
//! (`Plan::Technique`). The player asks for it from the abilities menu (`Ability::Weapon`), as
//! `use:lunge:E` ([`crate::action::Action::Act`]) or `use:shield_wall`, `use:piercing_shot:12,5`
//! ([`crate::action::Action::Cast`] of an id that is no spell's: resolved after the spells); a
//! creature chooses one at times, by its tags (`creatures/technique.rs`).
//!
//! **Refusals first, then the costs.** An active is refused, taking no time and spending
//! nothing, without the ability, for a triggered one, while what one holds is not for it
//! ([`Actor::holds_for`]: a weapon of its skill, its style's grip),
//! short of stamina, while a status blocks the action it is, without the aim it asks, and by its
//! own refusals ([`World::may_aim_so`]: nobody hostile there, no room to lunge, nothing to shoot).
//! Then it pays both its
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
//! `blow.rs::resolve`; Piercing shot's flight, `shoot.rs::fly`) and cleared after it. The blows
//! draw as any blow does.

use super::knockback::Knock;
use super::melee::{Leaves, MeleeAttack, MeleeBlow};
use crate::ability::{Ability, Fit};
use crate::action::{AttackKind, Event};
use crate::combat::{Profile, Target};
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
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, Spent, World};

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

/// A weapon active under way (not saved): what its attack does beyond a plain one
/// that its profile cannot carry, read where the attack is resolved, cleared after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::world) struct Technique {
    /// Whose it is.
    pub(super) by: Option<ActorId>,
    /// The Defence categories their next attack is rolled without (False lead): taken by that
    /// attack.
    pub(super) ignores: Categories,
    /// Their next shot flies on past the first it hits (Piercing shot): taken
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
        self.abilities_through(content, skills.trained())
            .contains(&id)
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
            return self.refuse(msg::combat::NO_ABILITY);
        };
        let def = content.weapon_ability(id);
        let Some(active) = def.active else {
            return self.refuse(msg::combat::FIRES_BY_ITSELF);
        };
        if let Fit::Blocked(why) = Ability::Weapon(skill, id).fit(me, &content) {
            return self.refuse(Msg::new(msg::combat::REASON).role("reason", why.reason(&content)));
        }
        let player = me.id;
        if let Err(why) = self.may_aim_so(player, id, aim) {
            return self.refuse(why);
        }
        let shoots = (active.aim == ActiveAim::Cell).then(|| me.ammunition_item(&content));
        if let Some(Err(why)) = shoots.flatten().map(|item| self.may_use_up(item)) {
            return self.refuse(why);
        }
        self.train_stat(crate::content::StatUse::Exerted);
        let price = self.carry_out(player, Plan::Technique { id, aim }, events);
        if !matches!(def.effect, WeaponDoes::Buff { .. }) {
            self.exert(crate::content::Activity::Fight);
        }
        Spent::Turn(price)
    }

    /// Whether weapon active `id` can be used `aim`ed so from where actor `by` stands, else why
    /// not: what [`Ability::fit`] does not know, the place.
    pub(in crate::world) fn may_aim_so(
        &self,
        by: ActorId,
        id: WeaponAbilityId,
        aim: Aimed,
    ) -> Result<(), Msg> {
        let def = self.content.weapon_ability(id);
        let asks = def.active.map(|a| a.aim);
        match (asks, aim) {
            (Some(ActiveAim::Direction), Aimed::Dir(dir)) => {
                self.toward(by, def.effect, dir).map(|_| ())
            }
            (Some(ActiveAim::Cell), Aimed::Cell(at)) => {
                self.may_loose_here()?;
                let me = &self.state.actors[&by];
                let Some(shot) = me.shot(&self.content) else {
                    return Err(msg::combat::NOTHING_READY_TO_SHOOT.into());
                };
                self.may_reach(me.pos, at, shot.range, msg::combat::AIM_SHOOT)
            }
            // A sweep may start where it is aimed; a buff asks nothing.
            (Some(ActiveAim::Nothing), Aimed::Nothing | Aimed::Dir(_)) => {
                let sweeps = matches!(def.effect, WeaponDoes::Sweep { .. });
                if sweeps && self.hostiles_beside(by).is_empty() {
                    return Err(msg::combat::NOBODY_BESIDE_YOU.into());
                }
                Ok(())
            }
            (Some(ActiveAim::Direction), _) => Err(msg::combat::WHICH_WAY.into()),
            (Some(ActiveAim::Cell), _) => Err(msg::combat::WHERE.into()),
            (Some(ActiveAim::Nothing), Aimed::Cell(_)) => Err(msg::combat::AIMED_AT_NOTHING.into()),
            (None, _) => Err(msg::combat::FIRES_BY_ITSELF.into()),
        }
    }

    /// Actor `by` uses weapon active `id`, `aim`ed so (`Plan::Technique`), its refusals behind it
    /// (module docs). Returns the price, set before it is made, as `by` may die of the answer
    /// to its blow; with nothing to use it on, it waits.
    pub(in crate::world) fn technique(
        &mut self,
        by: ActorId,
        id: WeaponAbilityId,
        aim: Aimed,
        events: &mut Vec<Event>,
    ) -> i64 {
        self.say_technique(by, id);
        let effect = self.content.weapon_ability(id).effect;
        let done = match (effect, aim) {
            (WeaponDoes::Sweep { to_hit }, _) => {
                let from = match aim {
                    Aimed::Dir(dir) => dir,
                    _ => Dir::N,
                };
                Some(self.sweep(by, id, (from, to_hit), events))
            }
            (WeaponDoes::Buff { status, severity }, _) => {
                Some(self.active_buff(by, id, (status, severity), events))
            }
            (_, Aimed::Dir(dir)) => self.active_blow(by, id, dir, events),
            (_, Aimed::Cell(at)) => self.active_shot(by, id, at, events),
            (_, Aimed::Nothing) => None,
        };
        done.unwrap_or_else(|| self.price_of(by, ActionKind::Wait))
    }

    /// What the player is told of a creature's weapon active `id`, if they see it: their own needs
    /// no line.
    fn say_technique(&mut self, by: ActorId, id: WeaponAbilityId) {
        let me = &self.state.actors[&by];
        if by == self.state.player || !self.perception.sees_actors_at(me.pos) {
            return;
        }
        let line = Msg::new(msg::creatures::USES_TECHNIQUE)
            .role("who", self.called_phrase(me))
            .role("ability", self.content.weapon_ability_phrase(id));
        self.say(line);
    }

    /// Actor `by` pays weapon active `id`'s stamina (and its cooldown, if it has one).
    fn pay_active(&mut self, by: ActorId, id: WeaponAbilityId, events: &mut Vec<Event>) {
        let cost = self.state.actors[&by].weapon_stamina(&self.content, id);
        if let Some(stamina) = self.content.resource_id(STAMINA) {
            self.spend_resource(by, stamina, cost, events);
        }
        if let Some(cooldown) = self
            .content
            .weapon_ability(id)
            .active
            .and_then(|a| a.cooldown)
        {
            self.afflict(by, cooldown, 1, None, events);
        }
    }

    /// The time weapon active `id` takes actor `by` when the action it is costs `base`: its
    /// `percent` of it, cut by Practised technique (never below half), at least 1.
    pub(in crate::world) fn active_price(
        &self,
        by: ActorId,
        id: WeaponAbilityId,
        base: i64,
    ) -> i64 {
        let percent = self
            .content
            .weapon_ability(id)
            .active
            .map_or(100, |a| a.percent);
        let me = &self.state.actors[&by];
        let cut = if me.rare().talents.is_empty() {
            0
        } else {
            me.talent_mods(&self.content).offence.weapon_energy_percent
        };
        let least = i64::from(self.content.tuning().weapon_active.least_percent);
        let percent = (i64::from(percent) * i64::from((100 + cut).max(0)) / 100).max(least);
        percent_of(base, u32::try_from(percent).unwrap_or(u32::MAX))
    }

    /// A weapon active's blow by actor `by` at the hostile in `dir`: Vital strike, Sunder, False
    /// lead, Mighty swing, Hip throw (with what is held), Shield rush (a bash with the shield held),
    /// and Lunge (reaching on). `None`, nothing spent, with nobody hostile there.
    fn active_blow(
        &mut self,
        by: ActorId,
        id: WeaponAbilityId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Option<i64> {
        let content = self.content.clone();
        let effect = content.weapon_ability(id).effect;
        let (target, seen, beside) = self.toward(by, effect, dir).ok()?;
        let me = &self.state.actors[&by];
        let (with, item, profile) = match effect {
            WeaponDoes::Knockback { bash: true, .. } => {
                let shield = me.shield_item(&content);
                (shield, shield, me.bash(&content)?.1)
            }
            _ => {
                let plain = me.melee(&content);
                (
                    me.weapon_item(&content),
                    None,
                    technique_profile(effect, plain),
                )
            }
        };
        // A sure critical on a thing without vitals is one less, and may come to ×1 (`ambush.rs`):
        // the player is told so of theirs.
        let plain = by == self.state.player
            && effect == WeaponDoes::SureCritical
            && self.no_vital_spot_for(target, profile.crit);
        let first = MeleeBlow::of(me, item, profile, &content);
        let skills = match item {
            Some(_) => first.made.skills,
            None => me.attack_skills(&content, AttackKind::Melee, None),
        };
        let base = self.attack_price(by, ActionKind::Melee, with, skills);
        let price = self.active_price(by, id, base);
        self.pay_active(by, id, events);
        if let WeaponDoes::IgnoreDefence { categories } = effect {
            self.action.technique = Technique {
                by: Some(by),
                ignores: categories,
                pierce: false,
            };
        }
        let attack = MeleeAttack {
            leaves: if plain {
                Leaves::NoVitals
            } else {
                Leaves::Nothing
            },
            answered: beside,
            ..MeleeAttack::single(by, target, seen, first)
        };
        let blow = self.melee_attack(attack, events);
        self.action.technique = Technique::default();
        if let Some(knock) = Knock::of(effect) {
            self.knock_back((by, target), dir, blow, knock, events);
        }
        Some(price)
    }

    /// Whom a weapon active's blow by actor `by` strikes in `dir`: the hostile beside it, or for
    /// Lunge the first one along `dir` within its reach, the cells before it empty of actors and
    /// passable; with whether the player sees it and whether it stands beside `by`. Else why not:
    /// no shield to bash with, nobody there, the way blocked, or the first one met no foe.
    fn toward(
        &self,
        by: ActorId,
        effect: WeaponDoes,
        dir: Dir,
    ) -> Result<(ActorId, bool, bool), Msg> {
        let me = &self.state.actors[&by];
        let reach = match effect {
            WeaponDoes::Knockback { bash: true, .. } if me.bash(&self.content).is_none() => {
                return Err(msg::combat::NO_SHIELD_TO_BASH.into());
            }
            WeaponDoes::ReachBlow { reach } => reach,
            _ => 1,
        };
        let level = self.state.current();
        let mut cell = me.pos;
        for pace in 1..=reach {
            cell = cell.step(dir);
            if pace == reach || self.state.actor_at(level.id(), cell).is_some() {
                let (target, seen) = self.foe_at(by, cell)?;
                return Ok((target, seen, pace == 1));
            }
            // A lunge is no step: nothing is sprung on the way, but it needs room.
            if !level.is_walkable(&self.content, cell) {
                return Err(msg::combat::NO_ROOM_TO_LUNGE.into());
            }
        }
        Err(msg::combat::NOBODY_THERE.into())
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
        // A rooted one is never driven (`rooted.rs`), nor an unyielding one, nor one planted
        // (`plant.rs`).
        if self.has_trait(target, Trait::Rooted) || self.has_trait(target, Trait::Unyielding) {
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
        if self.state.actor_at(level.id(), to).is_some() {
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

    /// Whirl and Staff sweep: a blow at every hostile beside actor `by`, clockwise from `from`,
    /// each at `to_hit`, with each the free blows the end of an attack brings; with a weapon in
    /// each hand the blades take turns.
    fn sweep(
        &mut self,
        by: ActorId,
        id: WeaponAbilityId,
        (from, to_hit): (Dir, i32),
        events: &mut Vec<Event>,
    ) -> i64 {
        let around = self.hostiles_beside(by);
        let price = self.active_price(by, id, self.blow_price(by));
        self.pay_active(by, id, events);
        self.strike_around(by, around, from, to_hit, events);
        price
    }

    /// A blow of actor `by`'s at each of `around` (hostiles beside it, as
    /// [`World::hostiles_beside`] lists them), clockwise from `from`, each at `to_hit` more, with
    /// each the free blows the end of an attack brings; with a weapon in each hand the blades take
    /// turns. Whirl's and Staff sweep's loop ([`World::sweep`]), and a melee attack's while Holy
    /// wrath is on (`world/classes/holy_wrath.rs`). Prices and spends nothing.
    pub(in crate::world) fn strike_around(
        &mut self,
        by: ActorId,
        mut around: Vec<(ActorId, bool)>,
        from: Dir,
        to_hit: i32,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        // Clockwise from `from`: the list is clockwise from the north.
        let here = self.state.actors[&by].pos;
        let turn = |pos: Pos| {
            let at = Dir::from_delta(pos.x - here.x, pos.y - here.y);
            let i = Dir::ALL.iter().position(|&d| Some(d) == at).unwrap_or(0);
            let start = Dir::ALL.iter().position(|&d| d == from).unwrap_or(0);
            (i + Dir::ALL.len() - start) % Dir::ALL.len()
        };
        around.sort_by_key(|&(t, _)| self.state.actors.get(&t).map_or(0, |a| turn(a.pos)));
        for (i, (target, seen)) in around.into_iter().enumerate() {
            if !self.stands(by) {
                break;
            }
            // Gone, or left behind by a trample step (`trample.rs`).
            let me = &self.state.actors[&by];
            let (here, level) = (me.pos, me.level);
            if !(self.state.actors.get(&target))
                .is_some_and(|a| a.level == level && a.pos.chebyshev(here) == 1)
            {
                continue;
            }
            let me = &self.state.actors[&by];
            let off = (i % 2 == 1).then(|| me.off_hand(&content)).flatten();
            let blade = off.map(|(item, _)| item);
            let mut profile = (blade.and_then(|item| me.held_blow(&content, item)))
                .map_or_else(|| me.melee(&content), |(_, profile)| profile);
            profile.to_hit += to_hit;
            let blow = MeleeBlow::of(me, blade, profile, &content);
            self.melee_attack(MeleeAttack::single(by, target, seen, blow), events);
        }
    }

    /// A weapon active's shot by actor `by` at `at` with the missile weapon and ammunition it has
    /// ready: Piercing shot (flying on past the first it hits), Gap shot (unsoaked), Volley (its
    /// `shots` one after another, each a shot as a plain one is loosed, for the time of one; it
    /// stops early when the ammunition runs out or the shooter falls). `None`, nothing spent, with
    /// nothing to shoot.
    fn active_shot(
        &mut self,
        by: ActorId,
        id: WeaponAbilityId,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> Option<i64> {
        let content = self.content.clone();
        let effect = content.weapon_ability(id).effect;
        let me = &self.state.actors[&by];
        let (launcher, _) = me.launcher(&content)?;
        let mut shot = me.shot(&content)?;
        if effect == WeaponDoes::IgnoreProtection {
            shot.profile.penetration = ALL_PROTECTION;
        }
        let price = self.active_price(by, id, self.shot_price(by, launcher));
        self.pay_active(by, id, events);
        self.action.technique = Technique {
            by: Some(by),
            pierce: effect == WeaponDoes::PierceShot,
            ..Technique::default()
        };
        let shots = match effect {
            WeaponDoes::Volley { shots } => {
                if by == self.state.player {
                    self.say(msg::combat::LOOSE_A_VOLLEY);
                }
                shots
            }
            _ => 1,
        };
        let mut next = Some(shot);
        for _ in 0..shots {
            let Some(shot) = next.take() else {
                break;
            };
            self.loose(by, at, shot, events);
            if self.state.death.is_some() || !self.stands(by) {
                break;
            }
            // The next shot is drawn and readied as a plain one is.
            next = self.state.actors[&by].shot(&content);
        }
        self.action.technique = Technique::default();
        Some(price)
    }

    /// Shield wall: `status` (`severity` degrees) on actor `by`, for its percent of its action
    /// (`hold_back`).
    fn active_buff(
        &mut self,
        by: ActorId,
        id: WeaponAbilityId,
        (status, severity): (StatusId, u16),
        events: &mut Vec<Event>,
    ) -> i64 {
        let action =
            (self.content.weapon_ability(id).active).map_or(ActionKind::Wait, |a| a.action);
        let base = self.price_of(by, action);
        self.pay_active(by, id, events);
        self.afflict(by, status, severity, Some(by), events);
        self.active_price(by, id, base)
    }

    /// The side of a target `attacker`'s attack strikes, without the Defence categories False lead
    /// ignores (each positive bonus there taken away), which this attack takes: the one place
    /// [`Technique::ignores`] is read (`blow.rs::resolve`).
    pub(super) fn take_false_lead(&mut self, attacker: ActorId, target: Target) -> Target {
        if self.action.technique.by != Some(attacker) {
            return target;
        }
        let ignores = std::mem::take(&mut self.action.technique.ignores);
        target.without(ignores.iter())
    }

    /// Whether the shot `shooter` looses flies on past the first it hits (Piercing shot): the one
    /// place [`Technique::pierce`] is read (`shoot.rs::fly`), which this shot takes.
    pub(super) fn take_pierce(&mut self, shooter: ActorId) -> bool {
        self.action.technique.by == Some(shooter)
            && std::mem::take(&mut self.action.technique.pierce)
    }
}

/// `plain`, a blow's profile, as the active that does `effect` strikes it.
pub(super) fn technique_profile(effect: WeaponDoes, plain: Profile) -> Profile {
    match effect {
        WeaponDoes::SureCritical => Profile {
            sure_critical: true,
            ..plain
        },
        WeaponDoes::IgnoreProtection => Profile {
            penetration: ALL_PROTECTION,
            ..plain
        },
        WeaponDoes::DoubleDice { to_hit } => Profile {
            damage: twice(plain.damage),
            to_hit: plain.to_hit + to_hit,
            ..plain
        },
        _ => plain,
    }
}

/// `dice` rolled twice: twice the dice, the bonus once (Mighty swing).
fn twice(dice: Roll) -> Roll {
    dice.more(dice.groups().first().map_or(0, Dice::count))
}
