//! Fire on the ground (docs/dev/world.md; `data/rules/fire.toml`, `content/fire.rs`, each
//! terrain's `burn` table): burnable terrain catches fire, burns a while, spreads, and burns out.
//!
//! - **Lit** ([`World::ignite`], from `sear.rs`'s shared hook, so every fire area: a burst, a
//!   cone, a breath, a fire zone as it is laid; and [`World::catch_fire`] from `lay_fire`, a fire
//!   left on a cell): a cell whose terrain has a `burn` turns its `burning` terrain, whose light
//!   the light cache re-derives as `set_terrain` changes it, and is kept in
//!   [`LevelState::burning`] ([`Blaze`]: what it was, when it caught). Never on the overworld.
//! - **Exposure**: a burnable cell catches only once it has stood beside fire, without a
//!   break, for its terrain's `catch` time under the weather over it (clear under a roof and
//!   below ground; [`World::weather_over`]). As a cell catches, each burnable neighbour not yet
//!   burning or catching is given its catch moment in [`LevelState::catching`], by the weather
//!   at that moment; as a fire goes out (or is doused), a neighbour whose catch is still to come
//!   and that has no burning neighbour left is spared. A catch due at the very moment its last
//!   burning neighbour burns out still comes, and a neighbour catching at the moment another
//!   goes out is no break, whatever the cells' order. Rain puts nothing out: it only makes the wait long,
//!   so wet grass beside short-lived grass fire never catches, while a tree's long fire lights it.
//! - **Spread and burn-out** ([`World::fires_burn`], at the end of every turn on the current
//!   level): every burning cell (its burn-out, `burns` seconds after it caught) and every
//!   catching cell (its catch) has one event due in [`LevelState::burn_due`], ordered by (game
//!   time, cell). Burnt out, a cell becomes its `leaves` (a laid web the ground it covered, which
//!   may then catch in turn; a feature with none, a web or furniture, the ground its cell keeps,
//!   `crate::ground`). Events are taken earliest first, so a chain keeps its own game time
//!   however long a turn or a rest was, and a turn costs only the events due in it: nothing scans
//!   the level.
//!   What never burns but stands on ground that does (a statue on grass) waits as that ground
//!   would, which at its catch is burnt at once, without a fire of its own.
//! - **Soot**: a burn-out chars what it stood beside, and a feature burnt away to its ground its
//!   own cell (`world/combat/sear.rs`, [`crate::scorch::burn_out`]): a stain no rule reads.
//! - **Harm** ([`World::fire_turn_start`], [`World::fire_tread`]): whoever starts a turn in a
//!   burning cell or steps into one takes the rules' `harm`, less resistance, as `Harm::Fire`:
//!   a kill is no one's. It never burns a firewalker (`firewalk.rs`) or a flyer.
//! - **Douse** ([`World::douse_fires`]): a spell that douses fire puts the cells out; each is
//!   what it was before it caught, and starts its wait again beside a fire still burning.
//! - **A frozen chunk** of a world (`world/turn/freeze.rs`, §5.4): nothing catches there and a
//!   neighbour there is given no catch moment; its own fires and waiting cells keep their moments
//!   with their events out of the queue ([`LevelState::pause_fires`]), and go on as it thaws, as
//!   each burnable cell beside fire across its lines starts its wait ([`World::fire_across`]).
//! - **Creatures** go round burning cells (`ai.rs::route` adds the rules' `avoid`) and step out
//!   of one they stand in ([`World::flee_fire`]), unless fire cannot hurt them.
//!
//! Determinism: game time and `BTreeMap`/`BTreeSet` order only; the weather is a pure function
//! of the seed and the time (`crate::weather`); one roll per burn (`fire/burn/<actor key>`),
//! nothing else draws.

use crate::action::Event;
use crate::chunk::{CHUNK, Chunk};
use crate::combat::Blow;
use crate::content::{ActionKind, Burn, DamageTypeId, LevelKind, Trait};
use crate::damage::{Damage, IMMUNE};
use crate::geom::{Dir, Pos};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::time::{Duration, GameTime};
use crate::weather::{self, Weather};
use crate::world::combat::fight::{self, Harm};
use crate::world::turn::freeze::of_chunk;
use crate::world::turn::plan::Plan;
use crate::world::{ActorId, LevelState, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A burning cell (module docs): the terrain it was, which says how it burns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blaze {
    /// The terrain that caught fire: its `burn` table rules the rest.
    pub(crate) from: crate::content::TerrainId,
    /// When it caught.
    pub(crate) lit: GameTime,
}

impl Blaze {
    /// When it burns out.
    fn due(&self, content: &crate::content::Content) -> GameTime {
        let burns = content.terrain(self.from).burn.map_or(0, |b| b.burns);
        self.lit + Duration::seconds(u64::from(burns))
    }
}

impl LevelState {
    /// Whether cell `p` is burning.
    pub(crate) fn is_burning(&self, p: Pos) -> bool {
        self.burning.contains_key(&p)
    }

    /// Whether a cell beside `p` is burning.
    fn fire_beside(&self, p: Pos) -> bool {
        Dir::ALL.iter().any(|&d| self.is_burning(p.step(d)))
    }

    /// Whether a cell beside `p` is burning at `when`: burning now, or catching at that very
    /// moment (an event of the same moment still to come), so that a fire going out as another
    /// beside the same cell catches is no break, whichever of the two is taken first.
    fn fire_beside_at(&self, p: Pos, when: GameTime) -> bool {
        (Dir::ALL.iter())
            .map(|&d| p.step(d))
            .any(|q| self.is_burning(q) || self.catching.get(&q) == Some(&when))
    }

    /// Cell `p` waits to catch no more: its catch, if any, is dropped.
    fn spare(&mut self, p: Pos) {
        if let Some(at) = self.catching.remove(&p) {
            self.burn_due.remove(&(at, p));
        }
    }

    /// Chunk `c` of a world freezes (`world/turn/freeze.rs`): the events of its burning and
    /// catching cells leave the queue, so none is taken while it is frozen; the cells keep their
    /// moments.
    pub(crate) fn pause_fires(&mut self, content: &crate::content::Content, c: Chunk) {
        let due: Vec<(GameTime, Pos)> = (of_chunk(&self.burning, c))
            .map(|(&p, b)| (b.due(content), p))
            .chain(of_chunk(&self.catching, c).map(|(&p, &at)| (at, p)))
            .collect();
        for event in due {
            self.burn_due.remove(&event);
        }
    }

    /// Chunk `c` of a world thaws, its moments shifted (`world/turn/freeze.rs`): the events of
    /// its burning and catching cells go back in the queue.
    pub(crate) fn resume_fires(&mut self, content: &crate::content::Content, c: Chunk) {
        let due: Vec<(GameTime, Pos)> = (of_chunk(&self.burning, c))
            .map(|(&p, b)| (b.due(content), p))
            .chain(of_chunk(&self.catching, c).map(|(&p, &at)| (at, p)))
            .collect();
        self.burn_due.extend(due);
    }
}

impl World {
    /// A fire area of `kind` reached `cells` of the current level: what burns among them catches
    /// fire now, if it is the rules' damage type (fire).
    pub(in crate::world) fn ignite(&mut self, kind: Option<DamageTypeId>, cells: &[Pos]) {
        let rules = self.content.fire();
        if kind == Some(rules.damage_type.id()) {
            self.catch_fire(cells);
        }
    }

    /// A fire is on `cells` of the current level: what burns among them catches fire now.
    pub(in crate::world) fn catch_fire(&mut self, cells: &[Pos]) {
        let now = self.state.time;
        for &p in cells {
            self.set_alight(p, now);
        }
    }

    /// Cell `p` of the current level catches fire at `at`, if its terrain burns and it is not
    /// the overworld.
    fn set_alight(&mut self, p: Pos, at: GameTime) {
        let level = self.state.current();
        // Nothing catches in a frozen chunk (§5.4).
        if level.kind() == LevelKind::Overworld || !level.in_focus(p) {
            return;
        }
        let Some(from) = level.terrain_at(p) else {
            return;
        };
        let Some(burn) = self.content.terrain(from).burn else {
            self.state.current_mut().spare(p);
            self.burn_under(p);
            return;
        };
        // The fire melts the snow there (`snow.rs`).
        self.clear_snow(p);
        self.set_terrain(p, burn.burning);
        let blaze = Blaze { from, lit: at };
        let due = blaze.due(&self.content);
        let level = self.state.current_mut();
        level.spare(p);
        level.burning.insert(p, blaze);
        level.burn_due.insert((due, p));
        // Its burnable neighbours start their wait (module docs).
        let mut wet = None;
        for d in Dir::ALL {
            self.wait_to_catch(p.step(d), at, &mut wet);
        }
    }

    /// Cell `p` of the current level stands beside fire from `since`: unless it burns or waits
    /// already, or never burns, it is given its catch moment, its terrain's `catch` under the
    /// weather over it then. `open` caches the weather under the open sky at `since`.
    fn wait_to_catch(&mut self, p: Pos, since: GameTime, open: &mut Option<Weather>) {
        let level = self.state.current();
        // A cell of a frozen chunk is given no catch moment: it starts its wait as it thaws
        // ([`World::fire_across`]).
        if level.is_burning(p) || level.catching.contains_key(&p) || !level.in_focus(p) {
            return;
        }
        let burn = (level.terrain_at(p)).and_then(|t| self.content.terrain(t).burn);
        let Some(burn) = burn.or_else(|| self.burn_of_ground(p)) else {
            return;
        };
        // A place's own weather (a castle's roof's) is its own; the run's is the same over every
        // other place, and is looked up once.
        let weather = if self.sheltered(p) {
            Weather::Clear
        } else if let Some(own) = self.content.level_weather(self.place_at(p)) {
            own
        } else {
            *open.get_or_insert_with(|| self.weather_at(p, since))
        };
        let at = since + Duration::seconds(u64::from(burn.catch.under(weather)));
        let level = self.state.current_mut();
        level.catching.insert(p, at);
        level.burn_due.insert((at, p));
    }

    /// Whether cell `p` of the current level is out of the weather: below ground (its place's,
    /// [`crate::world::LevelState::record_at`]), or under a roof.
    fn sheltered(&self, p: Pos) -> bool {
        let level = self.state.current();
        !level.record_at(p).kind.is_sky_exposed() || level.roofed_at(&self.content, p)
    }

    /// The weather under the open sky over cell `p` at `at`: its place's own, else the run's
    /// (the dev override while it lasts).
    fn weather_at(&self, p: Pos, at: GameTime) -> Weather {
        let over = (self.state).weather_over(&self.content, self.place_at(p));
        weather::weather_at(
            self.state.seed,
            at,
            self.state.climate(&self.content),
            over.as_ref(),
        )
    }

    /// The weather a fire on cell `p` of the current level catches by now (module docs): the
    /// open sky's, or clear out of it. Dev and tests.
    pub fn weather_over(&self, p: Pos) -> Weather {
        if self.sheltered(p) {
            Weather::Clear
        } else {
            self.weather_at(p, self.state.time)
        }
    }

    /// The fire beside the cells around `p` of the current level may have gone out at `when`:
    /// each that waits to catch later and has no burning neighbour left is spared.
    fn spare_around(&mut self, p: Pos, when: GameTime) {
        for d in Dir::ALL {
            let q = p.step(d);
            let level = self.state.current_mut();
            let waits = level.catching.get(&q).is_some_and(|&at| at > when);
            // A cell of a frozen chunk is spared, if at all, as it thaws.
            if waits && level.in_focus(q) && !level.fire_beside_at(q, when) {
                level.spare(q);
            }
        }
    }

    /// The end of a turn (module docs): on the current level, every event of fire due by now,
    /// earliest first: a catch, or a burn-out.
    pub(in crate::world) fn fires_burn(&mut self, events: &mut Vec<Event>) {
        let now = self.state.time;
        loop {
            let level = self.state.current_mut();
            let Some(&(when, p)) = level.burn_due.first() else {
                return;
            };
            if when > now {
                return;
            }
            level.burn_due.pop_first();
            if let Some(blaze) = level.burning.get(&p).copied() {
                if blaze.due(&self.content) == when {
                    self.fire_out(p, blaze, when, events);
                }
                continue;
            }
            if level.catching.get(&p) == Some(&when) {
                level.catching.remove(&p);
                self.set_alight(p, when);
            }
        }
    }

    /// The fire on `p` has burned out at `when`: the cell is what its terrain leaves, or the
    /// ground a laid web covered, which may catch in turn; a feature that leaves nothing named
    /// burns away to the ground its cell keeps (`crate::ground`), else to its own default, or to
    /// what fire leaves of that.
    fn fire_out(&mut self, p: Pos, blaze: Blaze, when: GameTime, events: &mut Vec<Event>) {
        self.state.current_mut().burning.remove(&p);
        self.burn_away(p, blaze, when, events);
        // After a laid web's ground has caught in its place: no break beside it.
        self.spare_around(p, when);
    }

    /// Burnt-out cell `p` becomes what its fire leaves ([`Self::fire_out`]).
    fn burn_away(&mut self, p: Pos, blaze: Blaze, when: GameTime, events: &mut Vec<Event>) {
        let from = self.content.terrain(blaze.from);
        let Some(burn) = from.burn else {
            return;
        };
        let ground = self.content.default_ground(blaze.from);
        let under = self.web_burnt(p, blaze.from, events);
        let left = under.or(burn.leaves).or_else(|| {
            let kept = self.state.current().ground_at(&self.content, p);
            let ground = kept.or(ground)?;
            let burnt = self.content.terrain(ground).burn.and_then(|b| b.leaves);
            burnt.or(Some(ground))
        });
        let Some(left) = left else {
            return;
        };
        self.set_terrain(p, left);
        self.burn_under(p);
        // Its soot on what it stood beside, and char on its own cell where it burnt away to the
        // ground (`sear.rs`); a laid web's ground that catches in turn chars as it burns out.
        let own = under.is_none() && !self.content.terrain(left).remains;
        self.sear_burn_out(p, own, when);
        if under.is_some() {
            self.set_alight(p, when);
        }
    }

    /// How the ground under what stands on `p` of the current level burns, if it does.
    fn burn_of_ground(&self, p: Pos) -> Option<Burn> {
        let level = self.state.current();
        let stands =
            (level.terrain_at(p)).filter(|&t| self.content.terrain(t).stands_on_ground())?;
        let ground = (level.ground_at(&self.content, p)).or(self.content.default_ground(stands))?;
        self.content.terrain(ground).burn
    }

    /// What stands on `p` and burns no more, or never did (a burnt tree, a statue), stands on
    /// what the fire leaves of its ground.
    fn burn_under(&mut self, p: Pos) {
        if let Some(burnt) = self.burn_of_ground(p).and_then(|b| b.leaves) {
            self.clear_snow(p);
            self.state.current_mut().ground.insert(p, burnt);
        }
    }

    /// A spell that douses fire reached `cells` of the current level: the burning ones go out,
    /// each what it was before it caught; the cells beside them with no fire left beside them
    /// wait no more, and a doused cell beside a fire still burning starts its wait again.
    pub(in crate::world) fn douse_fires(&mut self, cells: &[Pos]) {
        let now = self.state.time;
        let mut out = Vec::new();
        for &p in cells {
            let Some(blaze) = self.state.current_mut().burning.remove(&p) else {
                continue;
            };
            let due = blaze.due(&self.content);
            self.state.current_mut().burn_due.remove(&(due, p));
            self.set_terrain(p, blaze.from);
            out.push(p);
        }
        let mut wet = None;
        for &p in &out {
            self.spare_around(p, now);
            if self.state.current().fire_beside(p) {
                self.wait_to_catch(p, now, &mut wet);
            }
        }
    }

    /// Chunks `thawed` of the current level came into focus (`world/turn/freeze.rs`): across each
    /// of their lines, each burnable cell beside a burning one starts its wait now, as beside a
    /// fire newly lit, and each cell waiting to catch with no fire beside it any more is spared
    /// (§5.4: while one side was frozen, neither gave the other anything).
    pub(in crate::world) fn fire_across(&mut self, thawed: &[Chunk]) {
        let level = self.state.current();
        if level.burning.is_empty() && level.catching.is_empty() {
            return;
        }
        let (mut beside, mut broken) = (BTreeSet::new(), BTreeSet::new());
        for &c in thawed {
            let o = c.origin();
            // The cells within one of the chunk's edge, on either side: its columns and one more
            // each way, its rows and one more each way.
            let cols = Pos::new(o.x - 1, i32::MIN)..Pos::new(o.x + CHUNK + 1, i32::MIN);
            let rows = o.y - 1..=o.y + CHUNK;
            let band = |p: Pos| {
                rows.contains(&p.y)
                    && (Chunk::of(p) != c || Dir::ALL.iter().any(|&d| Chunk::of(p.step(d)) != c))
            };
            for &b in level.burning.range(cols.clone()).map(|(p, _)| p) {
                if !band(b) || !level.in_focus(b) {
                    continue;
                }
                for d in Dir::ALL {
                    let n = b.step(d);
                    let across =
                        Chunk::of(n) != Chunk::of(b) && (Chunk::of(n) == c || Chunk::of(b) == c);
                    if across && level.in_focus(n) {
                        beside.insert(n);
                    }
                }
            }
            for &q in level.catching.range(cols).map(|(p, _)| p) {
                if band(q) && level.in_focus(q) && !level.fire_beside(q) {
                    broken.insert(q);
                }
            }
        }
        let level = self.state.current_mut();
        for q in broken {
            level.spare(q);
        }
        let (now, mut wet) = (self.state.time, None);
        for n in beside {
            self.wait_to_catch(n, now, &mut wet);
        }
    }

    /// Actor `id` stepped onto `to`: a fire there burns it.
    pub(in crate::world) fn fire_tread(&mut self, id: ActorId, to: Pos, events: &mut Vec<Event>) {
        if self.state.current().is_burning(to) {
            self.fire_burns(id, events);
        }
    }

    /// Actor `id`'s turn starts where it stands: a fire there burns it.
    pub(in crate::world) fn fire_turn_start(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let level = self.state.current();
        if level.burning.is_empty() {
            return;
        }
        let Some(pos) = self.state.actors.get(&id).map(|a| a.pos) else {
            return;
        };
        if level.is_burning(pos) {
            self.fire_burns(id, events);
        }
    }

    /// The fire on actor `id`'s cell burns it: the rules' harm, less what it resists, as a
    /// place's harm (a kill is no one's).
    fn fire_burns(&mut self, id: ActorId, events: &mut Vec<Event>) {
        // Fire on the ground never burns a firewalker (`firewalk.rs`), nor a flyer above it.
        if self.walks_fire(id) || self.has_trait(id, Trait::Airborne) {
            return;
        }
        let content = self.content.clone();
        let rules = content.fire();
        let Some(actor) = self.state.actors.get(&id) else {
            return;
        };
        let pos = actor.pos;
        let rolled = rules.harm.roll(&mut draw!(self, "fire/burn/{}", actor.key));
        let damage = Damage::new(rolled, Some(rules.damage_type.id()));
        let taken = self.taken_or_absorbed(id, damage, events);
        let verb = content.damage_verb(Some(rules.damage_type.id()), false);
        let fire = (self.state.current().terrain_at(pos)).map_or_else(
            || fight::word("fire"),
            |t| Phrase::id(format!("terrain:{}", content.terrain(t).id)),
        );
        if id == self.state.player {
            self.say(match taken {
                t if t <= 0 => Msg::new(msg::levels::FIRE_HARMLESS).role("fire", fire),
                _ => Msg::new(msg::levels::FIRE_BURNS_YOU)
                    .role("fire", fire)
                    .role("verb", verb.clone()),
            });
        } else if self.sees_doer(id, pos) {
            let who = fight::creature(content.creature(self.state.actors[&id].creature));
            self.say(
                Msg::new(msg::levels::FIRE_BURNS)
                    .role("fire", fire)
                    .role("verb", verb)
                    .role("who", who),
            );
        }
        if taken <= 0 {
            return;
        }
        let blow = Blow::plain(taken, damage.kind);
        if !self.hurt_by(id, &blow, Harm::Fire, events) {
            self.wounded(id, &blow, None, events);
        }
    }

    /// Whether fire cannot hurt actor `id` at all (it is immune to the rules' damage type, walks
    /// fire, or flies above it): it neither goes round fire nor steps out of it.
    pub(in crate::world) fn fireproof(&self, id: ActorId) -> bool {
        self.resistances_of(id)
            .get(Some(self.content.fire().damage_type.id()))
            >= IMMUNE
            || self.walks_fire(id)
            || self.has_trait(id, Trait::Airborne)
    }

    /// Creature `id`, about to follow `plan`, stands in fire: it steps out instead, onto the
    /// first free cell beside it (in [`Dir::ALL`] order) that is walkable, not burning, and not
    /// shunned, unless it is held fast, cannot be hurt by fire, or has nowhere to go.
    pub(in crate::world) fn flee_fire(&self, id: ActorId, plan: Plan) -> Plan {
        let level = self.state.current();
        let Some(me) = self.state.actors.get(&id) else {
            return plan;
        };
        if level.burning.is_empty() || !level.is_burning(me.pos) || self.fireproof(id) {
            return plan;
        }
        if (me.effects.blocking(&self.content, ActionKind::Step)).is_some() {
            return plan;
        }
        let shuns = self.shuns(id);
        let out = Dir::ALL.into_iter().find(|&d| {
            let to = me.pos.step(d);
            level.is_walkable(&self.content, to)
                && !level.is_burning(to)
                && !shuns(to)
                && self.state.actor_at(&me.level, to).is_none()
        });
        out.map_or(plan, Plan::Step)
    }

    /// Dev: the current level's burning cells, in position order.
    pub fn burning(&self) -> impl Iterator<Item = (Pos, &Blaze)> {
        self.state.current().burning.iter().map(|(&p, b)| (p, b))
    }

    /// Dev: the current level's cells waiting to catch, and when they will, in position order.
    pub fn catching(&self) -> impl Iterator<Item = (Pos, GameTime)> {
        self.state.current().catching.iter().map(|(&p, &t)| (p, t))
    }
}
