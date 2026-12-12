//! The road through a local area of a road cell: from a junction near the middle out to every
//! road port (`ports.rs`: the place where the road crosses that side, which the square across
//! computes alike) and to the corner of every diagonal neighbouring road or location, two cells
//! wide, in gentle bends. Where it crosses water it becomes a bridge. A diagonal road crosses at
//! the corner's three rim cells and nowhere else on the rim, and every square meeting at that
//! corner opens them alike ([`open_corners`]).

use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use super::water::{course, line};
use crate::geom::{Dir, Pos};
use crate::rng::Rng;

/// How far the road runs straight in from its port, square to the side.
const STUB: i32 = 3;

/// Lays the road to the road `ports` and towards the diagonal `ways` (directions on the
/// overworld). Returns its junction.
pub(super) fn lay(land: &mut Land, rng: &mut Rng, ways: &[Dir], ports: &[Port]) -> Option<Pos> {
    lay_to(land, rng, ways, ports, None)
}

/// [`lay`], its junction `at` if given (a location's entrance, `placed.rs`), else drawn near the
/// middle.
pub(super) fn lay_to(
    land: &mut Land,
    rng: &mut Rng,
    ways: &[Dir],
    ports: &[Port],
    at: Option<Pos>,
) -> Option<Pos> {
    let corners: Vec<Dir> = (ways.iter().copied())
        .filter(|d| d.delta().0 != 0 && d.delta().1 != 0)
        .collect();
    let ports: Vec<Port> = (ports.iter().copied())
        .filter(|p| p.kind == PortKind::Road)
        .collect();
    if corners.is_empty() && ports.is_empty() {
        return None;
    }
    let (w, h) = (land.width(), land.height());
    let c = land.center();
    let junction = at.unwrap_or_else(|| Pos::new(c.x + rng.range(-4, 4), c.y + rng.range(-2, 2)));
    for port in ports {
        let cells = port.cells((w, h));
        let (ix, iy) = port.side.opposite().delta();
        let inward = |p: Pos, k: i32| Pos::new(p.x + ix * k, p.y + iy * k);
        let inner = inward(cells[0], STUB);
        // The bends stay off the rim: the rim has the road only at its port.
        wind(land, rng, junction, inner, false);
        for k in 0..=STUB {
            for &p in &cells {
                pave(land, inward(p, k), true);
            }
        }
    }
    // A diagonal road keeps crossing at the corner: it winds to the cell inside the corner, and
    // the corner's three rim cells are road (the corner rule, [`open_corners`]).
    for way in corners {
        let (dx, dy) = way.delta();
        let x = if dx < 0 { 1 } else { w - 2 };
        let y = if dy < 0 { 1 } else { h - 2 };
        wind(land, rng, junction, Pos::new(x, y), false);
        for p in corner_cells((w, h), way) {
            pave(land, p, true);
        }
    }
    Some(junction)
}

/// The road's rim cells and the stubs in from them, paved as [`lay`] paves them (the stub
/// `STUB` cells straight in from every road port, the three cells of every diagonal way's
/// corner), with no road between: for a road that ends at a place of the square's own (a
/// steading's yard, `steading.rs`), which joins them its own way. Returns the inner end of each,
/// where its way on starts. Draws nothing.
pub(super) fn stubs(land: &mut Land, ways: &[Dir], ports: &[Port]) -> Vec<Pos> {
    let (w, h) = (land.width(), land.height());
    let mut ends = Vec::new();
    for port in ports.iter().filter(|p| p.kind == PortKind::Road) {
        let cells = port.cells((w, h));
        let (ix, iy) = port.side.opposite().delta();
        let inward = |p: Pos, k: i32| Pos::new(p.x + ix * k, p.y + iy * k);
        for k in 0..=STUB {
            for &p in &cells {
                pave(land, inward(p, k), true);
            }
        }
        ends.push(inward(cells[0], STUB));
    }
    for way in (ways.iter()).filter(|d| d.delta().0 != 0 && d.delta().1 != 0) {
        let (dx, dy) = way.delta();
        for p in corner_cells((w, h), *way) {
            pave(land, p, true);
        }
        let x = if dx < 0 { 1 } else { w - 2 };
        let y = if dy < 0 { 1 } else { h - 2 };
        ends.push(Pos::new(x, y));
    }
    ends
}

/// The corner `corner` (NE, SE, SW, or NW) of a `w`×`h` square, and the rim cell beside it on
/// each of its two sides: where a diagonal road crosses.
fn corner_cells((w, h): (i32, i32), corner: Dir) -> [Pos; 3] {
    let (dx, dy) = corner.delta();
    let (x, y) = (
        if dx < 0 { 0 } else { w - 1 },
        if dy < 0 { 0 } else { h - 1 },
    );
    [Pos::new(x, y), Pos::new(x - dx, y), Pos::new(x, y - dy)]
}

/// **The corner rule** (docs/design/level-generators.md §7.3): where a diagonal road crosses a
/// corner of the square (`crossed`, from the overworld: between this cell and the diagonal one,
/// or between the two cells beside that corner), the corner's three rim cells are open in every
/// square meeting there, so the rims facing each other carry on: the road's own square paves
/// them (`lay`), the others lay open ground. Nothing else of a diagonal road reaches the rim.
pub(super) fn open_corners(land: &mut Land, crossed: &[Dir]) {
    let size = (land.width(), land.height());
    for &corner in crossed {
        for p in corner_cells(size, corner) {
            if land.claim(p) != Claim::Fixed {
                land.set(p, land.ground);
                land.set_claim(p, Claim::Fixed);
            }
        }
        let (dx, dy) = corner.delta();
        let [c, ..] = corner_cells(size, corner);
        land.claim_at_least(Pos::new(c.x - dx, c.y - dy), Claim::Clear);
    }
}

/// The side a road that ends in the square runs on towards as a trail, past its junction: the
/// one opposite its only way out (`ways`, directions on the overworld, and its road `ports`); a
/// road with several ways out or none has none.
pub(super) fn dead_end(ways: &[Dir], ports: &[Port]) -> Option<Dir> {
    let corners = ways.iter().filter(|d| d.delta().0 != 0 && d.delta().1 != 0);
    let sides = (ports.iter().filter(|p| p.kind == PortKind::Road)).map(|p| p.side);
    let exits: Vec<Dir> = corners.copied().chain(sides).collect();
    let [only] = exits[..] else {
        return None;
    };
    let (dx, dy) = only.delta();
    if dx != 0 && dy != 0 {
        Dir::from_delta(-dx, 0)
    } else {
        Some(only.opposite())
    }
}

/// A crossing's road (a bridge, a ford: `crossing.rs`), built straight, never wandering: each
/// road port's stub runs straight in ([`stubs`]); two ends (the ports on either bank) are joined
/// by one straight line, in one row when the ports lie on the crossing's line (`ports.rs`), and
/// more ends each run straight to the middle. Draws nothing. Returns its junction.
pub(super) fn straight(land: &mut Land, ways: &[Dir], ports: &[Port]) -> Option<Pos> {
    let ends = stubs(land, ways, ports);
    match ends[..] {
        [] => None,
        [a, b] => {
            segment(land, a, b, false);
            Some(Pos::new((a.x + b.x) / 2, (a.y + b.y) / 2))
        }
        _ => {
            let middle = land.center();
            for end in ends {
                segment(land, end, middle, false);
            }
            Some(middle)
        }
    }
}

/// A road from `from` to `to` in gentle bends, two cells wide; on the rim only if `rim`.
fn wind(land: &mut Land, rng: &mut Rng, from: Pos, to: Pos, rim: bool) {
    let points = course(rng, from, to, 1, 5);
    for pair in points.windows(2) {
        segment(land, pair[0], pair[1], rim);
    }
}

/// A straight road from `a` to `b`, two cells wide; on the rim only if `rim`.
fn segment(land: &mut Land, a: Pos, b: Pos, rim: bool) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    // Two cells wide: the second beside the first, across the way it runs.
    let side = if dx.abs() >= 2 * dy.abs() {
        (0, 1)
    } else {
        (1, 0)
    };
    for p in line(a, b) {
        for q in [p, Pos::new(p.x + side.0, p.y + side.1)] {
            pave(land, q, rim);
        }
    }
}

pub(super) fn pave(land: &mut Land, p: Pos, rim: bool) {
    if !land.in_bounds(p) || (!rim && land.on_edge(p)) {
        return;
    }
    // Over water, and over the bridge a road crossing it laid before, a bridge.
    let surface = if land.is_water(p) || land.get(p) == Some(land.kit.bridge) {
        land.kit.bridge
    } else {
        land.kit.road
    };
    land.set(p, surface);
    land.set_claim(p, Claim::Fixed);
    // Nothing grows right beside the road.
    for d in Dir::ALL {
        land.claim_at_least(p.step(d), Claim::Clear);
    }
}
