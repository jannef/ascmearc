//! A castle's roles by depth (#2694; docs/design/level-generators.md §3.1 step 6): the rooms of
//! the ranges take the roles of `[[castle.roles]]` (`data/generators.toml`) by how many doors
//! they lie from the floor's way in, counted over the room graph (`graph.rs`): guardrooms and
//! stores shallow, the kitchen beside the hall, the chapel and the armoury in the middle, the
//! lord's chambers and the strongroom deepest. A role is dressed as its room effect where one
//! fits and the floor's special rooms leave room for it (`special.rs`: a box room, the effect not
//! banned on the floor and eligible for the room; its roles in a drawn order), else with its
//! furniture (`dress.rs`).

use super::{Floor, Kind};
use crate::content::{CastleSpec, Dressing, RoomEffectId, SpecialRoom};
use crate::geom::{Dir, Pos};
use crate::mapgen::{Canvas, dress, special, treasury};
use crate::rng::Rng;

/// Gives the rooms of the ranges (not the rooms of the stairs) their roles, in the table's
/// order: each role `count` rooms (a draw) among those that suit it, drawn; a room's depth is
/// its doors from the way in, in percent of the deepest room of the ranges.
pub(super) fn assign(
    rng: &mut Rng,
    floor: &mut Floor,
    (depths, s): (&[u32], &CastleSpec),
    (up, down): (usize, Option<usize>),
) {
    let range: Vec<usize> = (0..floor.rooms.len())
        .filter(|&i| matches!(floor.rooms[i].kind, Kind::Range(_)))
        .filter(|&i| depths[i] != u32::MAX && i != up && Some(i) != down)
        .collect();
    let deepest = range.iter().map(|&i| depths[i]).max().unwrap_or(0).max(1);
    for (k, role) in s.roles.iter().enumerate() {
        let want = rng.range(role.count[0] as i32, role.count[1] as i32) as usize;
        let mut fit: Vec<usize> = (range.iter().copied())
            .filter(|&i| {
                let room = &floor.rooms[i];
                let depth = depths[i] * 100 / deepest;
                room.role.is_none()
                    && room.cells.len() >= role.least
                    && (role.depth[0]..=role.depth[1]).contains(&depth)
                    && beside(floor, s, i, role.beside.as_deref())
            })
            .collect();
        rng.shuffle(&mut fit);
        for i in fit.into_iter().take(want) {
            floor.rooms[i].role = Some(k);
        }
    }
}

/// Whether room `i` has a door to a room named `what` (its kind's name or its role's id).
fn beside(floor: &Floor, s: &CastleSpec, i: usize, what: Option<&str>) -> bool {
    let Some(what) = what else {
        return true;
    };
    (floor.links.iter())
        .filter_map(|l| match (l.room == i, l.corridor == i) {
            (true, _) => Some(l.corridor),
            (_, true) => Some(l.room),
            _ => None,
        })
        .any(|j| {
            let room = &floor.rooms[j];
            room.kind.label() == what || room.role.is_some_and(|k| s.roles[k].id == what)
        })
}

/// Dresses each room with a role, in a drawn order: its effect where one fits and the floor's
/// `budget` of special rooms is not spent ([`special::taken`]), else its furniture.
pub(super) fn dress(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (floor, s): (&Floor, &CastleSpec),
    budget: usize,
) {
    let mut roled: Vec<usize> = (0..floor.rooms.len())
        .filter(|&i| floor.rooms[i].role.is_some())
        .collect();
    rng.shuffle(&mut roled);
    for i in roled {
        let Some(k) = floor.rooms[i].role else {
            continue;
        };
        let role = &s.roles[k];
        let effect = (role.effect.as_deref()).and_then(|e| canvas.content.room_effects().id(e));
        let room = special::taken(canvas) < budget;
        if room && effect.is_some_and(|e| made(canvas, rng, floor, (i, e))) {
            continue;
        }
        let furniture = (role.furniture.as_ref())
            .and_then(|f| Some((canvas.content.terrain_id(&f.terrain)?, f)));
        if let Some((terrain, f)) = furniture {
            let dressing = Dressing {
                terrain,
                per_cells: f.per_cells,
                most: f.most,
            };
            dress::dress(canvas, rng, &floor.rooms[i].cells, dressing);
        }
    }
}

/// Makes room `i` special with `effect` if it fits there (module docs); whether it did.
fn made(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &Floor,
    (i, effect): (usize, RoomEffectId),
) -> bool {
    let room = &floor.rooms[i];
    let e = canvas.content.room_effect(effect);
    if !room.is_box() || canvas.room_odds.bans(effect) || e.sealed.is_some() {
        return false;
    }
    let cells = room
        .cells
        .iter()
        .filter(|p| canvas.is_walkable(**p))
        .count();
    let (min, max) = (room.min.step(Dir::NW), room.max.step(Dir::SE));
    let doors: Vec<Pos> = floor.doors(i).iter().map(|d| d.0).collect();
    let sealable = e.secret_doors.is_none() || treasury::fits_room(canvas, (min, max), &doors);
    e.eligible(cells)
        && special::allowed(canvas, e)
        && sealable
        && special::place(canvas, rng, SpecialRoom::rect(effect, min, max))
}
