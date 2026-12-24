//! Creature behavior: what a creature does with each action the
//! scheduler gives it. Deterministic, no randomness but its noticing check for each hostile its
//! sight reaches and it has not noticed (`notice.rs`, at the look); outplayable by design.
//!
//! Each action, in order:
//! 1. **Look**: the hostile actors it sees, by the player's rules of sight with its own eyes and
//!    radius (`sight.rs`), once it has noticed them (`notice.rs::looks_at`: a check for each
//!    hostile its sight reaches and it has not noticed, every look); the nearest is its target
//!    (ties: the lower actor id). An invisible actor it does not see at all, unless it is Seeing
//!    or eyeless (`unseen.rs`).
//! 2. **Fight**: a melee creature attacks a target next to it, else steps along a shortest path
//!    toward it; one that throws (a giant's boulders, `hurl.rs`) throws on the way whenever the
//!    target is in range with a clear line of fire; one that gazes (`gaze.rs`) looks it in the
//!    eye first whenever its gaze is ready and the target within its range. A ranged creature shoots when the target is
//!    within its range with a clear line of fire (no opaque cell and nobody in between), else
//!    steps toward the nearest cell that gives it one (failing that, toward the target). A
//!    caster casts the first spell of its list that goes from where it stands
//!    (`creature_cast.rs`), else closes to where one would the same way; one that can cast
//!    nothing at the target (out of mana, Silenced) shoots if it can, else fights in melee. A
//!    dragon breathes its element at the target whenever its breath is ready
//!    and the target stands in the cone's reach with a clear line (`breath.rs`), and fights in
//!    melee otherwise. Leaving its routine, it remembers where it was (its post).
//!    An unharmed lurker waits where it stands instead of stepping toward it (`lurk.rs`).
//!    A blinker whose way to it is blocked blinks to its side (`blink.rs`).
//!    On a turn it would idle (wait or patrol), a spider may spin a web beside it (`spin.rs`).
//! 3. **Search**: with no hostile in sight, it goes to where it last saw one.
//! 4. **Listen**: failing that, to the cell it placed the last noise on whose maker it did not
//!    see (its hearing check's guess, `world/turn/hearing.rs`; what it heard since it last acted,
//!    the newest first). Only creatures with enemies (a faction hostile to someone) go to look;
//!    wildlife does not care. A noise heard replaces where it last saw one (newest knowledge
//!    wins). Beside the heard cell it swings at it, someone there or empty air (which spends the
//!    cell); beside where it last saw one, it strikes at one it does not see there (`swing.rs`).
//! 5. **Return**: then back to its post (waiting beside it while someone stands on it), and
//!    carries on with its patrol route (or waits). A creature the player swapped places with
//!    (`talk.rs`) has its old cell as its post, so it steps back onto its route.
//!
//! Paths (`path.rs`) go over walkable cells, for an incorporeal creature solid ones too
//! (`incorporeal.rs`, at a step's extra cost), and, for creatures that open doors, closed doors (it
//! opens the door, then steps in); a locked door only for one carrying a key that fits it (it
//! unlocks the door as it opens it), else it is a wall to it. Other actors it sees
//! block: a path may lead through one only when the way around is much longer, and then the
//! creature waits behind it; an ally of the player's swaps places with one that makes way
//! (`talk.rs`). One it does not see is no obstacle; stepping into it is a bump
//! (`swing.rs`). A creature hostile to the player never steps into a sanctuary (a
//! special room its effect makes creatures shun): its paths go around
//! it, and it waits when the only way leads in. Melee attacks and shots are real (`fight.rs`,
//! `shoot.rs`: rolled against Defence, they hurt and kill; a shot spends an arrow, which flies
//! and comes down to lie where it fell); a ranged creature with nothing left to shoot fights in
//! melee. A caster's spells are cast (`creature_cast.rs`). Each is an [`Event::Attacked`], a noise, and, if the player perceives it, a
//! message. Steps and opened doors make noise too. Creatures neither flee nor change how they
//! fight when hurt; a frightened one (a status that `flees`: Hound's bay) runs from who frightened
//! it (`sign_picks.rs`).

use super::path::{Cost, Search};
use super::swing::unseen_by;
use super::unseen::invisible_to;
use crate::action::{AttackKind, Event};
use crate::content::{ActionKind, Combat, Content, SpellId, Stance, Trait};
use crate::fov::radius2;
use crate::geom::{Dir, Pos};
use crate::noise::Heard;
use crate::sight::{self, LineOfSight};
use crate::skills::Use;
use crate::world::combat::notice::{self, Look};
use crate::world::turn::stride::Coarse;
use crate::world::{Actor, ActorId, Mind, Patrol, World, WorldState};

/// Extra cost of a path through a cell another actor stands on, in steps: a creature walks a
/// detour of up to this many more steps around someone in its way, else waits behind them.
const CROWD: u32 = 4;
/// Extra cost of a closed door on a path: opening it takes an action.
pub(super) const DOOR: u32 = 1;
/// Extra cost of a locked door on top of [`DOOR`], for a creature with the key: unlocking it.
const UNLOCK: u32 = 1;
/// Extra cost of a wedged door on top of [`DOOR`]: kicking it in takes several actions.
pub(super) const WEDGE: u32 = 6;
/// Path searches look this many cells beyond the distance to their target...
pub(in crate::world) const SEARCH_MARGIN: i32 = 12;
/// ...and at most this far from the creature.
const SEARCH_LIMIT: i32 = 64;

/// What a creature does with one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Plan {
    Attack {
        target: ActorId,
        kind: AttackKind,
    },
    /// Call forth creatures of its side (`summon.rs`).
    Summon,
    /// Breathe its element at the cell a hostile stands on (`breath.rs`).
    Breathe(Pos),
    /// Look a hostile in the eye (`gaze.rs`).
    Gaze(ActorId),
    /// Blink to the side of the hostile on this cell, its path there blocked (`blink.rs`).
    Blink(Pos),
    /// Spin a web on this cell beside it (`spin.rs`).
    Spin(Pos),
    /// Swing at this cell beside it, where it heard someone and sees no one (`swing.rs`).
    Swing(Pos),
    /// Cast a spell of its list on someone (`creature_cast.rs`).
    Cast {
        spell: SpellId,
        on: ActorId,
    },
    Step(Dir),
    Patrol,
    Wait,
}

/// Where a path query leaves a creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Route {
    /// It is already where it wants to be.
    There,
    Step(Dir),
    /// The way is blocked by someone for now.
    Wait,
    /// No way there.
    Unreachable,
}

/// What a step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Stepped {
    /// Moved, for this energy price.
    Moved(i64),
    /// Opened the closed door in the way instead, for this energy price (priced before the door
    /// swings: a trap on it may kill the opener).
    Opened(i64),
    /// Unlocked the locked door in the way with its key, and opened it, for this energy price.
    Unlocked(i64),
    /// Bumped into one it does not see on the cell, for the step's price (`swing.rs`).
    Bumped(i64),
    Blocked,
}

/// The cell the newest noise of `heard` whose maker was not seen was placed on (the listener's
/// guess, `world/turn/hearing.rs`; [`Heard::seen`]).
pub(super) fn newest_unseen(heard: &[Heard]) -> Option<Pos> {
    heard.iter().rev().find(|h| !h.seen).map(|h| h.at)
}

impl World {
    /// One action of creature `id` on the current level, taken whenever the scheduler lets it act
    /// (phase 2; `schedule.rs` decides who acts when, and so how often). Returns the action's
    /// energy price, which with the creature's speed decides how soon it may act again: a step
    /// costs the step onto the destination ([`crate::world::LevelState::step_price`]), anything else its
    /// action's cost (an attack, opening a door, waiting; [`crate::content::Content::action_cost`],
    /// where a creature type may give its attacks their own) over the 6-second base.
    ///
    /// This is the one place a creature decides and does something; whatever the action lets
    /// the player perceive (events, noise) starts here too. What the creature heard since it
    /// last acted ([`crate::world::Actor::heard`]) is read here and spent.
    pub(in crate::world) fn creature_turn(&mut self, id: ActorId, events: &mut Vec<Event>) -> i64 {
        // A new action: its looks check afresh (`notice.rs`).
        self.missed_looks.clear();
        self.action.ahead.remove(&id);
        // A target dummy never acts (`dummy.rs`).
        if self.dummy(id).is_some() {
            return self.price_of(id, ActionKind::Wait);
        }
        // A zone where it stands does what it does first, awake or not (`zone.rs`); it may not
        // live to act.
        self.zone_turn_start(id, events);
        // So does a fire (`fire.rs`).
        if self.state.actors.contains_key(&id) {
            self.fire_turn_start(id, events);
        }
        if !self.state.actors.contains_key(&id) {
            return 0;
        }
        // One that walks after the player does nothing else (`pursuer.rs`).
        if self.has_trait(id, Trait::Pursuer) {
            return self.pursuer_turn(id, events);
        }
        // Asleep (a teeming den's sleeper, `den.rs`), it takes no turn.
        if let Some(price) = self.sleep_on(id) {
            return price;
        }
        // A visitor's time is up (`encounter_walk.rs`).
        self.moves_on(id);
        // Away from a resting player, it takes coarse turns (`stride.rs`).
        let slow = match self.coarse_turn(id, events) {
            Coarse::Strode(price) => return price,
            Coarse::Slow => true,
            Coarse::Usual => false,
        };
        let heard = (self.state.actors.get_mut(&id))
            .map(|a| std::mem::take(&mut a.heard))
            .unwrap_or_default();
        // Its innate statuses, then its aura (`aura.rs`).
        self.aura_turn(id, events);
        // The self-buff step (`unseen.rs`): it fades from sight when it may, then goes on.
        self.fades(id, events);
        // Frightened (Hound's bay, `sign_picks.rs`), it runs; held fast (Drowning grip,
        // `hold.rs`), it fights back or struggles instead of stepping.
        // Aware of the player wearing a Parley, it may hold its hand (`parley.rs`).
        self.parley_turn(id);
        let plan = self.decide(id, &heard);
        let plan = self.frightened(id, plan);
        let plan = self.struggle_first(id, plan, events);
        // In fire, it steps out of it (`fire.rs`).
        let plan = self.flee_fire(id, plan);
        // Rooted, it never moves (`rooted.rs`).
        let plan = self.rooted_plan(id, plan);
        // Idle, a spider may spin a web (`spin.rs`).
        let plan = self.spin_plan(id, plan);
        let price = match plan {
            Plan::Attack {
                target,
                kind: AttackKind::Ranged,
            } => self.creature_shoots(id, target, events),
            Plan::Attack {
                target,
                kind: AttackKind::Thrown,
            } => self.creature_hurls(id, target, events),
            // A vortex bursts where it would strike (`creature_burst.rs`).
            Plan::Attack {
                kind: AttackKind::Melee,
                ..
            } if self.bursts_on_touch(id) => self.creature_bursts(id, events),
            Plan::Attack { target, .. } => self.creature_strikes(id, target, events),
            Plan::Summon => self.creature_summons(id, events),
            Plan::Breathe(at) => self.creature_breathes(id, at, events),
            Plan::Gaze(target) => self.creature_gazes(id, target, events),
            Plan::Blink(at) => self.creature_blinks(id, at, events),
            Plan::Spin(at) => self.creature_spins(id, at, events),
            Plan::Swing(_) => self.swings_at_air(id),
            Plan::Cast { spell, on } => self.creature_casts(id, (spell, on), events),
            Plan::Step(dir) => self.step_or_wait(id, dir, events).1,
            Plan::Patrol => self.patrol(id, events),
            Plan::Wait => self.price_of(id, ActionKind::Wait),
        };
        // Waiting, it is still: harder to notice until it acts again (`notice.rs`).
        self.set_waited(id, plan == Plan::Wait);
        // Going about its routine, it may mutter to itself (`talk.rs`), or cry (`aura.rs`).
        self.mutter(id);
        self.cry(id, plan);
        if slow {
            self.pays_ahead(id, price)
        } else {
            price
        }
    }

    /// Creature `id`'s melee attack on `target`; returns its price.
    pub(super) fn creature_strikes(
        &mut self,
        id: ActorId,
        target: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let kind = AttackKind::Melee;
        let skills = self.skills_of(id, kind, None);
        let with = self.state.actors[&id].blow_item(&self.content);
        let price = self.attack_price(id, kind.action(), with, skills);
        self.attack(id, target, events);
        price
    }

    /// Creature `id` steps in `dir` ([`World::creature_steps`]); returns what it did and its
    /// price: the step, opening the door in the way, or waiting when blocked.
    pub(in crate::world) fn step_or_wait(
        &mut self,
        id: ActorId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> (Stepped, i64) {
        let stepped = self.creature_steps(id, dir, events);
        let price = match stepped {
            Stepped::Moved(price)
            | Stepped::Opened(price)
            | Stepped::Unlocked(price)
            | Stepped::Bumped(price) => price,
            // Struck down by a free blow as it turned to go, it is gone: nothing to price.
            Stepped::Blocked if !self.state.actors.contains_key(&id) => 0,
            Stepped::Blocked => self.price_of(id, ActionKind::Wait),
        };
        (stepped, price)
    }

    /// Steps 1 to 5 of the module docs: what creature `id`, having `heard` what it heard since it
    /// last acted, does now. Updates its mind.
    fn decide(&mut self, id: ActorId, heard: &[Heard]) -> Plan {
        // An ally has a mind of its own (`ally.rs`): its master's enemies, then its order.
        if self.state.actors[&id].rare().ally.is_some() {
            return self.ally_decides(id);
        }
        let seen = self.look_for_hostile(id);
        let mut mind = self.state.actors[&id].mind;
        let pos = self.state.actors[&id].pos;
        let plan = match seen {
            Some((target, at)) => {
                mind.last_seen = Some(at);
                mind.noise = None;
                mind.post.get_or_insert(pos);
                // A lurker waits for it where it stands (`lurk.rs`).
                self.lurker_waits(id, self.fight(id, target, at))
            }
            None => {
                // Newest knowledge wins (`swing.rs`): what it hears now replaces where it last
                // saw someone. One that hunts goes to the player as to a noise (`unseen.rs`).
                let at = self.noise_to_look_into(id, heard);
                if at.is_some() {
                    mind.last_seen = None;
                }
                if let Some(at) = at.or_else(|| self.hunted(id)) {
                    mind.noise = Some(at);
                    mind.post.get_or_insert(pos);
                }
                self.search_or_return(id, &mut mind)
            }
        };
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.mind = mind;
        }
        plan
    }

    /// Step 4: where creature `id` goes to look into what it heard ([`newest_unseen`]), if it
    /// has enemies at all.
    fn noise_to_look_into(&self, id: ActorId, heard: &[Heard]) -> Option<Pos> {
        let faction = self.state.actors[&id].faction(&self.content)?;
        let has_enemies = self.content.factions().has_enemies(faction);
        newest_unseen(heard).filter(|_| has_enemies)
    }

    /// Creature `id` looks ([`World::look_for`]) for the nearest hostile actor (ties: the lower
    /// id), and where it stands. Sight is computed only if a hostile is within the creature's
    /// sight radius, nearest first, and only as far as the first one it sees: line of sight only
    /// out to its distance.
    pub(in crate::world) fn look_for_hostile(&mut self, id: ActorId) -> Option<(ActorId, Pos)> {
        self.look_for(id, &notice::hostile)
    }

    /// Creature `id` looks for the nearest actor that `wanted` (of the state, the content, the
    /// creature, and the other) says it is after (ties: the lower id), and where it stands; a
    /// disguised mimic never. Sight as [`World::look_for_hostile`] computes it. Its look:
    /// it forgets what has lapsed, then makes its noticing check for each of them its sight
    /// reaches and it has not noticed, nearest first (`notice.rs`), the nearest seen its answer.
    /// Each look the player stays unnoticed by marks Stealth's `sneak` use.
    pub(in crate::world) fn look_for(
        &mut self,
        id: ActorId,
        wanted: &dyn Fn(&WorldState, &Content, &Actor, &Actor) -> bool,
    ) -> Option<(ActorId, Pos)> {
        let World {
            state,
            content,
            lights,
            missed_looks,
            ..
        } = self;
        notice::forget(state, content, id);
        let me = &state.actors[&id];
        let def = content.creature(me.creature);
        let radius = sight::sight_radius(state, content, def.sight);
        let reach2 = radius2(radius);
        let from = me.pos;
        // Only those in focus are anyone to it (`LevelState::focus_bound`).
        let focus = state
            .levels
            .get(me.level.as_str())
            .and_then(|l| l.focus_bound());
        let near = state.actors.in_focus(&me.level, focus);
        let mut hostiles: Vec<(i32, ActorId, Pos)> = (state.actors.of(&near))
            .filter(|a| a.id != id && a.pos.dist2(me.pos) <= reach2)
            // A disguised mimic is a chest to every eye (`mimic.rs`).
            .filter(|a| !a.effects.hides(content))
            // An invisible one is no one to its eyes (`unseen.rs`).
            .filter(|a| !invisible_to(me, a))
            .filter(|a| wanted(state, content, me, a))
            .map(|a| (a.pos.dist2(me.pos), a.id, a.pos))
            .collect();
        if hostiles.is_empty() {
            return None;
        }
        hostiles.sort_unstable();
        let eye = me.eyes(content, &content.vision_profiles()[def.vision]);
        let mut los: Option<LineOfSight> = None;
        let (mut nearest, mut missed) = (None, false);
        for (d2, other, p) in hostiles {
            // Missed already in this action (a second look of an ally's): no second check.
            if missed_looks.contains(&(id, other)) {
                continue;
            }
            let reach = LineOfSight::radius_for(d2).min(radius);
            let los = match los.take() {
                Some(l) if l.radius() >= reach => los.insert(l),
                _ => {
                    let level = state.current();
                    let stops = level.sight_stops(content, from, state.time);
                    los.insert(LineOfSight::compute(from, reach, stops))
                }
            };
            match notice::looks_at(state, content, lights, los, &eye, id, other, p) {
                Look::Seen => {
                    nearest.get_or_insert((other, p));
                }
                Look::Missed => {
                    missed_looks.push((id, other));
                    missed |= other == state.player;
                }
                Look::Unseen => {}
            }
        }
        if missed && self.trains(Use::Sneak) {
            self.train(Use::Sneak);
        }
        nearest
    }

    /// Step 2: attack the target at `at`, or get where the creature can. A ranged creature
    /// with nothing to shoot (no missile weapon ready, or no ammunition for it left) fights in
    /// melee; it shoots no farther than its missile weapon does.
    pub(in crate::world) fn fight(&self, id: ActorId, target: ActorId, at: Pos) -> Plan {
        let me = &self.state.actors[&id];
        let def = self.content.creature(me.creature);
        let attack = |kind| Plan::Attack { target, kind };
        // A summoner (`summon.rs`) summons whenever it may.
        if self.summons_at(id, at) {
            return Plan::Summon;
        }
        // A gazer (`gaze.rs`) looks it in the eye whenever it may.
        if self.gazes_at(id, target, at) {
            return Plan::Gaze(target);
        }
        // A creature that throws (`hurl.rs`) throws whenever it can from where it stands.
        if self.hurls_at(id, target, at) {
            return attack(AttackKind::Thrown);
        }
        // A dragon (`breath.rs`) breathes whenever it may; else it fights in melee below.
        if self.breathes_at(id, target, at) {
            return Plan::Breathe(at);
        }
        // A thief beside the player with its theft ready (`snatch.rs`) strikes to steal.
        if self.snatches_at(id, target) {
            return attack(AttackKind::Melee);
        }
        // A caster (`creature_cast.rs`) casts whatever of its list goes from where it stands.
        if let Some((spell, on)) = self.creature_spell(id, target, at) {
            return Plan::Cast { spell, on };
        }
        let close_in = || match self.route_to_shore(id, at, 1) {
            Route::Step(dir) => Plan::Step(dir),
            // A blinker (`blink.rs`) blinks past what blocks its way.
            Route::Wait | Route::Unreachable if self.blinks_at(id, at) => Plan::Blink(at),
            Route::There | Route::Wait | Route::Unreachable => Plan::Wait,
        };
        let melee = || {
            if me.pos.chebyshev(at) <= 1 {
                attack(AttackKind::Melee)
            } else {
                close_in()
            }
        };
        let shoots = (me.launcher(&self.content))
            .filter(|_| me.ammunition_item(&self.content).is_some())
            .and_then(|(launcher, _)| self.content.object(launcher).range);
        // A caster closes to where its spells reach; one that can cast nothing at the target
        // (out of mana, Silenced) shoots if it can, else fights in melee.
        let spells = (def.combat == Combat::Caster)
            .then(|| self.spell_reach_at(id, target))
            .flatten();
        let (kind, range) = match (spells, def.combat, shoots) {
            (Some(reach), _, _) => (AttackKind::Spell, reach),
            (None, Combat::Ranged | Combat::Caster, Some(reach)) => {
                (AttackKind::Ranged, def.range.min(reach))
            }
            _ => return melee(),
        };
        let reach2 = radius2(range);
        let can_hit = |q: Pos| q.dist2(at) <= reach2 && self.clear_shot(q, at, id, target);
        match self.route(id, at, range, can_hit) {
            // In reach, yet no spell of its list goes from here (a friend in the way of its
            // area): it fights rather than stand idle.
            Route::There if kind == AttackKind::Spell => melee(),
            Route::There => attack(kind),
            Route::Step(dir) => Plan::Step(dir),
            Route::Wait => Plan::Wait,
            Route::Unreachable => close_in(),
        }
    }

    /// Steps 3 to 5: with no hostile in sight, go to where one was last seen, then to where a
    /// noise was heard, then back to the post, then carry on.
    fn search_or_return(&self, id: ActorId, mind: &mut Mind) -> Plan {
        for (spot, heard) in [(&mut mind.last_seen, false), (&mut mind.noise, true)] {
            let Some(at) = *spot else { continue };
            match self.go_look(id, at, heard) {
                // A swing at empty air spends the square (`swing.rs`).
                Some(plan @ Plan::Swing(_)) => {
                    *spot = None;
                    return plan;
                }
                Some(plan) => return plan,
                None => *spot = None,
            }
        }
        if let Some(post) = mind.post {
            // Someone on it (the player who swapped places with it, perhaps): it waits beside
            // it until they are gone.
            let level = &self.state.current_level;
            let taken = (self.state.actor_at(level, post)).is_some_and(|a| a.id != id);
            let reach = i32::from(taken);
            match self.route(id, post, reach, |q| q.chebyshev(post) <= reach) {
                Route::Step(dir) => return Plan::Step(dir),
                Route::Wait => return Plan::Wait,
                Route::There if taken => return Plan::Wait,
                Route::There | Route::Unreachable => mind.post = None,
            }
        }
        // Back to its routine, the fight is over: a roar may frighten it again (`roar.rs`).
        mind.heard_roar = false;
        Plan::Patrol
    }

    /// The way to cell `spot`, `heard` there or last seen there, to look there; `None` once
    /// there, or if it cannot get there. Beside it, it swings at it (`swing.rs`): at one it does
    /// not see there, and at a heard cell even if no one is there. A heard cell, someone on the
    /// spot (perhaps the one it lost in the dark), or one no one can stand on (a door shut or
    /// kicked at): next to it will do.
    fn go_look(&self, id: ActorId, spot: Pos, heard: bool) -> Option<Plan> {
        if let Some(swing) = self.swing_at(id, spot, heard) {
            return Some(swing);
        }
        let taken = self.state.actor_at(&self.state.current_level, spot);
        let solid = (self.state.current().terrain.get(spot))
            .is_none_or(|t| !self.open_to(id, self.content.terrain(*t)));
        let reach = i32::from(heard || solid || taken.is_some_and(|a| a.id != id));
        match self.route(id, spot, reach, |q| q.chebyshev(spot) <= reach) {
            Route::Step(dir) => Some(Plan::Step(dir)),
            Route::Wait => Some(Plan::Wait),
            Route::There | Route::Unreachable => None,
        }
    }

    /// Whether a shot from `from` at `target` on `to` would fly clear: no opaque cell and no
    /// actor (but the shooter `shooter` itself, who would have moved) on the line between.
    pub(in crate::world) fn clear_shot(
        &self,
        from: Pos,
        to: Pos,
        shooter: ActorId,
        target: ActorId,
    ) -> bool {
        let level = self.state.current();
        let line: Vec<Pos> = from.line_between(to).collect();
        if line.iter().any(|&p| level.is_opaque(&self.content, p)) {
            return false;
        }
        let near = (self.state).in_focus_near(level.id(), from, from.chebyshev(to));
        !(self.state.actors.of_near(&near))
            .any(|a| a.id != shooter && a.id != target && line.contains(&a.pos))
    }

    /// How creature `id` gets to a cell `goal` accepts, all of which lie within `reach` of
    /// `target`: a shortest path over walkable cells (and closed doors, if it opens them) that
    /// no one else it sees stands on: one it does not see is no obstacle (`swing.rs`).
    pub(in crate::world) fn route(
        &self,
        id: ActorId,
        target: Pos,
        reach: i32,
        goal: impl Fn(Pos) -> bool,
    ) -> Route {
        let level = self.state.current();
        let me = &self.state.actors[&id];
        let opens_doors = me.is(Trait::OpensDoors);
        // An incorporeal creature goes through solid terrain too (`incorporeal.rs`).
        let phases = me.is(Trait::Incorporeal);
        let phaseable = |p: Pos| phases && level.phaseable(&self.content, p);
        // Sorted once, searched for every cell the path search expands.
        let near = (self.state.actors).in_focus(level.id(), level.focus_bound());
        let mut others: Vec<Pos> = (self.state.actors.of(&near))
            .filter(|a| a.id != id && !unseen_by(&self.state, &self.content, me, a))
            .map(|a| a.pos)
            .collect();
        others.sort_unstable();
        let occupied = |p: Pos| others.binary_search(&p).is_ok();
        if goal(me.pos) {
            return Route::There;
        }
        let shuns = self.shuns(id);
        // Fire costs a detour, unless it cannot hurt it (`fire.rs`).
        let fire = if !level.burning.is_empty() && !self.fireproof(id) {
            self.content.fire().avoid
        } else {
            0
        };
        // One that swims, or is afloat, goes through deep water as over ground (`swim.rs`).
        let open = self.opens_to(id);
        let cost = |p: Pos| {
            let Some(def) = level.terrain.get(p).map(|t| self.content.terrain(*t)) else {
                return Cost::Impassable;
            };
            if shuns(p) {
                return Cost::Impassable;
            }
            let enter = if open(def) {
                1
            } else if phaseable(p) {
                1 + super::incorporeal::WALL
            } else if opens_doors && def.is_closed_door() {
                match level.locks.get(&p) {
                    None if level.wedged.contains_key(&p) => 1 + DOOR + WEDGE,
                    None => 1 + DOOR,
                    Some(lock) if me.key_for(&self.content, lock).is_some() => 1 + DOOR + UNLOCK,
                    Some(_) => return Cost::Impassable,
                }
            } else {
                return Cost::Impassable;
            };
            let enter = if fire > 0 && level.is_burning(p) {
                enter + fire
            } else {
                enter
            };
            Cost::Steps(if occupied(p) { enter + CROWD } else { enter })
        };
        let search = Search {
            from: me.pos,
            target,
            reach,
            bound: (me.pos.chebyshev(target) + SEARCH_MARGIN).min(SEARCH_LIMIT),
        };
        let free_goal = |p: Pos| {
            let def = level.terrain.get(p).map(|t| self.content.terrain(*t));
            goal(p) && !occupied(p) && (def.is_some_and(&open) || phaseable(p))
        };
        match search.first_step(cost, free_goal) {
            Some(dir) => {
                let next = me.pos.step(dir);
                match occupied(next) && self.makes_way_for(id, next).is_none() {
                    true => Route::Wait,
                    false => Route::Step(dir),
                }
            }
            None => Route::Unreachable,
        }
    }

    /// Which cells creature `id` keeps out of on the current level: a creature hostile to the
    /// player does not step into a special room whose effect it shuns (a sanctuary) from outside
    /// it; one already inside may move about in it, and leave. A pursuer shuns nothing; a
    /// shopkeeper keeps out of every place but its own (its town's chunk on the walk).
    pub(in crate::world) fn shuns(&self, id: ActorId) -> impl Fn(Pos) -> bool + '_ {
        let level = self.state.current();
        let hostile = self.stance(id, self.state.player) == Stance::Hostile
            && !self.has_trait(id, Trait::Pursuer);
        let me = self.state.actors.get(&id);
        let inside = me.and_then(|me| level.room_at(me.pos));
        let home = (me.filter(|me| me.is(Trait::Shopkeeper))).map(|me| level.record_at(me.pos).id);
        move |p: Pos| {
            home.is_some_and(|home| level.record_at(p).id != home)
                || hostile
                    && level.room_at(p).is_some_and(|room| {
                        inside != Some(room) && self.content.room_effect(room.effect).shunned
                    })
        }
    }

    /// Creature `id` steps in `dir`: onto a walkable cell no one stands on (or swapping places
    /// with one who makes way for it, [`World::makes_way_for`]), or, for a creature
    /// that opens doors, opening a closed door there (unlocking it first if it is locked and the
    /// creature carries a key that fits; else it is blocked), which sets off a trap on the door
    /// ([`World::swing_open`]). Either makes noise. An overloaded
    /// creature opens doors but does not step. A creature hostile to the player does not step
    /// (or open a door) into a sanctuary ([`World::shuns`]): it waits.
    pub(in crate::world) fn creature_steps(
        &mut self,
        id: ActorId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Stepped {
        let level = self.state.current();
        let actor = &self.state.actors[&id];
        let (from, to) = (actor.pos, actor.pos.step(dir));
        let Some(def) = level.terrain.get(to).map(|t| self.content.terrain(*t)) else {
            return Stepped::Blocked;
        };
        // Held fast, it cannot step at all (a status that `blocks` steps; `lucky.rs`).
        let held = actor.effects.blocking(&self.content, ActionKind::Step);
        if self.shuns(id)(to) || held.is_some() {
            return Stepped::Blocked;
        }
        // An incorporeal creature slips through solid terrain, a closed door too, left shut.
        let through = actor.is(Trait::Incorporeal) && level.phaseable(&self.content, to);
        if !through && def.is_closed_door() && actor.is(Trait::OpensDoors) {
            let open = self.price_of(id, ActionKind::OpenDoor);
            // A wedged door it cannot open: it kicks at it (`wedge.rs`), and so does a pursuer
            // at a locked one.
            let openable = level
                .locks
                .get(&to)
                .is_none_or(|lock| actor.key_for(&self.content, lock).is_some());
            let kicks = match openable {
                true => level.wedged.contains_key(&to),
                false => actor.is(Trait::Pursuer),
            };
            if kicks {
                let price = self.creature_kicks_wedge(id, to, events);
                return Stepped::Opened(price);
            }
            let stepped = match level.locks.get(&to) {
                None => Stepped::Opened(open),
                Some(lock) if actor.key_for(&self.content, lock).is_some() => {
                    Stepped::Unlocked(self.price_of(id, ActionKind::Unlock) + open)
                }
                Some(_) => return Stepped::Blocked,
            };
            self.state.current_mut().locks.remove(&to);
            self.swing_open(id, to, events);
            return stepped;
        }
        // An overloaded creature cannot move: it waits.
        let overloaded = !self.load_of(id).penalty().can_move();
        if !(self.open_to(id, def) || through) || overloaded {
            return Stepped::Blocked;
        }
        let mut swap = None;
        if self.state.actor_at(level.id(), to).is_some() {
            // One it does not see there, it bumps into (`swing.rs`).
            if let Some(price) = self.bump_into(id, to) {
                return Stepped::Bumped(price);
            }
            swap = self.makes_way_for(id, to);
            if swap.is_none() {
                return Stepped::Blocked;
            }
        }
        let fleeing = self.flees(id, to);
        // Stepping away from beside a hostile opportunist, it is struck as it turns to go
        // (`free_blow.rs`); struck down, it never steps.
        if !self.step_away(id, to, events) {
            return Stepped::Blocked;
        }
        // Ice there may give way under it.
        let footing = self.tread(id, from, to);
        let price = self.step_price_at(id, to, fleeing) + self.tread_price(id, footing);
        self.move_actor(id, to);
        events.push(Event::ActorMoved {
            actor: id,
            from,
            to,
        });
        self.after_tread(id, (from, to), footing, events);
        self.make_step_noise(id, to, fleeing);
        if let Some(other) = swap {
            self.swap_places(other, to, from, None, events);
        }
        // It knows nothing of traps: one there goes off; a pit costs it its next action.
        let climb = self.step_onto_trap(to, id, events);
        // Stepping up beside a hostile gatekeeper, it is struck as it comes (`free_blow.rs`).
        self.step_up(id, from, events);
        Stepped::Moved(price + climb)
    }

    /// The routine: the next step of the creature's patrol route; it waits when blocked (or
    /// opens a closed door in the way, if it can) and when it has no route. Returns the price.
    fn patrol(&mut self, id: ActorId, events: &mut Vec<Event>) -> i64 {
        let Some(dir) = (self.state.actors[&id].patrol.as_ref()).map(Patrol::next) else {
            return self.price_of(id, ActionKind::Wait);
        };
        let (stepped, price) = self.step_or_wait(id, dir, events);
        if let Stepped::Moved(_) = stepped
            && let Some(patrol) = (self.state.actors.get_mut(&id)).and_then(|a| a.patrol.as_mut())
        {
            patrol.advance(1);
        }
        price
    }
}
