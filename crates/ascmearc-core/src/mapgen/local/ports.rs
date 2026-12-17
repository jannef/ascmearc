//! Ports: where a course crosses the edge between two squares (docs/design/level-generators.md
//! §7.3).
//!
//! A port is a place along one of a square's four straight sides and a width, a pure function of
//! the world: the run seed, the edge (its two overworld cells, the smaller first), the course's
//! kind, and the river and lake bands that lie along the edge's ends. Both squares of an edge
//! compute the same ports and neither generates the other: the bands come first (each square
//! asks the world what its own and its neighbour's band cover of the edge, `water::Bands`), then
//! each kind's port is drawn by a hash among the edge's cells no band covers (a stream's among
//! all of them: it may run into a band; a road's the one nearest the middle, so it runs on
//! straight, #3489), the kinds in a fixed order ([`PortKind::ALL`]), each keeping [`GAP`] cells
//! from those before it. Each square lays its ports on its rim first
//! ([`lay`] for ways, `road.rs` for roads, `water::streams` for streams), then joins them the way
//! it does.
//!
//! The **map** router decides which edges a course crosses from the hand-made overworld: a road
//! port where both cells are road (or one a location, or the pass beside a road on a side), and
//! a way, two cells of open ground, on every edge between two walkable cells, and towards a
//! walkable corner neighbour, so every square keeps a way out ([`route`]). The **fall** router (`fall.rs`) decides the streams:
//! a stream port, one to three cells of shallow water, on every edge a stream crosses on its way
//! down, also towards a mountain it comes out of and a river or lake it runs into. A lane port
//! crosses each edge of the lane tree ([`Lanes`]): from each cell of a land grown as fields
//! (farmland) to the one straight neighbour nearer the nearest road or location (`lanes.rs`).

use super::Setting;
use super::fall::Streams;
use super::land::{Claim, Land};
use super::water::Bands;
use crate::content::{Content, LandKind, Landscape, LevelTemplate, LocalArea};
use crate::geom::{Dir, Pos};

/// What crosses an edge at a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortKind {
    /// A road, two cells wide.
    Road,
    /// A lane, one cell of dirt road, from a cell of a land grown as fields (farmland) on towards
    /// the nearest road or location ([`Lanes`], `lanes.rs`).
    Lane,
    /// A way: two cells of open ground, on every edge between two walkable cells.
    Way,
    /// A stream: one to three cells of shallow water, as many as springs above it.
    Stream,
}

impl PortKind {
    /// Every kind, in the order they are placed on an edge: a stream last, since it may lie
    /// under a band and so always finds room.
    pub const ALL: [PortKind; 4] = [
        PortKind::Road,
        PortKind::Lane,
        PortKind::Way,
        PortKind::Stream,
    ];

    /// The kind's name in `gen --edge` (`road`, `lane`, `way`, `stream`).
    pub fn id(self) -> &'static str {
        match self {
            PortKind::Road => "road",
            PortKind::Lane => "lane",
            PortKind::Way => "way",
            PortKind::Stream => "stream",
        }
    }

    /// The kind named `id`.
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// How many rim cells its port takes, unless it says otherwise (a stream: one to three).
    pub fn width(self) -> i32 {
        match self {
            PortKind::Road | PortKind::Way => 2,
            PortKind::Lane | PortKind::Stream => 1,
        }
    }
}

/// A course crossing side `side` (N, E, S, or W) of a square: its `width` cells along that side
/// start `at` cells from the side's west or north end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub side: Dir,
    pub kind: PortKind,
    pub at: i32,
    pub width: i32,
}

impl Port {
    /// The port's cells on the rim of a `size` square, in order along the side.
    pub fn cells(self, size: (i32, i32)) -> Vec<Pos> {
        (self.at..self.at + self.width)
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

/// The ports the routers give the square of `area` (whose overworld `setting` describes, and
/// whose streams `streams` are) on its four straight sides, side by side in the order N, E, S, W.
///
/// **Which sides keep a way out** (docs/design/level-generators.md §7.5), in order: (1) a way on
/// every side whose neighbour is walkable; (2) a way on every other side one of whose corner
/// neighbours is walkable, at that corner's end of the side (the overworld is walked diagonally
/// too); (3) if that leaves none, one way on one side, chosen by a hash of the cell. A way on a
/// side with no square across it is plain open ground on the rim, placed by the same hash. The
/// map's rim has none. A way placed after a side's first ports keeps [`GAP`] from them.
pub(super) fn route(
    content: &Content,
    area: &LocalArea<'_>,
    setting: &Setting,
    streams: &Streams,
) -> Vec<Port> {
    route_in(content, area, setting, streams, None)
}

/// [`route`], for a square of campaign `world`'s surface if given (`mapgen::square_terrain`):
/// its neighbours are the squares the world makes (`super::world_area`: a location's square
/// too), and a road port on a side where a placed level's road end lies, the square's own or the
/// one across the edge, lies in line with it (`placed.rs`, docs/design/ceaptun-chunks.md §3.2).
pub(super) fn route_in(
    content: &Content,
    area: &LocalArea<'_>,
    setting: &Setting,
    streams: &Streams,
    world: Option<&str>,
) -> Vec<Port> {
    let (seed, size) = (setting.world.seed, setting.size);
    let bands = Bands::of(setting, size);
    // A river's square is land on the world (#3433): walked as any land square is.
    let river = |d: Dir| {
        world.is_some()
            && content.fill_at(area.overworld, area.pos.step(d))
                == Some(crate::content::Fill::River)
    };
    let walkable =
        |d: Dir| (area.neighbor(d)).is_some_and(|t| content.terrain(t).walkable) || river(d);
    // Lanes: on the edges of the lane tree ([`Lanes`]), between a field cell and the
    // neighbour its lane leads on to.
    let tree = Lanes::of(content, area.overworld, seed);
    let lane = |d: Dir| {
        let across = area.pos.step(d);
        tree.toward(area.pos) == Some(across) || tree.toward(across) == Some(area.pos)
    };
    // The bands over each side, this square's and its neighbour's on the facing rim.
    let covered: Vec<(Dir, Vec<bool>)> = (SIDES.iter())
        .filter(|side| area.neighbor(**side).is_some())
        .map(|&side| {
            let across = area.pos.step(side);
            let beside = match world {
                Some(campaign) => super::world_area(content, campaign, across),
                None => content.local_area_at(area.overworld, across),
            };
            let theirs = beside.map(|beside| Setting::read(content, &beside, seed, size));
            let theirs = theirs.as_ref().map(|s| Bands::of(s, size));
            let under = (0..length(size, side))
                .map(|o| {
                    bands.covers(rim_cell(size, side, o))
                        || (theirs.as_ref())
                            .is_some_and(|b| b.covers(rim_cell(size, side.opposite(), o)))
                })
                .collect();
            (side, under)
        })
        .collect();
    // Within: only among the offsets of this run of the side, if given.
    let on_within = |side: Dir,
                     kinds: &[(PortKind, i32)],
                     end: End,
                     taken: &[Port],
                     within: Option<(i32, i32)>| {
        let Some((_, under)) = covered.iter().find(|(s, _)| *s == side) else {
            return Vec::new();
        };
        let key = edge_key(area.pos, side);
        let outside = |o: i32| within.is_some_and(|(lo, hi)| o < lo || o >= hi);
        let covered = |o: i32| under.get(o as usize).copied().unwrap_or(true) || outside(o);
        let taken: Vec<Port> = (taken.iter().copied()).filter(|p| p.side == side).collect();
        let (len, way) = (length(size, side), (covered, end));
        let aligned = |kind: PortKind| {
            world.and_then(|c| super::placed::aligned(content, (c, area.pos), (side, kind), size))
        };
        let road_at = aligned(PortKind::Road);
        // A road onto, off, or between crossings lies in the middle of the side, wet or dry
        // (`crossing.rs`): every edge of a bridge's row (or column) puts its road at the same
        // place, so the bridge runs straight from bank to bank.
        let crossing = |p: Pos| {
            matches!(
                content.fill_at(area.overworld, p),
                Some(crate::content::Fill::Crossing(_))
            )
        };
        let bridged = crossing(area.pos) || crossing(area.pos.step(side));
        let road_at = road_at.or_else(|| bridged.then(|| middle(len, PortKind::Road.width())));
        let stream_at = aligned(PortKind::Stream);
        let fixed = |kind: PortKind| match kind {
            PortKind::Road => road_at,
            PortKind::Stream => stream_at,
            PortKind::Lane | PortKind::Way => None,
        };
        place_at(seed, key, (side, len), kinds, (way, &taken), fixed)
    };
    let on = |side: Dir, kinds: &[(PortKind, i32)], end: End, taken: &[Port]| {
        on_within(side, kinds, end, taken, None)
    };
    let way = [(PortKind::Way, PortKind::Way.width())];
    let mut ports = Vec::new();
    for side in SIDES {
        let mut kinds = Vec::new();
        if setting.roads.contains(&side) {
            kinds.push((PortKind::Road, PortKind::Road.width()));
        }
        if lane(side) {
            kinds.push((PortKind::Lane, PortKind::Lane.width()));
        }
        if walkable(side) {
            kinds.push((PortKind::Way, PortKind::Way.width()));
        }
        let stream = (streams.inflow.iter().copied())
            .chain(streams.out)
            .find(|(d, _)| *d == side);
        if let Some((_, width)) = stream {
            kinds.push((PortKind::Stream, width));
        }
        let first = on(side, &kinds, None, &[]);
        ports.extend(first);
        // A river's band across the side (#3433) parts it into dry runs, the banks: each run
        // without a way across gets one, so both banks of the river keep a way to the square
        // beside them.
        if walkable(side) {
            for run in dry_runs(&covered, side) {
                let open = |p: &Port| p.kind != PortKind::Stream;
                let inside = |p: &Port| p.side == side && p.at >= run.0 && p.at + p.width <= run.1;
                if !ports.iter().any(|p| open(p) && inside(p)) {
                    let more = on_within(side, &way, None, &ports, Some(run));
                    ports.extend(more);
                }
            }
        }
        if !walkable(side) {
            for (end, corner) in corners(side).into_iter().enumerate() {
                if walkable(corner) {
                    let at_end = on(side, &way, Some(end == 1), &ports);
                    ports.extend(at_end);
                }
            }
        }
    }
    if !ports.iter().any(|p| p.kind == PortKind::Way) {
        let (x, y) = (area.pos.x, area.pos.y);
        let first = crate::rng::lattice(seed, "way_out", 2, (x, y)) % 4;
        if let Some(way) = (0..4)
            .map(|i| SIDES[((first + i) % 4) as usize])
            .find_map(|side| on(side, &way, None, &ports).pop())
        {
            ports.push(way);
        }
    }
    ports.sort_by_key(|p| SIDES.iter().position(|s| *s == p.side));
    ports
}

/// The runs of side `side` no band covers (`covered`, per side), each as its first offset and
/// the one past its last.
fn dry_runs(covered: &[(Dir, Vec<bool>)], side: Dir) -> Vec<(i32, i32)> {
    let Some((_, under)) = covered.iter().find(|(s, _)| *s == side) else {
        return Vec::new();
    };
    let mut runs = Vec::new();
    let mut start = None;
    for (o, wet) in (under.iter().copied().chain([true])).enumerate() {
        match (start, wet) {
            (None, false) => start = Some(o as i32),
            (Some(lo), true) => {
                runs.push((lo, o as i32));
                start = None;
            }
            _ => {}
        }
    }
    runs
}

/// The lane tree of an overworld (docs/design/level-generators.md §7.3): every cell of a land
/// grown as fields (farmland) that a road or a location reaches through such cells sends one lane
/// on, to the straight neighbour one step nearer the nearest road or location, so each square's
/// lanes lead to the road and no field cell has more than it needs. A pure function of the map
/// and the seed: both squares of an edge read the same tree.
pub(super) struct Lanes {
    seed: u64,
    /// Steps from each cell to the nearest road or location through field cells (0 on one;
    /// `None` where none is reached, and off the fields).
    steps: crate::grid::Grid<Option<u32>>,
}

impl Lanes {
    /// The lane tree of `overworld` for `seed`.
    pub(super) fn of(content: &Content, overworld: &LevelTemplate, seed: u64) -> Self {
        let map = &overworld.terrain;
        let fields = |p: Pos| {
            (map.get(p).and_then(|t| content.terrain(*t).landscape))
                .and_then(|l| content.lands().get(l))
                .is_some_and(|d| matches!(d.kind, LandKind::Fields(_)))
        };
        let root = |p: Pos| {
            map.get(p).is_some_and(|t| {
                let def = content.terrain(*t);
                def.landscape == Some(Landscape::Road) || def.stairs.is_some()
            })
        };
        let mut steps = crate::grid::Grid::new(map.width(), map.height(), None);
        let mut ring: Vec<Pos> = map.iter().map(|(p, _)| p).filter(|p| root(*p)).collect();
        for p in &ring {
            steps[*p] = Some(0);
        }
        let mut n = 0;
        while !ring.is_empty() {
            n += 1;
            let mut next = Vec::new();
            for p in ring {
                for q in SIDES.map(|d| p.step(d)) {
                    if fields(q) && !root(q) && steps.get(q) == Some(&None) {
                        steps[q] = Some(n);
                        next.push(q);
                    }
                }
            }
            ring = next;
        }
        Self { seed, steps }
    }

    /// Where the lane of overworld cell `pos` leads: its straight neighbour one step nearer a road
    /// or a location (among several, one by a hash of the cell); `None` for a cell that is not a
    /// field cell a road reaches, or is a road or location itself.
    pub(super) fn toward(&self, pos: Pos) -> Option<Pos> {
        let n = self.steps.get(pos).copied().flatten().filter(|n| *n > 0)?;
        let nearer: Vec<Pos> = (SIDES.map(|d| pos.step(d)).into_iter())
            .filter(|q| self.steps.get(*q).copied().flatten() == Some(n - 1))
            .collect();
        let h = crate::rng::lattice(self.seed, "lane_toward", 0, (pos.x, pos.y));
        nearer
            .get((h % nearer.len().max(1) as u64) as usize)
            .copied()
    }
}

/// Places `kinds` (each with its width, in [`PortKind::ALL`]'s order) on side `side`, `len`
/// cells long, of the edge `key`: each among the offsets whose cells `covered` says no band
/// covers (a stream's among all of them), at least [`END`] from the side's ends and [`GAP`] from
/// the ports before it and the ports `taken` already on the side, a way within the quarter of the
/// side at `end` if it names one, drawn by a hash of the seed, the edge, and the kind; a road
/// the offset nearest the middle of the side.
#[cfg(test)]
fn place(
    seed: u64,
    key: (u32, (i32, i32)),
    side: (Dir, i32),
    kinds: &[(PortKind, i32)],
    way: ((impl Fn(i32) -> bool, End), &[Port]),
) -> Vec<Port> {
    place_at(seed, key, side, kinds, way, |_| None)
}

/// The offset of the middle of a side `len` cells long for a port `width` cells wide.
fn middle(len: i32, width: i32) -> i32 {
    (len - width) / 2
}

/// [`place`], a port of a kind at the offset `fixed` gives for it, if any, instead of where it
/// would go, placed first: a road in line with a placed level's road end (`placed.rs`) or in the
/// middle of a crossing's edge, a stream in line with the end of a placed level's watercourse.
fn place_at(
    seed: u64,
    (across, cell): (u32, (i32, i32)),
    (side, len): (Dir, i32),
    kinds: &[(PortKind, i32)],
    ((covered, end), taken): ((impl Fn(i32) -> bool, End), &[Port]),
    fixed: impl Fn(PortKind) -> Option<i32>,
) -> Vec<Port> {
    let mut placed: Vec<Port> = Vec::new();
    for &(kind, width) in kinds {
        if let Some(at) = fixed(kind) {
            placed.push(Port {
                side,
                kind,
                at,
                width,
            });
        }
    }
    for kind in PortKind::ALL {
        let Some(&(_, width)) = kinds.iter().find(|(k, _)| *k == kind) else {
            continue;
        };
        if fixed(kind).is_some() {
            continue;
        }
        let apart = |o: i32| {
            (placed.iter().chain(taken))
                .all(|q| o + width + GAP <= q.at || q.at + q.width + GAP <= o)
        };
        let dry = |o: i32| kind == PortKind::Stream || (o..o + width).all(|i| !covered(i));
        let at_end = |o: i32| match end {
            None => true,
            Some(false) => o < len / 4,
            Some(true) => o + width > len - len / 4,
        };
        let open: Vec<i32> = (END..=len - END - width)
            .filter(|o| dry(*o) && apart(*o) && at_end(*o))
            .collect();
        // A road crosses the middle of the side, or as near it as the water lets it, so it runs
        // on straight from square to square (#3489).
        let at = if kind == PortKind::Road {
            open.iter()
                .copied()
                .min_by_key(|o| (o - middle(len, width)).abs())
        } else {
            let name = format!("port_{}", kind.id());
            let h = crate::rng::lattice(seed, &name, across, cell);
            (!open.is_empty()).then(|| open[(h % open.len() as u64) as usize])
        };
        let Some(at) = at else {
            continue;
        };
        placed.push(Port {
            side,
            kind,
            at,
            width,
        });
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

    /// A road and a way on a side with a band over its first 15 cells, for each of 200 cells.
    #[test]
    fn ports_keep_off_bands_and_apart_roads_first() {
        let kinds = [(PortKind::Way, 2), (PortKind::Road, 2)];
        for cell in 0..200 {
            let band = (|o: i32| o < 15, None);
            let ports = place(3, (0, (cell, 9)), (Dir::E, 40), &kinds, (band, &[]));
            assert_eq!(ports.len(), 2, "{ports:?}");
            assert_eq!(ports[0].kind, PortKind::Road, "roads first");
            for p in &ports {
                assert!(p.at >= 15 && p.at + 2 <= 40 - END, "{p:?}");
            }
            let (a, b) = (ports[0].at, ports[1].at);
            assert!(a + 2 + GAP <= b || b + 2 + GAP <= a, "{ports:?}");
        }
    }

    #[test]
    fn with_no_room_off_the_band_no_way_crosses() {
        let kinds = [(PortKind::Way, 2), (PortKind::Road, 2)];
        let full = (|_: i32| true, None);
        assert!(place(3, (0, (1, 1)), (Dir::N, 80), &kinds, (full, &[])).is_empty());
    }

    /// A stream may lie under the band, keeps apart from the rest, and keeps off the ends.
    #[test]
    fn a_stream_keeps_apart_from_the_ways_and_off_the_ends() {
        let kinds = [(PortKind::Stream, 3), (PortKind::Way, 2)];
        for cell in 0..200 {
            let band = (|o: i32| o < 15, None);
            let ports = place(3, (0, (cell, 9)), (Dir::E, 40), &kinds, (band, &[]));
            let kinds: Vec<_> = ports.iter().map(|p| (p.kind, p.width)).collect();
            assert_eq!(kinds, [(PortKind::Way, 2), (PortKind::Stream, 3)]);
            let (way, stream) = (ports[0], ports[1]);
            assert!(way.at + 2 + GAP <= stream.at || stream.at + 3 + GAP <= way.at);
            assert!(stream.at >= END && stream.at + 3 <= 40 - END, "{stream:?}");
        }
    }

    #[test]
    fn under_a_band_all_along_a_stream_still_crosses() {
        let kinds = [(PortKind::Stream, 3), (PortKind::Way, 2)];
        let full = (|_: i32| true, None);
        let ports = place(3, (0, (1, 1)), (Dir::N, 80), &kinds, (full, &[]));
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].kind, PortKind::Stream);
    }

    #[test]
    fn a_way_at_one_end_stays_in_its_quarter_and_off_the_side_s_ports() {
        let way = [(PortKind::Way, 2)];
        let open = |end| (|_: i32| false, end);
        for cell in 0..100 {
            let key = (1, (cell, 2));
            let west = place(3, key, (Dir::N, 80), &way, (open(Some(false)), &[]));
            assert!(
                west.len() == 1 && (END..20).contains(&west[0].at),
                "{west:?}"
            );
            let east = place(3, key, (Dir::N, 80), &way, (open(Some(true)), &[]));
            assert!(east.len() == 1 && east[0].at + 2 > 60, "{east:?}");
            assert!(east[0].at + 2 <= 80 - END, "{east:?}");
            // A stream already crossing that end of the side (towards a river, out of the
            // mountains): the way keeps GAP from it rather than paving over it.
            let stream = Port {
                side: Dir::N,
                kind: PortKind::Stream,
                at: 8 + cell % 6,
                width: 3,
            };
            let west = place(3, key, (Dir::N, 80), &way, (open(Some(false)), &[stream]));
            assert_eq!(west.len(), 1, "{west:?}");
            let w = west[0];
            assert!(w.at < 20, "{w:?}");
            assert!(
                w.at + 2 + GAP <= stream.at || stream.at + 3 + GAP <= w.at,
                "{w:?}"
            );
        }
    }

    #[test]
    fn overrides_replace_only_the_sides_they_name() {
        let way = |side, at| Port {
            side,
            kind: PortKind::Way,
            at,
            width: 2,
        };
        let routed = vec![way(Dir::N, 10), way(Dir::E, 20)];
        let asked = [Port {
            side: Dir::E,
            kind: PortKind::Road,
            at: 5,
            width: 2,
        }];
        let ports = overridden(routed, &asked);
        assert_eq!(ports, vec![way(Dir::N, 10), asked[0]]);
    }
}
