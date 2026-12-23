//! A corridor between two rooms: dug through rock from a door of the one to a door of the other, or
//! into a corridor the other has already.

use crate::search::{cheapest_path_out, flood};
use crate::{Dir, Pos};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

/// What it costs to end in a corridor of the other room's and not at a door: dear enough that most
/// rooms are walked through, and less than a second corridor beside the first.
const MEET: u32 = 8;

/// What a cell is to a corridor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Dug already, and in no room.
    Floor,
    /// Rock, and what it costs to dig.
    Rock(u32),
    /// Never dug: a room's own cells and walls, the floor's edge.
    Shut,
}

/// A door, and the way out of its room.
pub type Door = (Pos, Dir);

/// A corridor as [`dig`] found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corridor {
    /// Its cells, those that are floor already with them, the doors not.
    pub cells: Vec<Pos>,
    /// The door it leaves by.
    pub from: Door,
    /// The door it ends at; none if it runs into a corridor.
    pub to: Option<Door>,
}

/// The cheapest corridor on a floor of `size` from one of the doors `from`, all on one side of a
/// room and each with what it costs to take, to one of the doors `to`, or into a corridor that
/// reaches one of `joined`, the doors the far room has already. Each bend costs `turn`.
pub fn dig(
    (w, h): (i32, i32),
    from: &[(Door, u32)],
    (to, joined): (&[Door], &[Door]),
    ground: impl Fn(Pos) -> Ground,
    turn: u32,
) -> Option<Corridor> {
    let front = |(door, out): Door| door.step(out);
    let starts: Vec<(Pos, u32)> = from.iter().map(|(d, cost)| (front(*d), *cost)).collect();
    let out = from.first().map(|((_, out), _)| *out);
    let goals: BTreeMap<Pos, Dir> = to.iter().copied().collect();
    let ends = joined.iter().map(|d| front(*d));
    let net = flood(w, h, ends, |p| ground(p) == Ground::Floor);
    let cost = |p: Pos| match ground(p) {
        Ground::Shut => goals.contains_key(&p).then_some(1),
        _ if net[p] => Some(MEET),
        Ground::Floor => Some(1),
        Ground::Rock(cost) => Some(cost),
    };
    let goal = |p: Pos| goals.contains_key(&p) || net[p];
    let mut cells = cheapest_path_out(w, h, (&starts, out), cost, goal, turn)?;
    let from = from
        .iter()
        .find(|(d, _)| cells.first() == Some(&front(*d)))?
        .0;
    let to = cells.last().and_then(|p| goals.get_key_value(p));
    let to = to.map(|(p, out)| (*p, *out));
    if to.is_some() {
        cells.pop();
    }
    Some(Corridor { cells, from, to })
}
