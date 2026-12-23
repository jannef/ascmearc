//! Creatures' spells: a `combat = "caster"`
//! creature casts the spells of its type's `spells` list (`content/creature_spells.rs`) through
//! the player's spell code: the same reach, roll, and degrees at its own stats
//! ([`Cast::by_creature`]), and what it does ([`World::spell_goes_off`]). Enemy-only as a choice
//! of its AI; an ally
//! caster casts the same way at its master's enemies.
//!
//! **Paid in mana**: each cast spends the spell's cost ([`crate::world::Actor::spell_cost`], through
//! [`World::spend_mana`]); a creature's pool is its type's `mana` and its mental stats', and
//! comes back at the usual slow pace. Out of mana it fights as a melee creature (or shoots, with
//! a missile weapon and ammunition), so it never stands idle.
//!
//! **When** ([`World::creature_spell`], asked in `ai.rs::fight` after a summoning, a throw,
//! and a breath): the first spell of its list, in its order, that it may cast now (it has the
//! mana, its casting is not blocked (Raging, a unique's hush), no status of its denies a
//! component the spell needs (Silenced a spoken one, Webbed a gesture; the spell components
//! design §11), its hands leave one free for a gesture (`magic/free_hand.rs`), it is not on the
//! overworld) and that goes from where it stands:
//! - a **buff** it does not have yet, on itself;
//! - a **heal** by touch on itself or a friend beside it below half its hit points (itself first);
//! - a **hex** at the hostile it fights, which does not have its status yet and whose type is
//!   not immune to it, in reach;
//! - a **damage** spell at that hostile, in reach.
//!
//! "In reach" is the spell's shape's: a ray or a bolt within its range with a clear line
//! ([`World::clear_shot`]), a `seeking` one (Magic missile) with no wall between, whoever stands
//! there; a touch beside it; a burst within its range with a clear line, the
//! caster outside its cells; a burst about the caster with the hostile in its cells; a cone or
//! a line whose cells hold the hostile, with a clear line to it. An area spell is never cast
//! where its cells hold a friend of the caster's (anyone not hostile to it), and a harmful area
//! spell (a burst, a cone, a line, or Chain lightning's arcs; `creature_spells.rs::harms_an_area`)
//! not while its area cooldown status is on. Deciding draws
//! nothing. Otherwise the AI closes to the farthest reach of the aimed spells it could cast at
//! the hostile ([`World::spell_reach_at`], at most its type's `range`), and with none, fights
//! as a melee creature.
//!
//! **What** ([`World::creature_casts`]): the mana is spent, a harmful area spell's cooldown taken
//! (its type's `area_cooldown`), its Spellcraft check made as the player's is (`miscast.rs`), the
//! chanting heard (a spell's noise), and the cast said; then the spell does what the player's
//! would, unless it fizzled, and a failed check's miscast follows. An `attack` spell's
//! roll adds its level's quarter, as its natural attacks do ([`World::creature_aim`]). A cast
//! trains nothing. The action costs a `cast`.
//!
//! **Words**: the player who sees the caster is told what it casts ("The kobold shaman casts
//! spark at you!", "The lich casts haste."); its blows are said as the player's spells' are
//! ("The spark shocks you."), a hex on a creature the player sees as theirs ("The goblin is
//! weakened."), a heal as "The kobold looks better.". Unseen, the chanting is heard.

use crate::action::{AttackKind, Event};
use crate::content::{
    ActionKind, LevelKind, Shape, SpellData, SpellId, SpellPurpose, Stance, Trait, harms_an_area,
};
use crate::fov::radius2;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::world::magic::cast::Cast;
use crate::world::magic::spell::{burst_cells, cone_cells};
use crate::world::{ActorId, World};

impl World {
    /// What a creature adds to its `attack` spells' roll: its level's quarter, as its natural
    /// attacks' `to_hit`; 0 for the player.
    pub(in crate::world) fn creature_aim(&self, id: ActorId) -> i32 {
        if id == self.state.player {
            return 0;
        }
        (self.state.actors.get(&id)).map_or(0, |a| {
            i32::from(self.content.creature(a.creature).level) / 4
        })
    }

    /// Whether creature `id` may cast at all now: its casting is not blocked, it stands in no
    /// unique's silence (`hush.rs`), and it is not on the overworld.
    fn casts_now(&self, id: ActorId) -> bool {
        let me = &self.state.actors[&id];
        self.state.current().kind() != LevelKind::Overworld
            && (me.effects.blocking(&self.content, ActionKind::Cast)).is_none()
            && !self.hushed(id)
    }

    /// Whether creature `id` may cast `def` now: no status of its denies a component it needs
    /// (Silenced a spoken one), it has a free hand for a gesture (`free_hand.rs`), it has the
    /// mana, and, a harmful area spell, its area cooldown is off.
    fn affords(&self, id: ActorId, def: &SpellData) -> bool {
        let me = &self.state.actors[&id];
        let cooling = || {
            let cooldown = self.content.creature(me.creature).area_cooldown;
            harms_an_area(def) && cooldown.is_some_and(|(_, s, _)| me.effects.has(s))
        };
        (me.effects.denying(&self.content, &def.components)).is_none()
            && !me.hands_full_for(&self.content, def)
            && me.mana >= me.spell_cost(&self.content, def)
            && !cooling()
    }

    /// The spell creature `id` casts now, fighting `target` on `at`, and on whom (module docs).
    pub(in crate::world) fn creature_spell(
        &self,
        id: ActorId,
        target: ActorId,
        at: Pos,
    ) -> Option<(SpellId, ActorId)> {
        let me = &self.state.actors[&id];
        let spells = &self.content.creature(me.creature).spells;
        if spells.is_empty() || !self.casts_now(id) {
            return None;
        }
        spells.iter().find_map(|&spell| {
            let def = self.content.spell(spell);
            if !self.affords(id, def) {
                return None;
            }
            let on = match def.kind {
                SpellPurpose::Buff => {
                    let (status, _) = def.effect.laid()?;
                    (!me.effects.has(status)).then_some(id)
                }
                SpellPurpose::Heal => self.wounded_friend(id),
                SpellPurpose::Hex | SpellPurpose::Damage => (self.worth_aiming(def, target)
                    && self.reaches(id, def, (target, at)))
                .then_some(target),
                _ => None,
            }?;
            Some((spell, on))
        })
    }

    /// The farthest creature `id` would cast at `target` from: the longest reach of the aimed
    /// spells of its list it may cast at it now (module docs), at most its type's `range`;
    /// `None` without one.
    pub(super) fn spell_reach_at(&self, id: ActorId, target: ActorId) -> Option<i32> {
        let me = &self.state.actors[&id];
        let def = self.content.creature(me.creature);
        if def.spells.is_empty() || !self.casts_now(id) {
            return None;
        }
        (def.spells.iter())
            .map(|&s| self.content.spell(s))
            .filter(|s| matches!(s.kind, SpellPurpose::Hex | SpellPurpose::Damage))
            .filter(|s| self.affords(id, s) && self.worth_aiming(s, target))
            .map(|s| {
                let reach = me.spell_reach(&self.content, s);
                match s.shape {
                    Shape::Touch => 1,
                    Shape::Burst if s.about_caster() => reach.radius.unwrap_or(1),
                    _ => reach.range.unwrap_or(1),
                }
            })
            .max()
            .map(|reach| reach.clamp(1, def.range.max(1)))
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
        let heals = |a: &crate::world::Actor| !a.is(Trait::Undead) && !a.is_hole();
        let hurt = |a: &crate::world::Actor| a.hp * 2 < a.max_hp() && heals(a);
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
    fn friend_in(&self, id: ActorId, cells: &[Pos]) -> bool {
        let near = self.state.in_focus(&self.state.actors[&id].level);
        (self.state.actors.of(&near)).any(|a| {
            a.id != id && cells.contains(&a.pos) && self.stance(id, a.id) != Stance::Hostile
        })
    }

    /// Creature `id` casts `spell` on `on` (its AI saw to it that it can). Returns the price: a
    /// `cast`.
    pub(in crate::world) fn creature_casts(
        &mut self,
        id: ActorId,
        (spell, on): (SpellId, ActorId),
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let price = self.price_of(id, ActionKind::Cast);
        let def = content.spell(spell);
        let (Some(me), Some(at)) = (
            self.state.actors.get(&id),
            self.state.actors.get(&on).map(|a| a.pos),
        ) else {
            return price;
        };
        let here = me.pos;
        let cast = Cast::by_creature(me, &content, (spell, def));
        let cooldown = content.creature(me.creature).area_cooldown;
        if !self.spend_mana(id, me.spell_base(&content, def)) {
            return price;
        }
        // Its Spellcraft check, as it is paid (`miscast.rs`): a fizzle stops the spell.
        let fizzled = self.check_cast(id, &cast);
        if let Some((_, status, degrees)) = cooldown.filter(|_| harms_an_area(def)) {
            self.afflict(id, status, degrees, None, events);
        }
        self.make_noise(id, Act::Attack(AttackKind::Spell));
        // A spell at the player or cast near them stops a rest; one farther off is only told: what
        // it says meanwhile is held, then logged. A hurt to the player stops a rest all the same
        // (`rest.rs`, `World::stirs`).
        let far = on != self.state.player && !self.near_player(id) && !self.near_player(on);
        let mut goes_off = |w: &mut Self| {
            w.say_cast(id, def, on);
            if !fizzled {
                let from = events.len();
                w.spell_goes_off(&cast, (here, at), events);
                let by = crate::action::SpellCast {
                    by: id,
                    school: def.school,
                };
                crate::world::magic::spell::mark_cast(&mut events[from..], here, by);
            }
            // The miscast its check drew, if any: in its place, or after it (`miscast.rs`).
            let aim = crate::world::magic::miscast::Aim::Creature(on);
            w.after_cast(id, &cast, aim, events);
        };
        if !far {
            goes_off(self);
            return price;
        }
        let lines = self.aside(goes_off);
        match &mut self.action.held {
            Some(outer) => outer.extend(lines),
            None => lines.into_iter().for_each(|line| self.note(line)),
        }
        price
    }

    /// Whether actor `id` stands within [`World::stop_within`] of the player.
    fn near_player(&self, id: ActorId) -> bool {
        let here = self.player_pos();
        let close = self.stop_within();
        (self.state.actors.get(&id)).is_some_and(|a| a.pos.chebyshev(here) <= close)
    }

    /// What the player is told of creature `id` casting `def` on `on`, if they see it.
    fn say_cast(&mut self, id: ActorId, def: &SpellData, on: ActorId) {
        let me = &self.state.actors[&id];
        if !self.perception.sees_actors_at(me.pos) {
            return;
        }
        let who = self.called_phrase(me);
        let name = self.content.spell_phrase(def);
        let player = self.state.player;
        let them = (self.state.actors.get(&on))
            .filter(|a| on == player || self.perception.sees_actors_at(a.pos))
            .map(|a| self.called_phrase(a));
        let line = match (on, them) {
            _ if on == id => Msg::new(msg::creatures::CASTS),
            _ if on == player => Msg::new(msg::creatures::CASTS_AT_YOU),
            (_, Some(them)) if def.kind == SpellPurpose::Heal => {
                Msg::new(msg::creatures::CASTS_ON).role("target", them)
            }
            (_, Some(them)) => Msg::new(msg::creatures::CASTS_AT).role("target", them),
            (_, None) => Msg::new(msg::creatures::CASTS),
        };
        self.say(line.role("who", who).role("spell", name));
    }
}
