//! Water in local areas: a river's band along its course (`course.rs`), a lake shore along the
//! sides that border one on the overworld, ponds, and streams. Running water (a river's) gets a
//! flow on every cell; along a stretch of river it runs one way at one speed, turning only where
//! the course bends. A stream is shallow water from its ports and its spring to a meeting place
//! inside (`fall.rs` routes it), or in a river's square to the river.

use super::super::connect::cheapest_path;
use super::Setting;
use super::course::Segment;
use super::land::{Claim, Land};
use super::noise::{self, World};
use super::ports::{Port, PortKind};
use crate::content::Flow;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;

/// Flow speed of rivers, in percent.
const RIVER_SPEED: u16 = 100;
/// Water deeper than this many columns in is deep water where water lies all around it, the
/// shore three columns wide staying wadeable.
const DEEP: i32 = 3;
/// How many cells around the square the bands are read over: the rim's neighbours in the squares
/// beside it, and theirs, which the deep rule looks at.
const MARGIN: i32 = 2;
/// A lake's banks wander up to this many columns in or out.
const BEND: i32 = 8;
/// A river's banks wander up to this many columns in or out, on its own width.
const RIVER_BEND: i32 = 3;
/// How wide a river's band is from its course to either bank, in columns: the least and the
/// most, by the world field `river_width`.
const RIVER_HALF: (i32, i32) = (9, 14);
/// How far a river winds off its course, at most: columns across, rows down (the world fields
/// `river_wx`, `river_wy`, octaves a square tall).
const WIND: (i32, i32) = (30, 15);
/// How wide a brook's band is from its course to either bank, in columns: never more than
/// [`DEEP`], so it is wadeable all the way, and wide enough that its water is unbroken however its
/// course runs and winds.
const BROOK_HALF: i32 = 3;
/// How far a brook winds off its course, at most: columns across, rows down.
const BROOK_WIND: (i32, i32) = (12, 6);
/// How far from a held end of a course's piece (a placed level's watercourse, `course.rs`) the
/// piece's band is calm, in tenths of a column: it winds in step with the distance, not at all at the end and in
/// full from here on, so it meets the level's water exactly. Within [`REACH`] of the square, so
/// every square that reads a cell near the end reads the end too.
const CALM: i32 = 400;
/// How near a course must come to a square for its band to reach it, in cells: the winding and
/// the widest band, with the margin.
pub(super) const REACH: i32 = WIND.0 + RIVER_HALF.1 + RIVER_BEND + MARGIN + 1;
const _: () = assert!(CALM / 10 + MARGIN < REACH && BROOK_HALF <= DEEP);

/// The step closest to the way `v` points on screen.
fn nearest(v: (i32, i32)) -> Dir {
    let dot = |a: (i32, i32), b: (i32, i32)| a.0 * b.0 + a.1 * b.1;
    let screen = |d: Dir| (d.delta().0, 2 * d.delta().1);
    // Each step's length on screen, in thousandths: 1, 2, and √5.
    let length = |d: Dir| match d.delta() {
        (0, _) => 2000,
        (_, 0) => 1000,
        _ => 2236,
    };
    (Dir::ALL.iter().copied())
        .max_by_key(|d| i64::from(dot(v, screen(*d))) * 1_000_000 / length(*d))
        .unwrap_or(Dir::S)
}

/// The lake squares and the river course around a square and the world fields its bands are
/// made of, read over the square and [`MARGIN`] cells around it.
///
/// **The bands are one world function** (#3352): how deep in the water a cell lies is a
/// function of its world cell and the map alone. A lake's band: its width and its bank's wander
/// are world fields, and the distance is to the lake square's own cells. A river's band (#3433):
/// the distance is to the river's course (`course.rs`, drawn from the map alone), from the cell
/// moved by the world's winding fields, against a width that is a world field too. So two
/// squares give one answer for one cell: the water runs on across a chunk line as one body. A
/// lake square farther than a square away lies more than a band's width off, so the three by
/// three squares around a square are all that can reach it; a course is read where it comes
/// within [`REACH`] of the square.
pub(super) struct Bands {
    size: (i32, i32),
    /// The square's top-left world cell.
    origin: Pos,
    /// The lake squares around, each side and corner in one order: the order of their world
    /// cells, the same from every square beside them.
    lakes: Vec<Dir>,
    /// The pieces of a river's course near enough to reach the square.
    course: Vec<Segment>,
    /// How far the banks wander in or out, per cell: the world field `bank`. The fields are
    /// made only where a lake square lies around or a course comes near (empty otherwise:
    /// nothing reads them).
    meander: Grid<i32>,
    /// How wide a lake's band and a river's are, per cell: the world fields `lake_width` and
    /// `river_width`.
    lake_width: Grid<i32>,
    river_width: Grid<i32>,
    /// How far a river winds off its course, across and down: the world fields `river_wx` and
    /// `river_wy`.
    wind_x: Grid<i32>,
    wind_y: Grid<i32>,
}

impl Bands {
    /// The bands of the square `setting` describes, `size` cells.
    pub fn of(setting: &Setting, size: (i32, i32)) -> Self {
        let mut lakes = setting.lakes.clone();
        lakes.sort_by_key(|d| (d.delta().1, d.delta().0));
        let none = || Grid::new(0, 0, 0);
        let origin = setting.world.origin;
        let mut bands = Self {
            size,
            origin,
            lakes,
            course: setting.course.clone(),
            meander: none(),
            lake_width: none(),
            river_width: none(),
            wind_x: none(),
            wind_y: none(),
        };
        if bands.is_empty() {
            return bands;
        }
        let world = World {
            origin: Pos::new(origin.x - MARGIN, origin.y - MARGIN),
            ..setting.world
        };
        let (w, h) = (size.0 + 2 * MARGIN, size.1 + 2 * MARGIN);
        bands.meander = world.field("bank", w, h, &[(8, 2), (3, 1)]);
        if !bands.lakes.is_empty() {
            bands.lake_width = world.field("lake_width", w, h, &[(24, 1)]);
        }
        if !bands.course.is_empty() {
            bands.river_width = world.field("river_width", w, h, &[(24, 1)]);
            bands.wind_x = world.field("river_wx", w, h, &[(60, 1)]);
            bands.wind_y = world.field("river_wy", w, h, &[(60, 1)]);
        }
        bands
    }

    pub fn is_empty(&self) -> bool {
        self.lakes.is_empty() && self.course.is_empty()
    }

    /// A field's value at the square's cell `p` (up to [`MARGIN`] off it).
    fn at(field: &Grid<i32>, p: Pos) -> i32 {
        field[Pos::new(p.x + MARGIN, p.y + MARGIN)]
    }

    /// From the lake square `at` to the cell `p`: how many columns and rows lie between them,
    /// counting `p`'s own (none inside it), each with its sign (towards `p`).
    fn gap(&self, p: Pos, at: Dir) -> (i32, i32) {
        let (dx, dy) = at.delta();
        let one = |v: i32, d: i32, n: i32| {
            let (lo, hi) = (d * n, d * n + n - 1);
            if v < lo {
                v - lo
            } else if v > hi {
                v - hi
            } else {
                0
            }
        };
        (one(p.x, dx, self.size.0), one(p.y, dy, self.size.1))
    }

    /// How far `p` lies from the lake square `at`, in tenths of a column (a row counts as
    /// two): none on the cells that touch it, rounded about its corners.
    fn distance(&self, p: Pos, at: Dir) -> i32 {
        let (gx, gy) = self.gap(p, at);
        let (ax, ay) = ((gx.abs() - 1).max(0), (gy.abs() - 1).max(0));
        (100 * (ax * ax + 4 * ay * ay)).isqrt()
    }

    /// How deep in a river's band `p` lies, in tenths of a column (positive: in it), and the way
    /// it runs there: the deepest of the course's pieces, each its band's half width less the
    /// distance from it of `p` wound off it by the winding fields; none with no course near. A
    /// brook's band is narrow, of one width, and winds less; a piece's winding calms to none at its
    /// own held ends.
    fn river(&self, p: Pos) -> Option<(i32, Dir)> {
        if self.course.is_empty() {
            return None;
        }
        let at = (self.origin.x + p.x, self.origin.y + p.y);
        let off = |field: &Grid<i32>| i64::from(Self::at(field, p) - noise::MAX / 2) * 2;
        let (off_x, off_y) = (off(&self.wind_x), off(&self.wind_y));
        let width = Self::at(&self.river_width, p);
        let meander = Self::at(&self.meander, p) - noise::MAX / 2;
        let (lo, hi) = RIVER_HALF;
        let river = (lo + width * (hi - lo + 1) / (noise::MAX + 1)).min(hi)
            + (meander * RIVER_BEND * 4 / noise::MAX).clamp(-RIVER_BEND, RIVER_BEND);
        let mut best: Option<(i32, Dir)> = None;
        for s in &self.course {
            let ((most_x, most_y), half) = if s.brook {
                (BROOK_WIND, BROOK_HALF)
            } else {
                (WIND, river)
            };
            // Calm near the piece's own held ends.
            let calm = [(s.held.0, s.from), (s.held.1, s.to)]
                .into_iter()
                .filter(|(held, _)| *held)
                .map(|(_, end)| {
                    Segment {
                        from: end,
                        to: end,
                        ..*s
                    }
                    .distance(at)
                })
                .fold(CALM, i32::min);
            let wound = |off: i64, most: i32| {
                (off * i64::from(most) * i64::from(calm) / i64::from(noise::MAX * CALM)) as i32
            };
            let cell = (at.0 + wound(off_x, most_x), at.1 + wound(off_y, most_y));
            let depth = 10 * half - s.distance(cell);
            if best.is_none_or(|(d, _)| depth > d) {
                best = Some((depth, nearest(s.way())));
            }
        }
        best
    }

    /// How deep into the water of a band `p` lies (positive: in it), and its flow if a river's;
    /// none without a band. `p` may lie up to [`MARGIN`] cells off the square. A pure function
    /// of the world: every square that reaches the same world cell gets the same answer.
    pub fn depth(&self, p: Pos) -> Option<(i32, Option<Dir>)> {
        if self.is_empty() {
            return None;
        }
        // In tenths, so the nearest water wins even where whole columns tie.
        let mut best: Option<(i32, Option<Dir>)> = None;
        if !self.lakes.is_empty() {
            let bend = ((Self::at(&self.meander, p) - noise::MAX / 2) * 30 / noise::MAX)
                .clamp(-BEND, BEND);
            let (lo, hi) = (16, 22);
            let reach =
                (lo + Self::at(&self.lake_width, p) * (hi - lo + 1) / (noise::MAX + 1)).min(hi);
            for at in &self.lakes {
                let depth = 10 * (reach + bend) - self.distance(p, *at);
                if best.is_none_or(|(d, _)| depth > d) {
                    best = Some((depth, None));
                }
            }
        }
        if let Some((depth, way)) = self.river(p)
            && best.is_none_or(|(d, _)| depth > d)
        {
            best = Some((depth, Some(way)));
        }
        best.map(|(d, flow)| (d.div_euclid(10), flow))
    }

    /// Whether a band's water covers `p`.
    pub fn covers(&self, p: Pos) -> bool {
        self.depth(p).is_some_and(|(d, _)| d > 0)
    }

    /// Whether `p` is water: a band's (its depth read in `depths`), or a lake's square (deep in
    /// every cell).
    fn wet(&self, depths: &Depths, p: Pos) -> bool {
        let inside = |at: Dir| self.gap(p, at) == (0, 0);
        self.lakes.iter().any(|at| inside(*at)) || depths.at(p).is_some_and(|(d, _)| d > 0)
    }

    /// Whether a band is deep water at `p` (up to one cell off the square; its depth and its
    /// neighbours' read in `depths`): more than [`DEEP`] columns in or beside a lake's square,
    /// with water all around it, so the shore stays wadeable however the banks wander. A river's
    /// band is deep in its middle, its margins wadeable. A world function like [`Bands::depth`]:
    /// deep meets deep across a chunk line, whichever square lies there.
    pub fn deep(&self, depths: &Depths, p: Pos) -> bool {
        // Beside a lake's square it is as deep as the square, however narrow the band.
        let touches = self.lakes.iter().any(|at| self.distance(p, *at) == 0);
        depths.at(p).is_some_and(|(d, _)| d > DEEP || touches)
            && Dir::ALL.iter().all(|d| self.wet(depths, p.step(*d)))
    }
}

/// Every cell's [`Bands::depth`] over the square and [`MARGIN`] cells around it, read once: the
/// deep rule asks each water cell's neighbours too, and the shore's pass asks again (#3438: on a
/// crossing, water nearly everywhere, each cell's depth was read about ten times).
pub(super) struct Depths(Grid<Option<(i32, Option<Dir>)>>);

impl Depths {
    pub fn of(bands: &Bands) -> Self {
        let (w, h) = (bands.size.0 + 2 * MARGIN, bands.size.1 + 2 * MARGIN);
        let mut grid = Grid::new(w, h, None);
        for y in 0..h {
            for x in 0..w {
                grid[Pos::new(x, y)] = bands.depth(Pos::new(x - MARGIN, y - MARGIN));
            }
        }
        Self(grid)
    }

    /// The depth at the square's cell `p` (up to [`MARGIN`] cells off it).
    fn at(&self, p: Pos) -> Option<(i32, Option<Dir>)> {
        self.0[Pos::new(p.x + MARGIN, p.y + MARGIN)]
    }
}

/// Rivers along their courses and lake shores along the sides and corners the overworld puts
/// them on. Banks are kept clear. Returns the river's deep water: what parts the square into
/// banks (`reach::banks`).
///
/// A band is a course of the world ([`Bands`]): its bank wanders by a world field and its width
/// by another, never by a draw of the square's stream, so it is the same in every attempt and
/// runs on into the next square as one body of water.
pub(super) fn sides(land: &mut Land, setting: &Setting) -> Grid<bool> {
    let mut divide = Grid::new(land.width(), land.height(), false);
    let bands = Bands::of(setting, (land.width(), land.height()));
    if bands.is_empty() {
        return divide;
    }
    let depths = Depths::of(&bands);
    for p in land.cells() {
        let Some((depth, way)) = depths.at(p) else {
            continue;
        };
        if depth > 0 {
            match way {
                _ if bands.deep(&depths, p) => {
                    land.set(p, land.kit.deep_water);
                    divide[p] = way.is_some();
                }
                Some(dir) => land.set_running(p, Flow::new(dir, RIVER_SPEED)),
                None => land.set(p, land.kit.water),
            }
            land.set_claim(p, Claim::Fixed);
        } else if depth > -3 {
            land.keep_clear(p);
        }
    }
    // Shallows the deep water closes off in this square (the banks wander along the side and
    // across it) are deep too, the rim's as well, and so is an islet of the band (a dip in its
    // bank, ground the deep water rings): every shallow water and every bank left is waded or
    // walked to from the land. Only a pocket's cells change: the square across still counts a
    // rim cell so made as water (`Bands::wet`), so nothing of its own changes.
    let land_side = |p: Pos| depths.at(p).is_none_or(|(d, _)| d <= -3);
    let shore = shore_reach(land, land_side);
    let in_reach = |p: Pos| depths.at(p).is_some_and(|(d, _)| d > -3);
    let cut_off: Vec<Pos> = (land.cells())
        .filter(|p| !shore[*p] && in_reach(*p) && land.is_walkable(*p))
        .collect();
    for p in cut_off {
        land.set(p, land.kit.deep_water);
        land.set_claim(p, Claim::Fixed);
    }
    divide
}

/// The walkable cells reached (4-connected) from walkable ground that is not water and lies on
/// the `land_side` of the bands (not an islet of one).
fn shore_reach(land: &Land, land_side: impl Fn(Pos) -> bool) -> crate::grid::Grid<bool> {
    let mut reached = crate::grid::Grid::new(land.width(), land.height(), false);
    let mut queue: std::collections::VecDeque<Pos> = (land.cells())
        .filter(|p| land.is_walkable(*p) && !land.is_water(*p) && land_side(*p))
        .collect();
    for p in &queue {
        reached[*p] = true;
    }
    while let Some(p) = queue.pop_front() {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(d);
            if land.in_bounds(q) && !reached[q] && land.is_walkable(q) {
                reached[q] = true;
                queue.push_back(q);
            }
        }
    }
    reached
}

/// A pond of still water away from the middle of the area, if one fits on open land.
pub(super) fn pond(land: &mut Land, rng: &mut Rng, size: (i32, i32)) {
    let (w, h) = (land.width(), land.height());
    let center = land.center();
    for _ in 0..30 {
        let rx = rng.range(size.0, size.1);
        let ry = (rx / 2).max(2);
        let c = Pos::new(rng.range(rx + 3, w - rx - 4), rng.range(ry + 3, h - ry - 4));
        let (dx, dy) = ((c.x - center.x).abs(), 2 * (c.y - center.y).abs());
        if dx.max(dy) < rx + 14 {
            continue;
        }
        let cells = land.blob(rng, c, rx, ry, 250);
        let margin = |p: Pos| {
            Dir::ALL
                .iter()
                .all(|d| land.claim(p.step(*d)) == Claim::Free)
        };
        if cells.is_empty() || !cells.iter().all(|p| margin(*p) && !land.on_edge(*p)) {
            continue;
        }
        for p in &cells {
            land.set(*p, land.kit.water);
            land.set_claim(*p, Claim::Fixed);
        }
        return;
    }
}

/// Cells of the line from `a` to `b` (8-connected, both ends included).
pub(super) fn line(a: Pos, b: Pos) -> Vec<Pos> {
    let (dx, dy) = ((b.x - a.x).abs(), -(b.y - a.y).abs());
    let (sx, sy) = ((b.x - a.x).signum(), (b.y - a.y).signum());
    let mut err = dx + dy;
    let mut p = a;
    let mut out = vec![p];
    while p != b {
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            p.x += sx;
        }
        if e2 <= dx {
            err += dx;
            p.y += sy;
        }
        out.push(p);
    }
    out
}

/// Cells of the line from `a` to `b` with no diagonal steps (each one goes across first, then
/// along), so the cells are 4-connected.
pub(super) fn line4(a: Pos, b: Pos) -> Vec<Pos> {
    let mut out: Vec<Pos> = Vec::new();
    for p in line(a, b) {
        if let Some(&last) = out.last()
            && last.x != p.x
            && last.y != p.y
        {
            out.push(Pos::new(p.x, last.y));
        }
        out.push(p);
    }
    out
}

/// A winding course from `from` to `to`: `bends` points between them, each pushed sideways by up
/// to `sway` (columns across a vertical course, half as many rows across a horizontal one).
pub(super) fn course(rng: &mut Rng, from: Pos, to: Pos, bends: i32, sway: i32) -> Vec<Pos> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let horizontal = dx.abs() >= 2 * dy.abs();
    let mut points = vec![from];
    for i in 1..=bends {
        let base = Pos::new(from.x + dx * i / (bends + 1), from.y + dy * i / (bends + 1));
        let push = rng.range(-sway, sway);
        points.push(if horizontal {
            Pos::new(base.x, base.y + push / 2)
        } else {
            Pos::new(base.x + push, base.y)
        });
    }
    points.push(to);
    points
}

/// A point on side `side` (N, E, S, or W) of the map, 10 cells from its corners (5 on the west
/// and east sides).
pub(super) fn point_on(land: &Land, rng: &mut Rng, side: Dir) -> Pos {
    let margin = 10;
    let (w, h) = (land.width(), land.height());
    match side {
        Dir::N => Pos::new(rng.range(margin, w - 1 - margin), 0),
        Dir::S => Pos::new(rng.range(margin, w - 1 - margin), h - 1),
        Dir::W => Pos::new(0, rng.range(margin / 2, h - 1 - margin / 2)),
        _ => Pos::new(w - 1, rng.range(margin / 2, h - 1 - margin / 2)),
    }
}

/// How far a stream runs straight in from its port, square to the side.
const STUB: i32 = 3;

/// A placed level the streams keep round: its top-left cell and size (`placed.rs`).
type KeepOut = Option<(Pos, (i32, i32))>;

/// Lays the streams of the square: each stream port's stream (`ports`, its cells on the rim and
/// a stub straight in) winding to a meeting place inside, as wide as at its port; a spring rises
/// at the meeting place, and with `pond` (nowhere lower) the water stands there in a pond. All of
/// it is shallow water, laid for good (a band's water, laid before, stays as it is), so a way is
/// never blocked; the rim has a stream only at its ports. Draws from `rng` (the courses' stream)
/// only where a stream runs. Round a placed level (`keep_out`, its top-left cell and size,
/// `placed.rs`) the meeting place is beside it, and each stream runs the cheapest way round it.
/// In a river's square (`river`, #3433) each stream runs instead to the river's water nearest
/// its stub, and joins it there.
pub(super) fn streams(
    land: &mut Land,
    rng: &mut Rng,
    ports: &[Port],
    (spring, pond): (bool, bool),
    (keep_out, river): (KeepOut, bool),
) {
    let ports: Vec<Port> = (ports.iter().copied())
        .filter(|p| p.kind == PortKind::Stream)
        .collect();
    if ports.is_empty() && !spring {
        return;
    }
    let (w, h) = (land.width(), land.height());
    let meet = Pos::new(rng.range(w / 4, 3 * w / 4), rng.range(h / 3, 2 * h / 3));
    let meet = keep_out.map_or(meet, |block| beside(meet, block));
    let shallow = land.kit.shallow_water;
    let joins = river && (land.cells()).any(|p| land.is_water(p) && !land.on_edge(p));
    // The pond first: the streams run into it.
    if pond {
        let rx = rng.range(3, 5);
        for p in land.blob(rng, meet, rx, (rx / 2).max(2), 250) {
            wet(land, p, land.kit.water, false);
        }
    }
    for port in ports {
        let cells = port.cells((w, h));
        let (ix, iy) = port.side.opposite().delta();
        let inward = |p: Pos, k: i32| Pos::new(p.x + ix * k, p.y + iy * k);
        for k in 0..=STUB {
            for &p in &cells {
                wet(land, inward(p, k), shallow, true);
            }
        }
        // Across the way it runs: along the side, as its port's cells lie.
        let beside = match port.side {
            Dir::N | Dir::S => (1, 0),
            _ => (0, 1),
        };
        let from = inward(cells[0], STUB);
        // In a river's square, to the band's water nearest the stub (rows count double).
        let water = (joins)
            .then(|| {
                (land.cells())
                    .filter(|p| land.is_water(*p) && !land.on_edge(*p))
                    .min_by_key(|p| ((p.x - from.x).pow(2) + 4 * (p.y - from.y).pow(2), p.y, p.x))
            })
            .flatten();
        let run: Vec<Pos> = match (keep_out, water) {
            (_, Some(to)) => {
                let points = course(rng, from, to, 2, 6);
                (points.windows(2))
                    .flat_map(|pair| line4(pair[0], pair[1]))
                    .collect()
            }
            (None, None) => {
                let points = course(rng, from, meet, 2, 6);
                (points.windows(2))
                    .flat_map(|pair| line4(pair[0], pair[1]))
                    .collect()
            }
            (Some(block), None) => round(land, (from, meet), block),
        };
        for p in run {
            for k in 0..port.width {
                wet(
                    land,
                    Pos::new(p.x + beside.0 * k, p.y + beside.1 * k),
                    shallow,
                    false,
                );
            }
        }
    }
    if !joins {
        wet(land, meet, shallow, false);
    }
}

/// Whether `p` lies in `block` (its top-left cell and size) or within `by` cells of it.
fn near((at, (bw, bh)): (Pos, (i32, i32)), p: Pos, by: i32) -> bool {
    (at.x - by..at.x + bw + by).contains(&p.x) && (at.y - by..at.y + bh + by).contains(&p.y)
}

/// `meet`, or, inside a placed level `block` or within two cells of it, the cell three cells off
/// its nearest side.
fn beside(meet: Pos, block: (Pos, (i32, i32))) -> Pos {
    if !near(block, meet, 2) {
        return meet;
    }
    let (at, (bw, bh)) = block;
    let sides = [
        (meet.x - at.x, Pos::new(at.x - 3, meet.y)),
        (at.x + bw - 1 - meet.x, Pos::new(at.x + bw + 2, meet.y)),
        (meet.y - at.y, Pos::new(meet.x, at.y - 3)),
        (at.y + bh - 1 - meet.y, Pos::new(meet.x, at.y + bh + 2)),
    ];
    (sides.into_iter())
        .min_by_key(|(d, _)| *d)
        .map_or(meet, |(_, p)| p)
}

/// A stream's way from `from` to `to` round a placed level `block` (and a cell off it, for a
/// stream up to three wide): the cheapest, under roads laid before it, never on the rim.
fn round(land: &Land, (from, to): (Pos, Pos), block: (Pos, (i32, i32))) -> Vec<Pos> {
    let (w, h) = (land.width(), land.height());
    let cost = |p: Pos| {
        if land.on_edge(p) || near(block, p, 1) {
            return None;
        }
        Some(if land.claim(p) == Claim::Fixed { 4 } else { 1 })
    };
    cheapest_path(w, h, &[(from, 0)], cost, |p| p == to, 2).unwrap_or_default()
}

/// Lays `t` on `p` for good, unless it is off the map, already laid for good (a band, a pond),
/// or on the rim and not `rim`.
fn wet(land: &mut Land, p: Pos, t: crate::content::TerrainId, rim: bool) {
    if !land.in_bounds(p) || (!rim && land.on_edge(p)) || land.claim(p) == Claim::Fixed {
        return;
    }
    land.set(p, t);
    land.set_claim(p, Claim::Fixed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_8_connected_and_end_to_end() {
        for (a, b) in [
            (Pos::new(0, 0), Pos::new(9, 3)),
            (Pos::new(5, 9), Pos::new(2, 0)),
            (Pos::new(3, 3), Pos::new(3, 3)),
        ] {
            let cells = line(a, b);
            assert_eq!(cells.first(), Some(&a));
            assert_eq!(cells.last(), Some(&b));
            assert!(cells.windows(2).all(|w| w[0].chebyshev(w[1]) == 1));
        }
    }

    #[test]
    fn trails_lines_take_no_diagonal_steps() {
        let cells = line4(Pos::new(2, 1), Pos::new(9, -6));
        assert_eq!(cells.first(), Some(&Pos::new(2, 1)));
        assert_eq!(cells.last(), Some(&Pos::new(9, -6)));
        assert!(cells.windows(2).all(|w| w[0].dist2(w[1]) == 1));
    }
}
