//! The road through a local area of a road cell: from a junction near the middle out to every
//! road port (`ports.rs`: the place where the road crosses that side, which the square across
//! computes alike) and to the corner of every diagonal neighbouring road or location, two cells
//! wide, in gentle bends. Where it crosses water it becomes a bridge.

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
    let junction = Pos::new(c.x + rng.range(-4, 4), c.y + rng.range(-2, 2));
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
    // A diagonal road keeps crossing at the corner cell.
    for way in corners {
        let end = match way {
            Dir::NE => Pos::new(w - 2, 0),
            Dir::SE => Pos::new(w - 2, h - 1),
            Dir::SW => Pos::new(0, h - 1),
            _ => Pos::new(0, 0),
        };
        wind(land, rng, junction, end, true);
    }
    Some(junction)
}

/// A road from `from` to `to` in gentle bends, two cells wide; on the rim only if `rim`.
fn wind(land: &mut Land, rng: &mut Rng, from: Pos, to: Pos, rim: bool) {
    let points = course(rng, from, to, 1, 5);
    for pair in points.windows(2) {
        let (dx, dy) = (pair[1].x - pair[0].x, pair[1].y - pair[0].y);
        // Two cells wide: the second beside the first, across the way it runs.
        let side = if dx.abs() >= 2 * dy.abs() {
            (0, 1)
        } else {
            (1, 0)
        };
        for p in line(pair[0], pair[1]) {
            for q in [p, Pos::new(p.x + side.0, p.y + side.1)] {
                pave(land, q, rim);
            }
        }
    }
}

fn pave(land: &mut Land, p: Pos, rim: bool) {
    if !land.in_bounds(p) || (!rim && land.on_edge(p)) {
        return;
    }
    let surface = if land.is_water(p) {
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
