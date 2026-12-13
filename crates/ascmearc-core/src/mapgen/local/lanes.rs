//! Lanes: farmland's courses (docs/design/level-generators.md §6.5, §7.3). The map router gives a
//! lane port on each edge of the lane tree (`ports.rs`, `Lanes`): from each farmland cell to the
//! one neighbour nearer a road or a location. Each square lays its lane ports' rim cells and runs
//! a lane, one cell of dirt road, from each a few cells straight in and on to its junction (the
//! road's, else the middle) by the cheapest way. In farmland that way keeps to the field lines
//! (`farm.rs`): a cell inside a block costs more than any way round it beside the lines, so a lane
//! goes in among the crops only as far as its port and its junction make it, runs along the
//! hedges, and crosses a line square on, where it must. Laid `Fixed` with the other courses,
//! before the rim is sealed; it draws nothing.

use super::super::connect::cheapest_path;
use super::farm::Blocks;
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;

/// How far a lane runs straight in from its port, square to the side.
const STUB: i32 = 2;

/// What a lane pays to enter a cell: beside a field line, across a line, along a course already
/// laid (a stream, a road), which it keeps as it is, or inside a block, off the lines. INSIDE is
/// more than every other cell of the largest square (120 × 120) and its turn together (14,400 ×
/// 8), so a lane crosses as few cells inside blocks as it can, and only then is as short as it can
/// be; a path through every cell of that square still costs less than `u32::MAX`. Where the land
/// has no field lines, every cell not laid is PLAIN, dearer than ALONG.
const BESIDE: u32 = 1;
const ACROSS: u32 = 6;
const ALONG: u32 = 2;
const INSIDE: u32 = 1 << 17;
const PLAIN: u32 = 3;
/// What a lane pays to turn.
const TURN: u32 = 2;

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
                None => PLAIN,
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
        if let Some(path) = cheapest_path(w, h, &starts, cost, |p| p == to, TURN) {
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
