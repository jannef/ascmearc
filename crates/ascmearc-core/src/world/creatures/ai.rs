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
//! 4. **Listen**: failing that, to where it last heard a noise whose source it could not see
//!    ([`crate::noise`]; what it heard since it last acted, the newest first). Only creatures
//!    with enemies (a faction hostile to someone) go to look; wildlife does not care. A noise
//!    from the cell of one it does not see for its being invisible is one to look into, and
//!    beside that cell (or the one it last saw it on) it strikes at it (`unseen.rs`).
//! 5. **Return**: then back to its post (waiting beside it while someone stands on it), and
//!    carries on with its patrol route (or waits). A creature the player swapped places with
//!    (`talk.rs`) has its old cell as its post, so it steps back onto its route.
//!
//! Paths (`path.rs`) go over walkable cells, for an incorporeal creature solid ones too
//! (`incorporeal.rs`, at a step's extra cost), and, for creatures that open doors, closed doors (it
//! opens the door, then steps in); a locked door only for one carrying a key that fits it (it
//! unlocks the door as it opens it), else it is a wall to it. Other actors
//! block: a path may lead through one only when the way around is much longer, and then the
//! creature waits behind it. A creature hostile to the player never steps into a sanctuary (a
//! special room its effect makes creatures shun): its paths go around
//! it, and it waits when the only way leads in. Melee attacks and shots are real (`fight.rs`,
//! `shoot.rs`: rolled against Defence, they hurt and kill; a shot spends an arrow, which flies
//! and comes down to lie where it fell); a ranged creature with nothing left to shoot fights in
//! melee. A caster's spells are cast (`creature_cast.rs`). Each is an [`Event::Attacked`], a noise, and, if the player perceives it, a
//! message. Steps and opened doors make noise too. Creatures neither flee nor change how they
//! fight when hurt; a frightened one (a status that `flees`: Hound's bay) runs from who frightened
//! it (`sign_picks.rs`).

use super::path::{Cost, Search};
use super::unseen::invisible_to;
use crate::action::{AttackKind, Event};
use crate::content::{ActionKind, Combat, Content, SpellId, Stance};
use crate::fov::radius2;
use crate::geom::{Dir, Pos};
use crate::noise::Heard;
use crate::sight::{self, LineOfSight};
use crate::skills::Use;
use crate::world::combat::notice::{self, Look};
use crate::world::turn::stride::Coarse;
use crate::world::{Actor, ActorId, Mind, World, WorldState};

/// Extra cost of a path through a cell another actor stands on, in steps: a creature walks a
/// detour of up to this many more steps around someone in its way, else waits behind them.
const CROWD: u32 = 4;
/// Extra cost of a closed door on a path: opening it takes an action.
const DOOR: u32 = 1;
/// Extra cost of a locked door on top of [`DOOR`], for a creature with the key: unlocking it.
const UNLOCK: u32 = 1;
/// Extra cost of a wedged door on top of [`DOOR`]: kicking it in takes several actions.
const WEDGE: u32 = 6;
/// Path searches look this many cells beyond the distance to their target...
const SEARCH_MARGIN: i32 = 12;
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
    Blocked,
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
        // Asleep (a teeming den's sleeper, `den.rs`), it takes no turn.
        if let Some(price) = self.slumbers(id) {
            return price;
        }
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
        let plan = self.held_back(id, plan, events);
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
            Plan::Attack { target, kind } => {
                let skills = self.skills_of(id, kind, None);
                let with = self.state.actors[&id].blow_item(&self.content);
                let with = with.filter(|_| kind == AttackKind::Melee);
                let price = self.attack_price(id, kind.action(), with, skills);
                self.attack(id, target, kind, events);
                price
            }
            Plan::Summon => self.creature_summons(id, events),
            Plan::Breathe(at) => self.creature_breathes(id, at, events),
            Plan::Gaze(target) => self.creature_gazes(id, target, events),
            Plan::Blink(at) => self.creature_blinks(id, at, events),
            Plan::Spin(at) => self.creature_spins(id, at, events),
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
            price.saturating_mul(i64::from(crate::world::turn::stride::STRIDE))
        } else {
            price
        }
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
            Stepped::Moved(price) | Stepped::Opened(price) | Stepped::Unlocked(price) => price,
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
        if self.state.actors[&id].ally.is_some() {
            return self.ally_plan(id);
        }
        let seen = self.nearest_hostile_in_sight(id);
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
                // One that hunts goes to the player as to a noise (`unseen.rs`).
                let at = self.noise_to_look_into(id, heard);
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

    /// Step 4: where creature `id` goes to look into what it heard: the newest noise whose source
    /// it does not see (by the rules of sight), if it has enemies at all. Line of sight is
    /// computed lazily, as [`World::nearest_in_sight`] does: only out to the noise being checked,
    /// widened only when a farther one must be, and not at all for a noise beyond its sight or
    /// from where one it does not see stands.
    pub(super) fn noise_to_look_into(&mut self, id: ActorId, heard: &[Heard]) -> Option<Pos> {
        let World {
            state,
            content,
            lights,
            ..
        } = self;
        let me = &state.actors[&id];
        let def = content.creature(me.creature);
        let has_enemies = me
            .faction(content)
            .is_some_and(|f| content.factions().has_enemies(f));
        if heard.is_empty() || !has_enemies {
            return None;
        }
        let radius = sight::sight_radius(state, content, def.sight).max(0);
        let reach2 = radius2(radius);
        let from = me.pos;
        let eye = me.eyes(content, &content.vision_profiles()[def.vision]);
        // A noise from where one it does not see stands is one to look into: an invisible one
        // (`unseen.rs`), or a hostile it has not noticed (`notice.rs`).
        let unseen: Vec<Pos> = (state.actors.on_level(&me.level))
            .filter(|a| a.id != id)
            .filter(|a| invisible_to(content, me, a) || !notice::knows(state, content, me, a))
            .map(|a| a.pos)
            .collect();
        let mut los: Option<LineOfSight> = None;
        for at in heard.iter().rev().map(|h| h.at) {
            if unseen.contains(&at) {
                return Some(at);
            }
            let d2 = at.dist2(from);
            // Beyond its sight radius no line of sight reaches: it does not see the cell.
            if d2 > reach2 {
                return Some(at);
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
            if !sight::sees(state, content, lights, los, &eye, at) {
                return Some(at);
            }
        }
        None
    }

    /// The nearest hostile actor creature `id` sees (ties: the lower id), and where it stands.
    /// Sight is computed only if a hostile is within the creature's sight radius, nearest first,
    /// and only as far as the first one it sees: line of sight only out to its distance.
    pub(in crate::world) fn nearest_hostile_in_sight(
        &mut self,
        id: ActorId,
    ) -> Option<(ActorId, Pos)> {
        self.nearest_in_sight(id, &notice::hostile)
    }

    /// The nearest actor creature `id` sees that `wanted` (of the state, the content, the
    /// creature, and the other) says it is after (ties: the lower id), and where it stands; a
    /// disguised mimic never. Sight as [`World::nearest_hostile_in_sight`] computes it. Its look:
    /// it forgets what has lapsed, then makes its noticing check for each of them its sight
    /// reaches and it has not noticed, nearest first (`notice.rs`), the nearest seen its answer.
    /// Each look the player stays unnoticed by marks Stealth's `sneak` use.
    pub(in crate::world) fn nearest_in_sight(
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
        let mut hostiles: Vec<(i32, ActorId, Pos)> = (state.actors.on_level(&me.level))
            .filter(|a| a.id != id && a.pos.dist2(me.pos) <= reach2)
            // A disguised mimic is a chest to every eye (`mimic.rs`).
            .filter(|a| !a.effects.hides(content))
            // An invisible one is no one to its eyes (`unseen.rs`).
            .filter(|a| !invisible_to(content, me, a))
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
        // (out of mana, Silenced, in a silent vault) shoots if it can, else fights in melee.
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
        for spot in [&mut mind.last_seen, &mut mind.noise] {
            let Some(at) = *spot else { continue };
            match self.go_look(id, at) {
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

    /// The way to cell `spot`, to look there; `None` once there, or if it cannot get there.
    /// A hostile it does not see for its being invisible on the spot, beside it, it strikes at.
    /// When someone it cannot see stands on the spot (perhaps the one it lost in the dark), or
    /// no one can stand there (a door shut or kicked at), next to it will do.
    fn go_look(&self, id: ActorId, spot: Pos) -> Option<Plan> {
        // One it does not see for its being invisible, it strikes at (`unseen.rs`).
        if let Some(strike) = self.strike_at_heard(id, spot) {
            return Some(strike);
        }
        let taken = self.state.actor_at(&self.state.current_level, spot);
        let solid = (self.state.current().terrain.get(spot))
            .is_none_or(|t| !self.open_to(id, self.content.terrain(*t)));
        let reach = i32::from(solid || taken.is_some_and(|a| a.id != id));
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
        let occupied = |p: Pos| {
            (self.state.actors.on_level(&level.id))
                .any(|a| a.pos == p && a.id != shooter && a.id != target)
        };
        from.line_between(to)
            .all(|p| !level.is_opaque(&self.content, p) && !occupied(p))
    }

    /// How creature `id` gets to a cell `goal` accepts, all of which lie within `reach` of
    /// `target`: a shortest path over walkable cells (and closed doors, if it opens them) that
    /// no one else stands on.
    pub(in crate::world) fn route(
        &self,
        id: ActorId,
        target: Pos,
        reach: i32,
        goal: impl Fn(Pos) -> bool,
    ) -> Route {
        let level = self.state.current();
        let me = &self.state.actors[&id];
        let opens_doors = self.content.creature(me.creature).opens_doors;
        // An incorporeal creature goes through solid terrain too (`incorporeal.rs`).
        let phases = self.content.incorporeal(me.creature).is_some();
        let phaseable = |p: Pos| phases && level.phaseable(&self.content, p);
        // Sorted once, searched for every cell the path search expands.
        let mut others: Vec<Pos> = (self.state.actors.on_level(&level.id))
            .filter(|a| a.id != id)
            .map(|a| a.pos)
            .collect();
        others.sort_unstable();
        let occupied = |p: Pos| others.binary_search(&p).is_ok();
        if goal(me.pos) {
            return Route::There;
        }
        let shuns = self.shuns(id);
        // Fire costs a detour, unless it cannot hurt it (`fire.rs`).
        let fire = (self.content.fire())
            .filter(|_| !level.burning.is_empty() && !self.fireproof(id))
            .map_or(0, |rules| rules.avoid);
        // One that swims goes through deep water as over ground (`swim.rs`).
        let open = |def: &crate::content::TerrainDef| self.open_to(id, def);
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
            goal(p) && !occupied(p) && (def.is_some_and(open) || phaseable(p))
        };
        match search.first_step(cost, free_goal) {
            Some(dir) if occupied(me.pos.step(dir)) => Route::Wait,
            Some(dir) => Route::Step(dir),
            None => Route::Unreachable,
        }
    }

    /// Which cells creature `id` keeps out of on the current level: a creature hostile to the
    /// player does not step into a special room whose effect it shuns (a sanctuary) from outside
    /// it; one already inside may move about in it, and leave. Hallowed ground (Sanctuary,
    /// `sanctuary.rs`) is shunned the same way.
    pub(in crate::world) fn shuns(&self, id: ActorId) -> impl Fn(Pos) -> bool + '_ {
        let level = self.state.current();
        let hostile = self.stance(id, self.state.player) == Stance::Hostile;
        let from = self.state.actors.get(&id).map(|me| me.pos);
        let inside = from.and_then(|from| level.room_at(from));
        move |p: Pos| {
            hostile
                && (level.room_at(p).is_some_and(|room| {
                    inside != Some(room) && self.content.room_effect(room.effect).shunned
                }) || level.shuts_out(from, p, self.state.time))
        }
    }

    /// Creature `id` steps in `dir`: onto a walkable cell no one stands on, or, for a creature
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
        let phases = self.content.incorporeal(actor.creature).is_some();
        let through = phases && level.phaseable(&self.content, to);
        if !through && def.is_closed_door() && self.content.creature(actor.creature).opens_doors {
            let open = self.price_of(id, ActionKind::OpenDoor);
            // A wedged door it cannot open: it kicks at it (`wedge.rs`).
            let openable = level
                .locks
                .get(&to)
                .is_none_or(|lock| actor.key_for(&self.content, lock).is_some());
            if level.wedged.contains_key(&to) && openable {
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
        if !(self.open_to(id, def) || through)
            || overloaded
            || self.state.actor_at(&level.id, to).is_some()
        {
            return Stepped::Blocked;
        }
        let fleeing = self.flees(id, to);
        // Stepping away from beside a hostile opportunist, it is struck as it turns to go
        // (`free_blow.rs`); struck down, it never steps.
        if !self.step_away(id, to, events) {
            return Stepped::Blocked;
        }
        // Ice there may give way under it; never under an incorporeal one.
        let footing = if phases {
            crate::world::levels::ice::Footing::Plain
        } else {
            self.tread(id, from, to)
        };
        let onto = self.content.terrain(self.state.current().terrain[to]);
        let price = self.step_price(id, onto, fleeing) + self.tread_price(id, footing);
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.pos = to;
        }
        events.push(Event::ActorMoved {
            actor: id,
            from,
            to,
        });
        self.after_tread(id, (from, to), footing, events);
        self.make_step_noise(id, to, fleeing);
        // It knows nothing of traps: one there goes off; a pit costs it its
        // next action. Nothing of an incorporeal one presses down.
        let climb = if phases {
            0
        } else {
            self.step_onto_trap(to, id, events)
        };
        // Stepping up beside a hostile gatekeeper, it is struck as it comes (`free_blow.rs`).
        self.step_up(id, from, events);
        Stepped::Moved(price + climb)
    }

    /// The routine: the next step of the creature's patrol route; it waits when blocked (or
    /// opens a closed door in the way, if it can) and when it has no route. Returns the price.
    fn patrol(&mut self, id: ActorId, events: &mut Vec<Event>) -> i64 {
        let Some(dir) = (self.state.actors[&id].patrol.as_ref()).map(|p| p.route[p.step]) else {
            return self.price_of(id, ActionKind::Wait);
        };
        let (stepped, price) = self.step_or_wait(id, dir, events);
        if let Stepped::Moved(_) = stepped
            && let Some(patrol) = (self.state.actors.get_mut(&id)).and_then(|a| a.patrol.as_mut())
        {
            patrol.step = (patrol.step + 1) % patrol.route.len();
        }
        price
    }
}
