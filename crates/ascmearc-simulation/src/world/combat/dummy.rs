//! Target dummies: a creature whose type has
//! a `training` table ([`DummyTraining`]). It is a creature so that every attack (a blow, a
//! bash, a kick, a shot, a throw) finds it as it finds anyone, through `World::resolve`; the
//! rest is a hook each:
//! - it never acts ([`World::creature_turn`] waits for it) and never dies ([`World::hurt`] and
//!   [`World::dies`] pass it by), so it earns no one experience, kills, quest credit, or loot;
//! - the player bumps it as they bump a hostile (`travel.rs`), though it is of the peaceful
//!   folk, so nothing else treats it as an enemy;
//! - a blow at it wakes and angers no one, makes no noise of its own, and trains no stat
//!   (`World::resolve`): only weapon skills and styles, at its `percent` of the marks, and
//!   only below its `melee` rank (blows, bashes, kicks, throws) or `ranged` rank (shots)
//!   ([`World::practise_on`]);
//! - a missile that reaches it stops there, hit or miss, and drops beside it, or is destroyed
//!   by its `breaks` chance ([`World::dummy_catches`], called by `World::fly`).

use crate::action::AttackKind;
use crate::content::{DummyTraining, Trait, WeaponSkillId};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::rng::{Rng, draw};
use crate::world::{ActorId, World};

impl DummyTraining {
    /// Whether an attack of `kind` with a weapon skill or style at `value` still learns here.
    pub(super) fn teaches(self, kind: AttackKind, value: u16) -> bool {
        value
            < match kind {
                AttackKind::Ranged => self.ranged,
                _ => self.melee,
            }
    }

    /// Where a missile loosed at the dummy on `at` comes down, with a `breaks` chance of its own:
    /// nowhere by the dummy's chance (never one that never breaks), else on one of the `free`
    /// cells beside it, or on the dummy's own when there is none.
    pub(super) fn catches(
        self,
        (at, free): (Pos, &[Pos]),
        breaks: u32,
        rng: &mut Rng,
    ) -> Option<Pos> {
        if breaks > 0 && self.breaks > 0 && rng.chance(self.breaks) {
            return None;
        }
        Some(match free.len() {
            0 => at,
            n => free[rng.index(n)],
        })
    }
}

impl World {
    /// What actor `id` teaches as a target dummy, if it is one.
    pub(crate) fn dummy(&self, id: ActorId) -> Option<DummyTraining> {
        let actor = self.state.actors.get(&id)?;
        if id == self.state.player {
            return None;
        }
        self.content.creature(actor.creature).training
    }

    /// Whether nothing harms or kills actor `id`: a target dummy, or one with the trait.
    pub(in crate::world) fn deathless(&self, id: ActorId) -> bool {
        self.dummy(id).is_some() || self.has_trait(id, Trait::Deathless)
    }

    /// The player hit `target`, an opponent of `level`, with weapon skill or style `skill` in an
    /// attack of `kind`: its marks ([`World::practise`]), a dummy's share of them below its
    /// value, nothing from it up, where the first hit on it is told so (once of each skill,
    /// [`crate::world::WorldState::dummy_told`], and once a blow); any other deathless one teaches
    /// nothing.
    pub(super) fn practise_on(
        &mut self,
        target: ActorId,
        (kind, skill): (AttackKind, WeaponSkillId),
        level: u32,
    ) {
        let Some(training) = self.dummy(target) else {
            if !self.deathless(target) {
                self.practise(skill, true, level);
            }
            return;
        };
        let value = self.state.player().weapon_skills.get(skill).value;
        if !training.teaches(kind, u16::from(value)) {
            let all = crate::msg::combat::DUMMY_LEARNED_ALL.into();
            if self.state.dummy_told.insert(skill) && !self.action.news.contains(&all) {
                self.action.news.push(all);
            }
            return;
        }
        self.practise_at(skill, true, level, training.percent);
    }

    /// A missile (`lands`, if anything comes down) loosed at the dummy on cell `at`, hit or
    /// miss, with a `breaks` chance of its own, comes down as the dummy
    /// [`catches`](DummyTraining::catches) it.
    pub(super) fn dummy_catches(
        &mut self,
        dummy: ActorId,
        at: Pos,
        (lands, breaks): (Option<Stack>, u32),
    ) {
        let (Some(training), Some(lands)) = (self.dummy(dummy), lands) else {
            return;
        };
        let level = self.state.current();
        let free: Vec<Pos> = (Dir::ALL.iter())
            .map(|d| at.step(*d))
            .filter(|p| level.is_walkable(&self.content, *p))
            .filter(|p| self.state.actor_at(level.id(), *p).is_none())
            .collect();
        let mut rng = draw!(self, "dummy/catch/{}", self.state.actors.key(dummy));
        if let Some(cell) = training.catches((at, &free), breaks, &mut rng) {
            self.come_down(cell, lands);
        }
    }
}
