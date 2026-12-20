//! Special rooms in generated levels (`docs/dev/special-rooms.md`).
//!
//! A floor makes a special room with the branch's `chance` (its `room_effects` table, else the
//! shared one: `Canvas::room_odds`), and again for each further one up to `per_level`
//! ([`budget`]); a castle's roles count toward it. Each is drawn kind first ([`draw`]: a
//! favoured effect by its fixed share, the rest by their own `weight`, among those the branch does
//! not ban and the floor allows), then tried in the floor's spots in a drawn order until one makes
//! it ([`fill`]); a kind made nowhere is set aside and another drawn. A rooms level's special room
//! is the room with its walls and doors; a cave's is a blob of its floor ([`chamber`]) with the
//! rock around it. A room whose effect creatures shun (a sanctuary), or a teeming den, is never
//! one a creature patrols through. Every generator decides this last, from the same stream, so a
//! level without a special room is exactly what it would be without them.

use super::Canvas;
use crate::alignment::Alignment;
use crate::content::{
    Altar, RoomEffectDef, RoomEffectId, RoomEffects, RoomOdds, SpecialRoom, TerrainId,
};
use crate::geom::{Dir, Pos};
use crate::rng::Rng;
use std::collections::VecDeque;

/// Chambers a cave level tries for a special room: about as many as a rooms level has rooms.
const CAVE_CHAMBERS: usize = 8;
/// A cave chamber is the floor within this squared distance of its middle (radius 5)...
const CHAMBER_R2: i32 = 30;
/// ...and has at least this many cells, else there is no room for one there.
const MIN_CHAMBER: usize = 12;
/// A cave chamber's middle lies farther than this (Chebyshev) from the arrival, so the player
/// never arrives inside one.
const AWAY: i32 = 10;

/// How many special rooms this floor makes: one with the odds' `chance`, another with it again,
/// and so on up to `per_level`.
pub(super) fn budget(canvas: &Canvas, rng: &mut Rng) -> usize {
    let odds = canvas.room_odds;
    if !odds.generated() || canvas.content.room_effects().defs().is_empty() {
        return 0;
    }
    (0..odds.per_level)
        .take_while(|_| rng.chance(u32::from(odds.chance)))
        .count()
}

/// The special rooms this floor holds that count toward its budget: all but a hidden cave, made
/// by its own step.
pub(super) fn taken(canvas: &Canvas) -> usize {
    let effects = canvas.content.room_effects();
    (canvas.rooms.iter())
        .filter(|r| effects.get(r.effect).cave.is_none())
        .count()
}

/// Makes special rooms until the floor holds `budget` (module docs): each kind drawn among those
/// the floor allows ([`allowed`]), then `make_at` tried at each of `spots` spots in a drawn order
/// until it makes one; a kind made at none is set aside.
pub(super) fn fill(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (budget, spots): (usize, usize),
    mut make_at: impl FnMut(&mut Canvas, &mut Rng, RoomEffectId, usize) -> bool,
) {
    let content = canvas.content;
    let mut failed: Vec<&str> = Vec::new();
    while taken(canvas) < budget {
        let open = |e: &RoomEffectDef| !failed.contains(&e.id.as_str()) && allowed(canvas, e);
        let Some(id) = draw(content.room_effects(), canvas.room_odds, rng, open) else {
            return;
        };
        let mut order: Vec<usize> = (0..spots).collect();
        rng.shuffle(&mut order);
        if !order.into_iter().any(|i| make_at(canvas, rng, id, i)) {
            failed.push(&content.room_effect(id).id);
        }
    }
}

/// A room of a rooms, castle, minster, or mines floor that may be made special: its box with
/// its walls and doors, its doors, and its walkable cells.
pub(super) struct Spot {
    pub(super) min: Pos,
    pub(super) max: Pos,
    pub(super) doors: Vec<Pos>,
    pub(super) cells: usize,
}

/// [`fill`] over the rooms `spots`: an effect with `secret_doors` only in a room it can seal, a
/// sealed one in a box of its own stamped into the rock (`treasury.rs`), not a room.
pub(super) fn fill_rooms(canvas: &mut Canvas, rng: &mut Rng, budget: usize, spots: &[Spot]) {
    fill(
        canvas,
        rng,
        (budget, spots.len()),
        |canvas, rng, effect, i| {
            let (e, s) = (canvas.content.room_effect(effect), &spots[i]);
            if e.sealed.is_some() {
                return super::treasury::stamp(canvas, rng, effect);
            }
            e.eligible(s.cells)
                && (e.secret_doors.is_none()
                    || super::treasury::fits_room(canvas, (s.min, s.max), &s.doors))
                && place(canvas, rng, SpecialRoom::rect(effect, s.min, s.max))
        },
    );
}

/// Draws the effect of a special room among the effects not banned that `eligible` allows: by
/// the favoured ones' shares first (one draw in 0..100, walking them in effect order), else, or
/// when that draw lands past their shares, by the weights of the others (or, when every eligible
/// effect is favoured, by the favoured ones' shares). `None` when no effect is eligible.
pub(crate) fn draw(
    effects: &RoomEffects,
    odds: &RoomOdds,
    rng: &mut Rng,
    eligible: impl Fn(&RoomEffectDef) -> bool,
) -> Option<RoomEffectId> {
    let open: Vec<RoomEffectId> = (0..effects.defs().len())
        .filter_map(|i| u8::try_from(i).ok().map(RoomEffectId))
        // A hidden cave is made by its own step (`hidden_cave.rs`), never drawn for a room.
        .filter(|&id| effects.get(id).cave.is_none())
        .filter(|&id| !odds.bans(id) && eligible(effects.get(id)))
        .collect();
    let favoured: Vec<(RoomEffectId, u32)> = (open.iter())
        .filter_map(|&id| odds.share(id).map(|s| (id, u32::from(s))))
        .collect();
    if !favoured.is_empty() {
        let at = rng.below(100);
        let mut sum = 0;
        for &(id, share) in &favoured {
            sum += share;
            if sum > at {
                return Some(id);
            }
        }
    }
    let rest: Vec<(RoomEffectId, u32)> = (open.iter())
        .filter(|&&id| odds.share(id).is_none())
        .map(|&id| (id, u32::from(effects.get(id).weight)))
        .collect();
    let pool = if rest.is_empty() { &favoured } else { &rest };
    rng.weighted(pool, |&(_, w)| w).map(|&(id, _)| id)
}

/// Whether this floor allows effect `e` anywhere: for a den with a population of its own, folk
/// of it to fill it (`den::peopled`).
pub(super) fn allowed(canvas: &Canvas, e: &RoomEffectDef) -> bool {
    (e.swarm.as_ref()).is_none_or(|s| super::den::peopled(canvas.content, s, canvas.least))
}

/// Makes `room` special ([`make`]), its altar drawn first if its effect has `sides` (one more
/// draw, only for such an effect: an altar room's altar, its kind and faith, by the level's altar
/// weights, `Canvas::altar_odds` ([`roll_altar`])), and its dressing stood along its walls after
/// if it has `dressing` (`dress.rs`; more draws, only for such an effect).
pub(super) fn place(canvas: &mut Canvas, rng: &mut Rng, room: SpecialRoom) -> bool {
    let effect = canvas.content.room_effect(room.effect);
    let altar = effect.sides.is_some().then(|| roll_altar(canvas, rng));
    let dressing = effect.dressing;
    if !make(canvas, room, altar) {
        return false;
    }
    if let Some(dressing) = dressing
        && let Some(room) = canvas.rooms.last().cloned()
    {
        super::dress::dress(canvas, rng, &room.cells(), dressing);
    }
    true
}

/// Makes `room` special: unless it overlaps another special room, or creatures shun it (or it is a teeming den, a tempting hoard,
/// or a room with secret doors) and one patrols through it. Its altar, if its feature is one, is
/// `altar` (an old altar without one). Returns whether it did.
pub(super) fn make(canvas: &mut Canvas, room: SpecialRoom, altar: Option<Altar>) -> bool {
    let effect = canvas.content.room_effect(room.effect);
    let patrolled = || {
        canvas.creatures.iter().any(|c| {
            let mut p = c.pos;
            room.contains(p)
                || c.route.iter().any(|d| {
                    p = p.step(*d);
                    room.contains(p)
                })
        })
    };
    if canvas.rooms.iter().any(|r| r.overlaps(&room))
        || ((effect.shunned
            || effect.swarm.is_some()
            || effect.hoard.is_some()
            || effect.secret_doors.is_some())
            && patrolled())
    {
        return false;
    }
    // A room with dressing and no wall to stand it by (a cave chamber in the open) stays plain.
    if effect.dressing.is_some() && super::dress::spots(canvas, &room.cells()).is_empty() {
        return false;
    }
    let feature = match effect.feature {
        Some(terrain) => match feature_cell(canvas, &room, terrain) {
            Some(at) => Some((at, terrain)),
            None => return false,
        },
        None => None,
    };
    if let Some((at, terrain)) = feature {
        canvas.set(at, terrain);
        // An altar's side is its record's, not the room's.
        let light = if Some(terrain) == canvas.content.altars().terrain {
            let altar = altar.unwrap_or(Altar::of(Alignment::Neutral));
            canvas.altars.insert(at, altar);
            canvas.content.altar_glow(&altar)
        } else {
            room.side.and_then(|side| effect.side_light(side))
        };
        if let Some(light) = light {
            canvas.lights.insert(at, light);
        }
    }
    canvas.rooms.push(room);
    true
}

/// A generated altar: its kind and faith drawn by the level's weights and `altar_faith`
/// (`Canvas::altar_odds`, [`Content::altar_table`]), one `below(total)` from `rng`.
pub(super) fn roll_altar(canvas: &Canvas, rng: &mut Rng) -> Altar {
    let (weights, faith) = canvas.altar_odds;
    let table = canvas.content.altar_table(&weights, faith);
    let roll = rng.below(crate::content::table_total(&table));
    crate::content::pick_altar(&table, roll).unwrap_or(Altar::of(Alignment::Neutral))
}

/// Where a room's feature goes: the cell of plain floor nearest the
/// middle of its box (ties by cell order) that nothing else holds (no stamp, light, creature or
/// patrol, trap, or object), that is no door's neighbour, and without which the room's walkable
/// cells stay joined; `None` when there is none. A feature not walked through stands through the
/// placement step (`place.rs`), which nudges it to the nearest such cell that cuts no way.
fn feature_cell(canvas: &Canvas, room: &SpecialRoom, terrain: TerrainId) -> Option<Pos> {
    let content = canvas.content;
    let cells = room.cells();
    let middle = Pos::new((room.min.x + room.max.x) / 2, (room.min.y + room.max.y) / 2);
    let walked: Vec<Pos> = (canvas.creatures.iter())
        .flat_map(|c| {
            let mut p = c.pos;
            std::iter::once(p).chain(c.route.iter().map(move |d| {
                p = p.step(*d);
                p
            }))
        })
        .collect();
    let by_door = |p: Pos| {
        (Dir::ALL.iter()).any(|&d| {
            let q = p.step(d);
            canvas.terrain.in_bounds(q) && content.terrain(canvas.get(q)).is_door()
        })
    };
    let mut free: Vec<Pos> = (cells.iter().copied())
        .filter(|&p| canvas.is_free_floor(p) && !walked.contains(&p))
        .filter(|p| !canvas.traps.contains_key(p) && !canvas.objects.contains_key(p))
        .filter(|&p| !by_door(p))
        .collect();
    free.sort_by_key(|p| (p.dist2(middle), *p));
    let walkable: Vec<Pos> = (cells.iter().copied())
        .filter(|&p| canvas.is_walkable(p))
        .collect();
    let fits = |p: Pos| free.contains(&p) && joined(&walkable, p);
    let at = free.iter().copied().find(|&at| joined(&walkable, at))?;
    if content.terrain(terrain).walkable {
        return Some(at);
    }
    super::place::blocking(canvas, at, fits)
}

/// Whether `cells` less `without` are all joined to each other, 4-connected.
pub(super) fn joined(cells: &[Pos], without: Pos) -> bool {
    let open: Vec<Pos> = cells.iter().copied().filter(|&p| p != without).collect();
    let Some(&first) = open.first() else {
        return true;
    };
    let mut found = vec![first];
    let mut queue = VecDeque::from([first]);
    while let Some(p) = queue.pop_front() {
        for q in super::CARDINALS.map(|d| p.step(d)) {
            if open.contains(&q) && !found.contains(&q) {
                found.push(q);
                queue.push_back(q);
            }
        }
    }
    found.len() == open.len()
}

/// A cave's special rooms (module docs): each tried at [`CAVE_CHAMBERS`] chambers about middles
/// drawn among the free floor away from the arrival `up`, a room with secret doors, or a sealed
/// one, in a box of its own stamped into the rock (`treasury.rs`).
pub(super) fn cave_rooms(canvas: &mut Canvas, rng: &mut Rng, up: Pos) {
    let budget = budget(canvas, rng);
    fill(
        canvas,
        rng,
        (budget, CAVE_CHAMBERS),
        |canvas, rng, effect, _| {
            let e = canvas.content.room_effect(effect);
            if e.secret_doors.is_some() || e.sealed.is_some() {
                return super::treasury::stamp(canvas, rng, effect);
            }
            let middles: Vec<Pos> = (canvas.cells())
                .filter(|p| canvas.is_free_floor(*p) && p.chebyshev(up) > AWAY)
                .filter(|p| !canvas.rooms.iter().any(|r| r.contains(*p)))
                .collect();
            let Some(&middle) = rng.pick(&middles) else {
                return false;
            };
            let floor = chamber(canvas, middle);
            if floor.len() < MIN_CHAMBER || !e.eligible(floor.len()) {
                return false;
            }
            // The rock around the floor belongs to it too, so its walls look as its floor does.
            let mut cells = floor.clone();
            for &p in &floor {
                for q in Dir::ALL.map(|d| p.step(d)) {
                    if canvas.terrain.in_bounds(q) && !canvas.is_walkable(q) {
                        cells.push(q);
                    }
                }
            }
            place(canvas, rng, SpecialRoom::blob(effect, cells))
        },
    );
}

/// The walkable cells (vaults left out) reachable from `middle` without leaving the circle of
/// [`CHAMBER_R2`] around it, 4-connected, in the order found.
fn chamber(canvas: &Canvas, middle: Pos) -> Vec<Pos> {
    let open =
        |p: Pos| canvas.is_walkable(p) && !canvas.is_stamped(p) && p.dist2(middle) <= CHAMBER_R2;
    let mut found = vec![middle];
    let mut queue = VecDeque::from([middle]);
    while let Some(p) = queue.pop_front() {
        for q in super::CARDINALS.map(|d| p.step(d)) {
            if open(q) && !found.contains(&q) {
                found.push(q);
                queue.push_back(q);
            }
        }
    }
    found
}
