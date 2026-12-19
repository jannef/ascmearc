//! How a spell of a type that arcs or conducts spreads from those it harmed (the spell types
//! design `docs/design/spell-types-and-new-spells.md` §3, §4, §7 entry 1; `arc` and `conducts` in
//! `[types]`, `data/spells.toml`): [`World::spell_type_spreads`], one line in `cast_damage`, before
//! `spell_lands` says and walks all it struck. It reads the cast's events in order, each new strike
//! appended and read in its turn, so every creature harmed conducts and then arcs once, however it
//! came to be struck (one struck through the water only arcs).
//!
//! - **Conducting** ([`World::water_reach`]): a creature harmed on water that `conducts` (a
//!   terrain field: what a cell costs) strikes everyone in the water around it not yet struck, in
//!   actor id order, as far as the cost of the cells crossed stays below the type's `reach`. The
//!   harm falls off evenly with that cost: `harm × (reach − cost) / reach`, rounded down, and a
//!   strike of none is not made. Those the cast itself harmed (all at the roll: a line's or a
//!   burst's several) conduct together, in one walk from all their cells: a wader takes the roll
//!   by its cheapest way to whichever of them is nearest in cost, the most any of them would carry
//!   it (ties: the one harmed first is where the flash comes from). One struck so carries it no
//!   further (a line of waders would carry it past the reach), but arcs at what it took; one an
//!   arc struck conducts alone, at the harm it took. Ice and dry ground carry nothing, and a
//!   flyer (`world/creatures/flight.rs`) is above the water: the water never strikes one, and
//!   one struck over it starts nothing in it.
//! - **Arcing** ([`World::arc_from`]): the creature harmed strikes the nearest beside it not yet
//!   struck, at the harm it was struck with, ties by actor id, by the type's chance, or Conductor's, or for certain while the
//!   spell's `arcs` last (a spell with `arcs` reaches [`ARC_REACH`] cells, never through what stops
//!   sight). A ray, a bolt, a touch, or a line arcs; a burst and a cone only conduct.
//!
//! It spares no one (the owner's Q14): the caster and their allies are struck like anyone. Every
//! strike is [`World::spell_strikes`] at the roll the cast settled, with no roll to hit and no
//! Evasion (the water's at less). A spell turned back and a mishap never come here, so they spread nothing. One that
//! took no hit points (a miss, one that resisted it all) spreads nothing either.
//!
//! Determinism: one `below(100)` per creature harmed with someone to jump to, only for a chance
//! below 100 and past the certain jumps, in event order. The water's walk is a bounded cheapest-path
//! search over a `BTreeMap`, its cost per cell at least 1, so it visits only cells within `reach`;
//! its heap orders by cost, then the index of the cell a way starts on, so ties go to the first.
//! Saves: nothing is stored.

use crate::action::{AttackKind, Event};
use crate::combat::Strike;
use crate::content::{ARC_REACH, DamageTypeId, Shape, SpellData, Trait};
use crate::damage::Damage;
use crate::geom::Pos;
use crate::rng::draw;
use crate::world::{ActorId, World};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// One cast's spreading so far.
struct Spread {
    by: ActorId,
    kind: DamageTypeId,
    /// Everyone it has struck at, harmed or not.
    struck: BTreeSet<ActorId>,
    /// The harm before resistance each spread strike carried: the water's less than the roll the
    /// cast settled, an arc's what the one it jumped from took.
    carried: BTreeMap<ActorId, i32>,
    /// Those the water struck, who carry it no further through water.
    wet: BTreeSet<ActorId>,
    /// How far water carries it (`conducts`), if it does.
    conducts: Option<u32>,
    /// The percent chance of an arc (`None`: it does not arc).
    chance: Option<u8>,
    /// How far an arc reaches.
    reach: i32,
    /// The jumps still taken without a draw.
    jumps: i32,
}

impl World {
    /// `by`'s spell `def`, with `jumps` certain jumps ([`crate::world::Reach`]), rolled `rolled`
    /// and made the events `made`: it spreads from everyone it harmed (module docs), each new
    /// strike's events added to `made`.
    pub(in crate::world) fn spell_type_spreads(
        &mut self,
        by: ActorId,
        (def, jumps): (&SpellData, Option<i32>),
        rolled: i32,
        made: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let (Some(kind), Some(rule)) = (def.damage_type, content.spell_type(def.damage_type))
        else {
            return;
        };
        let single = matches!(
            def.shape,
            Shape::Ray | Shape::Bolt | Shape::Touch | Shape::Line
        );
        let own = (self.state.actors.get(&by))
            .map_or(0, |a| a.talent_mods(&content).magic.arc_chance(kind));
        let chance = rule.arc.filter(|_| single).map(|c| c.max(own));
        if chance.is_none() && rule.conducts.is_none() {
            return;
        }
        let mut spread = Spread {
            by,
            kind,
            struck: (made.iter())
                .filter_map(|e| spell_blow(e, by).map(|(target, ..)| target))
                .collect(),
            carried: BTreeMap::new(),
            wet: BTreeSet::new(),
            conducts: rule.conducts.map(u32::from),
            chance,
            reach: if def.effect.arcs.is_some() {
                ARC_REACH
            } else {
                1
            },
            jumps: jumps.unwrap_or(0),
        };
        let harmed = |e: &Event| match spell_blow(e, by) {
            Some((who, to, Strike::Hit { .. })) => Some((who, to)),
            _ => None,
        };
        // The cast's own blows: they conduct together, from all their cells at once.
        let own = made.len();
        // A flyer (`world/creatures/flight.rs`) is above the water: it carries nothing into it.
        let cells: Vec<Pos> = (made.iter().filter_map(harmed))
            .filter(|&(who, _)| !self.has_trait(who, Trait::Airborne))
            .map(|(_, to)| to)
            .collect();
        self.conduct((cells.as_slice(), rolled), &mut spread, made);
        let mut next = 0;
        while next < made.len() && self.state.death.is_none() {
            let blow = harmed(&made[next]);
            next += 1;
            let Some((who, cell)) = blow else {
                continue;
            };
            let harm = spread.carried.get(&who).copied().unwrap_or(rolled);
            if next > own && !spread.wet.contains(&who) && !self.has_trait(who, Trait::Airborne) {
                self.conduct((&[cell][..], harm), &mut spread, made);
            }
            self.arc_from((cell, harm), &mut spread, made);
        }
    }

    /// Creatures were harmed by `harm` on `cells`: everyone in the water the type reaches from
    /// them not yet struck is struck, in actor id order, by what the water carries to them by
    /// their cheapest way to any of `cells`, the flash from that cell.
    fn conduct(
        &mut self,
        (cells, harm): (&[Pos], i32),
        spread: &mut Spread,
        made: &mut Vec<Event>,
    ) {
        let Some(reach) = spread.conducts else {
            return;
        };
        let water = self.water_reach(cells, reach);
        if water.is_empty() {
            return;
        }
        let near = self.state.in_focus(&self.state.current_level);
        let waders: Vec<(ActorId, Pos, i32)> = (self.state.actors.of(&near))
            .filter(|a| !a.in_retinue() && !spread.struck.contains(&a.id))
            // A flyer over the water is not in it (`world/creatures/flight.rs`).
            .filter(|a| !self.has_trait(a.id, Trait::Airborne))
            .filter_map(|a| {
                (water.get(&a.pos))
                    .map(|&(cost, from)| (a.id, cells[from], carried(harm, cost, reach)))
            })
            .filter(|&(.., harm)| harm > 0)
            .collect();
        for (id, from, harm) in waders {
            if self.state.death.is_none() {
                spread.wet.insert(id);
                self.spread_strike(id, (from, false), harm, spread, made);
            }
        }
    }

    /// The water electricity reaches from `from` on the current level, each cell with the cost of
    /// the cheapest way there over 8 neighbours from any of `from` (each one's own 0; each cell
    /// entered adds its terrain's `conducts`), every cost below `reach`, and the index in `from`
    /// of the cell that way starts on (ties: the lowest index). A cell of `from` that carries
    /// nothing starts nothing. Ice and dry ground carry nothing, so they part the water.
    pub(super) fn water_reach(&self, from: &[Pos], reach: u32) -> BTreeMap<Pos, (u32, usize)> {
        let level = self.state.current();
        let cost = |p: Pos| {
            (level.terrain.get(p))
                .and_then(|t| self.content.terrain(*t).conducts)
                .map(u32::from)
        };
        let mut spent = BTreeMap::new();
        let mut open: BinaryHeap<_> = (from.iter().enumerate())
            .filter(|&(_, &cell)| cost(cell).is_some())
            .map(|(i, &cell)| Reverse((0, i, cell)))
            .collect();
        while let Some(Reverse((at, i, p))) = open.pop() {
            if spent.contains_key(&p) {
                continue;
            }
            spent.insert(p, (at, i));
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let near = Pos::new(p.x + dx, p.y + dy);
                    if spent.contains_key(&near) {
                        continue;
                    }
                    if let Some(step) = cost(near).map(|c| at + c).filter(|&c| c < reach) {
                        open.push(Reverse((step, i, near)));
                    }
                }
            }
        }
        spent
    }

    /// A creature was harmed by `harm` on `from`: the nearest within reach not yet struck, ties by
    /// actor id, is struck by the same if the draw says so (no draw with no one there, for a
    /// certain jump, or at a chance of 100).
    fn arc_from(&mut self, (from, harm): (Pos, i32), spread: &mut Spread, made: &mut Vec<Event>) {
        let Some(chance) = spread.chance else {
            return;
        };
        let level = self.state.current();
        let content = &self.content;
        let clear = |to: Pos| from.line_between(to).all(|p| !level.is_opaque(content, p));
        let near = self.state.in_focus(&level.record.id);
        let nearest = (self.state.actors.of(&near))
            .filter(|a| !a.in_retinue() && !spread.struck.contains(&a.id))
            .filter(|a| from.chebyshev(a.pos) <= spread.reach && clear(a.pos))
            .map(|a| (from.chebyshev(a.pos), a.id))
            .min();
        let Some((_, id)) = nearest else {
            return;
        };
        let goes = if spread.jumps > 0 {
            spread.jumps -= 1;
            true
        } else {
            chance >= 100
                || draw!(self, "spell_arc/jump/{}", self.state.actors.key(spread.by)).below(100)
                    < u32::from(chance)
        };
        if goes {
            self.spread_strike(id, (from, true), harm, spread, made);
        }
    }

    /// The cast strikes `target` from `source`, by `harm` (the roll it settled, or what the water
    /// carried of it).
    fn spread_strike(
        &mut self,
        target: ActorId,
        source: (Pos, bool),
        harm: i32,
        spread: &mut Spread,
        made: &mut Vec<Event>,
    ) {
        spread.struck.insert(target);
        spread.carried.insert(target, harm);
        // A jump or the water flashes from where it came to whom it strikes (`flash.rs`).
        if let Some(to) = self.state.actors.get(&target).map(|a| a.pos) {
            let way: Vec<Pos> = source.0.line_between(to).chain([to]).collect();
            self.flash(Some(spread.kind), source.0, &way);
        }
        let damage = Damage::new(harm, Some(spread.kind));
        let hit = Strike::Hit { critical: false };
        self.spell_strikes(spread.by, target, source, (damage, hit), true, made);
    }
}

/// What water that took `cost` of `reach` leaves of `harm`: it falls off evenly, rounded down.
fn carried(harm: i32, cost: u32, reach: u32) -> i32 {
    let left = i64::from(reach.saturating_sub(cost));
    i32::try_from(i64::from(harm) * left / i64::from(reach.max(1))).unwrap_or(0)
}

/// `event`, if it is a blow of `by`'s spell: whom it struck at, on what cell, and how.
fn spell_blow(event: &Event, by: ActorId) -> Option<(ActorId, Pos, Strike)> {
    match *event {
        Event::Attacked {
            attacker,
            target,
            kind: AttackKind::Spell,
            to,
            strike: Some(strike),
            ..
        } if attacker == by => Some((target, to, strike)),
        _ => None,
    }
}
