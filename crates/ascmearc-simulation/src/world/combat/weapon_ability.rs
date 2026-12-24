//! Weapon abilities (the combat progression design
//! §4): what a rank in a weapon skill or a fighting style teaches, for the player and, by the same
//! rule and data, for every creature with the rank (`content/weapon_ability.rs` holds the data).
//!
//! **Who has one**: an actor whose rank in one of the ability's skills, as abilities read it
//! ([`Actor::ability_value`]: a weapon talent's ranks and Early mastery count), is at least the
//! ability's. It *works* only through what the actor fights with: a triggered ability fires for
//! the skill and style of the attack concerned (the attack's for the attacker, what the actor
//! holds for the one attacked), and a switch (a free blow, Measure) is on while the actor wields
//! a weapon of the skill or fights in the style ([`World::ability_switches`]).
//!
//! **Triggers: one hook.** Triggered abilities fire as every power of a fight does, through
//! [`World::trigger`] (`powers.rs`), at [`Moments::on`] each trigger. It is called from the lines
//! that already raise each event (`blow.rs::resolve` for hits,
//! criticals, big hits, kills, being struck, and the blocked and dodged attributions;
//! `ambush.rs::sneak_trigger` for a sneak attack that hits, from `resolve` and the spell attack;
//! `after_attack` for a parry; the two-weapon attack for both hands;
//! `step_up` for a hostile approaching; `cast.rs::cast_single` for a spell's attack blocked by
//! a shield, `reflect.rs`). A fight with no qualifying rank keeps its draws: a power draws its
//! chance, if it has one, and what it does as it lands (Pinning shot's turns, Rend's dice, a free
//! shot).
//!
//! **Statuses that ease by actions** (Staggered, Pinned, Light-footed): a status with
//! `per_action` eases a degree with each action its sufferer takes, instead of with time
//! ([`World::spend_actions`], called where each action's price is paid): at one degree it is the
//! next action's, which is priced with it. One given during the sufferer's own action is not
//! eased by that action.

use super::blow::Made;
use super::fight::{End, creature, death_message, word};
use super::free_blow::FreeBlows;
use super::powers::{CombatPower, Moments, Situation};
use super::shoot::Loose;
use crate::action::{AttackKind, Event};
use crate::combat::{self, Blow, Category, Strike};
use crate::content::{
    Content, ExtraDice, FreeBlowKind, LevelKind, On, Power, PowerDef, PowerDoes, StatusId, Trigger,
    Ways, WeaponAbilityId, WeaponDoes, WeaponSkillId,
};
use crate::damage::Damage;
use crate::dice::{Dice, Roll};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::draw;
use crate::talent::TalentMods;
use crate::world::{Actor, ActorId, AttackSkills, Spent, World};

/// A power the data writes.
#[derive(Debug)]
pub(super) struct Written(PowerDef);

impl Written {
    /// `actor`'s that work in `on`, by what they do, then by source, then by name
    /// (`powers.rs`): of its weapon abilities, those of the skills concerned.
    pub(super) fn all_of(actor: &Actor, content: &Content, on: &Situation) -> Vec<Self> {
        let how = Ways::of(on.made.kind);
        let works = |p: &PowerDef| Moments::of(p.when).meets(on.moment) && p.how.meets(how);
        let mut all: Vec<(u16, PowerDef)> = Vec::new();
        let mut add = |source: u16, powers: &[PowerDef]| {
            all.extend(powers.iter().filter(|p| works(p)).map(|&p| (source, p)));
        };
        add(0, &content.creature(actor.creature).powers);
        add(1, &actor.talent_mods(content).powers);
        for a in content.weapon_abilities() {
            if let WeaponDoes::Power(p) = a.effect
                && works(&p)
                && (on.made.skills.trained())
                    .any(|s| a.skills.contains(&s) && actor.ability_value(content, s) >= a.value)
            {
                add(2, &[p]);
            }
        }
        // Of what it holds, a bash asks only the shield it was made with.
        let bash = Moments::on(Trigger::Bash) == on.moment;
        let bashed = actor.struck_with(on.made.hand);
        for (slot, item) in actor.equipment().items() {
            if bash && bashed != Some(item) {
                continue;
            }
            let held = if content.slot(slot).hand { 256 } else { 0 };
            let source = 3 + held + u16::from(slot.0);
            add(source, actor.object_powers(item, content));
            if let Some(unique) = actor.unique_at(item, content) {
                add(source, &unique.powers);
            }
        }
        all.sort_by_key(|&(source, p)| (p.effect.order(), source, p.id));
        all.into_iter().map(|(_, p)| Self(p)).collect()
    }
}

impl CombatPower for Written {
    const WHEN: Moments = Moments::OF_DATA;

    /// Its chance is drawn first, whatever comes of it.
    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        let PowerDef { id, chance, .. } = self.0;
        if chance < 100 {
            let owner = world.state.actors.key(on.owner);
            let mut rng = draw!(world, "power/{}/{owner}", id.as_str());
            if !rng.chance(u32::from(chance)) {
                return;
            }
        }
        if world.state.actors.contains_key(&on.owner) {
            world.power_does(self.0.effect, *on, events);
        }
    }
}

/// The switches an actor's weapon abilities turn on, with what it fights with now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Switches {
    pub(super) free_blows: FreeBlows,
    /// Its Parry counts against shots and throws (Measure).
    pub(super) parry_missiles: bool,
}

impl Actor {
    /// Its value in weapon skill or style `skill` as weapon abilities read it: its own, raised
    /// by a weapon talent's `value` (Stylist) and by Early mastery; an untrained skill
    /// stays 0.
    pub fn ability_value(&self, content: &Content, skill: WeaponSkillId) -> u16 {
        let value = self.weapon_skills.value(skill);
        if value == 0 || self.rare().talents.is_empty() {
            return value;
        }
        let def = content.weapon_skills().skill(skill);
        let talents = self.talent_mods(content);
        let (_, by) = talents.offence.weapon_benefit(&def.id, def.role, value);
        let raised = i32::from(TalentMods::raised(value, by)) + talents.offence.ability_value;
        u16::try_from(raised.max(0)).unwrap_or(u16::MAX)
    }

    /// The weapon abilities it knows, each once, with the skill it is listed under (the first
    /// of the ability's skills, in skill order, whose value teaches it), in skill order, then
    /// value, then path order: the abilities menu's order.
    pub fn weapon_abilities(&self, content: &Content) -> Vec<(WeaponSkillId, WeaponAbilityId)> {
        let mut known: Vec<(WeaponSkillId, u16, WeaponAbilityId)> = Vec::new();
        for (skill, _) in self.weapon_skills.trained() {
            let value = self.ability_value(content, skill);
            for (id, ability) in content.weapon_abilities_for(skill, value) {
                if !known.iter().any(|&(_, _, k)| k == id) {
                    known.push((skill, ability.value, id));
                }
            }
        }
        known.sort();
        known.into_iter().map(|(s, _, id)| (s, id)).collect()
    }

    /// The weapon abilities `skills` bring (an attack's: its weapon skill's and its style's), each
    /// once, in path order.
    pub(super) fn abilities_through(
        &self,
        content: &Content,
        skills: impl Iterator<Item = WeaponSkillId>,
    ) -> Vec<WeaponAbilityId> {
        let mut found: Vec<WeaponAbilityId> = skills
            .flat_map(|skill| {
                let value = self.ability_value(content, skill);
                content.weapon_abilities_for(skill, value).map(|(id, _)| id)
            })
            .collect();
        found.sort();
        found.dedup();
        found
    }
}

impl World {
    /// The switches actor `actor`'s weapon abilities turn on with what it holds now: those of
    /// the wielded weapon's skill and of the style its hands are in (the one place they are
    /// read; [`World::free_blows_of`] folds the free blows in). No draw.
    pub(super) fn ability_switches(&self, actor: &Actor) -> Switches {
        let content = &self.content;
        let mut switches = Switches::default();
        if content.weapon_abilities().is_empty() || actor.weapon_skills.is_empty() {
            return switches;
        }
        let held = actor.attack_skills(content, AttackKind::Melee, None);
        for id in actor.abilities_through(content, held.trained()) {
            match content.weapon_ability(id).effect {
                WeaponDoes::FreeBlow(kind) => {
                    let blows = &mut switches.free_blows;
                    match kind {
                        FreeBlowKind::Riposte => blows.riposte = true,
                        FreeBlowKind::Cleave => blows.cleave = true,
                        FreeBlowKind::GreatCleave => blows.great_cleave = true,
                        FreeBlowKind::Opportunist => blows.opportunist = true,
                        FreeBlowKind::Gatekeeper => blows.gatekeeper = true,
                        FreeBlowKind::Flurry => blows.flurry = true,
                    }
                }
                WeaponDoes::ParryMissiles => switches.parry_missiles = true,
                // Powers fire, and actives are used: no switch.
                _ => {}
            }
        }
        switches
    }

    /// What actor `id`'s Brace adds to its blow (Brace of steel): to-hit and a status on a foe
    /// it hits; `None` unless its gatekeeper's blow is a weapon ability's.
    pub(super) fn brace_of(&self, id: ActorId) -> Option<(i32, StatusId)> {
        let actor = self.state.actors.get(&id)?;
        let brace = actor.talent_mods(&self.content).offence.brace?;
        self.ability_switches(actor)
            .free_blows
            .gatekeeper
            .then_some(brace)
    }

    /// The skills actor `id` defends with: those of a blow with what it holds.
    pub(super) fn held_skills(&self, id: ActorId) -> AttackSkills {
        self.skills_of(id, AttackKind::Melee, None)
    }

    /// What a power of the data does for `fired`'s owner. It draws only as it lands.
    fn power_does(&mut self, does: PowerDoes, fired: Situation, events: &mut Vec<Event>) {
        let by = fired.owner;
        let content = self.content.clone();
        match does {
            PowerDoes::Status {
                status,
                severity,
                turns,
                on,
            } => {
                let whom = match on {
                    On::Target => fired.other,
                    On::Own => by,
                };
                let severity = match turns {
                    Some(dice) => {
                        let max = i32::from(content.status(status).max);
                        let mut rng = draw!(
                            self,
                            "weapon_ability/status/{}/{}",
                            self.state.actors.key(by),
                            self.state.actors.key(whom)
                        );
                        let rolled = dice.roll(&mut rng).clamp(1, max);
                        u16::try_from(rolled).unwrap_or(1)
                    }
                    None => severity,
                };
                self.afflict(whom, status, severity, Some(by), events);
                let has = self
                    .state
                    .actors
                    .get(&whom)
                    .is_some_and(|a| a.effects.has(status));
                let mut triggers = Trigger::ALL.into_iter();
                let raised = triggers.find(|&t| Moments::on(t) == fired.moment);
                if let Some(trigger) = raised.filter(|t| t.defending() && whom != by && has) {
                    self.staggers_from(by, whom, trigger, status);
                }
            }
            PowerDoes::ExtraDamage { dice, kind } => {
                self.extra_damage(by, fired, (dice, kind), events);
            }
            PowerDoes::FreeShot {} => self.free_shot(by, fired, events),
            PowerDoes::ReflectSpell { per_turn } => self.count_reflection(by, per_turn),
            PowerDoes::Resource {
                resource,
                amount,
                critical,
            } => {
                let critical = critical.filter(|_| fired.critical());
                self.build_resource(by, resource, critical.unwrap_or(amount));
            }
            PowerDoes::Disarm { difficulty } => {
                if fired.other == self.state.player && by != fired.other {
                    self.knock_away(by, difficulty);
                }
            }
            PowerDoes::Spell {
                spell,
                length,
                damage,
            } => self.free_spell(fired, (spell, length, damage), events),
        }
    }

    /// The player's defending ability (Staggering block) left `whom`, who attacked them, with
    /// `status`: "The orc staggers from your shield." Said only for the player's, of one they
    /// see.
    fn staggers_from(&mut self, by: ActorId, whom: ActorId, trigger: Trigger, status: StatusId) {
        if by != self.state.player {
            return;
        }
        let Some(them) = self.state.actors.get(&whom) else {
            return;
        };
        if !self.perception.sees_actors_at(them.pos) {
            return;
        }
        let content = self.content.clone();
        let who = creature(content.creature(them.creature));
        let staggers = content.ids().staggered == Some(status);
        let from = match trigger {
            Trigger::Blocked => Some("shield"),
            Trigger::Parried => Some("parry"),
            _ => None,
        };
        let id = match (staggers, from) {
            (true, None) => msg::combat::STAGGERS,
            (true, Some(_)) => msg::combat::STAGGERS_FROM,
            (false, None) => msg::combat::STATUS,
            (false, Some(_)) => msg::combat::STATUS_FROM,
        };
        let mut line = Msg::new(id)
            .role("who", who)
            .role("status", content.seen_or_name(status));
        if let Some(from) = from {
            line = line.role("from", word(from));
        }
        self.action.news.push(line);
    }

    /// An `extra_damage` effect (Rend): `dice` rolled once more (no bonus, no riders) on the
    /// other end, of the blow's kind of damage (or `kind`), resisted but never soaked, after the
    /// blow's own damage. Said: "Your blades rend the orc."
    fn extra_damage(
        &mut self,
        by: ActorId,
        fired: Situation,
        (dice, kind): (ExtraDice, Option<crate::content::DamageTypeId>),
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let target = fired.other;
        let (Some(me), Some(them)) = (self.state.actors.get(&by), self.state.actors.get(&target))
        else {
            return;
        };
        // The weapon's own dice, without their bonus: its first (a weapon's one) group.
        let bare = |r: Roll| {
            (r.groups().first()).map_or(Dice::of(0, 0), |g| Dice::of(g.count(), g.sides()))
        };
        let main = me.weapon(&content).map(|(_, a)| bare(a.damage));
        let off = me.off_hand(&content).map(|(_, a)| bare(a.damage));
        let rolls: Vec<Dice> = match dice {
            ExtraDice::MainHand => main.into_iter().collect(),
            ExtraDice::OffHand => off.into_iter().collect(),
            ExtraDice::Fixed(d) => vec![d],
        };
        if rolls.is_empty() {
            return;
        }
        let kind = kind.or(fired.blow.and_then(|b| b.kind));
        let player = self.state.player;
        let seen_them = self.perception.sees_actors_at(them.pos);
        let seen_me = self.perception.sees_actors_at(me.pos);
        let names = (
            creature(content.creature(me.creature)),
            creature(content.creature(them.creature)),
            content.creature(them.creature).dies_arg(),
        );
        let mut rng = draw!(self, "weapon_ability/harm/{}/{}", me.key, them.key);
        let amount: i32 = rolls.iter().map(|d| d.roll(&mut rng).max(0)).sum();
        let amount = self.resisted(target, Damage { amount, kind });
        let end = if seen_them {
            End::Seen(names.1)
        } else {
            End::Unseen
        };
        if by == player {
            let line = Msg::new(msg::combat::BLADES_REND).role("target", end.phrase());
            self.action.news.push(line);
        } else if target == player && seen_me {
            let line = Msg::new(msg::combat::BLADES_REND_YOU).role("actor", names.0);
            self.action.news.push(line);
        }
        if amount > 0 {
            let mut made = Vec::new();
            let died = self.hurt(target, amount, super::fight::Harm::Actor(by), &mut made);
            if died && by == player && seen_them {
                self.action.news.push(death_message(&end, names.2.clone()));
                self.action.told.push(target);
            }
            if by != player || seen_them {
                events.extend(made);
            }
        }
        if by == player {
            self.say_news();
        }
    }

    /// A `free_shot` effect (Point-blank): actor `by` looses what it has ready at the one that
    /// stepped up beside it, free (no time, no exertion): a shot with its missile weapon and the
    /// ammunition it has ready for an attack of [`AttackKind::Ranged`], else a throw of what it
    /// has ready to throw. Nothing without (no draw), on the overworld, or in a shop (the player).
    fn free_shot(&mut self, by: ActorId, fired: Situation, events: &mut Vec<Event>) {
        let content = self.content.clone();
        if self.state.current().kind() == LevelKind::Overworld {
            return;
        }
        let (Some(me), Some(at)) = (
            self.state.actors.get(&by),
            self.state.actors.get(&fired.other).map(|a| a.pos),
        ) else {
            return;
        };
        let loose = match fired.made.kind {
            AttackKind::Ranged => {
                let (Some(profile), Some(item), Some(range)) = (
                    me.ranged(&content),
                    me.ammunition_item(&content),
                    me.launcher_range(&content),
                ) else {
                    return;
                };
                Loose {
                    kind: AttackKind::Ranged,
                    item,
                    profile,
                    range,
                }
            }
            AttackKind::Thrown => {
                let Some(item) = me.ready_to_throw(&content) else {
                    return;
                };
                let (Some(profile), Some(range)) =
                    (me.thrown(item, &content), me.throw_range(item, &content))
                else {
                    return;
                };
                Loose {
                    kind: AttackKind::Thrown,
                    item,
                    profile,
                    range,
                }
            }
            AttackKind::Melee | AttackKind::Spell => return,
        };
        if by != self.state.player {
            self.loose(by, at, loose, events);
            return;
        }
        // In another's turn: said after that turn's reports, as a free blow is.
        self.told_after(|w| w.player_looses(at, loose, events));
    }

    /// The missile skills of actor `id` for a free shot: its missile weapon's (a shot), else
    /// what it has ready to throw (a throw); `None` with neither.
    fn missile_skills(&self, id: ActorId) -> Option<(AttackKind, AttackSkills)> {
        let me = self.state.actors.get(&id)?;
        if me.launcher(&self.content).is_some() {
            return Some((
                AttackKind::Ranged,
                self.skills_of(id, AttackKind::Ranged, None),
            ));
        }
        let item = me.ready_to_throw(&self.content)?;
        let thrown = me.inventory.get(item)?.object;
        Some((
            AttackKind::Thrown,
            self.skills_of(id, AttackKind::Thrown, Some(thrown)),
        ))
    }

    /// Actor `mover` has just stepped from `from` up beside others: each hostile it was not
    /// beside before fires what a hostile approaching fires (Point-blank), in actor order, while
    /// the mover stands.
    pub(super) fn approached(&mut self, mover: ActorId, from: Pos, events: &mut Vec<Event>) {
        let Some(me) = self.state.actors.get(&mover) else {
            return;
        };
        // Only those beside it can fire: the chunks that reach its cell.
        let near = self.state.in_focus_near(&me.level, me.pos, 1);
        let keepers: Vec<ActorId> = (self.state.actors.of_near(&near))
            .filter(|other| other.id != mover)
            .filter(|other| other.pos.chebyshev(me.pos) == 1 && other.pos.chebyshev(from) > 1)
            // Flat-footed (Stunned), it fires nothing out of its turn
            // (`surprise.rs`).
            .filter(|other| !self.off_guard(other.id))
            // Whom the keeper may strike: a hostile, or anyone in its blind fury (`blind_fury.rs`).
            .filter(|other| self.may_strike(other.id, mover))
            .map(|other| other.id)
            .collect();
        for keeper in keepers {
            if !self.state.actors.contains_key(&mover) || self.state.death.is_some() {
                return;
            }
            let Some((kind, skills)) = self.missile_skills(keeper) else {
                continue;
            };
            let approached = Situation {
                owner: keeper,
                moment: Moments::on(Trigger::Approaches),
                other: mover,
                made: Made::handless(kind, skills),
                power: None,
                blow: None,
            };
            self.trigger(approached, events);
        }
    }

    /// The end of a two-weapon attack by `attacker` on `target`: both hands' blows, `first` and
    /// `second` (`second_with` what it was made with), hit and the target lives: Rend's trigger,
    /// once per attack. A shield bash is no second hand, nor a flurry's bare fist.
    pub(super) fn both_hands(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        (first, second): (Option<Blow>, Option<Blow>),
        second_with: Option<crate::content::ObjectId>,
        events: &mut Vec<Event>,
    ) {
        let hit = |b: Option<Blow>| b.is_some_and(|b| matches!(b.strike, Strike::Hit { .. }));
        let weapon = second_with.is_some_and(|w| self.content.object(w).bash.is_none());
        if !(hit(first) && hit(second) && weapon && self.state.actors.contains_key(&target)) {
            return;
        }
        let skills = self.skills_of(attacker, AttackKind::Melee, None);
        let hit = Situation {
            owner: attacker,
            moment: Moments::on(Trigger::BothHandsHit),
            other: target,
            made: Made::handless(AttackKind::Melee, skills),
            power: None,
            blow: second,
        };
        self.trigger(hit, events);
    }

    /// What resolving an attack `made` so by `attacker` on `target` fires (`blow.rs::resolve`,
    /// beside the resources' builds): a hit, a critical, and a miss for the attacker, being struck for
    /// the target; a melee attack's miss by the target's Shield, or by its Dexterity or Dodge, for the
    /// target.
    pub(in crate::world) fn resolve_triggers(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        (made, power): (Made, Option<&Power>),
        blow: Blow,
        events: &mut Vec<Event>,
    ) {
        let mut raise = |world: &mut World, trigger: Trigger| {
            let mut on = Situation {
                owner: attacker,
                moment: Moments::on(trigger),
                other: target,
                made,
                power,
                blow: Some(blow),
            };
            if trigger.defending() {
                (on.owner, on.other) = (target, attacker);
                on.made.skills = world.held_skills(target);
            }
            world.trigger(on, events);
        };
        match blow.strike {
            Strike::Hit { .. } | Strike::Soaked | Strike::Resisted => {
                raise(self, Trigger::Hit);
                if blow.strike == (Strike::Hit { critical: true }) {
                    raise(self, Trigger::Critical);
                }
                raise(self, Trigger::Struck);
            }
            Strike::Missed { by } => {
                raise(self, Trigger::Miss);
                match by.filter(|_| made.kind == AttackKind::Melee) {
                    Some(Category::Shield) => raise(self, Trigger::Blocked),
                    Some(Category::Dexterity | Category::Dodge) => raise(self, Trigger::Dodged),
                    _ => {}
                }
            }
        }
    }

    /// `on`, a blow that left the other side alive, fires Deep cut's and Crushing blow's trigger if
    /// it was a big hit (a third of their hit points or more; `combat::big_hit`).
    pub(super) fn big_hit_trigger(&mut self, on: Situation, events: &mut Vec<Event>) {
        let victim = self.state.actors.get(&on.other);
        if let (Some(victim), Some(blow)) = (victim, on.blow)
            && combat::big_hit(blow.damage, victim.max_hp())
        {
            self.trigger(on, events);
        }
    }

    /// Actor `id`'s action is taken (its price paid): each of its statuses with `per_action`
    /// eases a degree (gone at none, an [`Event::Status`] end: "You find your feet again."), but
    /// those given during that action. The player's sleep (Asleep, `den.rs`) ends so too: one
    /// who acts is awake, unless it has them sleep on (`World::doze`). A creature's
    /// sleep never ends by its turns. Its count of reflections starts again, and the player's
    /// action taken Staggered trains Balance.
    pub(in crate::world) fn spend_actions(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let fresh: Vec<StatusId> = (self.fresh.iter())
            .filter(|(a, _)| *a == id)
            .map(|&(_, s)| s)
            .collect();
        self.fresh.retain(|(a, _)| *a != id);
        let content = self.content.clone();
        // The player who dozes sleeps on (`den.rs`): `run_turn` wakes them.
        let player = id == self.state.player && self.action.dozing == 0;
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        if actor.rare().reflected > 0 {
            actor.rare_mut().reflected = 0;
        }
        let spent: Vec<StatusId> = (actor.effects.iter())
            .map(|e| e.status)
            .filter(|&s| {
                let def = content.status(s);
                (def.per_action || (player && def.sleeps)) && !fresh.contains(&s)
            })
            .collect();
        let was_staggered = (content.ids().staggered).is_some_and(|s| spent.contains(&s));
        for status in spent {
            let left = (actor.edit(&content).effects.get_mut(status)).map_or(0, |e| {
                e.severity = e.severity.saturating_sub(1);
                e.severity
            });
            if left == 0 {
                // Not `ended`: none of these has a form or one that follows it.
                actor.edit(&content).effects.remove(status);
                events.push(Event::Status {
                    actor: id,
                    status,
                    began: false,
                });
            }
        }
        if was_staggered && id == self.state.player {
            self.train_staggered();
        }
    }

    /// The weapon abilities the player has learned, as a rank risen with marks says them:
    /// "You have learned the deep cut.".
    pub(super) fn learned(&self, before: &[(WeaponSkillId, WeaponAbilityId)]) -> Vec<Msg> {
        let content = &self.content;
        (self.state.player().weapon_abilities(content).into_iter())
            .filter(|(_, id)| !before.iter().any(|(_, b)| b == id))
            .map(|(_, id)| {
                let what = content.weapon_ability_phrase(id);
                Msg::new(msg::combat::LEARNED_ABILITY).role("ability", what)
            })
            .collect()
    }

    /// The dev action `weapon:SKILL:N` ([`crate::action::Action::SetWeaponValue`]): the player's
    /// value in weapon skill or style `skill` becomes `value`, said as a value risen is, with
    /// what the values teach. Takes no time.
    pub(in crate::world) fn set_weapon_value_dev(&mut self, skill: &str, value: u16) -> Spent {
        let content = self.content.clone();
        let table = content.weapon_skills();
        let Some(id) = table.id(skill) else {
            return self
                .refuse(Msg::new(msg::combat::NO_WEAPON_SKILL).role("skill", Arg::id(skill)));
        };
        let before = self.state.player().weapon_abilities(&content);
        self.player_mut().weapon_skills.raise(id, value);
        self.ranks_news(id, &before);
        self.say_news();
        Spent::NoTime
    }
}
