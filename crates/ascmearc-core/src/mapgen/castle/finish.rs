//! The last of a castle floor (#2694; `mod.rs` step 9): loops, sconces, patrols, locked dead
//! ends, and the special rooms and a shop on the rooms the roles left plain.

use super::site::{BAILEY, INNER, PASSAGE};
use super::{Floor, Kind, Room, door};
use crate::content::{CastleSpec, ObjectId, RoomEffectDef, SpecialRoom};
use crate::door::{Key, Lock};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::mapgen::{CARDINALS, Canvas, Needs, loops, place, shop, special, treasury};
use crate::object::Stack;
use crate::rng::Rng;

/// Loops (step 9, `loops.rs`): doors cut where they save a long walk, through the walls between
/// the rooms and the inner wall only; each links its two rooms.
pub(super) fn cut_loops(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &mut Floor,
    (up, s): (Pos, &CastleSpec),
) {
    let site = floor.site;
    let pal = canvas.pal;
    let fits = |_: &Canvas, o: &loops::Opening| {
        (o.cells.iter()).all(|q| matches!(site.ring[*q], INNER | BAILEY))
    };
    let cut = |canvas: &mut Canvas, o: &loops::Opening| {
        let terrain = match o.cells.len() {
            1 => door(pal, rng, s),
            _ => pal.floor,
        };
        for &q in &o.cells {
            canvas.set(q, terrain);
        }
    };
    for o in loops::open(canvas, up, &s.loops, fits, cut) {
        let (a, b) = o.sides();
        if let (Some(a), Some(b)) = (floor.room_at(a), floor.room_at(b))
            && a != b
        {
            floor.link(canvas, (a, b), o.cells[0], o.dir);
        }
    }
}

/// Sconces (step 9): in a room lit (the arrival's always, any other but the passage and the
/// vaults with `lit_chance`), one a 40 cells (one to six), in its corners first and then along
/// its walls, none by a door and each where it cuts no way; a lamp where none stands.
pub(super) fn light(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &Floor,
    up_room: usize,
    s: &CastleSpec,
) {
    for (i, room) in floor.rooms.iter().enumerate() {
        if matches!(room.kind, Kind::Passage | Kind::Vault) {
            continue;
        }
        if i != up_room && !rng.chance(s.lit_chance) {
            continue;
        }
        let want = (room.cells.len() / 40).clamp(1, 6);
        let walls = |p: Pos| {
            (CARDINALS.iter())
                .filter(|d| !canvas.is_passable(p.step(**d)))
                .count()
        };
        let mut spots: Vec<Pos> = room
            .cells
            .iter()
            .copied()
            .filter(|p| walls(*p) >= 2)
            .collect();
        let along = room.cells.iter().copied();
        spots.extend(along.filter(|p| walls(*p) == 1 && (p.x + p.y) % 7 == 0));
        let first = rng.index(spots.len().max(1));
        let mut placed: Vec<Pos> = Vec::new();
        for k in 0..spots.len() {
            let p = spots[(first + k) % spots.len()];
            if placed.len() >= want {
                break;
            }
            let free = canvas.is_free_floor(p)
                && !floor.by_door(p)
                && placed.iter().all(|q| q.chebyshev(p) > 4)
                && !place::cuts(&*canvas, p);
            if free {
                canvas.set(p, canvas.pal.sconce);
                placed.push(p);
            }
        }
        if placed.is_empty() {
            let free: Vec<Pos> = (room.cells.iter().copied())
                .filter(|p| canvas.is_free_floor(*p))
                .collect();
            if let Some(&p) = rng.pick(&free) {
                canvas.lights.insert(p, canvas.pal.lamp);
            }
        }
    }
}

/// Patrols (step 9), of the branch's `creatures`: one walks the wall passage's lap, where the
/// lap is whole; up to two walk back and forth across rooms other than the arrival's.
pub(super) fn patrols(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &Floor,
    up_room: usize,
    needs: Needs,
) {
    if needs.creatures.is_empty() {
        return;
    }
    if let Some((start, route)) = lap(canvas, floor)
        && let Some(&creature) = rng.pick(needs.creatures)
    {
        canvas.add_patrol(creature, start, route);
    }
    let mut rooms: Vec<usize> = (0..floor.rooms.len())
        .filter(|&i| i != up_room && floor.rooms[i].is_box())
        .filter(|&i| {
            matches!(
                floor.rooms[i].kind,
                Kind::Range(_) | Kind::Hall | Kind::Ward
            )
        })
        .collect();
    rng.shuffle(&mut rooms);
    for i in rooms.into_iter().take(rng.range(0, 2) as usize) {
        let Some(&creature) = rng.pick(needs.creatures) else {
            return;
        };
        let room = &floor.rooms[i];
        let k = (room.max.x - room.min.x).max(0) as usize;
        let route = (std::iter::repeat_n(Dir::E, k))
            .chain(std::iter::repeat_n(Dir::W, k))
            .collect();
        let y = (room.min.y + room.max.y) / 2;
        canvas.add_patrol(creature, Pos::new(room.min.x, y), route);
    }
}

/// A walk round the wall passage (its ring's walkable cells, through the towers), back to its
/// first free cell: each step to the next cell of the ring with the fewest ways on. `None` when
/// it does not close or leaves half the ring out (a block in the passage).
fn lap(canvas: &Canvas, floor: &Floor) -> Option<(Pos, Vec<Dir>)> {
    let site = floor.site;
    let on = |p: Pos| site.ring.get(p) == Some(&PASSAGE) && canvas.is_walkable(p);
    let total = canvas.cells().filter(|p| on(*p)).count();
    let start = canvas
        .cells()
        .find(|p| on(*p) && canvas.is_free_floor(*p))?;
    let mut seen = Grid::new(canvas.width(), canvas.height(), false);
    seen[start] = true;
    let (mut at, mut route) = (start, Vec::new());
    let onward = |seen: &Grid<bool>, p: Pos| {
        (CARDINALS.iter())
            .filter(|d| on(p.step(**d)) && !seen[p.step(**d)])
            .count()
    };
    while let Some(d) = (CARDINALS.into_iter())
        .filter(|d| on(at.step(*d)) && !seen[at.step(*d)])
        .min_by_key(|d| onward(&seen, at.step(*d)))
    {
        at = at.step(d);
        seen[at] = true;
        route.push(d);
    }
    let home = CARDINALS.into_iter().find(|d| at.step(*d) == start)?;
    route.push(home);
    (route.len() * 2 >= total).then_some((start, route))
}

/// Locks up to `most` rooms of the ranges with one door (not a room of the stairs) with the
/// lock `key` opens, and leaves the key on free floor in a room of the ranges or the great
/// spaces not locked.
pub(super) fn lock_rooms(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &Floor,
    stairs: [Option<usize>; 2],
    (key, most): (ObjectId, usize),
) {
    let lock = match canvas.content.object(key).key {
        Some(Key::Lock(ref id)) => Lock::new(Some(id)),
        _ => Lock::new(None),
    };
    let mut dead: Vec<usize> = (0..floor.rooms.len())
        .filter(|&i| matches!(floor.rooms[i].kind, Kind::Range(_)))
        .filter(|&i| !stairs.contains(&Some(i)) && floor.doors(i).len() == 1)
        .collect();
    rng.shuffle(&mut dead);
    let locked: Vec<usize> = dead
        .into_iter()
        .take(rng.range(0, most as i32) as usize)
        .collect();
    if locked.is_empty() {
        return;
    }
    let open: Vec<usize> = (0..floor.rooms.len())
        .filter(|i| !locked.contains(i))
        .filter(|&i| {
            matches!(
                floor.rooms[i].kind,
                Kind::Range(_) | Kind::Hall | Kind::Ward
            )
        })
        .collect();
    let Some(&i) = rng.pick(&open) else {
        return;
    };
    let free: Vec<Pos> = (floor.rooms[i].cells.iter().copied())
        .filter(|p| canvas.is_free_floor(*p))
        .collect();
    let Some(&at) = rng.pick(&free) else {
        return;
    };
    canvas.objects.insert(at, vec![Stack::one(key)]);
    for i in locked {
        let (door, _) = floor.doors(i)[0];
        canvas.set(door, canvas.pal.door_closed);
        canvas.locks.insert(door, lock.clone());
    }
}

/// The rooms of the ranges the roles left plain, boxes, may be special (as on a rooms floor):
/// the room with its walls and doors.
pub(super) fn special_rooms(canvas: &mut Canvas, rng: &mut Rng, floor: &Floor, up_room: usize) {
    for (i, room) in floor.rooms.iter().enumerate() {
        if room.role.is_some() || i == up_room || !plain(canvas, room) {
            continue;
        }
        if !special::roll(canvas, rng) {
            continue;
        }
        let (min, max) = (room.min.step(Dir::NW), room.max.step(Dir::SE));
        let cells = room
            .cells
            .iter()
            .filter(|p| canvas.is_walkable(**p))
            .count();
        let doors: Vec<Pos> = floor.doors(i).iter().map(|d| d.0).collect();
        let sealable = |e: &RoomEffectDef| {
            (e.secret_doors.is_none() || treasury::fits_room(canvas, (min, max), &doors))
                && (e.sealed.is_none() || treasury::fits_box(canvas, e))
        };
        let Some((effect, whole)) = special::pick(canvas, rng, cells, sealable) else {
            continue;
        };
        if canvas.content.room_effect(effect).sealed.is_some() {
            treasury::stamp(canvas, rng, effect);
            continue;
        }
        special::place(canvas, rng, SpecialRoom::rect(effect, min, max), whole);
    }
}

/// Whether `room` is a plain box of a range: no role, no special room over it.
fn plain(canvas: &Canvas, room: &Room) -> bool {
    matches!(room.kind, Kind::Range(_))
        && room.role.is_none()
        && room.is_box()
        && !canvas.rooms.iter().any(|r| r.contains(room.min))
}

/// A shop, rarely, in a plain room of a range with one door (`shop.rs`).
pub(super) fn shops(canvas: &mut Canvas, rng: &mut Rng, floor: &Floor, up_room: usize) {
    let candidates: Vec<shop::Candidate> = (floor.rooms.iter().enumerate())
        .filter(|&(i, r)| i != up_room && plain(canvas, r))
        .filter_map(|(i, r)| {
            let doors = floor.doors(i);
            let &[(door, out)] = doors.as_slice() else {
                return None;
            };
            (!canvas.locks.contains_key(&door)).then_some(shop::Candidate {
                min: r.min,
                max: r.max,
                door,
                out,
            })
        })
        .collect();
    shop::place(canvas, rng, &candidates);
}
