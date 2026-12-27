//! A creature's abilities in a fight: the weapon actives (`combat/weapon_active.rs`) its skill and
//! the weapon it holds give it, and the class actives of its talents (`classes/`), and
//! the threat of its Intimidate, used as the player uses them, for its own stamina and rage
//! ([`World::use_ability`]).
//!
//! Where it would strike, close in, or shoot ([`World::fight`]), with the chance of
//! `[creature_ability]` in `data/rules/tuning.toml`, it uses one of those that are ready
//! ([`Ability::fit`], [`World::may_aim`]) and that its tags say suit the moment, each as likely as another:
//!
//! - `ranged`: a shot, with no friend of its on the line;
//! - `melee` and `area`: a sweep, with two foes it knows of beside it;
//! - `guard`: with a foe beside it, itself below half its hit points, and not guarded so yet;
//! - `melee` and `ranged`, at a cell: a charge, not beside its target yet, over no fire that would
//!   burn it, by one that neither is rooted nor lies in wait (`lurk.rs`);
//! - `melee` alone: a blow at its target;
//! - `heal`: itself below half its hit points, at whatever distance;
//! - `strengthen`: with its target beside it;
//! - `hinder` alone or with `area`: a threat or a war cry, at a target that has ears, a mind to
//!   fear with, and not its status yet, by one that does not lie in wait and has not met a ward
//!   against it in this fight.
//!
//! One that is `player_only` it never considers.

use crate::ability::{Ability, Aim, Fit};
use crate::action::{AttackKind, Meal};
use crate::content::{ClassActive, StatusId, Tag, Trait, WeaponDoes};
use crate::geom::{Dir, Pos};
use crate::rng::draw;
use crate::world::combat::lurk::lies_in_wait;
use crate::world::combat::notice;
use crate::world::combat::weapon_active::Aimed;
use crate::world::creatures::unseen::invisible_to;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, World};

impl World {
    /// What creature `id` does to fight `target` on `at`: an attack or a step toward one
    /// ([`World::attack_or_close`]), or an ability in its place (module docs); but first a potion
    /// it needs (`draught.rs`), or a scroll, a wand, or a rod
    /// that suits the moment (`carried.rs`).
    pub(in crate::world) fn fight(&mut self, id: ActorId, target: ActorId, at: Pos) -> Plan {
        if let Some(item) = self.draught_for(id, at) {
            return Plan::Drink(Meal::Pack(item));
        }
        if let Some(plan) = self.magic_carried(id, target, at) {
            return plan;
        }
        let plan = self.attack_or_close(id, target, at);
        let kind = match plan {
            Plan::Shoot(_) => AttackKind::Ranged,
            Plan::Strike(_) | Plan::Step(_) => AttackKind::Melee,
            _ => return plan,
        };
        let ready = self.techniques(id, at, kind);
        if ready.is_empty() {
            return plan;
        }
        let mut rng = draw!(self, "technique/{}", self.state.actors.key(id));
        if !rng.chance(self.content.tuning().creature_ability.percent) {
            return plan;
        }
        ready[rng.below(ready.len() as u32) as usize]
    }

    /// The abilities creature `id` could use now in place of an attack of `kind` at its target on
    /// `at` (module docs).
    fn techniques(&self, id: ActorId, at: Pos, kind: AttackKind) -> Vec<Plan> {
        let (me, content) = (&self.state.actors[&id], &self.content);
        let weapon = (me.weapon_abilities(content).into_iter())
            .filter(|&(_, ability)| content.weapon_ability(ability).active.is_some())
            .map(|(skill, ability)| Ability::Weapon(skill, ability));
        let talents = content.talents();
        let class = (me.rare().talents.iter())
            .filter_map(|taken| talents.id(&taken.id))
            .flat_map(|id| talents.get(id).effects.iter())
            .filter_map(|effect| effect.active().map(Ability::Class));
        let others = [Ability::Intimidate, Ability::Vigour];
        let others = others.into_iter().filter(|a| a.had_by(me, content));
        (weapon.chain(class).chain(others))
            .filter_map(|ability| {
                let aim = self.suits(me, ability, at, kind)?;
                let ready = ability.fit(me, content) == Fit::Ready
                    && self.may_aim(id, ability, aim).is_ok();
                ready.then_some(Plan::Use { ability, aim })
            })
            .collect()
    }

    /// How `me` would aim `ability` in place of an attack of `kind` at the one on `at`, if its
    /// tags suit the moment (module docs).
    fn suits(&self, me: &Actor, ability: Ability, at: Pos, kind: AttackKind) -> Option<Aimed> {
        let (tags, player_only) = ability.purpose(&self.content);
        if player_only.is_some() {
            return None;
        }
        let beside = me.pos.chebyshev(at) <= 1;
        let level = self.state.current();
        let waits = !beside && lies_in_wait(me);
        let at_a_cell = ability.aim(&self.content) == Aim::Cell;
        if at_a_cell && tags.has(Tag::Melee) && tags.has(Tag::Ranged) {
            let burns = |p| level.is_burning(p) && !self.fireproof(me.id);
            let rushes = kind == AttackKind::Melee && !beside && !waits && !me.is(Trait::Rooted);
            return (rushes && !me.pos.line_between(at).any(burns)).then_some(Aimed::Cell(at));
        }
        let lays = self.lays(me, ability);
        if tags.has(Tag::Hinder) && !tags.has(Tag::Melee) && !tags.has(Tag::Ranged) {
            let them = self.state.actor_at(level.id(), at)?;
            // It does not ask whether they see it: in the dark it may threaten in vain.
            let heeds = |s| !them.effects.has(s) && !self.heedless(them.id, s);
            let hears = self.content.creature(them.creature).ears.is_some();
            let worth = hears && !me.mind.warded_off && lays.is_some_and(heeds);
            return (worth && !waits).then_some(match at_a_cell {
                true => Aimed::Cell(at),
                false => Aimed::Nothing,
            });
        }
        if tags.has(Tag::Heal) && !at_a_cell {
            return (me.hp * 2 < me.max_hp()).then_some(Aimed::Nothing);
        }
        if at_a_cell != (kind == AttackKind::Ranged) {
            return None;
        }
        if at_a_cell {
            let range = me.shot(&self.content)?.range;
            let friend = self.friend_in(me.id, &self.bolt_line(me.pos, at, range));
            return (tags.has(Tag::Ranged) && !friend).then_some(Aimed::Cell(at));
        }
        let does = match ability {
            Ability::Weapon(_, id) => Some(self.content.weapon_ability(id).effect),
            _ => None,
        };
        let dir = Dir::from_delta((at.x - me.pos.x).signum(), (at.y - me.pos.y).signum())?;
        if tags.has(Tag::Melee) && tags.has(Tag::Area) {
            let known = self.hostiles_beside(me.id).into_iter().filter(|(them, _)| {
                let them = &self.state.actors[them];
                notice::knows(&self.state, &self.content, me, them) && !invisible_to(me, them)
            });
            (known.count() >= 2).then_some(Aimed::Dir(dir))
        } else if tags.has(Tag::Guard) {
            let held = lays.is_some_and(|s| me.effects.has(s));
            (beside && me.hp * 2 < me.max_hp() && !held).then_some(Aimed::Nothing)
        } else if tags.has(Tag::Strengthen) {
            beside.then_some(Aimed::Nothing)
        } else {
            // Not beside, only a blow that reaches it, straight along a line, will do.
            let reach = match does {
                Some(WeaponDoes::ReachBlow { reach }) => i32::from(reach),
                _ => 1,
            };
            let (dx, dy) = ((at.x - me.pos.x).abs(), (at.y - me.pos.y).abs());
            let straight = dx == 0 || dy == 0 || dx == dy;
            (tags.has(Tag::Melee) && straight && dx.max(dy) <= reach).then_some(Aimed::Dir(dir))
        }
    }

    /// The status `ability` of `me`'s gives, if one is what it is for.
    fn lays(&self, me: &Actor, ability: Ability) -> Option<StatusId> {
        let content = &self.content;
        match ability {
            Ability::Weapon(_, id) => match content.weapon_ability(id).effect {
                WeaponDoes::Buff { status, .. } => Some(status),
                _ => None,
            },
            Ability::Class(ClassActive::WarCry) => {
                (me.talent_mods(content).martial.war_cry).map(|cry| cry.status)
            }
            Ability::Intimidate => Some(content.intimidate().status.id()),
            _ => None,
        }
    }
}
