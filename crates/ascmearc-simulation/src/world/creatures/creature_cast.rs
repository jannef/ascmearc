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
//!    a mending buff on itself so hurt; and harm at such a friend that absorbs it (necrotic, an
//!    undead);
//! 2. `strengthen` or `guard`: a buff it does not have yet, on itself;
//! 3. `melee`, `ranged`, or `hinder`: harm at the hostile it fights that does not absorb it, or a
//!    hex it is not under yet and whose type is not immune to it, in reach.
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
//! lightning's arcs; `creature_spells.rs::harms_an_area`), a scroll's or a wand's too, it chooses
//! no other for `[creature_area_spell]` seconds of `data/rules/tuning.toml`, or until the fight is over for it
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
    LevelKind, Shape, SpellData, SpellId, SpellPurpose, Stance, StatusId, Tag, Tags, Trait,
    harms_an_area,
};
use crate::fov::radius2;
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::time::Duration;
use crate::world::creatures::ai::Route;
use crate::world::magic::spell::{burst_cells, cone_cells};
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, World};

/// What a spell or a rod is used for, the most pressing first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Moment {
    /// Someone is badly hurt.
    Hurt,
    /// It is badly hurt, and would get away.
    Away,
    /// Before the first blow.
    Before,
    /// Against the foe.
    Blow,
}

impl Moment {
    /// What one with these `tags` is for; `None` for what no fight asks for.
    pub(super) fn of(tags: Tags) -> Option<Self> {
        let any = |of: &[Tag]| of.iter().any(|&tag| tags.has(tag));
        if tags.has(Tag::Heal) {
            Some(Self::Hurt)
        } else if any(&[Tag::Strengthen, Tag::Guard]) {
            Some(Self::Before)
        } else if any(&[Tag::Melee, Tag::Ranged, Tag::Hinder]) {
            Some(Self::Blow)
        } else {
            tags.has(Tag::Flee).then_some(Self::Away)
        }
    }

    /// Whether it asks that `me` be below half its hit points, and it is not.
    pub(super) fn too_well(self, me: &Actor) -> bool {
        matches!(self, Self::Hurt | Self::Away) && me.hp * 2 >= me.max_hp()
    }
}

/// How a spell or a rod's effect goes from its user to the one it is aimed at.
pub(super) struct Way {
    pub shape: Shape,
    /// It flies past whoever stands between (Magic missile).
    pub seeking: bool,
    /// It goes off about its user.
    pub about: bool,
    pub range: i32,
    pub radius: i32,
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
    fn spells_go(&self, id: ActorId) -> bool {
        self.state.current().kind() != LevelKind::Overworld && !self.hushed(id)
    }

    /// Whether `me` considers `spell` now, its own, a scroll's, or a wand's: one creatures
    /// cast, and no harmful area spell too soon after another (module docs).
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
        let moment = Moment::of(tags)?;
        let on = match def.kind {
            SpellPurpose::Buff => {
                let (status, _) = def.effect.laid()?;
                (!moment.too_well(me) && !me.effects.has(status)).then_some(id)
            }
            // A heal harms the undead (`heal_harm.rs`): an undead caster heals no one, and no one
            // heals an undead.
            SpellPurpose::Heal if me.is(Trait::Undead) => None,
            SpellPurpose::Heal => self.wounded_friend(id, |a| !a.is(Trait::Undead)),
            // Harm that heals who absorbs it and lays nothing on it (Flay bleeds), at a hurt friend
            // beside it.
            SpellPurpose::Damage if !harms_an_area(def) => {
                let friend = self.wounded_friend(id, |a| {
                    def.effect.laid().is_none()
                        && a.id != id
                        && a.resistances(&self.content).absorbs(def.damage_type)
                });
                if let Some(friend) = friend {
                    return Some((Moment::Hurt, friend));
                }
                (self.worth_aiming(def, target) && self.reaches(id, def, (target, at)))
                    .then_some(target)
            }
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
            Plan::Read { item, .. } | Plan::Zap { item, .. } => {
                (self.state.actors[&id].inventory.get(item))
                    .map(|stack| self.content.object(stack.object))
                    .and_then(|def| match &def.read {
                        Some(reading) => reading.spell(),
                        None => def.wand.map(|wand| wand.spell),
                    })
            }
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

    /// Whether aiming `def` at `target` would do anything: a damage spell unless it heals it; a hex
    /// only at one without its status whose type is not immune to it; Web at one a web could catch
    /// (`world/levels/web.rs`).
    fn worth_aiming(&self, def: &SpellData, target: ActorId) -> bool {
        if def.kind != SpellPurpose::Hex {
            return !self.resistances_of(target).absorbs(def.damage_type);
        }
        if def.effect.web {
            return self.catchable(target);
        }
        (def.effect.laid()).is_some_and(|(status, _)| self.would_take(target, status))
    }

    /// Whether `target` has not `status` yet, and its type is not immune to it.
    pub(super) fn would_take(&self, target: ActorId, status: StatusId) -> bool {
        (self.state.actors.get(&target)).is_some_and(|them| {
            let immune = &self.content.creature(them.creature).immune;
            !them.effects.has(status) && !immune.contains(&status)
        })
    }

    /// Whom creature `id` would heal by touch, of those it `heals`: itself below half its hit
    /// points, else the first friend beside it (lowest id) below half theirs.
    fn wounded_friend(&self, id: ActorId, heals: impl Fn(&Actor) -> bool) -> Option<ActorId> {
        let me = &self.state.actors[&id];
        // No magic reaches a hole in the world (`hole.rs`).
        let hurt = |a: &Actor| a.hp * 2 < a.max_hp() && heals(a) && !a.is_hole();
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

    /// The step of healer `id` toward the nearest friend hurt below half within its type's
    /// `tends` cells, while it has a heal to cast and nobody to cast it on where it stands.
    pub(super) fn tends_to(&self, id: ActorId) -> Option<Dir> {
        let me = &self.state.actors[&id];
        let cells = self.content.creature(me.creature).tends;
        let heals = |a: &Actor| !a.is(Trait::Undead);
        if cells == 0
            || self.wounded_friend(id, heals).is_some()
            || !(self.castable_now(id).into_iter())
                .any(|s| self.content.spell(s).kind == SpellPurpose::Heal)
        {
            return None;
        }
        let near = self.state.in_focus(&me.level);
        let friend = (self.state.actors.of(&near))
            .filter(|a| a.id != id && a.hp * 2 < a.max_hp() && heals(a) && !a.is_hole())
            .filter(|a| a.pos.chebyshev(me.pos) <= cells)
            .filter(|a| self.stance(id, a.id) != Stance::Hostile)
            .min_by_key(|a| (a.pos.chebyshev(me.pos), a.id))?
            .pos;
        match self.route(id, friend, 1, |q| q.chebyshev(friend) <= 1) {
            Route::Step(dir) => Some(dir),
            _ => None,
        }
    }

    /// Whether `def`, cast by creature `id` from where it stands, reaches `target` on `at`
    /// (module docs).
    fn reaches(&self, id: ActorId, def: &SpellData, (target, at): (ActorId, Pos)) -> bool {
        let reach = self.state.actors[&id].spell_reach(&self.content, def);
        let way = Way {
            shape: def.shape,
            seeking: def.seeking,
            about: def.about_caster(),
            range: reach.range.unwrap_or(1),
            radius: reach.radius.unwrap_or(1),
        };
        self.goes_to(id, &way, (target, at))
    }

    /// Whether what goes `way` from where creature `id` stands reaches `target` on `at`, and an
    /// area of it no friend.
    pub(super) fn goes_to(&self, id: ActorId, way: &Way, (target, at): (ActorId, Pos)) -> bool {
        let here = self.state.actors[&id].pos;
        let (range, radius) = (way.range, way.radius);
        let level = self.state.current();
        let in_range = at.dist2(here) <= radius2(range);
        let clear = || self.clear_shot(here, at, id, target);
        match way.shape {
            Shape::Touch => here.chebyshev(at) <= 1,
            // A seeking one flies past whoever stands between: only a wall stops it.
            Shape::Ray | Shape::Bolt if way.seeking => {
                self.bolt_line(here, at, range).contains(&at)
            }
            Shape::Ray | Shape::Bolt => in_range && clear(),
            Shape::Burst if way.about => {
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
