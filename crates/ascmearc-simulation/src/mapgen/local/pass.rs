//! The pass's way through the rock (docs/design/continuous-world.md §9.2, the design's O15): a
//! cut from every port the land beside lays on the pass's sides (`ports.rs`, the land's own
//! ports, read from the map and the seed, never from a neighbour's cells) to a junction inside,
//! and, where the ports lie on one side only, on to the rim of the side opposite, the way the
//! pass leads on (Beorggeat's mouth on the north, where the Ascmearc begins). The rest of the
//! square is rock (`mapgen/fill.rs`).

use super::Setting;
use super::fall;
use super::ports::{self, Port};
use super::water::{course, line4};
use crate::content::Content;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;

/// How far the cut runs straight in from a port or its mouth, square to the side.
const STUB: i32 = 3;
/// How many cells wide its mouth is on the rim.
const MOUTH: i32 = 3;

/// The ports the land beside square `pos` of campaign `campaign`'s surface lays on the edges
/// it shares with it for `seed`, as `pos` sees them (on its own sides), for a `size` square,
/// their streams read from the run's `fall`.
pub(in crate::mapgen) fn ports_toward(
    content: &Content,
    (campaign, seed): (&str, u64),
    (pos, fall): (Pos, &fall::Fall),
    size: (i32, i32),
) -> Vec<Port> {
    let mut found = Vec::new();
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        let Some(area) = super::world_area(content, campaign, pos.step(side)) else {
            continue;
        };
        let setting = Setting::read(content, &area, seed, size);
        let streams = fall.at(area.pos);
        let theirs = ports::route_in(content, &area, &setting, &streams, Some(campaign));
        found.extend(
            (theirs.into_iter())
                .filter(|p| p.side == side.opposite())
                .map(|p| Port { side, ..p }),
        );
    }
    found
}

/// The cells of the way cut through the pass `id` (`local:x,y`, square `pos`) of campaign
/// `campaign` for `seed`, a `size` square (module docs): three cells wide inside, on the rim only
/// at the land's ports and the mouth; and the mouth's cells on the rim (none where the land's
/// ports lie on more than one side). Drawn from the square's map stream (`map/<id>`); the run's
/// `fall` gives the land's streams beside it.
pub(in crate::mapgen) fn way(
    content: &Content,
    (campaign, seed): (&str, u64),
    (id, pos): (&str, Pos),
    size: (i32, i32),
    fall: &fall::Fall,
) -> (Grid<bool>, Vec<Pos>) {
    let (w, h) = size;
    let mut cut = Grid::new(w, h, false);
    let ports = ports_toward(content, (campaign, seed), (pos, fall), size);
    let mut ends: Vec<Port> = ports.clone();
    let mut sides: Vec<Dir> = ports.iter().map(|p| p.side).collect();
    sides.dedup();
    let mut mouth = Vec::new();
    // Ports on one side only: the pass leads on through the side opposite.
    if let [only] = sides[..] {
        let side = only.opposite();
        let len = ports::length(size, side);
        let h = crate::rng::lattice(seed, "pass_mouth", 0, (pos.x, pos.y));
        let at = len / 4 + (h % (len / 2 - MOUTH) as u64) as i32;
        let port = Port {
            side,
            kind: ports::PortKind::Way,
            at,
            width: MOUTH,
        };
        mouth = port.cells(size);
        ends.push(port);
    }
    if ends.is_empty() {
        return (cut, mouth);
    }
    let mut rng = Rng::map(seed, id, 0);
    let c = Pos::new(w / 2, h / 2);
    let junction = Pos::new(c.x + rng.range(-8, 8), c.y + rng.range(-8, 8));
    let inside = |p: Pos| Pos::new(p.x.clamp(2, w - 3), p.y.clamp(2, h - 3));
    for end in ends {
        let cells = end.cells(size);
        let (ix, iy) = end.side.opposite().delta();
        for k in 0..=STUB {
            for p in &cells {
                cut[Pos::new(p.x + ix * k, p.y + iy * k)] = true;
            }
        }
        let from = Pos::new(cells[0].x + ix * STUB, cells[0].y + iy * STUB);
        let points: Vec<Pos> = (course(&mut rng, from, junction, 2, 10).into_iter())
            .map(inside)
            .collect();
        for pair in points.windows(2) {
            for p in line4(pair[0], pair[1]) {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let q = inside(Pos::new(p.x + dx, p.y + dy));
                        cut[q] = true;
                    }
                }
            }
        }
    }
    (cut, mouth)
}
