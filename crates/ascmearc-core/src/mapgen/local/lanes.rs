//! Lanes: farmland's courses (docs/design/level-generators.md §6.5, §7.3). The map router gives a
//! lane port on every edge between two cells of a land grown as fields, and between such a cell
//! and a road or a location (`ports.rs`); each square lays its lane ports' rim cells and runs a
//! lane, one cell of dirt road, from each a few cells straight in and on to its junction (the
//! road's, else the middle) by the cheapest way, which in farmland keeps beside the field lines
//! (`farm.rs`), so a lane runs along a hedge and crosses one only where it must. Laid `Fixed`
//! with the other courses, before the rim is sealed; it draws nothing.

use super::super::connect::cheapest_path;
use super::farm::Blocks;
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;

/// How far a lane runs straight in from its port, square to the side.
const STUB: i32 = 2;

/// What a lane pays to enter a cell: beside a field line, inside a block, across a line, or
/// along a course already laid (a stream, a road), which it keeps as it is.
const BESIDE: u32 = 1;
const INSIDE: u32 = 3;
const ACROSS: u32 = 6;
const ALONG: u32 = 2;

/// Lays the lanes to the lane `ports`, joining them at `to`; along the field lines of `blocks`
/// where the land has them.
pub(super) fn lay(land: &mut Land, ports: &[Port], blocks: Option<Blocks>, to: Pos) {
    let (w, h) = (land.width(), land.height());
    let world = land.world;
    // The field lines over the square, read once: the cheapest path asks of each cell often.
    let lines = blocks.map(|b| {
        let cells = land.cells().map(|p| b.on_line(world.cell(p))).collect();
        Grid::from_vec(w, h, cells)
    });
    let line = |p: Pos| {
        lines
            .as_ref()
            .is_some_and(|g| g.get(p).copied().unwrap_or(false))
    };
    for port in ports.iter().filter(|p| p.kind == PortKind::Lane) {
        let (ix, iy) = port.side.opposite().delta();
        let mut lane: Vec<Pos> = Vec::new();
        for &rim in &port.cells((w, h)) {
            lane.extend((0..=STUB).map(|k| Pos::new(rim.x + ix * k, rim.y + iy * k)));
        }
        let starts: Vec<(Pos, u32)> = lane.last().map(|p| (*p, 0)).into_iter().collect();
        let cost = |p: Pos| {
            if land.on_edge(p) {
                return None;
            }
            if land.is_laid(p) {
                return land.is_walkable(p).then_some(ALONG);
            }
            Some(match blocks {
                None => INSIDE,
                Some(_) if line(p) => ACROSS,
                Some(_)
                    if [Dir::N, Dir::E, Dir::S, Dir::W]
                        .iter()
                        .any(|d| line(p.step(*d))) =>
                {
                    BESIDE
                }
                Some(_) => INSIDE,
            })
        };
        if let Some(path) = cheapest_path(w, h, &starts, cost, |p| p == to, 2) {
            lane.extend(path);
        }
        for p in lane {
            if land.in_bounds(p) && !land.is_laid(p) {
                land.set(p, land.kit.road);
                land.set_claim(p, Claim::Fixed);
            }
        }
    }
}
