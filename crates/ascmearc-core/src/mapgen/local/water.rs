//! Water in local areas: a river or a lake shore along the sides that border one on the
//! overworld, ponds, and streams. Running water (a river's) gets a flow on every cell; along a
//! stretch of river it runs one way at one speed, turning only where the water bends. A stream is
//! shallow water from its ports and its spring to a meeting place inside (`fall.rs` routes it).

use super::super::connect::cheapest_path;
use super::Setting;
use super::land::{Claim, Land};
use super::noise::{self, World};
use super::ports::{Port, PortKind};
use crate::content::Flow;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;

/// Flow speed of rivers, in percent.
const RIVER_SPEED: u16 = 100;
/// A lake's still water deeper than this many columns in is deep water (not on the map's edge, so
/// every side keeps its ways out), the shore three columns wide staying wadeable.
const DEEP: i32 = 3;

/// How far `p` lies from side `side` of a `size` map, in columns (a row counts as two: cells are
/// about twice as tall as wide); corners measure from the corner across the diagonal.
fn from_side(size: (i32, i32), p: Pos, side: Dir) -> i32 {
    let (w, h) = (size.0 - 1, size.1 - 1);
    let (dx, dy) = side.delta();
    let across_x = match dx {
        -1 => p.x,
        1 => w - p.x,
        _ => 0,
    };
    let across_y = match dy {
        -1 => 2 * p.y,
        1 => 2 * (h - p.y),
        _ => 0,
    };
    if dx != 0 && dy != 0 {
        // Distance to the corner's diagonal, scaled by 1/√2 ≈ 7/10.
        (across_x + across_y) * 7 / 10
    } else {
        across_x + across_y
    }
}

/// The two ways water can run along side `side`: parallel to it.
fn along(side: Dir) -> [Dir; 2] {
    match side {
        Dir::N | Dir::S => [Dir::E, Dir::W],
        Dir::E | Dir::W => [Dir::S, Dir::N],
        // The NW and SE corners' diagonal runs from bottom-left to top-right, NE and SW's from
        // top-left to bottom-right.
        Dir::NW | Dir::SE => [Dir::NE, Dir::SW],
        Dir::NE | Dir::SW => [Dir::SE, Dir::NW],
    }
}

fn dot(a: Dir, b: (i32, i32)) -> i32 {
    let (ax, ay) = a.delta();
    ax * b.0 + ay * b.1
}

/// Which way a river along `side` runs: the way along the side closest to its own flow on the
/// overworld, then to all the neighboring river's flows.
fn river_way(side: Dir, flow: Dir, all: (i32, i32)) -> Dir {
    let [a, b] = along(side);
    let key = |d: Dir| (dot(d, flow.delta()), dot(d, all));
    if key(b) > key(a) { b } else { a }
}

/// How far along side `side` the world cell of `p` lies, in columns (a row counts as two): what
/// a band's width is a function of, so the band along one square's side meets the next one's.
fn along_side(world: World, p: Pos, side: Dir) -> i32 {
    let (x, y) = world.cell(p);
    match side {
        Dir::E | Dir::W => 2 * y,
        _ => x,
    }
}

/// A band's width at `p` along `side`: from `lo` to `hi` columns, wandering slowly along it.
fn band_width(world: World, name: &str, p: Pos, side: Dir, (lo, hi): (i32, i32)) -> i32 {
    let v = world.along(name, along_side(world, p, side), 48);
    (lo + v * (hi - lo + 1) / (noise::MAX + 1)).min(hi)
}

/// The bands of a square: the world fields their banks wander by, read once per square.
pub(super) struct Bands<'s> {
    setting: &'s Setting,
    world: World,
    size: (i32, i32),
    /// How far the banks wander in or out, per cell: the world field `bank`.
    meander: Grid<i32>,
    /// The sum of the rivers' flows on the overworld, which breaks a tie in a river's way.
    all: (i32, i32),
}

impl<'s> Bands<'s> {
    /// The bands of the square `setting` describes, `size` cells.
    pub fn of(setting: &'s Setting, size: (i32, i32)) -> Self {
        let world = setting.world;
        let meander = world.field("bank", size.0, size.1, &[(8, 2), (3, 1)]);
        let all = setting.rivers.iter().fold((0, 0), |(x, y), (_, f)| {
            let (dx, dy) = f.delta();
            (x + dx, y + dy)
        });
        Self {
            setting,
            world,
            size,
            meander,
            all,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.setting.rivers.is_empty() && self.setting.lakes.is_empty()
    }

    /// How deep into the water of a band `p` lies (positive: in it), and its flow if a river's;
    /// none without a band. A pure function of the world: the square across an edge asks it of
    /// this square's rim (`ports.rs`) and gets what this square lays.
    pub fn depth(&self, p: Pos) -> Option<(i32, Option<Dir>)> {
        // Banks wander up to 8 columns in or out; the water never leaves its side.
        let bend = ((self.meander[p] - noise::MAX / 2) * 30 / noise::MAX).clamp(-8, 8);
        let mut best: Option<(i32, Option<Dir>)> = None;
        for &(side, flow) in &self.setting.rivers {
            let width = band_width(self.world, "river_width", p, side, (11, 15));
            let depth = width + bend - from_side(self.size, p, side);
            if best.is_none_or(|(d, _)| depth > d) {
                best = Some((depth, Some(river_way(side, flow, self.all))));
            }
        }
        for &side in &self.setting.lakes {
            let width = band_width(self.world, "lake_width", p, side, (16, 22));
            let depth = width + bend - from_side(self.size, p, side);
            if best.is_none_or(|(d, _)| depth > d) {
                best = Some((depth, None));
            }
        }
        best
    }

    /// Whether a band's water covers `p`.
    pub fn covers(&self, p: Pos) -> bool {
        self.depth(p).is_some_and(|(d, _)| d > 0)
    }
}

/// Rivers and lake shores along the sides the overworld puts them on. Banks are kept clear.
///
/// A band is a course of the world: its bank wanders by a world field and its width by the
/// world position along the side, never by a draw of the square's stream, so it is the same in
/// every attempt and meets the band along the same side of the next square.
pub(super) fn sides(land: &mut Land, setting: &Setting) {
    let bands = Bands::of(setting, (land.width(), land.height()));
    if bands.is_empty() {
        return;
    }
    let mut middle = Vec::new();
    for p in land.cells() {
        let Some((depth, way)) = bands.depth(p) else {
            continue;
        };
        if depth > 0 {
            match way {
                Some(dir) => land.set_running(p, Flow::new(dir, RIVER_SPEED)),
                None => {
                    land.set(p, land.kit.water);
                    if depth > DEEP {
                        middle.push(p);
                    }
                }
            }
            land.set_claim(p, Claim::Fixed);
        } else if depth > -3 {
            land.claim_at_least(p, Claim::Clear);
        }
    }
    // Deep water only where still water lies all around it (never on the map's edge), so the
    // shore stays wadeable however the banks wander.
    let wet = |land: &Land, p: Pos| land.get(p) == Some(land.kit.water);
    let deep: Vec<Pos> = (middle.iter().copied())
        .filter(|p| Dir::ALL.iter().all(|d| wet(land, p.step(*d))))
        .collect();
    for p in deep {
        land.set(p, land.kit.deep_water);
    }
    // Shallows the deep water closes off (the banks wander along the side and across it) are
    // deep too: every still water left is waded to from the shore.
    if !middle.is_empty() {
        let shore = shore_reach(land);
        let cut_off: Vec<Pos> = (land.cells())
            .filter(|p| wet(land, *p) && !shore[*p] && !land.on_edge(*p))
            .collect();
        for p in cut_off {
            land.set(p, land.kit.deep_water);
        }
    }
}

/// The walkable cells reached (4-connected) from walkable ground that is not water.
fn shore_reach(land: &Land) -> crate::grid::Grid<bool> {
    let mut reached = crate::grid::Grid::new(land.width(), land.height(), false);
    let mut queue: std::collections::VecDeque<Pos> = (land.cells())
        .filter(|p| land.is_walkable(*p) && !land.is_water(*p))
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

/// A point on side `side` (N, E, S, or W) of the map, `margin` cells from its corners.
pub(super) fn point_on(land: &Land, rng: &mut Rng, side: Dir, margin: i32) -> Pos {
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

/// Lays the streams of the square: each stream port's stream (`ports`, its cells on the rim and
/// a stub straight in) winding to a meeting place inside, as wide as at its port; a spring rises
/// at the meeting place, and with `pond` (nowhere lower) the water stands there in a pond. All of
/// it is shallow water, laid for good (a band's water, laid before, stays as it is), so a way is
/// never blocked; the rim has a stream only at its ports. Draws from `rng` (the courses' stream)
/// only where a stream runs. Round a placed level (`keep_out`, its top-left cell and size,
/// `placed.rs`) the meeting place is beside it, and each stream runs the cheapest way round it.
pub(super) fn streams(
    land: &mut Land,
    rng: &mut Rng,
    ports: &[Port],
    (spring, pond): (bool, bool),
    keep_out: Option<(Pos, (i32, i32))>,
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
        let run: Vec<Pos> = match keep_out {
            None => {
                let points = course(rng, from, meet, 2, 6);
                (points.windows(2))
                    .flat_map(|pair| line4(pair[0], pair[1]))
                    .collect()
            }
            Some(block) => round(land, (from, meet), block),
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
    wet(land, meet, shallow, false);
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

    #[test]
    fn rivers_run_along_their_side_and_downstream() {
        assert_eq!(river_way(Dir::W, Dir::S, (0, 1)), Dir::S);
        assert_eq!(river_way(Dir::E, Dir::SE, (1, 1)), Dir::S);
        assert_eq!(river_way(Dir::N, Dir::E, (1, 0)), Dir::E);
        // Flowing straight at the side: the other river cells decide.
        assert_eq!(river_way(Dir::N, Dir::S, (1, 2)), Dir::E);
        assert_eq!(river_way(Dir::SW, Dir::SE, (1, 1)), Dir::SE);
    }
}
