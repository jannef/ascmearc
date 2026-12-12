//! The steading (docs/design/level-generators.md §6.6): a lone farm, a location whose square the
//! local pipeline makes, so it keeps the edge contract like any square. Its land is made as a
//! road cell's (`mod.rs`, the land of most of its neighbours); the farm is laid after the streams,
//! before anything grows, from the steading's own stream (`steading/<id>`), the same in every
//! attempt.
//!
//! 1. **The plan**: a house and one or two outbuildings (outdoor vaults whose `steading` names
//!    the part), a yard between them, a fenced garden and orchard either side of the house; the
//!    whole turned so the house lies north or south of the yard, mirrored or not.
//! 2. **The site**: the place the plan fits on dry ground, off the rim by [`MARGIN`] (clear of the
//!    road's stubs), that scores best on level ground (no rock, no standing wet in the world
//!    fields), near water, a short walk from a road port (else a way port), with room for fields
//!    either side, and near the middle. Where the whole plan has no clear site, the plan without
//!    its outbuildings; then the house and its yard alone, where they fit best ([`Tier`]). No
//!    water within [`NEAR_WATER`] of the yard: a pond is dug beside the farm.
//! 3. **The fields**: two to four fenced fields round the farm, [`GAP`] cells off it, each where
//!    it fits on dry, free ground, ploughed, stubbled, and cropped in strips or a pasture, its
//!    gate on the side towards the yard.
//! 4. **The track**: the road ends in the yard (design §7.5): its stubs are laid as the road's
//!    (`road::stubs`), and a track, one cell of dirt road, runs on from each to the yard by the
//!    cheapest way round the farm; with no road, one track runs from the yard to the nearest way
//!    port.
//! 5. **Grazed land**: after the land has grown, bushes and tall grass within [`GRAZED`] cells of
//!    the farm are grass ([`graze`]).
//! 6. **The folk** (#3391): the household the overworld's legend gives the steading
//!    (`content/folk.rs`), placed last, when the land is made ([`settle`]), each on a free cell of
//!    the part of the farm it keeps to, spread along that part's cells in row order; no draw. A
//!    lived-in steading's house is an intact one (`ruin = false`), never the burnt one.
//!
//! Nothing here touches the rim but the road's stubs, which are the road's own. Every gate is a
//! closed door, which the join and the checks count as a way (`reach.rs`); the orchard's trees
//! stand in rows with open rows between, so they cut nothing, and the join is the safety net.

use super::super::connect::cheapest_path;
use super::Setting;
use super::fields::Fields;
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use crate::content::{CreatureSpawn, FarmPart, Folk, SteadingPart, Turn, Vault};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;

/// How far the farm keeps from the rim: the road's stubs run three cells in.
const MARGIN: i32 = 5;
/// The yard's rows.
const YARD: i32 = 5;
/// The garden's and the orchard's size, their fence included.
const PLOT: (i32, i32) = (9, 6);
/// Cells of open ground between the farm and its fields.
const GAP: i32 = 2;
/// How far the fields keep from the rim.
const FIELD_MARGIN: i32 = 2;
/// The fields' size, their fence included: across from the farm (most, least), and along it at
/// most.
const FIELD_DEPTH: (i32, i32) = (16, 7);
const FIELD_LENGTH: i32 = 22;
/// Water within this many cells of the yard's middle is near; none, and a pond is dug.
const NEAR_WATER: i32 = 14;
/// How far round the farm the land is grazed.
const GRAZED: i32 = 8;

/// A rectangle: its top-left cell and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    at: Pos,
    size: (i32, i32),
}

impl Rect {
    fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            at: Pos::new(x, y),
            size: (w, h),
        }
    }

    fn cells(self) -> impl Iterator<Item = Pos> {
        let Rect { at, size: (w, h) } = self;
        (at.y..at.y + h).flat_map(move |y| (at.x..at.x + w).map(move |x| Pos::new(x, y)))
    }

    fn middle(self) -> Pos {
        Pos::new(self.at.x + self.size.0 / 2, self.at.y + self.size.1 / 2)
    }

    /// Whether `p` lies on its border.
    fn on_border(self, p: Pos) -> bool {
        let Rect { at, size: (w, h) } = self;
        p.x == at.x || p.y == at.y || p.x == at.x + w - 1 || p.y == at.y + h - 1
    }

    /// Grown by `n` cells on every side.
    fn grown(self, n: i32) -> Self {
        Rect::new(
            self.at.x - n,
            self.at.y - n,
            self.size.0 + 2 * n,
            self.size.1 + 2 * n,
        )
    }

    /// Moved by `d`.
    fn shifted(self, d: Pos) -> Self {
        Rect::new(self.at.x + d.x, self.at.y + d.y, self.size.0, self.size.1)
    }

    /// Whether it shares a cell with `o`.
    fn meets(self, o: Rect) -> bool {
        self.at.x < o.at.x + o.size.0
            && o.at.x < self.at.x + self.size.0
            && self.at.y < o.at.y + o.size.1
            && o.at.y < self.at.y + self.size.1
    }

    /// Whether `p` lies in it.
    fn holds(self, p: Pos) -> bool {
        self.meets(Rect::new(p.x, p.y, 1, 1))
    }

    /// The smallest rectangle holding both.
    fn union(self, o: Rect) -> Self {
        let x0 = self.at.x.min(o.at.x);
        let y0 = self.at.y.min(o.at.y);
        let x1 = (self.at.x + self.size.0).max(o.at.x + o.size.0);
        let y1 = (self.at.y + self.size.1).max(o.at.y + o.size.1);
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
}

/// A fenced plot of the farm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plot {
    /// Beds of crop and dug earth.
    Garden,
    /// Fruit trees in rows on grass.
    Orchard,
    /// Ploughed, stubbled, and cropped in strips.
    Arable,
    Pasture,
}

/// The farm drawn at the origin: its size, its buildings, its yard, and its garden and orchard.
struct Layout {
    size: (i32, i32),
    buildings: Vec<(Pos, Vault)>,
    yard: Rect,
    plots: Vec<(Rect, Plot)>,
}

/// What the rest of the square's making needs of the farm.
#[derive(Clone, Copy, Debug)]
pub(super) struct Farm {
    /// The middle of the yard: where the road and the lanes end, and where the square starts.
    pub yard: Pos,
    /// The farm and its fields.
    bounds: Rect,
    /// The cells of each part of the farm a household keeps to ([`settle`]): each building's own
    /// (its vault's cells), the yard, and the inside of the garden and the orchard.
    homes: Vec<(FarmPart, Vec<Pos>)>,
}

/// The way a rectangle lies flipped top to bottom (`flip`) and mirrored left to right (`mirror`).
fn turn(flip: bool, mirror: bool) -> Turn {
    match (flip, mirror) {
        (false, false) => Turn::ALL[0],
        // Mirrored, then turned half round: upside down.
        (true, false) => Turn::ALL[6],
        (false, true) => Turn::ALL[4],
        (true, true) => Turn::ALL[2],
    }
}

/// How much of the plan a site must hold, from the whole down to the house and its yard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Whole,
    /// No outbuildings.
    NoOutbuildings,
    /// The house and its yard only.
    House,
}

/// Draws the plan (module docs, 1) of `tier`; a `lived` steading's house is an intact one.
fn plan(land: &Land, rng: &mut Rng, tier: Tier, lived: bool) -> Layout {
    let compact = tier == Tier::House;
    let content = land.content;
    let of = |part: SteadingPart| {
        let mut v: Vec<&Vault> = (content.vaults().iter())
            .filter(|v| v.is_outdoor() && v.steading == Some(part))
            .filter(|v| !(lived && part == SteadingPart::House && v.ruin))
            .collect();
        v.sort_by(|a, b| a.id().cmp(b.id()));
        v
    };
    let houses = of(SteadingPart::House);
    let mut outbuildings = of(SteadingPart::Outbuilding);
    let house = (!houses.is_empty()).then(|| houses[rng.index(houses.len())]);
    rng.shuffle(&mut outbuildings);
    let count = 1 + rng.index(2);
    outbuildings.truncate(if tier == Tier::Whole { count } else { 0 });
    let (flip, mirror) = (rng.chance(50), rng.chance(50));
    // Drawn with the house north of the yard, its door (at the bottom of its file) on it, and
    // the outbuildings south, upside down so their doors face it too; turned at the end.
    let house = house.map(|v| v.turned(turn(flip, mirror)));
    let outbuildings: Vec<Vault> = (outbuildings.iter())
        .map(|v| v.turned(turn(!flip, mirror)))
        .collect();
    let (hw, hh) = house.as_ref().map_or((5, 3), |v| (v.width(), v.height()));
    let plots = if compact { 0 } else { PLOT.0 + 1 };
    let row_a = (hw + 2 * plots, if compact { hh } else { hh.max(PLOT.1) });
    let row_c = (
        (outbuildings.iter()).map(|v| v.width() + 3).sum::<i32>() - 1,
        (outbuildings.iter()).map(|v| v.height()).max().unwrap_or(0),
    );
    let w = row_a.0.max(row_c.0 + 2);
    let h = row_a.1 + YARD + row_c.1;
    let left = (w - row_a.0) / 2;
    let mut buildings = Vec::new();
    let mut plots_at = Vec::new();
    let put = |r: Rect| {
        let x = if mirror {
            w - r.at.x - r.size.0
        } else {
            r.at.x
        };
        let y = if flip { h - r.at.y - r.size.1 } else { r.at.y };
        Rect::new(x, y, r.size.0, r.size.1)
    };
    if let Some(house) = house {
        let r = put(Rect::new(left + plots, row_a.1 - hh, hw, hh));
        buildings.push((r.at, house));
    }
    if !compact {
        let y = row_a.1 - PLOT.1;
        plots_at.push((put(Rect::new(left, y, PLOT.0, PLOT.1)), Plot::Garden));
        let x = left + plots + hw + 1;
        plots_at.push((put(Rect::new(x, y, PLOT.0, PLOT.1)), Plot::Orchard));
    }
    let n = outbuildings.len() as i32;
    for (i, v) in outbuildings.into_iter().enumerate() {
        let x = match (n, i) {
            (1, _) => (w - v.width()) / 2,
            (_, 0) => 1,
            _ => w - 1 - v.width(),
        };
        let r = put(Rect::new(x, row_a.1 + YARD, v.width(), v.height()));
        buildings.push((r.at, v));
    }
    let yard = put(Rect::new(0, row_a.1, w, YARD));
    Layout {
        size: (w, h),
        buildings,
        yard,
        plots: plots_at,
    }
}

/// Counts over rectangles of a grid of flags, by summed area.
struct Sums {
    width: i32,
    height: i32,
    sums: Vec<i32>,
}

impl Sums {
    fn of(land: &Land, flag: impl Fn(Pos) -> bool) -> Self {
        let (w, h) = (land.width(), land.height());
        let mut sums = vec![0; ((w + 1) * (h + 1)) as usize];
        let i = |x: i32, y: i32| (y * (w + 1) + x) as usize;
        for y in 0..h {
            for x in 0..w {
                let here = i32::from(flag(Pos::new(x, y)));
                sums[i(x + 1, y + 1)] =
                    here + sums[i(x, y + 1)] + sums[i(x + 1, y)] - sums[i(x, y)];
            }
        }
        Self {
            width: w,
            height: h,
            sums,
        }
    }

    /// How many cells of `r` are flagged; a cell off the grid counts as flagged.
    fn count(&self, r: Rect) -> i32 {
        let i = |x: i32, y: i32| (y * (self.width + 1) + x) as usize;
        let (x0, y0) = (r.at.x.clamp(0, self.width), r.at.y.clamp(0, self.height));
        let x1 = (r.at.x + r.size.0).clamp(0, self.width);
        let y1 = (r.at.y + r.size.1).clamp(0, self.height);
        let off = r.size.0 * r.size.1 - (x1 - x0) * (y1 - y0);
        off + self.sums[i(x1, y1)] - self.sums[i(x0, y1)] - self.sums[i(x1, y0)]
            + self.sums[i(x0, y0)]
    }
}

/// How far each cell lies from the nearest water, in steps of eight ways; `i32::MAX` with none.
fn water_distance(land: &Land) -> Grid<i32> {
    let (w, h) = (land.width(), land.height());
    let mut dist = Grid::new(w, h, i32::MAX);
    let mut queue = std::collections::VecDeque::new();
    for p in land.cells().filter(|p| land.is_water(*p)) {
        dist[p] = 0;
        queue.push_back(p);
    }
    while let Some(p) = queue.pop_front() {
        for d in Dir::ALL {
            let q = p.step(d);
            if land.in_bounds(q) && dist[q] == i32::MAX {
                dist[q] = dist[p] + 1;
                queue.push_back(q);
            }
        }
    }
    dist
}

/// Where a road or a track from outside comes in: the inner end of each road port's stub, else
/// the cell inside each way port.
fn comings(land: &Land, setting: &Setting, ports: &[Port]) -> Vec<Pos> {
    let size = (land.width(), land.height());
    let inward = |port: &Port, k: i32| {
        let (ix, iy) = port.side.opposite().delta();
        let p = port.cells(size)[0];
        Pos::new(p.x + ix * k, p.y + iy * k)
    };
    let roads: Vec<Pos> = (ports.iter())
        .filter(|p| p.kind == PortKind::Road)
        .map(|p| inward(p, 3))
        .chain(diagonal_roads(land, setting))
        .collect();
    if !roads.is_empty() {
        return roads;
    }
    (ports.iter())
        .filter(|p| p.kind == PortKind::Way)
        .map(|p| inward(p, 1))
        .collect()
}

/// The cells inside the corners a diagonal road comes in by.
fn diagonal_roads(land: &Land, setting: &Setting) -> Vec<Pos> {
    let (w, h) = (land.width(), land.height());
    (setting.roads.iter())
        .filter(|d| d.delta().0 != 0 && d.delta().1 != 0)
        .map(|d| {
            let (dx, dy) = d.delta();
            Pos::new(
                if dx < 0 { 1 } else { w - 2 },
                if dy < 0 { 1 } else { h - 2 },
            )
        })
        .collect()
}

/// The top-left cell of the best site for a farm of `size` (module docs, 2), and whether it is
/// clear: none clear, the least blocked (a square all but drowned).
fn site(land: &Land, setting: &Setting, ports: &[Port], size: (i32, i32)) -> Option<(Pos, bool)> {
    let (w, h) = (land.width(), land.height());
    let blocked = Sums::of(land, |p| land.claim(p) != Claim::Free || land.is_water(p));
    let fields = Fields::new(land, setting);
    let rough = Sums::of(land, |p| fields.rock(p) > 0 || fields.wet(p) > 0);
    let water = water_distance(land);
    let comings = comings(land, setting, ports);
    let c = land.center();
    let mut best: Option<((i32, i32, i32, i32), Pos)> = None;
    for y in MARGIN + 1..=h - MARGIN - 1 - size.1 {
        for x in MARGIN + 1..=w - MARGIN - 1 - size.0 {
            let r = Rect::new(x, y, size.0, size.1);
            let m = r.middle();
            let near = match water[m] {
                i32::MAX => 0,
                d => (d - NEAR_WATER).max(0),
            };
            let walk = (comings.iter())
                .map(|q| (q.x - m.x).abs() + (q.y - m.y).abs())
                .min()
                .unwrap_or(0);
            let middle = (m.x - c.x).abs() + 2 * (m.y - c.y).abs();
            // Room for fields either side: blocked or off the square, it counts against.
            let beside = GAP + FIELD_DEPTH.1 + 3;
            let wide = Rect::new(x - beside, y, size.0 + 2 * beside, size.1);
            let room = blocked.count(wide) / 4;
            let score = 8 * rough.count(r) + 2 * near + walk / 2 + middle / 4 + room;
            let key = (blocked.count(r.grown(1)), score, y, x);
            if best.is_none_or(|(b, _)| key < b) {
                best = Some((key, Pos::new(x, y)));
            }
        }
    }
    best.map(|((blocked, ..), at)| (at, blocked == 0))
}

/// Lays the farm of a steading's square (module docs, 1 to 4) from its plan's stream `rng`: what
/// the rest of the making needs of it. A `lived` one (with folk) has an intact house.
pub(super) fn lay(
    land: &mut Land,
    setting: &Setting,
    ports: &[Port],
    rng: &mut Rng,
    lived: bool,
) -> Farm {
    // The most of the plan a clear site holds; none, the house and its yard where it fits best.
    let mut chosen = None;
    for tier in [Tier::Whole, Tier::NoOutbuildings] {
        let layout = plan(land, rng, tier, lived);
        if let Some((at, true)) = site(land, setting, ports, layout.size) {
            chosen = Some((layout, at));
            break;
        }
    }
    let (layout, at) = chosen.unwrap_or_else(|| {
        let compact = plan(land, rng, Tier::House, lived);
        let found = site(land, setting, ports, compact.size);
        let (w, h) = (land.width(), land.height());
        let middle = Pos::new((w - compact.size.0) / 2, (h - compact.size.1) / 2);
        let at = found.map_or(middle, |(at, _)| at);
        (compact, at)
    });
    let origin = at;
    let core = Rect::new(origin.x, origin.y, layout.size.0, layout.size.1);
    let yard_rect = layout.yard.shifted(origin);
    let yard = yard_rect.middle();
    let k = land.kit;
    // The farm keeps a ring of open ground round it.
    for p in core.grown(1).cells() {
        land.claim_at_least(p, Claim::Clear);
    }
    for p in yard_rect.cells() {
        if land.claim(p) != Claim::Fixed {
            land.set(p, k.road);
        }
    }
    let mut homes = vec![(FarmPart::Yard, yard_rect.cells().collect())];
    for (p, vault) in &layout.buildings {
        let at = Pos::new(origin.x + p.x, origin.y + p.y);
        super::stamp(land, vault, at);
        let part = match vault.steading {
            Some(SteadingPart::House) => FarmPart::House,
            _ => FarmPart::Outbuilding,
        };
        let own = (vault.template.terrain.iter())
            .filter(|(_, t)| **t != land.kit.void)
            .map(|(q, _)| Pos::new(at.x + q.x, at.y + q.y));
        homes.push((part, own.collect()));
    }
    for (r, plot) in &layout.plots {
        let part = match plot {
            Plot::Garden => FarmPart::Garden,
            _ => FarmPart::Orchard,
        };
        let r = r.shifted(origin);
        homes.push((part, r.cells().filter(|p| !r.on_border(*p)).collect()));
    }
    let mut farm = Grid::new(land.width(), land.height(), false);
    for (r, plot) in &layout.plots {
        fence(land, rng, r.shifted(origin), *plot, yard);
    }
    for p in core.cells() {
        if !yard_rect.holds(p) {
            farm[p] = true;
        }
        land.set_claim(p, Claim::Fixed);
    }
    let stubs = super::road::stubs(land, &setting.roads, ports);
    let mut bounds = core;
    if water_distance(land)[yard] > NEAR_WATER
        && let Some(pond) = pond(land, rng, core)
    {
        bounds = bounds.union(pond);
        for p in pond.cells() {
            farm[p] = true;
        }
    }
    for field in fields(land, rng, core) {
        let plot = if rng.chance(70) {
            Plot::Arable
        } else {
            Plot::Pasture
        };
        fence(land, rng, field, plot, yard);
        for p in field.cells() {
            farm[p] = true;
        }
        bounds = bounds.union(field);
    }
    let starts = match stubs.is_empty() {
        true => nearest(&comings(land, setting, ports), yard),
        false => stubs,
    };
    for from in starts {
        track(land, &farm, from, yard_rect);
    }
    Farm {
        yard,
        bounds,
        homes,
    }
}

/// Places the steading's `folk` (module docs, 6): each on a free cell of its part of the farm
/// (an outbuilding's, else the yard's; the yard's when its part has no free cell), the folk of
/// one part spread evenly along its free cells in row order. A free cell is walkable plain ground
/// (no feature, no door), holds no pile and no creature, and is not the square's start.
pub(super) fn settle(land: &mut Land, farm: &Farm, folk: &[Folk], start: Pos) {
    let content = land.content;
    let free = |land: &Land, p: Pos| {
        land.in_bounds(p)
            && p != start
            && land.is_walkable(p)
            && (land.get(p)).is_some_and(|t| !content.terrain(t).stands_on_ground())
            && !land.objects.contains_key(&p)
            && !land.creatures.iter().any(|c| c.pos == p)
    };
    let cells = |land: &Land, part: FarmPart| -> Vec<Pos> {
        let mut cells: Vec<Pos> = (farm.homes.iter())
            .filter(|(p, _)| *p == part)
            .flat_map(|(_, cells)| cells.iter().copied())
            .filter(|p| free(land, *p))
            .collect();
        cells.sort_by_key(|p| (p.y, p.x));
        cells
    };
    for part in [
        FarmPart::House,
        FarmPart::Outbuilding,
        FarmPart::Garden,
        FarmPart::Orchard,
        FarmPart::Yard,
    ] {
        let here: Vec<&Folk> = folk.iter().filter(|f| f.at == part).collect();
        if here.is_empty() {
            continue;
        }
        let mut open = cells(land, part);
        if open.len() < here.len() {
            open = cells(land, FarmPart::Yard);
        }
        let n = here.len();
        for (k, f) in here.into_iter().enumerate() {
            // Spread along the cells; one taken already (a yard shared with a part placed
            // before) moves on to the next free one.
            let from = (2 * k + 1) * open.len() / (2 * n);
            let Some(&at) = (open[from..].iter().chain(open[..from].iter()))
                .find(|p| free(land, **p))
            else {
                continue;
            };
            land.creatures.push(CreatureSpawn {
                creature: f.creature,
                faction: None,
                alignment: None,
                npc: f.npc.clone(),
                pos: at,
                route: Vec::new(),
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: true,
                asleep: false,
                status: Vec::new(),
            });
        }
    }
}

/// The one of `cells` nearest `to` (row order breaks ties), alone.
fn nearest(cells: &[Pos], to: Pos) -> Vec<Pos> {
    (cells.iter().copied())
        .min_by_key(|p| ((p.x - to.x).abs() + (p.y - to.y).abs(), p.y, p.x))
        .into_iter()
        .collect()
}

/// Fences plot `r` of kind `plot`, grows it, and sets its gate on its side nearest `yard`.
fn fence(land: &mut Land, rng: &mut Rng, r: Rect, plot: Plot, yard: Pos) {
    let k = land.kit;
    let strips: Vec<_> = (0..r.size.1 / super::farm::STRIP + 1)
        .map(|_| [k.plough, k.stubble, k.crop][rng.index(3)])
        .collect();
    for p in r.cells() {
        let (dx, dy) = (p.x - r.at.x - 1, p.y - r.at.y - 1);
        let t = match plot {
            _ if r.on_border(p) => k.fence,
            Plot::Garden if dy % 2 == 0 => k.crop,
            Plot::Garden => k.plough,
            Plot::Orchard if dx % 3 == 1 && dy % 2 == 0 => k.tree,
            Plot::Orchard | Plot::Pasture => k.grass,
            Plot::Arable => strips[(dy / super::farm::STRIP) as usize],
        };
        land.set(p, t);
        land.set_claim(p, Claim::Fixed);
    }
    let gate = (r.cells())
        .filter(|p| r.on_border(*p))
        .filter(|p| {
            let corner = (p.x == r.at.x || p.x == r.at.x + r.size.0 - 1)
                && (p.y == r.at.y || p.y == r.at.y + r.size.1 - 1);
            !corner
        })
        .min_by_key(|p| ((p.x - yard.x).abs() + (p.y - yard.y).abs(), p.y, p.x));
    if let Some(gate) = gate {
        land.set(gate, k.gate);
        // Nothing grows before it.
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            land.claim_at_least(gate.step(d), Claim::Clear);
        }
    }
    for p in r.grown(1).cells() {
        land.claim_at_least(p, Claim::Clear);
    }
}

/// Digs a pond beside the farm `core`, on free dry ground, if one fits: its cells.
fn pond(land: &mut Land, rng: &mut Rng, core: Rect) -> Option<Rect> {
    let rx = rng.range(3, 5);
    let ry = (rx / 2).max(2);
    let m = core.middle();
    let (hx, hy) = (core.size.0 / 2, core.size.1 / 2);
    let spots = [
        Pos::new(m.x + hx + GAP + rx + 1, m.y),
        Pos::new(m.x - hx - GAP - rx - 1, m.y),
        Pos::new(m.x, m.y + hy + GAP + ry + 1),
        Pos::new(m.x, m.y - hy - GAP - ry - 1),
    ];
    for c in spots {
        let cells = land.blob(rng, c, rx, ry, 250);
        let free = |p: Pos| {
            !land.on_edge(p)
                && Dir::ALL
                    .iter()
                    .all(|d| land.claim(p.step(*d)) == Claim::Free && !land.is_water(p.step(*d)))
        };
        if cells.is_empty() || !cells.iter().all(|p| free(*p)) {
            continue;
        }
        for &p in &cells {
            land.set(p, land.kit.water);
            land.set_claim(p, Claim::Fixed);
        }
        return Some(Rect::new(c.x - rx, c.y - ry, 2 * rx + 1, 2 * ry + 1));
    }
    None
}

/// Two to four fields round the farm `core` (module docs, 3), each the deepest that fits on its
/// side, the sides in a drawn order.
fn fields(land: &Land, rng: &mut Rng, core: Rect) -> Vec<Rect> {
    let (w, h) = (land.width(), land.height());
    let want = rng.range(2, 4) as usize;
    let mut sides = [Dir::N, Dir::E, Dir::S, Dir::W];
    rng.shuffle(&mut sides);
    let fits = |r: Rect, taken: &[Rect]| {
        r.at.x >= FIELD_MARGIN
            && r.at.y >= FIELD_MARGIN
            && r.at.x + r.size.0 <= w - FIELD_MARGIN
            && r.at.y + r.size.1 <= h - FIELD_MARGIN
            && r.cells()
                .all(|p| land.claim(p) == Claim::Free && !land.is_water(p))
            && !(taken.iter()).any(|t| t.grown(1).meets(r))
    };
    let (cx, cy) = (core.middle().x, core.middle().y);
    let mut taken: Vec<Rect> = Vec::new();
    for side in sides {
        if taken.len() == want {
            break;
        }
        // The deepest that fits, then the longest, centred on the farm's side or slid along it.
        let across = matches!(side, Dir::N | Dir::S);
        let (most_len, least_len) = match across {
            true => (FIELD_LENGTH.min(core.size.0), 10),
            false => (FIELD_LENGTH.min(core.size.1), 6),
        };
        let most_depth = if across {
            FIELD_DEPTH.0 / 2 + 1
        } else {
            FIELD_DEPTH.0
        };
        let mut found = None;
        'search: for depth in (FIELD_DEPTH.1.min(most_depth)..=most_depth).rev() {
            for len in (least_len..=most_len).rev() {
                for slide in [0, -len / 2, len / 2, -len, len] {
                    let r = match side {
                        Dir::N => {
                            Rect::new(cx - len / 2 + slide, core.at.y - GAP - depth, len, depth)
                        }
                        Dir::S => Rect::new(
                            cx - len / 2 + slide,
                            core.at.y + core.size.1 + GAP,
                            len,
                            depth,
                        ),
                        Dir::W => {
                            Rect::new(core.at.x - GAP - depth, cy - len / 2 + slide, depth, len)
                        }
                        _ => Rect::new(
                            core.at.x + core.size.0 + GAP,
                            cy - len / 2 + slide,
                            depth,
                            len,
                        ),
                    };
                    if fits(r, &taken) {
                        found = Some(r);
                        break 'search;
                    }
                }
            }
        }
        taken.extend(found);
    }
    taken
}

/// Runs a track, one cell of dirt road, from `from` to the yard by the cheapest way round the
/// farm's buildings and plots (`farm`), bridging a stream; never on the rim.
fn track(land: &mut Land, farm: &Grid<bool>, from: Pos, yard: Rect) {
    let (w, h) = (land.width(), land.height());
    let k = land.kit;
    let in_yard = |p: Pos| yard.holds(p);
    let cost = |p: Pos| {
        if land.on_edge(p) || farm[p] {
            return None;
        }
        if in_yard(p) {
            return Some(1);
        }
        let t = land.get(p)?;
        if t == k.shallow_water {
            return Some(8);
        }
        if land.is_water(p) {
            return None;
        }
        match land.is_laid(p) {
            true => land.is_walkable(p).then_some(1),
            false => Some(3),
        }
    };
    let Some(path) = cheapest_path(w, h, &[(from, 0)], cost, in_yard, 2) else {
        return;
    };
    for p in path {
        if !in_yard(p) && land.get(p) != Some(k.road) && land.get(p) != Some(k.bridge) {
            super::road::pave(land, p, false);
        }
    }
}

/// Grazes the land round the farm (module docs, 5): bushes and tall grass within [`GRAZED`] cells
/// of it, off the rim and not laid, are grass.
pub(super) fn graze(land: &mut Land, farm: &Farm) {
    let k = land.kit;
    let area = farm.bounds.grown(GRAZED);
    for p in area.cells() {
        if !land.in_bounds(p) || land.on_edge(p) || land.claim(p) == Claim::Fixed {
            continue;
        }
        if land
            .get(p)
            .is_some_and(|t| t == k.bush || t == k.tall_grass)
        {
            land.set(p, k.grass);
        }
    }
}
