//! Ports: where a course crosses the edge between two squares (docs/design/level-generators.md
//! §7.3).
//!
//! A port is a place along one of a square's four straight sides and a width, a pure function of
//! the world: the run seed, the edge (its two overworld cells, the smaller first), the course's
//! kind, and the river and lake bands that lie along the edge's ends. Both squares of an edge
//! compute the same ports and neither generates the other: the bands come first (each square
//! asks the world what its own and its neighbour's band cover of the edge, `water::Bands`), then
//! each kind's port is drawn by a hash among the edge's cells no band covers, the kinds in a
//! fixed order ([`PortKind::ALL`]), each keeping [`GAP`] cells from those before it. Each square
//! lays its ports on its rim first ([`lay`] for ways, `road.rs` for roads), then joins them the
//! way it does.
//!
//! The **map** router decides which edges a course crosses from the hand-made overworld: a road
//! port where both cells are road (or one a location), and a way, two cells of open ground, on
//! every edge between two walkable cells, and towards a walkable corner neighbour, so every square
//! keeps a way out ([`route`]).

use super::land::{Claim, Land};
use super::water::Bands;
use super::{SIZE, Setting};
use crate::content::{Content, LocalArea};
use crate::geom::{Dir, Pos};

/// What crosses an edge at a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortKind {
    /// A road, two cells wide.
    Road,
    /// A way: two cells of open ground, on every edge between two walkable cells.
    Way,
}

impl PortKind {
    /// Every kind, in the order they are placed on an edge.
    pub const ALL: [PortKind; 2] = [PortKind::Road, PortKind::Way];

    /// The kind's name in `gen --edge` (`road`, `way`).
    pub fn id(self) -> &'static str {
        match self {
            PortKind::Road => "road",
            PortKind::Way => "way",
        }
    }

    /// The kind named `id`.
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// How many rim cells its port takes.
    pub fn width(self) -> i32 {
        2
    }
}

/// A course crossing side `side` (N, E, S, or W) of a square: its cells along that side start
/// `at` cells from the side's west or north end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub side: Dir,
    pub kind: PortKind,
    pub at: i32,
}

impl Port {
    /// The port's cells on the rim of a `size` square, in order along the side.
    pub fn cells(self, size: (i32, i32)) -> Vec<Pos> {
        (self.at..self.at + self.kind.width())
            .map(|o| rim_cell(size, self.side, o))
            .collect()
    }
}

/// Rim cells kept between a port and either end of its side: the corners belong to two sides,
/// and a diagonal road crosses there.
const END: i32 = 3;

/// Cells kept between two ports on one edge.
pub(super) const GAP: i32 = 4;

/// The cell `o` cells along side `side` (from its west or north end) of a `size` square.
pub(super) fn rim_cell((w, h): (i32, i32), side: Dir, o: i32) -> Pos {
    match side {
        Dir::N => Pos::new(o, 0),
        Dir::S => Pos::new(o, h - 1),
        Dir::W => Pos::new(0, o),
        _ => Pos::new(w - 1, o),
    }
}

/// How many cells long side `side` of a `size` square is.
pub(super) fn length((w, h): (i32, i32), side: Dir) -> i32 {
    match side {
        Dir::N | Dir::S => w,
        _ => h,
    }
}

/// The edge on side `side` of overworld cell `pos`, as a key both its cells compute alike: 0
/// for an edge running north–south (a cell's east or west side), 1 for one running east–west,
/// and the smaller of its two cells (the west or north one).
fn edge_key(pos: Pos, side: Dir) -> (u32, (i32, i32)) {
    let other = pos.step(side);
    let (first, across) = match side {
        Dir::E | Dir::W => (if other.x < pos.x { other } else { pos }, 0),
        _ => (if other.y < pos.y { other } else { pos }, 1),
    };
    (across, (first.x, first.y))
}

/// The straight sides, in the order ports are listed.
const SIDES: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];

/// The two corners of side `side`: the one at its west or north end, then the other.
fn corners(side: Dir) -> [Dir; 2] {
    match side {
        Dir::N => [Dir::NW, Dir::NE],
        Dir::S => [Dir::SW, Dir::SE],
        Dir::W => [Dir::NW, Dir::SW],
        _ => [Dir::NE, Dir::SE],
    }
}

/// The offsets along a side where a way may start: anywhere (`None`), or within the quarter of
/// the side at its west or north end (`Some(false)`) or its other end (`Some(true)`).
type End = Option<bool>;

/// The ports the routers give the square of `area` (whose overworld `setting` describes) on its
/// four straight sides, side by side in the order N, E, S, W.
///
/// **Which sides keep a way out** (docs/design/level-generators.md §7.5), in order: (1) a way on
/// every side whose neighbour is walkable; (2) a way on every other side one of whose corner
/// neighbours is walkable, at that corner's end of the side (the overworld is walked diagonally
/// too); (3) if that leaves none, one way on one side, chosen by a hash of the cell. A way on a
/// side with no square across it is plain open ground on the rim, placed by the same hash. The
/// map's rim has none.
pub(super) fn route(content: &Content, area: &LocalArea<'_>, setting: &Setting) -> Vec<Port> {
    let seed = setting.world.seed;
    let bands = Bands::of(setting, SIZE);
    let walkable = |d: Dir| (area.neighbor(d)).is_some_and(|t| content.terrain(t).walkable);
    // The bands over each side, this square's and its neighbour's on the facing rim.
    let covered: Vec<(Dir, Vec<bool>)> = (SIDES.iter())
        .filter(|side| area.neighbor(**side).is_some())
        .map(|&side| {
            let theirs = (content.local_area_at(area.overworld, area.pos.step(side)))
                .map(|beside| Setting::read(content, &beside, seed));
            let theirs = theirs.as_ref().map(|s| Bands::of(s, SIZE));
            let under = (0..length(SIZE, side))
                .map(|o| {
                    bands.covers(rim_cell(SIZE, side, o))
                        || (theirs.as_ref())
                            .is_some_and(|b| b.covers(rim_cell(SIZE, side.opposite(), o)))
                })
                .collect();
            (side, under)
        })
        .collect();
    let on = |side: Dir, kinds: &[PortKind], end: End| {
        let Some((_, under)) = covered.iter().find(|(s, _)| *s == side) else {
            return Vec::new();
        };
        let key = edge_key(area.pos, side);
        let covered = |o: i32| under.get(o as usize).copied().unwrap_or(true);
        place(seed, key, (side, length(SIZE, side)), kinds, (covered, end))
    };
    let mut ports = Vec::new();
    for side in SIDES {
        let mut kinds = Vec::new();
        if setting.roads.contains(&side) {
            kinds.push(PortKind::Road);
        }
        if walkable(side) {
            kinds.push(PortKind::Way);
        }
        ports.extend(on(side, &kinds, None));
        if !walkable(side) {
            for (end, corner) in corners(side).into_iter().enumerate() {
                if walkable(corner) {
                    ports.extend(on(side, &[PortKind::Way], Some(end == 1)));
                }
            }
        }
    }
    if !ports.iter().any(|p| p.kind == PortKind::Way) {
        let (x, y) = (area.pos.x, area.pos.y);
        let first = crate::rng::lattice(seed, "way_out", 2, (x, y)) % 4;
        if let Some(way) = (0..4)
            .map(|i| SIDES[((first + i) % 4) as usize])
            .find_map(|side| on(side, &[PortKind::Way], None).pop())
        {
            ports.push(way);
        }
    }
    ports.sort_by_key(|p| SIDES.iter().position(|s| *s == p.side));
    ports
}

/// Places `kinds` (in [`PortKind::ALL`]'s order) on side `side`, `len` cells long, of the edge
/// `key`: each among the offsets whose cells `covered` says no band covers, at least [`END`]
/// from the side's ends and [`GAP`] from the ports before it, a way within the quarter of the
/// side at `end` if it names one, drawn by a hash of the seed, the edge, and the kind. A road
/// keeps to the middle half of the side where it can.
fn place(
    seed: u64,
    (across, cell): (u32, (i32, i32)),
    (side, len): (Dir, i32),
    kinds: &[PortKind],
    (covered, end): (impl Fn(i32) -> bool, End),
) -> Vec<Port> {
    let mut placed: Vec<Port> = Vec::new();
    for kind in PortKind::ALL.into_iter().filter(|k| kinds.contains(k)) {
        let width = kind.width();
        let apart = |o: i32| {
            placed
                .iter()
                .all(|q| o + width + GAP <= q.at || q.at + q.kind.width() + GAP <= o)
        };
        let at_end = |o: i32| match end {
            None => true,
            Some(false) => o < len / 4,
            Some(true) => o + width > len - len / 4,
        };
        let open: Vec<i32> = (END..=len - END - width)
            .filter(|o| (*o..*o + width).all(|i| !covered(i)) && apart(*o) && at_end(*o))
            .collect();
        let middle: Vec<i32> = (open.iter().copied())
            .filter(|o| kind == PortKind::Road && *o >= len / 4 && *o + width <= len - len / 4)
            .collect();
        let pool = if middle.is_empty() { open } else { middle };
        if pool.is_empty() {
            continue;
        }
        let name = format!("port_{}", kind.id());
        let h = crate::rng::lattice(seed, &name, across, cell);
        let at = pool[(h % pool.len() as u64) as usize];
        placed.push(Port { side, kind, at });
    }
    placed
}

/// `ports` with the sides `requested` names replaced by its ports (`gen --edge`).
pub(super) fn overridden(ports: Vec<Port>, requested: &[Port]) -> Vec<Port> {
    let named = |side: Dir| requested.iter().any(|r| r.side == side);
    (ports.into_iter().filter(|p| !named(p.side)))
        .chain(requested.iter().copied())
        .collect()
}

/// Lays the way ports: open ground on the rim, laid for good, and nothing in the way of the
/// cell inside it. (Roads lay their own, `road.rs`.)
pub(super) fn lay(land: &mut Land, ports: &[Port]) {
    let size = (land.width(), land.height());
    for port in ports.iter().filter(|p| p.kind == PortKind::Way) {
        let inward = port.side.opposite();
        for p in port.cells(size) {
            land.set(p, land.ground);
            land.set_claim(p, Claim::Fixed);
            land.claim_at_least(p.step(inward), Claim::Clear);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_cells_of_an_edge_key_it_alike() {
        let (a, b) = (Pos::new(4, 7), Pos::new(5, 7));
        assert_eq!(edge_key(a, Dir::E), edge_key(b, Dir::W));
        let (c, d) = (Pos::new(4, 7), Pos::new(4, 8));
        assert_eq!(edge_key(c, Dir::S), edge_key(d, Dir::N));
        assert_ne!(edge_key(a, Dir::E), edge_key(c, Dir::S));
    }

    #[test]
    fn ports_keep_off_bands_and_apart() {
        // A band over the side's first 15 cells.
        let kinds = [PortKind::Way, PortKind::Road];
        for cell in 0..200 {
            let ports = place(3, (0, (cell, 9)), (Dir::E, 40), &kinds, (|o| o < 15, None));
            assert_eq!(ports.len(), 2, "{ports:?}");
            assert_eq!(ports[0].kind, PortKind::Road, "roads first");
            for p in &ports {
                assert!(p.at >= 15 && p.at + 2 <= 40 - END, "{p:?}");
            }
            let (a, b) = (ports[0].at, ports[1].at);
            assert!(a + 2 + GAP <= b || b + 2 + GAP <= a, "{ports:?}");
        }
        // No room at all: no port.
        assert!(place(3, (0, (1, 1)), (Dir::N, 80), &kinds, (|_| true, None)).is_empty());
        // At one end: within its quarter.
        for cell in 0..100 {
            let way = [PortKind::Way];
            let west = place(
                3,
                (1, (cell, 2)),
                (Dir::N, 80),
                &way,
                (|_| false, Some(false)),
            );
            assert!(
                west.len() == 1 && (END..20).contains(&west[0].at),
                "{west:?}"
            );
            let east = place(
                3,
                (1, (cell, 2)),
                (Dir::N, 80),
                &way,
                (|_| false, Some(true)),
            );
            assert!(east.len() == 1 && east[0].at + 2 > 60, "{east:?}");
            assert!(east[0].at + 2 <= 80 - END, "{east:?}");
        }
    }

    #[test]
    fn overrides_replace_only_the_sides_they_name() {
        let way = |side, at| Port {
            side,
            kind: PortKind::Way,
            at,
        };
        let routed = vec![way(Dir::N, 10), way(Dir::E, 20)];
        let asked = [Port {
            side: Dir::E,
            kind: PortKind::Road,
            at: 5,
        }];
        let ports = overridden(routed, &asked);
        assert_eq!(ports, vec![way(Dir::N, 10), asked[0]]);
    }
}
