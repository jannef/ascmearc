//! Creatures' spells: a creature casts what it knows ([`Actor::spells`]) as the player casts theirs
//! ([`World::cast_at`]), at its own stats and its own value in each. Its type or its calling only
//! says which it starts with (`content/creature_spells.rs`). This is its AI's choice of one; an ally
//! casts the same way at its master's enemies.
//!
//! **Paid in mana**: each cast spends the spell's cost ([`Actor::spell_cost`], through
//! [`World::spend_mana`]); a creature's pool is its type's `mana` and its mental stats', and
//! comes back at the usual slow pace. Out of mana it fights as a melee creature (or shoots, with
//! a missile weapon and ammunition), so it never stands idle.
//!
//! **Which** ([`World::creature_spell`], asked in `ai.rs::attack_or_close` after a summoning, a
//! throw, and a breath): of the spells it may cast now ([`Ability::fit`]; none on the overworld or
//! in a unique's silence) that go from where it stands, those of the first of these its tags
//! ([`Ability::purpose`]) name, each as likely as another:
//! 1. `heal`: a touch on itself or a friend beside it below half its hit points (itself first), or
//!    a mending buff on itself so hurt;
//! 2. `strengthen` or `guard`: a buff it does not have yet, on itself;
//! 3. `melee`, `ranged`, or `hinder`: harm at the hostile it fights, or a hex it is not under yet
//!    and whose type is not immune to it, in reach.
//!
//! It casts whenever one goes, not by the chance of a weapon's or a class's abilities
//! (`technique.rs`): those vary a fighter's blows, but spells are how a caster fights, and it is
//! frail beside its enemy. Its mana is what holds it back.
//!
//! "In reach" is the spell's shape's: a ray or a bolt within its range with a clear line
//! ([`World::clear_shot`]), a `seeking` one (Magic missile) with no wall between, whoever stands
//! there; a touch beside it; a burst within its range with a clear line, the
//! caster outside its cells; a burst about the caster with the hostile in its cells; a cone or
//! a line whose cells hold the hostile, with a clear line to it. An area spell is never cast
//! where its cells hold a friend of the caster's (anyone not hostile to it). Otherwise the AI closes
//! to the farthest reach of the aimed spells it could cast at the hostile
//! ([`World::spell_reach_at`], at most its type's `range`), and with none, fights as a melee
//! creature.
//!
//! **Area spells are paced**: having chosen one that harms (a burst, a cone, a line, or Chain
//! lightning's arcs; `creature_spells.rs::harms_an_area`), a scroll's too, it chooses no other for
//! `[creature_area_spell]` seconds of `data/rules/tuning.toml`, or until the fight is over for it
//! ([`crate::world::turn::actor::Mind::no_area_until`]). It is a choice, no rule of casting.
//!
//! An `attack` spell's roll adds its level's quarter, as its natural attacks do
//! ([`World::creature_aim`]). A cast trains nothing.
//!
//! **Words**: the player who sees the caster is told what it casts ("The kobold shaman casts
//! spark at you!", "The lich casts haste."); its blows are said as the player's spells' are
//! ("The spark shocks you."), a hex on a creature the player sees as theirs ("The goblin is
//! weakened."), a heal as "The kobold looks better.". Unseen, a spell of words is heard.
//!
//! Determinism: one keyed draw (`spell/{key}`) where something suits, none otherwise.

use crate::ability::{Ability, Fit};
use crate::content::{
    LevelKind, Shape, SpellData, SpellId, SpellPurpose, Stance, Tag, Trait, harms_an_area,
};
use crate::fov::radius2;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::time::Duration;
use crate::world::magic::spell::{burst_cells, cone_cells};
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, World};

/// What a spell is cast for, the most pressing first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Moment {
    /// Someone is badly hurt.
    Hurt,
    /// Before the first blow.
    Before,
    /// Against the foe.
    Blow,
}

impl World {
    /// What a creature adds to its `attack` spells' roll: its level's quarter, as its natural
    /// attacks' `to_hit`; 0 for the player.
    pub(in crate::world) fn creature_aim(&self, id: ActorId) -> i32 {
        if id == self.state.player {
            return 0;
        }
        (self.state.actors.get(&id)).map_or(0, |a| i32::from(a.own_level) / 4)
    }

    /// The spells creature `id` knows and may cast now, as far as it may tell without a target
    /// (module docs).
    fn castable_now(&self, id: ActorId) -> Vec<SpellId> {
        let me = &self.state.actors[&id];
        let mut known = me.spells_known(&self.content).peekable();
        if known.peek().is_none() || !self.spells_go(id) {
            return Vec::new();
        }
        known
            .filter(|&spell| {
                self.considers(me, spell)
                    && Ability::Spell(spell).fit(me, &self.content) == Fit::Ready
            })
            .collect()
    }

    /// Whether a creature's spell goes off where creature `id` stands: none on the overworld or in
    /// a unique's silence.
    pub(super) fn spells_go(&self, id: ActorId) -> bool {
        self.state.current().kind() != LevelKind::Overworld && !self.hushed(id)
    }

    /// Whether `me` considers `spell` now, its own or a scroll's: one creatures cast, and no
    /// harmful area spell too soon after another (module docs).
    pub(super) fn considers(&self, me: &Actor, spell: SpellId) -> bool {
        let paced = (me.mind.no_area_until).is_some_and(|until| self.state.time < until);
        !(paced && harms_an_area(self.content.spell(spell)))
            && Ability::Spell(spell).purpose(&self.content).1.is_none()
    }

    /// The spell creature `id` casts now, fighting `target` on `at`, and on whom (module docs).
    pub(in crate::world) fn creature_spell(
        &mut self,
        id: ActorId,
        target: ActorId,
        at: Pos,
    ) -> Option<(SpellId, ActorId)> {
        let suits: Vec<_> = (self.castable_now(id).into_iter())
            .filter_map(|spell| Some((spell, self.suits_now(id, spell, (target, at))?)))
            .collect();
        let first = suits.iter().map(|&(_, (moment, _))| moment).min()?;
        let suits: Vec<_> = (suits.into_iter())
            .filter(|&(_, (moment, _))| moment == first)
            .map(|(spell, (_, on))| (spell, on))
            .collect();
        let mut rng = draw!(self, "spell/{}", self.state.actors.key(id));
        Some(suits[rng.below(suits.len() as u32) as usize])
    }

    /// The moment `spell` is for, cast by creature `id` now, and on whom; `None` if this is no
    /// such moment (module docs).
    pub(super) fn suits_now(
        &self,
        id: ActorId,
        spell: SpellId,
        (target, at): (ActorId, Pos),
    ) -> Option<(Moment, ActorId)> {
        let me = &self.state.actors[&id];
        let def = self.content.spell(spell);
        let (tags, _) = Ability::Spell(spell).purpose(&self.content);
        let moment = if tags.has(Tag::Heal) {
            Moment::Hurt
        } else if tags.has(Tag::Strengthen) || tags.has(Tag::Guard) {
            Moment::Before
        } else if [Tag::Melee, Tag::Ranged, Tag::Hinder].map(|t| tags.has(t)) != [false; 3] {
            Moment::Blow
        } else {
            return None;
        };
        let on = match def.kind {
            SpellPurpose::Buff => {
                let (status, _) = def.effect.laid()?;
                let hurt = moment != Moment::Hurt || me.hp * 2 < me.max_hp();
                (hurt && !me.effects.has(status)).then_some(id)
            }
            SpellPurpose::Heal => self.wounded_friend(id),
            SpellPurpose::Hex | SpellPurpose::Damage => (self.worth_aiming(def, target)
                && self.reaches(id, def, (target, at)))
            .then_some(target),
            _ => None,
        }?;
        Some((moment, on))
    }

    /// Creature `id` chose `plan`: after a harmful area spell it chooses no other for a while
    /// (module docs).
    pub(super) fn paces_area_spells(&mut self, id: ActorId, plan: Plan) {
        let spell = match plan {
            Plan::Cast { spell, .. } => Some(spell),
            Plan::Read { item, .. } => (self.state.actors[&id].inventory.get(item))
                .and_then(|stack| self.content.object(stack.object).read.as_ref()?.spell()),
            _ => None,
        };
        if spell.is_some_and(|spell| harms_an_area(self.content.spell(spell)))
            && let Some(me) = self.state.actors.get_mut(&id)
        {
            let pace = u64::from(self.content.tuning().creature_area_spell.seconds);
            me.mind.no_area_until = Some(self.state.time + Duration::seconds(pace));
        }
    }

    /// The farthest creature `id` would cast at `target` from: the longest reach of the aimed
    /// spells it may cast at it now (module docs), at most its type's `range`; `None` without one.
    pub(super) fn spell_reach_at(&self, id: ActorId, target: ActorId) -> Option<i32> {
        let me = &self.state.actors[&id];
        let range = self.content.creature(me.creature).range;
        (self.castable_now(id).into_iter())
            .map(|s| self.content.spell(s))
            .filter(|s| matches!(s.kind, SpellPurpose::Hex | SpellPurpose::Damage))
            .filter(|s| self.worth_aiming(s, target))
            .map(|s| {
                let reach = me.spell_reach(&self.content, s);
                match s.shape {
                    Shape::Touch => 1,
                    Shape::Burst if s.about_caster() => reach.radius.unwrap_or(1),
                    _ => reach.range.unwrap_or(1),
                }
            })
            .max()
            .map(|reach| reach.clamp(1, range.max(1)))
    }

    /// Whether aiming `def` at `target` would do anything: a damage spell always; a hex only
    /// at one without its status whose type is not immune to it; Web at one a web could catch
    /// (`world/levels/web.rs`).
    fn worth_aiming(&self, def: &SpellData, target: ActorId) -> bool {
        if def.kind != SpellPurpose::Hex {
            return true;
        }
        if def.effect.web {
            return self.catchable(target);
        }
        let (Some((status, _)), Some(them)) = (def.effect.laid(), self.state.actors.get(&target))
        else {
            return false;
        };
        !them.effects.has(status)
            && !self
                .content
                .creature(them.creature)
                .immune
                .contains(&status)
    }

    /// Whom creature `id` would heal by touch: itself below half its hit points, else the
    /// first friend beside it (lowest id) below half theirs.
    fn wounded_friend(&self, id: ActorId) -> Option<ActorId> {
        let me = &self.state.actors[&id];
        // A heal harms the undead (`heal_harm.rs`): an undead caster heals no one, and no one
        // heals an undead.
        if me.is(Trait::Undead) {
            return None;
        }
        // Nor does it reach a hole in the world (`hole.rs`).
        let heals = |a: &Actor| !a.is(Trait::Undead) && !a.is_hole();
        let hurt = |a: &Actor| a.hp * 2 < a.max_hp() && heals(a);
        if hurt(me) {
            return Some(id);
        }
        let near = self.state.in_focus(&me.level);
        (self.state.actors.of(&near))
            .filter(|a| a.id != id && a.pos.chebyshev(me.pos) <= 1)
            .filter(|a| self.stance(id, a.id) != Stance::Hostile && hurt(a))
            .map(|a| a.id)
            .next()
    }

    /// Whether `def`, cast by creature `id` from where it stands, reaches `target` on `at`
    /// (module docs).
    fn reaches(&self, id: ActorId, def: &SpellData, (target, at): (ActorId, Pos)) -> bool {
        let me = &self.state.actors[&id];
        let here = me.pos;
        let reach = me.spell_reach(&self.content, def);
        let range = reach.range.unwrap_or(1);
        let radius = reach.radius.unwrap_or(1);
        let level = self.state.current();
        let in_range = at.dist2(here) <= radius2(range);
        let clear = || self.clear_shot(here, at, id, target);
        match def.shape {
            Shape::Touch => here.chebyshev(at) <= 1,
            // A seeking one flies past whoever stands between: only a wall stops it.
            Shape::Ray | Shape::Bolt if def.seeking => {
                self.bolt_line(here, at, range).contains(&at)
            }
            Shape::Ray | Shape::Bolt => in_range && clear(),
            Shape::Burst if def.about_caster() => {
                let cells = burst_cells(here, radius, |p| {
                    p != here && level.is_opaque(&self.content, p)
                });
                cells.contains(&at) && !self.friend_in(id, &cells)
            }
            Shape::Burst => {
                let cells =
                    burst_cells(at, radius, |p| p != at && level.is_opaque(&self.content, p));
                in_range && !cells.contains(&here) && clear() && !self.friend_in(id, &cells)
            }
            Shape::Cone => {
                let cells = cone_cells(here, at, range, |p| level.is_opaque(&self.content, p));
                cells.contains(&at) && clear() && !self.friend_in(id, &cells)
            }
            Shape::Line => {
                let cells = self.bolt_line(here, at, range);
                cells.contains(&at) && clear() && !self.friend_in(id, &cells)
            }
            Shape::Myself => false,
        }
    }

    /// Whether any of `cells` holds a friend of creature `id`'s: someone else not hostile to it.
    pub(super) fn friend_in(&self, id: ActorId, cells: &[Pos]) -> bool {
        let near = self.state.in_focus(&self.state.actors[&id].level);
        (self.state.actors.of(&near)).any(|a| {
            a.id != id && cells.contains(&a.pos) && self.stance(id, a.id) != Stance::Hostile
        })
    }

    /// Does `act`, which `of` have a part in (a cast: its caster, and whom it is cast at). By the
    /// player or near them it stops a rest; one farther off is only told: what it says meanwhile
    /// is held, then logged. A hurt to the player stops a rest all the same (`rest.rs`,
    /// `World::stirs`).
    pub(in crate::world) fn aside_if_far(
        &mut self,
        of: [Option<ActorId>; 2],
        act: impl FnOnce(&mut Self),
    ) {
        if of.into_iter().flatten().any(|id| self.near_player(id)) {
            return act(self);
        }
        let lines = self.aside(act);
        match &mut self.action.held {
            Some(outer) => outer.extend(lines),
            None => lines.into_iter().for_each(|line| self.note(line)),
        }
    }

    /// Whether actor `id` stands within [`World::stop_within`] of the player.
    fn near_player(&self, id: ActorId) -> bool {
        let here = self.player_pos();
        let close = self.stop_within();
        (self.state.actors.get(&id)).is_some_and(|a| a.pos.chebyshev(here) <= close)
    }

    /// What the player is told of creature `id` casting `def` at `on` (`None`: no one), if they
    /// see it.
    pub(in crate::world) fn say_cast(&mut self, id: ActorId, def: &SpellData, on: Option<ActorId>) {
        let me = &self.state.actors[&id];
        if !self.sees_doer(id, me.pos) {
            return;
        }
        let who = self.called_phrase(me);
        let name = self.content.spell_phrase(def);
        let player = self.state.player;
        let them = on
            .and_then(|on| self.state.actors.get(&on))
            .filter(|a| a.id == player || self.perception.sees_actors_at(a.pos))
            .map(|a| self.called_phrase(a));
        let line = match (on, them) {
            _ if on == Some(id) => Msg::new(msg::creatures::CASTS),
            _ if on == Some(player) => Msg::new(msg::creatures::CASTS_AT_YOU),
            (_, Some(them)) if def.kind == SpellPurpose::Heal => {
                Msg::new(msg::creatures::CASTS_ON).role("target", them)
            }
            (_, Some(them)) => Msg::new(msg::creatures::CASTS_AT).role("target", them),
            (_, None) => Msg::new(msg::creatures::CASTS),
        };
        self.say(line.role("who", who).role("spell", name));
    }
}
