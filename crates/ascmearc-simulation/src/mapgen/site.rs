//! The site: what every floor of one branch shares,
//! so the branch is one place. A site is a small plain struct per kind, made at the top of a
//! floor's generation and never saved: a pure function of the run's seed and the branch (its data
//! included), so floors are still made in any order. Nothing in it comes from a finished floor.
//!
//! [`draw`] makes a site from the stream `site/<branch id>/<n>` ([`Rng::site`]) for the first `n`
//! in 0..16 whose check passes. The check reads the site and the branch's data only, every floor
//! of it, so the same site serves every floor and attempt; a site that never passes fails the
//! floor, as a floor fails whose attempts all fail.
//!
//! The mines' site ([`MineLode`]s, `mines.rs`): two to five lodes, each in a strip of the floor of
//! its own (bent bands through the rock, each moved a cell or so across itself per floor down, so a
//! lode leans as it goes). Places are in thousandths of a floor's inner box, so a floor of another
//! size keeps them where they are relative to the whole; a lode's width and lean are in cells. A
//! lode that is too short on some floor (the cells of the lodes before it left out, as the floor
//! lays them) is drawn again, a few times at most. The stairs, which are another on each floor
//! (`stairs.rs`), and its named vaults cut the lodes they meet there ([`MineFloor::new`]).

use crate::content::{DungeonDef, Generator, MinesParams};
use crate::geom::Pos;
use crate::grid::Grid;
use crate::rng::Rng;
use ascmearc_floors::Rect;

/// Sites drawn at most before one passes.
const TRIES: u32 = 16;
/// A place's scale: thousandths.
const SCALE: i32 = 1000;
/// Cells kept between the map's edge and the site's places.
const EDGE: i32 = 2;
/// Cells of rock kept between a lode and the station or a named vault.
const CLEAR: i32 = 2;
/// Draws at most of a lode in its strip.
const LODE_TRIES: u32 = 48;
/// The fewest lodes a mines site has (fewer if the data asks for fewer).
const LEAST_LODES: usize = 2;
/// The fewest cells a lode has on any floor.
const MIN_LODE: usize = 24;

/// The site the stream `site/<branch>/<n>` makes for the first `n` in 0..16 that `check` passes.
pub(super) fn draw<S>(
    seed: u64,
    branch: &str,
    make: impl Fn(&mut Rng) -> S,
    check: impl Fn(&S) -> bool,
) -> Option<S> {
    (0..TRIES).find_map(|n| {
        let site = make(&mut Rng::site(seed, branch, n));
        check(&site).then_some(site)
    })
}

/// A place in thousandths of a floor's inner box.
type Mille = (i32, i32);

/// A lode: its bent middle line through a few points, its width, and how far it moves a floor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MineLode {
    points: Vec<Mille>,
    width: i32,
    lean: (i32, i32),
}

/// A mines floor's workings to be: the station, and what the rock holds of the branch's lodes.
#[derive(Clone, Debug)]
pub(super) struct MineFloor {
    /// The station's floor, its corners inclusive, the `<` in its middle.
    pub station: (Pos, Pos),
    pub lodes: Vec<FloorLode>,
}

/// A lode on one floor.
#[derive(Clone, Debug)]
pub(super) struct FloorLode {
    /// Its middle line, cell after cell (each a king's move from the last).
    pub line: Vec<Pos>,
    /// Its cells, each with the place on `line` it lies beside, in the line's order.
    pub band: Vec<(Pos, usize)>,
    /// How far its cells reach from the line (Chebyshev): half its width.
    pub half: i32,
}

/// The lodes of `def` as its floor `depth` of size `size` has them: `None` if no site passes.
pub(super) fn mine_lodes(
    seed: u64,
    def: &DungeonDef,
    (depth, size): (u32, (i32, i32)),
) -> Option<Vec<FloorLode>> {
    let down = |depth: u32| (depth - def.first()) as i32;
    let mut floors = Vec::new();
    let mut params = None;
    for d in def.depths() {
        let Some(plan) = def.plan(d) else { continue };
        let Generator::Mines(p) = &plan.generator else {
            continue;
        };
        params.get_or_insert(p);
        floors.push((down(d), (plan.width, plan.height)));
    }
    let p = params?;
    let least = LEAST_LODES.min(p.lodes.0.max(0) as usize);
    let lodes = draw(
        seed,
        &def.id,
        |rng| draw_lodes(rng, p, &floors),
        |lodes| lodes.len() >= least,
    )?;
    Some(on_floor(&lodes, (down(depth), size)))
}

/// The lodes, each in a strip of its own, so they spread over the floor; a strip whose every draw
/// is too short on one of `floors` (how many floors down it is, and its size) is left without one.
fn draw_lodes(rng: &mut Rng, p: &MinesParams, floors: &[(i32, (i32, i32))]) -> Vec<MineLode> {
    let mut lodes: Vec<MineLode> = Vec::new();
    let want = rng.range(p.lodes.0, p.lodes.1).max(1);
    for k in 0..want {
        for _ in 0..LODE_TRIES {
            lodes.push(MineLode::new(rng, p, (k, want)));
            let long = |f| (on_floor(&lodes, f).last()).is_some_and(|l| l.band.len() >= MIN_LODE);
            if floors.iter().all(|f| long(*f)) {
                break;
            }
            lodes.pop();
        }
    }
    lodes
}

/// `lodes` on a floor of `size`, `down` floors below the first, each without the cells of those
/// before it.
fn on_floor(lodes: &[MineLode], (down, size): (i32, (i32, i32))) -> Vec<FloorLode> {
    let mut claimed = Grid::new(size.0, size.1, false);
    (lodes.iter())
        .map(|lode| lode.on(size, down, &mut claimed))
        .collect()
}

impl MineFloor {
    /// The floor with a station of the size `station` round `up`. The rock keeps the lodes clear of
    /// it and of `vaults`; one that has hardly a cell left is none.
    pub(super) fn new(
        lodes: &[FloorLode],
        (up, station): (Pos, (i32, i32)),
        vaults: &[Rect],
    ) -> Self {
        let (w, h) = station;
        let station = Rect::new(up.x - w / 2, up.y - h / 2, w, h);
        let clear = |p: Pos| {
            let p = Rect::new(p.x, p.y, 1, 1);
            (vaults.iter().chain([&station])).all(|b| b.gap(&p) >= CLEAR)
        };
        let mut lodes = lodes.to_vec();
        for lode in &mut lodes {
            lode.band.retain(|(p, _)| clear(*p));
        }
        lodes.retain(|l| l.band.len() >= MIN_LODE);
        let min = Pos::new(station.x, station.y);
        Self {
            station: (min, Pos::new(min.x + w - 1, min.y + h - 1)),
            lodes,
        }
    }
}

/// A place's cell on a floor of `size`.
fn cell((x, y): Mille, (w, h): (i32, i32)) -> Pos {
    Pos::new(
        EDGE + x * (w - 1 - 2 * EDGE) / SCALE,
        EDGE + y * (h - 1 - 2 * EDGE) / SCALE,
    )
}

impl MineLode {
    /// Draws the `k`th lode of `n`: its ends, mostly along the floor's length (in the `k`th of
    /// `n` strips down the floor) and now and then across it (in the `k`th strip along it), two
    /// bends between, its width, and its lean across itself.
    fn new(rng: &mut Rng, p: &MinesParams, (k, n): (i32, i32)) -> Self {
        let strip = |rng: &mut Rng| rng.range(k * SCALE / n, (k + 1) * SCALE / n);
        let along = rng.chance(70);
        let (a, b) = if along {
            (
                (rng.range(0, 250), strip(rng)),
                (rng.range(750, SCALE), strip(rng)),
            )
        } else {
            (
                (strip(rng), rng.range(0, 150)),
                (strip(rng), rng.range(850, SCALE)),
            )
        };
        let mut bend = |k: i32| {
            let along = |s: i32, e: i32| s + (e - s) * k / 3;
            (
                (along(a.0, b.0) + rng.range(-100, 100)).clamp(0, SCALE),
                (along(a.1, b.1) + rng.range(-150, 150)).clamp(0, SCALE),
            )
        };
        let points = vec![a, bend(1), bend(2), b];
        let width = rng.range(p.lode_width.0 / 2, p.lode_width.1 / 2) * 2 + 1;
        // It leans across itself: a lode along the floor up or down, one across it sideways.
        let lean = rng.range(-p.lean, p.lean);
        let lean = if along { (0, lean) } else { (lean, 0) };
        Self {
            points,
            width,
            lean,
        }
    }

    /// The lode on a floor of `size`, `down` floors below the first: its line through its points,
    /// moved by its lean, and its band, without the cells `claimed` already holds (a lode drawn
    /// before it), which it claims.
    fn on(&self, (w, h): (i32, i32), down: i32, claimed: &mut Grid<bool>) -> FloorLode {
        let points: Vec<Pos> = (self.points.iter())
            .map(|m| {
                let c = cell(*m, (w, h));
                Pos::new(
                    (c.x + self.lean.0 * down).clamp(EDGE, w - 1 - EDGE),
                    (c.y + self.lean.1 * down).clamp(EDGE, h - 1 - EDGE),
                )
            })
            .collect();
        let mut line = vec![points[0]];
        for pair in points.windows(2) {
            line.extend(pair[0].line_between(pair[1]));
            if line.last() != Some(&pair[1]) {
                line.push(pair[1]);
            }
        }
        let half = self.width / 2;
        let mut band = Vec::new();
        for (i, c) in line.iter().enumerate() {
            for dy in -half..=half {
                for dx in -half..=half {
                    let q = Pos::new(c.x + dx, c.y + dy);
                    let inner = q.x > 0 && q.y > 0 && q.x < w - 1 && q.y < h - 1;
                    if inner && !claimed[q] {
                        claimed[q] = true;
                        band.push((q, i));
                    }
                }
            }
        }
        FloorLode { line, band, half }
    }
}
