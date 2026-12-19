//! Traps: what a trap does when it goes off.
//!
//! A trap lies on a cell of a level ([`crate::content::Trap`], in the level state), hidden until
//! the player sets it off or sees a creature do it; then it is known, shown, and remembered.
//! Whoever steps onto a trap sets it off, the player and creatures alike (creatures know nothing
//! of traps yet, so they walk onto them, and luring them is a tactic): [`World::step_onto_trap`],
//! but for feet no trap springs under (a unique's Trapwise or Barefoot: `world/skills/trapwise.rs`).
//! A trap on a door is the door's, not the floor's: walking through
//! the doorway never sets it off; opening the door does, and kicking it (`world/fixtures/door.rs`), at
//! whoever opened or kicked it from the next cell. [`World::spring_trap`] is the one way a trap
//! goes off: it spends a charge (a trap with none left is spent and gone), makes the trap's noise
//! on its cell, and does what the trap does ([`crate::content::TrapEffect`]):
//!
//! - **shot**: a missile shoots out of a hidden slit, the nearest wall in one of the eight
//!   directions (ties go to the direction a hash of the level and the cell picks first), at the
//!   victim: it flies like any missile, attacking whoever stands in its way in turn (rolled
//!   against their Defence with the trap's to-hit and damage) until it hits, and comes down to
//!   lie where it fell;
//! - **strike**: an attack roll against the victim;
//! - **burst**: everyone on the cells within the radius that the blast reaches from the trap
//!   (shadowcast: walls stop it, but not the trap's own cell, so a door's blast bursts out on
//!   both sides of it, shut or open) takes one roll of the damage, half of it (at least 1) beyond
//!   radius − 1; no roll to hit; then the walls it reaches that are softer than its `blast` break
//!   ([`World::blast`]); then a hot one melts the ice it reaches, and whoever
//!   stood on it falls in ([`World::shock`]), and a cold one freezes the water it reaches
//!   ([`World::frost`]). The same burst a scroll casts ([`World::cast_burst`]);
//! - **bolt**: a line from the trap in its direction (the level's `dir`; else, set off from the
//!   next cell (a door's), toward the victim; else the longest clear line from it, ties to the
//!   earlier of N, NE, ... NW) until a wall, at most its length: everyone on it takes one roll of
//!   the damage ([`World::cast_bolt`]);
//! - **pit**: the victim takes the damage and loses its next action climbing out (the action's
//!   price is a `wait` more);
//! - **alarm**: only its noise;
//! - **teleport**: the victim is moved to a free cell of the level (walkable, no one there, no
//!   trap, no ice) that one could walk to from where the level is entered, never one walled in
//!   (a sealed room's: `landing.rs`), picked by a hash of the seed, the level, the turn, the victim, and the trap's cell,
//!   never by the gameplay random stream. A creature goes on from where it lands.
//!
//! Every roll comes from the gameplay random stream. Events say what happened
//! ([`Event::TrapSprung`], then a missile, a spell, what the trap did to whom, and deaths), and
//! perception decides what the player perceived of it and says so.

use crate::action::{Event, MissileEnd};
use crate::check::check;
use crate::combat::{self, Blow, Profile, Strike};
use crate::content::StatUse;
use crate::content::{ActionKind, Bolt, Effect, ObjectId, Trait, TrapEffect, TrapId};
use crate::damage::Damage;
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::perception::VIEW_RADIUS;
use crate::rng::draw;
use crate::skills::{Effect as SkillEffect, Use};
use crate::stats::Stat;
use crate::talent::TalentMods;
use crate::world::combat::fight::Harm;
use crate::world::magic::spell::Caster;
use crate::world::{ActorId, World, fnv1a};
use std::collections::BTreeSet;

/// How far past its victim a trap's missile flies on, at most, when it misses.
const OVERSHOOT: usize = 8;

impl World {
    /// Actor `victim` has just stepped onto `at`: a trap there goes off ([`World::spring_trap`]),
    /// unless it is on a door or a chest, which only opening or kicking it sets off, or the
    /// stepper flies over it (`flight.rs`). Returns the energy a pit's climb costs on top of the
    /// step. Last, an unstable room may move the stepper ([`World::warp_step`]).
    pub(in crate::world) fn step_onto_trap(
        &mut self,
        at: Pos,
        victim: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let level = self.state.current();
        let fixture = level.is_door(&self.content, at) || level.is_shut_chest(&self.content, at);
        // Feet that never spring a trap (Tiptoe, Hushfoot: `trapwise.rs`), and the weightless,
        // who press on nothing, before Light step's draws.
        let spared =
            fixture || self.has_trait(victim, Trait::Weightless) || self.treads_safely(at, victim);
        let climb = if spared || self.steps_lightly(at, victim) {
            0
        } else {
            // A creature knows nothing of traps; the player knows those they have found.
            let hidden = (self.state.current().traps.get(&at))
                .is_some_and(|t| victim != self.state.player || !t.known);
            let known = !hidden && self.state.current().traps.contains_key(&at);
            let sprung = self.sprung;
            let climb = self.spring_trap(at, victim, events);
            // The player walked onto a trap they knew of: it costs Intelligence marks.
            if known && self.sprung != sprung {
                self.stat_deed(crate::content::StatDeed::KnewBetter);
            }
            climb
        };
        self.warp_step(at, victim, events);
        climb
    }

    /// A hidden trap going off teaches Detect traps (`Use::Sprung`): always when it goes off
    /// under the player, half the time when it goes off under a creature they see.
    fn train_from_sprung(&mut self, hidden: bool, at: Pos, victim: ActorId) {
        if !hidden || !self.trains(Use::Sprung) {
            return;
        }
        let seen = victim != self.state.player && self.perception.sees_actors_at(at);
        if victim == self.state.player || (seen && self.state.training.chance(50)) {
            self.train(Use::Sprung);
        }
    }

    /// Whether the player, `victim`, steps onto the trap at `at` without setting it off (Light
    /// step): a pit never catches them; else a Dexterity
    /// check against the trap's difficulty (two draws of the gameplay stream, only with the
    /// talent and a trap there). Either way the trap stays, and is found.
    fn steps_lightly(&mut self, at: Pos, victim: ActorId) -> bool {
        if victim != self.state.player {
            return false;
        }
        let Some(kind) = self.state.current().traps.get(&at).map(|t| t.kind) else {
            return false;
        };
        let content = self.content.clone();
        let player = self.state.player();
        let talents = player.talent_mods(&content);
        if !talents.delving.sure_step && !talents.delving.pit_proof {
            return false;
        }
        let def = content.trap(kind);
        let pit = matches!(def.effect, TrapEffect::Pit { .. });
        let light = (talents.delving.pit_proof && pit)
            || (talents.delving.sure_step && {
                let dexterity = player.check_modifier(&content, Stat::Dexterity);
                check(
                    &mut draw!(self, "trap/sure_step/player"),
                    dexterity,
                    i32::from(def.difficulty),
                )
            });
        if light {
            self.know_trap(at);
            self.state.current_mut().trap_memory.insert(at, kind);
            let trap = self.content.trap_phrase(kind);
            self.say(Msg::new(msg::fixtures::STEP_LIGHTLY_OFF).role("trap", trap));
        }
        light
    }

    /// The trap on cell `at` of the current level goes off at actor `victim`, who stepped onto it
    /// (module docs); a trap set off from elsewhere (a trapped door, opened or kicked from the
    /// next cell) aims its missile or blades at the victim where it stands, its bolt (with no
    /// `dir` of its own) through them, and its blast at `at`. Pushes
    /// [`Event::TrapSprung`] and what came of it. Returns the energy the victim pays on top of its
    /// action: a pit's climb out, else 0. Nothing happens if no trap lies there. A trap the
    /// player rigged (`rig.rs`) deals its blows as the player's, so what it kills is their kill
    /// ([`World::trap_deals`]); one it springs on the player is a trap's harm all the same.
    pub(in crate::world) fn spring_trap(
        &mut self,
        at: Pos,
        victim: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let rigged = (self.state.current().traps.get(&at)).is_some_and(|t| t.rigged);
        let rigger = rigged.then_some(self.state.player);
        let before = std::mem::replace(&mut self.rigger, rigger);
        let climb = self.set_off(at, victim, events);
        self.rigger = before;
        climb
    }

    /// [`World::spring_trap`]'s work, with the rigger, if any, set aside in `self.rigger`.
    fn set_off(&mut self, at: Pos, victim: ActorId, events: &mut Vec<Event>) -> i64 {
        let content = self.content.clone();
        let level = self.state.current_mut();
        let Some(trap) = level.traps.get_mut(&at) else {
            return 0;
        };
        let (kind, dir, hidden) = (trap.kind, trap.dir, !trap.known);
        if let Some(charges) = &mut trap.charges {
            *charges = charges.saturating_sub(1);
            if *charges == 0 {
                level.traps.remove(&at);
            }
        }
        self.sprung += 1;
        self.train_from_sprung(hidden, at, victim);
        events.push(Event::TrapSprung {
            trap: kind,
            at,
            victim,
        });
        let def = content.trap(kind);
        self.sound_at(def.noise, at);
        // Its damage is its rung's at the level's danger (`TrapGrows`): the base without one.
        let danger = self.danger_at(at);
        match &def.effect_at(danger) {
            TrapEffect::Shot { object, attack } => {
                self.trap_shot(kind, at, victim, *object, Profile::bare(attack), events);
            }
            TrapEffect::Strike { attack } => {
                let profile = Profile::bare(attack);
                self.trap_strikes(kind, victim, (at, false), &profile, events);
            }
            TrapEffect::Burst(burst) => {
                self.cast_burst(Caster::Trap(kind), (at, at), burst, events);
            }
            TrapEffect::Bolt(bolt) => {
                // Set off from the next cell (a door's trap), it runs at whoever did.
                let from = self.state.actors.get(&victim).map(|a| a.pos);
                let toward = from.filter(|p| p.chebyshev(at) == 1);
                let dir = dir.or_else(|| toward.and_then(|p| Dir::toward(at, p)));
                self.trap_bolt(kind, at, dir, bolt, events);
            }
            TrapEffect::Pit { damage, kind: of } => {
                if !self.state.actors.contains_key(&victim) {
                    return 0;
                }
                let climb = self.climb_price(victim);
                let mut rng = draw!(self, "trap/pit/{}", self.state.actors.key(victim));
                // Dodging softens it (`world/skills/fall.rs`).
                let fall = Damage::new(self.broken_fall(victim, damage.roll(&mut rng, 0)), *of);
                let from = self.state.actors.get(&victim).map_or(at, |a| a.pos);
                self.trap_hurts(kind, victim, (from, false), fall, events);
                if victim == self.state.player {
                    self.train_stat(StatUse::Climb);
                    if self.trains(Use::Climb) {
                        self.train(Use::Climb);
                    }
                }
                return climb;
            }
            TrapEffect::Alarm => {}
            TrapEffect::Teleport => {
                self.teleport(victim, at, events);
            }
            TrapEffect::Polymorph => {
                if victim == self.state.player {
                    self.polymorph("trap");
                }
            }
        }
        0
    }

    /// What actor `victim`'s climb out of a pit costs on top of its step: an action's energy,
    /// halved and then skipped as Escape artist's [`SkillEffect::Climb`] says, for those trained in it.
    fn climb_price(&self, victim: ActorId) -> i64 {
        let climb = self.price_of(victim, ActionKind::Wait);
        let Some(actor) = self.state.actors.get(&victim) else {
            return climb;
        };
        if !actor
            .skills
            .trains_effect(&self.content, SkillEffect::Climb)
        {
            return climb;
        }
        match actor.skill_effect(&self.content, SkillEffect::Climb) {
            0 => climb,
            1 => climb / 2,
            _ => 0,
        }
    }

    /// Trap `trap` attacks `target` with `profile` from `source` (a cell, and whether a missile
    /// flew from it), rolled against its Defence and soaked by its Protection like any blow: the
    /// event and the blow ([`World::trap_deals`]).
    fn trap_strikes(
        &mut self,
        trap: TrapId,
        target: ActorId,
        source: (Pos, bool),
        profile: &Profile,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let to = self.state.actors.get(&target)?.pos;
        let struck = self.target_against(target, source.1);
        let mut rng = draw!(self, "trap/strike/{}", self.state.actors.key(target));
        let blow = combat::strike(profile, &struck, &mut rng);
        // Diamond soul's catch (`ascetic.rs`): a trap's missile too.
        let blow = self.caught_trap_shot(trap, target, source.1, blow, events);
        // A unique armour's Negate (`negate.rs`).
        let blow = self.negated(target, blow);
        events.push(Event::TrapStruck {
            trap,
            target,
            to,
            strike: blow.strike,
        });
        self.trap_deals(trap, target, source, blow, events);
        Some(blow)
    }

    /// Trap `trap` does `damage` to `target` from `source` with no roll to hit (a blast, a bolt,
    /// a fall), less what the target resists of its kind (nothing left
    /// of it is [`Strike::Resisted`]).
    pub(in crate::world) fn trap_hurts(
        &mut self,
        trap: TrapId,
        target: ActorId,
        source: (Pos, bool),
        damage: Damage,
        events: &mut Vec<Event>,
    ) {
        let Some(to) = self.state.actors.get(&target).map(|a| a.pos) else {
            return;
        };
        let taken = self.resisted(target, damage);
        let mut blow = Blow::plain(taken, damage.kind);
        if damage.amount > 0 && taken <= 0 {
            blow.strike = Strike::Resisted;
        }
        events.push(Event::TrapStruck {
            trap,
            target,
            to,
            strike: blow.strike,
        });
        self.trap_deals(trap, target, source, blow, events);
    }

    /// Trap `trap` deals `blow` to `target`, from `source`, the way every blow is dealt: a big
    /// hit's blood, the damage, which may kill (a trap's kill earns no one anything, but a rigged
    /// trap's is its rigger's, the player's, unless it is the rigger it kills), and if it lives the
    /// statuses its wound causes. The target's talents and what it wears scale the damage first
    /// (Trap sense: half; of Wariness: its percent less; together at most the `[harm]` `most_cut`
    /// of `data/traps.toml` off; rounded down, at least 1).
    fn trap_deals(
        &mut self,
        trap: TrapId,
        target: ActorId,
        source: (Pos, bool),
        mut blow: Blow,
        events: &mut Vec<Event>,
    ) {
        if blow.damage <= 0 {
            return;
        }
        // Trap sense's percent and what the target wears (of Wariness: less), together never
        // more than `most_cut` off: a trap always hurts.
        let most = self.content.trap_harm().most_cut;
        let percent = (self.state.actors.get(&target)).map_or(0, |a| {
            let worn = a.mods().get(Effect::TrapDamage);
            (a.talent_mods(&self.content).delving.trap_damage_percent - worn).max(-most)
        });
        if percent != 0 {
            let scaled = TalentMods::scaled(u64::try_from(blow.damage).unwrap_or(0), percent);
            blow.damage = i32::try_from(scaled).unwrap_or(i32::MAX).max(1);
        }
        self.spill(u32::from(trap.0), target, source, blow, 0);
        let by = self.rigger.filter(|&rigger| rigger != target);
        let harm = by.map_or(Harm::Trap(trap), Harm::Actor);
        if !self.hurt(target, blow.damage, harm, events) {
            self.wounded(target, &blow, by, events);
        }
    }

    /// A shot trap on `at` shoots `object` out of its slit at `victim` (module docs).
    fn trap_shot(
        &mut self,
        trap: TrapId,
        at: Pos,
        victim: ActorId,
        object: ObjectId,
        profile: Profile,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let target = self.state.actors.get(&victim).map_or(at, |a| a.pos);
        let slit = self.slit(at);
        let reach = slit.chebyshev(target).max(1) as usize + OVERSHOOT;
        let mut path = Vec::new();
        let mut struck_events = Vec::new();
        let mut struck = false;
        for cell in slit.ray(target).take(reach) {
            let level = self.state.current();
            // A frozen chunk of a world stops it as a wall does (§5.4).
            if level.is_opaque(&content, cell) || !level.in_focus(cell) {
                break;
            }
            path.push(cell);
            let someone = self.state.actor_at(&level.record.id, cell).map(|a| a.id);
            if let Some(someone) = someone {
                let source = (slit, true);
                let blow = self.trap_strikes(trap, someone, source, &profile, &mut struck_events);
                if blow.is_some_and(|b| b.strike.is_hit()) {
                    struck = true;
                    break;
                }
                // Caught (Diamond soul, `ascetic.rs`): it falls here.
                if std::mem::take(&mut self.caught) {
                    break;
                }
            }
        }
        let end = path.last().copied().unwrap_or(target);
        let breaks = content.object(object).breaks;
        let broke = struck
            && breaks > 0
            && draw!(self, "trap/shot_breaks/{}", self.state.actors.key(victim))
                .chance(u32::from(breaks));
        let fell = (!broke)
            .then(|| self.missile_ends(end, Stack::one(object)))
            .flatten();
        events.push(Event::Missile {
            object,
            from: Some(slit),
            path,
            end: if struck {
                MissileEnd::Struck
            } else {
                MissileEnd::Fell
            },
        });
        events.extend(struck_events);
        events.extend(fell);
    }

    /// Where a shot trap on `at` shoots from: the nearest opaque cell in the eight directions
    /// (outside the level counts), within [`VIEW_RADIUS`]; ties go to the direction a hash of the
    /// level and the cell picks first. With none, the cell that far in that direction. A chest's
    /// trap shoots out of the chest itself.
    fn slit(&self, at: Pos) -> Pos {
        let level = self.state.current();
        if level.is_shut_chest(&self.content, at) {
            return at;
        }
        let mut key = level.record.id.as_bytes().to_vec();
        key.extend_from_slice(&at.x.to_le_bytes());
        key.extend_from_slice(&at.y.to_le_bytes());
        let first = (fnv1a(&key) % 8) as usize;
        let mut best: Option<(i32, Pos)> = None;
        for k in 0..Dir::ALL.len() {
            let dir = Dir::ALL[(first + k) % Dir::ALL.len()];
            let mut p = at;
            for d in 1..=VIEW_RADIUS {
                p = p.step(dir);
                if level.is_opaque(&self.content, p) {
                    if best.is_none_or(|(nearest, _)| d < nearest) {
                        best = Some((d, p));
                    }
                    break;
                }
            }
        }
        let far = || {
            let (dx, dy) = Dir::ALL[first].delta();
            Pos::new(at.x + dx * VIEW_RADIUS, at.y + dy * VIEW_RADIUS)
        };
        best.map_or_else(far, |(_, p)| p)
    }

    /// The cells a bolt from `at` runs over in `dir`: the trap's cell, then on until a wall or
    /// `length` cells in all.
    pub(super) fn bolt_path(&self, at: Pos, dir: Dir, length: i32) -> Vec<Pos> {
        let level = self.state.current();
        let mut path = vec![at];
        let mut p = at;
        while path.len() < length.max(1) as usize {
            p = p.step(dir);
            // A frozen chunk of a world stops it as a wall does (§5.4).
            if level.is_opaque(&self.content, p) || !level.in_focus(p) {
                break;
            }
            path.push(p);
        }
        path
    }

    /// A bolt trap on `at` goes off along `dir`, or with none along the longest clear line from
    /// it (ties: the earlier direction, N first): the trap's own cell is struck too.
    fn trap_bolt(
        &mut self,
        trap: TrapId,
        at: Pos,
        dir: Option<Dir>,
        bolt: &Bolt,
        events: &mut Vec<Event>,
    ) {
        let length = bolt.length;
        let dir = dir.unwrap_or_else(|| {
            let mut best = (0, Dir::N);
            for d in Dir::ALL {
                let run = self.bolt_path(at, d, length).len();
                if run > best.0 {
                    best = (run, d);
                }
            }
            best.1
        });
        let path = self.bolt_path(at, dir, length);
        self.cast_bolt(Caster::Trap(trap), at, &path, bolt, events);
    }

    /// Moves `victim` from the teleport trap on `at` to a free cell of the level's margin
    /// (`world/turn/focus.rs`: the whole of a dense level) that one could walk to from where the
    /// level is entered ([`World::foot_reach`]; module docs). Every
    /// random landing but the blink's and a fall's comes here: a trap, a potion of blinking, a
    /// spell's or a lesson's mishap, an unstable room's warp, a rod. On a level where teleports
    /// fail (`no_teleport`, `seal.rs`) it is said and nothing moves: `false`.
    pub(in crate::world) fn teleport(
        &mut self,
        victim: ActorId,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> bool {
        if self.teleport_barred(victim) {
            return false;
        }
        let state = &self.state;
        let Some(from) = state.actors.get(&victim).map(|a| a.pos) else {
            return true;
        };
        let level = state.current();
        let near = state.in_focus(&level.record.id);
        let taken: BTreeSet<Pos> = (state.actors.of(&near)).map(|a| a.pos).collect();
        // Only where one could walk from the level's way in (`landing.rs`, #2644), within its
        // margin (`world/turn/focus.rs`).
        let reach = self.foot_reach(from);
        let free: Vec<Pos> = (level.margin().cells())
            .filter(|p| reach[*p] && self.lands_on(*p) && !taken.contains(p))
            .collect();
        if free.is_empty() {
            return true;
        }
        let mut key = state.seed.to_le_bytes().to_vec();
        key.extend_from_slice(level.record.id.as_bytes());
        key.extend_from_slice(&state.turn.to_le_bytes());
        key.extend_from_slice(&victim.0.to_le_bytes());
        key.extend_from_slice(&at.x.to_le_bytes());
        key.extend_from_slice(&at.y.to_le_bytes());
        let to = free[(fnv1a(&key) % free.len() as u64) as usize];
        self.teleport_to(victim, (from, to), events);
        true
    }

    /// Whether a teleport may land on cell `p` of the current level, someone standing there
    /// aside and how it lies aside ([`World::foot_reach`]): walkable, with no trap and no ice.
    /// A creature's blink (`blink.rs`) lands the same way, beside its target.
    pub(in crate::world) fn lands_on(&self, p: Pos) -> bool {
        let level = self.state.current();
        // Never on a frozen chunk of a world (`docs/design/continuous-world.md` §5.2).
        level.in_focus(p)
            && level.is_walkable(&self.content, p)
            && !level.traps.contains_key(&p)
            && level.ice_at(p).is_none()
    }

    /// Whether a teleport may land on cell `p` of the current level now: [`World::lands_on`],
    /// with no one there.
    pub(in crate::world) fn may_land(&self, p: Pos) -> bool {
        self.lands_on(p) && self.state.actor_at(&self.state.current_level, p).is_none()
    }

    /// Moves `victim` from one cell to another, at once: no step, no tread.
    pub(in crate::world) fn teleport_to(
        &mut self,
        victim: ActorId,
        (from, to): (Pos, Pos),
        events: &mut Vec<Event>,
    ) {
        // A rooted one is never moved (`rooted.rs`).
        if self.has_trait(victim, Trait::Rooted) {
            return;
        }
        // A creature goes on from where it lands (back to its post, if it had left one).
        self.move_actor(victim, to);
        events.push(Event::ActorMoved {
            actor: victim,
            from,
            to,
        });
    }

    /// Traps the player saw go off are known from now on: those they set off
    /// themselves, and those set off where they see (a creature they see stepping onto one).
    pub(in crate::world) fn learn_traps(&mut self, events: &[Event]) {
        let player = self.state.player;
        for event in events {
            if let Event::TrapSprung { at, victim, .. } = *event
                && (victim == player || self.perception.sees_actors_at(at))
            {
                self.know_trap(at);
            }
        }
    }

    /// The trap at `at` on the current level is known from now on: the player saw it go off
    /// ([`World::learn_traps`]) or found it. Returns its type, if a trap
    /// lies there.
    pub(in crate::world) fn know_trap(&mut self, at: Pos) -> Option<TrapId> {
        let trap = self.state.current_mut().traps.get_mut(&at)?;
        trap.known = true;
        Some(trap.kind)
    }
}
