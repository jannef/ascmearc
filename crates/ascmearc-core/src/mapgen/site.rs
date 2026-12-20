//! The site (#2689; #2640): what every floor of one branch shares,
//! so the branch is one place. A site is a small plain struct per kind, made at the top of a
//! floor's generation and never saved: a pure function of the run's seed and the branch (its data
//! included), so floors are still made in any order. Nothing in it comes from a finished floor.
//!
//! [`draw`] makes a site from the stream `site/<branch id>/<n>` ([`Rng::site`]) for the first `n`
//! in 0..16 whose check passes. The check reads the site and the branch's data only, every floor
//! of it, so the same site serves every floor and attempt; a site that never passes fails the
//! floor, as a floor fails whose attempts all fail.
//!
//! The mines' site ([`MineSite`], `mines.rs`): the shaft (the `<` stands there on every floor, in
//! the middle of its station), three to five lodes, each in a strip of the floor of its own (bent
//! bands through the rock, each moved a cell or so across itself per floor down, so a lode leans
//! as it goes), and the plot for the branch's named vaults,
//! sized for the most any floor names, clear of the station and of every floor's lodes. Places are
//! in thousandths of a floor's inner box, so a floor of another size keeps them where they are
//! relative to the whole; the station's and the plot's sizes, and a lode's width and lean, are in
//! cells. While it is drawn, a plot's place that meets the station on some floor is drawn again,
//! and so is a lode that crosses the station or the plot or is too short on some floor (the cells
//! of the lodes before it left out, as the floor lays them), a few times at most: the check that follows only confirms it.

use crate::content::{Content, DungeonDef, Generator, MinesParams};
use crate::geom::Pos;
use crate::grid::Grid;
use crate::rng::Rng;

/// Sites drawn at most before one passes, and draws at most of a plot's place.
const TRIES: u32 = 16;
/// A place's scale: thousandths.
const SCALE: i32 = 1000;
/// Cells kept between the map's edge and the site's places.
const EDGE: i32 = 2;
/// Cells of rock kept between a lode and the station, and between the station and the plot.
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

/// A floor of the branch as its site must fit it: how many floors down it is (0: the first), its
/// size, and its named vaults' sizes, in the order it stamps them.
#[derive(Clone, Debug)]
pub(super) struct SiteFloor {
    pub down: i32,
    pub size: (i32, i32),
    pub vaults: Vec<(i32, i32)>,
}

/// A place in thousandths of a floor's inner box.
type Mille = (i32, i32);

/// A mines branch's site (module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MineSite {
    shaft: Mille,
    /// The station's floor, `[width, height]`.
    station: (i32, i32),
    lodes: Vec<Lode>,
    /// The plot's place (its corner's, in the room the floor leaves it) and its size; none when
    /// no floor names a vault.
    plot: Option<(Mille, (i32, i32))>,
    /// The fewest lodes it must have.
    least: usize,
}

/// A lode: its bent middle line through a few points, its width, and how far it moves a floor.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Lode {
    points: Vec<Mille>,
    width: i32,
    lean: (i32, i32),
}

/// A mines floor's view of its site, in its own cells.
#[derive(Clone, Debug)]
pub(super) struct MineFloor {
    /// Where the `<` stands.
    pub shaft: Pos,
    /// The station's floor, its corners inclusive.
    pub station: (Pos, Pos),
    pub lodes: Vec<FloorLode>,
    /// The plot's corners, inclusive.
    pub plot: Option<(Pos, Pos)>,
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

/// The mines site of `def`, the floor `depth` of size `size` sees: `None` if no site passes.
pub(super) fn mine_floor(
    content: &Content,
    seed: u64,
    def: &DungeonDef,
    (depth, size): (u32, (i32, i32)),
) -> Option<MineFloor> {
    let mut floors = Vec::new();
    let mut params = None;
    for d in 1..=def.depth {
        let Some(plan) = def.plan(d) else { continue };
        let Generator::Mines(p) = &plan.generator else {
            continue;
        };
        params.get_or_insert(p);
        // The plan's vaults and a layer boss's lair: the plot holds whichever the floor stamps.
        let names = (plan.vaults.iter()).chain(def.boss_at(d).map(|b| &b.vault));
        let vaults = (names.filter_map(|n| content.vaults().iter().find(|v| v.id() == n)))
            .map(|v| (v.width(), v.height()))
            .collect();
        floors.push(SiteFloor {
            down: d as i32 - 1,
            size: (plan.width, plan.height),
            vaults,
        });
    }
    let params = params?;
    let plot = plot_size(&floors);
    let site = draw(
        seed,
        &def.id,
        |rng| MineSite::new(rng, params, plot, &floors),
        |site| site.check(&floors),
    )?;
    Some(site.at(size, depth as i32 - 1))
}

/// The plot that holds every floor's named vaults side by side, each with its ring of rock.
fn plot_size(floors: &[SiteFloor]) -> Option<(i32, i32)> {
    let ring = MinesParams::PLOT_RING;
    (floors.iter())
        .filter(|f| !f.vaults.is_empty())
        .map(|f| {
            let gaps = ring * (f.vaults.len() as i32 - 1);
            let wide: i32 = f.vaults.iter().map(|v| v.0).sum::<i32>() + gaps;
            let tall = f.vaults.iter().map(|v| v.1).max().unwrap_or(0);
            (wide + 2 * ring, tall + 2 * ring)
        })
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
}

impl MineSite {
    /// Draws a site: the shaft, the plot's place (drawn again while it meets the station on a
    /// floor), and the lodes, each drawn again while it fails a floor of `floors`, a few times at
    /// most.
    fn new(rng: &mut Rng, p: &MinesParams, plot: Option<(i32, i32)>, floors: &[SiteFloor]) -> Self {
        let mut site = Self {
            shaft: (rng.range(150, 850), rng.range(200, 800)),
            station: p.station,
            lodes: Vec::new(),
            plot: None,
            least: LEAST_LODES.min(p.lodes.0.max(0) as usize),
        };
        if let Some(size) = plot {
            for _ in 0..TRIES {
                site.plot = Some(((rng.range(0, SCALE), rng.range(0, SCALE)), size));
                if site.places_fit(floors) {
                    break;
                }
            }
        }
        // Each lode in a strip of its own, so the lodes spread over the floor; a strip whose
        // every draw fails is left without one.
        let want = rng.range(p.lodes.0, p.lodes.1).max(1);
        for k in 0..want {
            for _ in 0..LODE_TRIES {
                site.lodes.push(Lode::new(rng, p, (k, want)));
                if site.lode_fits(site.lodes.len() - 1, floors) {
                    break;
                }
                site.lodes.pop();
            }
        }
        site
    }

    /// The station on a floor of `size`, and the plot.
    fn places(&self, (w, h): (i32, i32)) -> (Pos, (Pos, Pos), Option<(Pos, Pos)>) {
        let shaft = cell(self.shaft, (w, h));
        let (sw, sh) = self.station;
        let min = Pos::new(shaft.x - sw / 2, shaft.y - sh / 2);
        let station = (min, Pos::new(min.x + sw - 1, min.y + sh - 1));
        // The plot's place is its corner's, within the room the floor leaves it.
        let plot = self.plot.map(|((mx, my), (pw, ph))| {
            let span = |side: i32, size: i32| (side - 2 * EDGE - size).max(0);
            let min = Pos::new(
                EDGE + mx * span(w, pw) / SCALE,
                EDGE + my * span(h, ph) / SCALE,
            );
            (min, Pos::new(min.x + pw - 1, min.y + ph - 1))
        });
        (shaft, station, plot)
    }

    /// The site on a floor of `size`, `down` floors below the first.
    pub(super) fn at(&self, size: (i32, i32), down: i32) -> MineFloor {
        let (shaft, station, plot) = self.places(size);
        let mut claimed = Grid::new(size.0, size.1, false);
        let lodes = (self.lodes.iter())
            .map(|lode| lode.on(size, down, &mut claimed))
            .collect();
        MineFloor {
            shaft,
            station,
            lodes,
            plot,
        }
    }

    /// Whether the station and the plot lie inside every floor, two cells apart.
    fn places_fit(&self, floors: &[SiteFloor]) -> bool {
        floors.iter().all(|f| {
            let (w, h) = f.size;
            let inside = |(min, max): (Pos, Pos)| {
                min.x >= EDGE && min.y >= EDGE && max.x <= w - 1 - EDGE && max.y <= h - 1 - EDGE
            };
            let (_, station, plot) = self.places(f.size);
            let plot_fits = match plot {
                Some(plot) => inside(plot) && !boxes_meet(plot, station, CLEAR),
                None => f.vaults.is_empty(),
            };
            inside(station) && plot_fits
        })
    }

    /// Whether the `k`th lode is long enough on every floor without the cells the lodes before it
    /// claim there (as [`MineSite::at`] lays them), and clear of the station and the plot.
    fn lode_fits(&self, k: usize, floors: &[SiteFloor]) -> bool {
        floors.iter().all(|f| {
            let (_, station, plot) = self.places(f.size);
            let claimed = &mut Grid::new(f.size.0, f.size.1, false);
            for l in &self.lodes[..k] {
                l.on(f.size, f.down, claimed);
            }
            let band = self.lodes[k].on(f.size, f.down, claimed).band;
            band.len() >= MIN_LODE
                && (band.iter()).all(|(p, _)| {
                    !boxes_meet((*p, *p), station, CLEAR)
                        && plot.is_none_or(|plot| !boxes_meet((*p, *p), plot, 1))
                })
        })
    }

    /// The site's own check (module docs): the station and the plot inside every floor and
    /// apart, enough lodes, and every lode long enough and clear of both on every floor.
    pub(super) fn check(&self, floors: &[SiteFloor]) -> bool {
        self.places_fit(floors)
            && self.lodes.len() >= self.least
            && (0..self.lodes.len()).all(|k| self.lode_fits(k, floors))
    }
}

/// A place's cell on a floor of `size`.
fn cell((x, y): Mille, (w, h): (i32, i32)) -> Pos {
    Pos::new(
        EDGE + x * (w - 1 - 2 * EDGE) / SCALE,
        EDGE + y * (h - 1 - 2 * EDGE) / SCALE,
    )
}

impl Lode {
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

/// Whether two boxes come within `k` cells of each other.
fn boxes_meet(a: (Pos, Pos), b: (Pos, Pos), k: i32) -> bool {
    a.0.x <= b.1.x + k && b.0.x <= a.1.x + k && a.0.y <= b.1.y + k && b.0.y <= a.1.y + k
}
