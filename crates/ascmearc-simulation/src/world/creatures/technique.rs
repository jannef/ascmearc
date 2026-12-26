//! A creature's weapon actives (`combat/weapon_active.rs`): whoever holds the weapon and has the
//! skill uses them as the player does, for its own stamina.
//!
//! Where it would strike, close in, or shoot ([`World::fight`]), with the chance of
//! `[weapon_active]` in `data/rules/tuning.toml`, it uses one of those that are ready
//! ([`Ability::fit`]) and that its tags say suit the moment, each as likely as another:
//!
//! - `ranged`: a shot, with no friend of its on the line;
//! - `melee` and `area`: a sweep, with two foes it knows of beside it;
//! - `guard`: with a foe beside it, itself below half its hit points, and not guarded so yet;
//! - `melee` alone: a blow at its target.
//!
//! One that is `player_only` it never considers.

use crate::ability::{Ability, Fit};
use crate::action::AttackKind;
use crate::content::{ActiveAim, Tag, WeaponAbility, WeaponDoes};
use crate::geom::{Dir, Pos};
use crate::rng::draw;
use crate::world::combat::notice;
use crate::world::combat::weapon_active::Aimed;
use crate::world::creatures::unseen::invisible_to;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, World};

impl World {
    /// What creature `id` does to fight `target` on `at`: an attack or a step toward one
    /// ([`World::attack_or_close`]), or a weapon active in its place (module docs).
    pub(in crate::world) fn fight(&mut self, id: ActorId, target: ActorId, at: Pos) -> Plan {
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
        if !rng.chance(self.content.tuning().weapon_active.creature_percent) {
            return plan;
        }
        ready[rng.below(ready.len() as u32) as usize]
    }

    /// The weapon actives creature `id` could use now in place of an attack of `kind` at its
    /// target on `at` (module docs).
    fn techniques(&self, id: ActorId, at: Pos, kind: AttackKind) -> Vec<Plan> {
        let me = &self.state.actors[&id];
        if me.weapon_skills.is_empty() {
            return Vec::new();
        }
        let content = &self.content;
        (me.weapon_abilities(content).into_iter())
            .filter_map(|(skill, ability)| {
                let aim = self.suits(me, content.weapon_ability(ability), at, kind)?;
                let ready = Ability::Weapon(skill, ability).fit(me, content) == Fit::Ready
                    && self.may_aim_so(id, ability, aim).is_ok();
                ready.then_some(Plan::Technique { id: ability, aim })
            })
            .collect()
    }

    /// How `me` would aim `def` in place of an attack of `kind` at the one on `at`, if its tags
    /// suit the moment (module docs).
    fn suits(&self, me: &Actor, def: &WeaponAbility, at: Pos, kind: AttackKind) -> Option<Aimed> {
        let active = def.active.filter(|_| def.purpose.player_only.is_none())?;
        let tags = def.purpose.tags;
        let shoots = active.aim == ActiveAim::Cell;
        if shoots != (kind == AttackKind::Ranged) {
            return None;
        }
        if shoots {
            let range = me.shot(&self.content)?.range;
            let friend = self.friend_in(me.id, &self.bolt_line(me.pos, at, range));
            return (tags.has(Tag::Ranged) && !friend).then_some(Aimed::Cell(at));
        }
        let beside = me.pos.chebyshev(at) <= 1;
        let dir = Dir::from_delta((at.x - me.pos.x).signum(), (at.y - me.pos.y).signum())?;
        if tags.has(Tag::Melee) && tags.has(Tag::Area) {
            let known = self.hostiles_beside(me.id).into_iter().filter(|(them, _)| {
                let them = &self.state.actors[them];
                notice::knows(&self.state, &self.content, me, them) && !invisible_to(me, them)
            });
            (known.count() >= 2).then_some(Aimed::Dir(dir))
        } else if tags.has(Tag::Guard) {
            let held =
                matches!(def.effect, WeaponDoes::Buff { status, .. } if me.effects.has(status));
            (beside && me.hp * 2 < me.max_hp() && !held).then_some(Aimed::Nothing)
        } else {
            // Not beside, only a blow that reaches it, straight along a line, will do.
            let reach = match def.effect {
                WeaponDoes::ReachBlow { reach } => i32::from(reach),
                _ => 1,
            };
            let (dx, dy) = ((at.x - me.pos.x).abs(), (at.y - me.pos.y).abs());
            let straight = dx == 0 || dy == 0 || dx == dy;
            (tags.has(Tag::Melee) && straight && dx.max(dy) <= reach).then_some(Aimed::Dir(dir))
        }
    }
}
