//! The minster (`docs/dev/mapgen.md` "The minster"): the cellars and crypts of a
//! house built round one room, falling to ruin and drowning deeper down.
//!
//! 1. **The central room** near the middle (a drawn half-height, its half-width twice that and
//!    one more, a drawn offset of a few cells), round or square by a draw, and **four
//!    corridors** from it, three cells wide, straight north, east, south, and west to within a
//!    few cells of the edge (the east and west ones end far enough in for a sunk drain).
//! 2. **The four quarters**, the rectangles between the corridors, each laid out by itself, a room
//!    round the stair it is given ([`takes`]): no wall, vault, or garth comes beside that. The
//!    floor's named vaults first (each stamped in a drawn quarter that holds it, and that
//!    quarter divided round it); then the quarter draws its **grain** (the least and most width
//!    of a room; a quarter draws another grain than the one before it, but one time in five)
//!    and, if large enough, a **garth** (an open court with an arcade of pillars and a cloister
//!    walk round it); the rest is cut by recursive division, both ways, down to the grain, round
//!    the central room, the vaults, and the garth.
//! 3. **A random vault** on one floor in five, clear of the core (the central room, the
//!    corridors, the cloisters); the rooms near it are left out.
//! 4. **Doors**: a spanning tree over the rooms that share a wall, in a drawn order; one to three
//!    doors from each quarter onto each corridor beside it; a door onto the core for a part a
//!    vault cut off (a part that cannot have one is joined to the nearest room that is by a
//!    passage through the rock, as a vault entrance is; one shut in by vaults and the edge is
//!    left as rock); and now and then a door
//!    between neighbours, for loops. A room with a door onto a corridor is mostly a chapel,
//!    else tombs, a store, or an ossuary; one inside mostly a store, else tombs or an ossuary;
//!    the largest inner room of a quarter is a chapter house one time in two. A door is the
//!    kind of the room it leads into from the core: stores shut, tombs shut or open, chapels
//!    open or a bare arch. Each vault entrance is joined to the nearest floor through the rock.
//! 5. **Fittings**: the floor's altar in the middle of the central room (its kind and faith by
//!    the level's `altars` and `altar_faith`), statues at the back of chapels, sarcophagi in
//!    rows in the tombs (more open the more ruin), the ossuaries' walls of bones, the chapter
//!    houses' pillar and statues. Each blocking one stands through `place::blocking`, its ways
//!    counted from the central room.
//! 6. **Ruin** (`ruin.rs`, [`MinsterParams::ruin`]): the arcade's pillars fallen, walls fallen
//!    into the next room, heaps of rubble, the fen in the garths and through outer walls.
//! 7. **Flood** ([`MinsterParams::flood`]): one end of the floor lies lower, the one away from
//!    the `<`, and each room a little higher or lower than its place on that slope. Shallow
//!    water stands where the floor lies low enough; deep water where it lies lower still, only
//!    in chapels, tombs, and garths and never at a shore; a culvert of running water down the
//!    east–west corridor toward the low end, ending in a sunk drain past its end; and broken
//!    drains (deep pits) in chapels and tombs. The central room and the corridors never hold
//!    deep water. Then everything walkable is joined again without deep water (`rejoin`), so a
//!    path between the stairs never needs a swim.
//! 8. A few lights (the arrival room always lit, candles by the altar, lamps over the central
//!    room), patrols, locked stores (the branch's key), and last the special rooms
//!    (`special.rs`), as a floor of rooms does.
//!
//! Everything draws from the level's map stream, in that order. The parameters are
//! [`MinsterParams`] (`content/generator.rs`, `data/generators.toml`): the flood and the ruin run
//! from the branch's first minster floor to its last.

use super::place::{self, Placing};
use super::stairs::Given;
use super::{Canvas, Needs, ruin, special, vault, voronoi};
use crate::content::{Flow, MinsterParams, ObjectId, TerrainId, Vault};
use crate::door::{Key, Lock};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::object::Stack;
use crate::rng::Rng;
use ascmearc_floors::search::{cheapest_path, flood};

/// The cloister walk's interior, columns and rows (odd, so its arcade has a pillar at each
/// corner). The plan's other dimensions are [`MinsterParams`].
const CLOISTER: (i32, i32) = (15, 11);
/// The plan's spine, first in [`Plan::rooms`] in this order.
const CENTRE: usize = 0;
const NORTH: usize = 1;
const EAST: usize = 2;
const SOUTH: usize = 3;
const WEST: usize = 4;

/// The terrain the minster is built of besides the palette's.
#[derive(Clone, Copy, Debug)]
struct Stones {
    shallow: TerrainId,
    running: TerrainId,
    ruin: ruin::Stones,
    bones: TerrainId,
    tomb: TerrainId,
    open_tomb: TerrainId,
    statue: TerrainId,
    altar: TerrainId,
    candles: TerrainId,
}

impl Stones {
    fn resolve(canvas: &Canvas) -> Option<Self> {
        let t = |id: &str| canvas.content.terrain_id(id);
        Some(Self {
            shallow: t("shallow_water")?,
            running: t("running_water")?,
            ruin: ruin::Stones {
                rubble: t("rubble")?,
                marsh: t("marsh")?,
                reeds: t("reeds")?,
            },
            bones: t("bone_wall")?,
            tomb: t("sarcophagus")?,
            open_tomb: t("open_sarcophagus")?,
            statue: t("statue")?,
            altar: canvas.content.altars().terrain?,
            candles: t("candles")?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Centre,
    Corridor,
    Cloister,
    ChapterHouse,
    Chapel,
    Tomb,
    Store,
    Ossuary,
}

impl Kind {
    /// The central room and the corridors: joined to each other from the start.
    fn is_spine(self) -> bool {
        matches!(self, Kind::Centre | Kind::Corridor)
    }

    /// The spine and the cloisters: vaults keep away from them, and they are never special,
    /// locked, furnished, or left out.
    fn is_core(self) -> bool {
        self.is_spine() || self == Kind::Cloister
    }

    /// Where water may stand deep (a garth's court too, `Plan::in_garth`).
    fn basin(self) -> bool {
        matches!(self, Kind::Chapel | Kind::Tomb)
    }
}

/// A room of the plan: its interior corners (inclusive); its walls are the ring around them.
#[derive(Clone, Debug)]
struct Room {
    min: Pos,
    max: Pos,
    kind: Kind,
    /// The quarter it lies in (none for the spine).
    quarter: Option<usize>,
    /// Round: only the ellipse inside its box is floor (the central room, by a draw).
    round: bool,
    /// Its doors (and doorways, arches, breaches), each with the direction leading out.
    doors: Vec<(Pos, Dir)>,
    /// A wall of it fell: it is open some other way than its doors.
    breached: bool,
}

impl Room {
    fn new(kind: Kind, (min, max): (Pos, Pos)) -> Self {
        Self {
            min,
            max,
            kind,
            quarter: None,
            round: false,
            doors: Vec::new(),
            breached: false,
        }
    }

    fn bounds(&self) -> (Pos, Pos) {
        (self.min, self.max)
    }

    fn contains(&self, p: Pos) -> bool {
        inside(self.bounds(), p)
    }

    /// Whether `p` is laid as its floor: in its box, and in a round room inside the ellipse.
    fn floor(&self, p: Pos) -> bool {
        if !self.contains(p) {
            return false;
        }
        if !self.round {
            return true;
        }
        let c = self.center();
        let (a, b) = (2 * (c.x - self.min.x) + 1, 2 * (c.y - self.min.y) + 1);
        let (dx, dy) = (2 * (p.x - c.x), 2 * (p.y - c.y));
        dx * dx * b * b + dy * dy * a * a <= a * a * b * b
    }

    fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        cells(self.bounds())
    }

    fn center(&self) -> Pos {
        Pos::new((self.min.x + self.max.x) / 2, (self.min.y + self.max.y) / 2)
    }

    fn size(&self) -> (i32, i32) {
        (self.max.x - self.min.x + 1, self.max.y - self.min.y + 1)
    }

    /// The cell just inside each door.
    fn door_fronts(&self) -> impl Iterator<Item = Pos> + '_ {
        self.doors.iter().map(|(d, out)| d.step(out.opposite()))
    }

    /// The middle of the wall facing its first door, and the way along that wall.
    fn back(&self) -> (Pos, Dir) {
        let c = self.center();
        match self.doors.first().map(|&(_, out)| out) {
            Some(Dir::N) => (Pos::new(c.x, self.max.y), Dir::E),
            Some(Dir::E) => (Pos::new(self.min.x, c.y), Dir::S),
            Some(Dir::W) => (Pos::new(self.max.x, c.y), Dir::S),
            _ => (Pos::new(c.x, self.min.y), Dir::E),
        }
    }

    /// The wall cells between it and `other` when one cell of wall parts them, each with the
    /// way from this room into the other.
    fn shared_wall(&self, other: &Room) -> Vec<(Pos, Dir)> {
        let rows = self.min.y.max(other.min.y)..=self.max.y.min(other.max.y);
        let cols = self.min.x.max(other.min.x)..=self.max.x.min(other.max.x);
        if self.max.x + 2 == other.min.x {
            rows.map(|y| (Pos::new(self.max.x + 1, y), Dir::E))
                .collect()
        } else if other.max.x + 2 == self.min.x {
            rows.map(|y| (Pos::new(self.min.x - 1, y), Dir::W))
                .collect()
        } else if self.max.y + 2 == other.min.y {
            cols.map(|x| (Pos::new(x, self.max.y + 1), Dir::S))
                .collect()
        } else if other.max.y + 2 == self.min.y {
            cols.map(|x| (Pos::new(x, self.min.y - 1), Dir::N))
                .collect()
        } else {
            Vec::new()
        }
    }
}

fn inside((min, max): (Pos, Pos), p: Pos) -> bool {
    (min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y)
}

fn cells((min, max): (Pos, Pos)) -> impl Iterator<Item = Pos> + use<> {
    (min.y..=max.y).flat_map(move |y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
}

/// The box `(min, max)` grown by `ring` cells each way.
fn grown((min, max): (Pos, Pos), ring: i32) -> (Pos, Pos) {
    (
        Pos::new(min.x - ring, min.y - ring),
        Pos::new(max.x + ring, max.y + ring),
    )
}

fn overlaps(a: (Pos, Pos), b: (Pos, Pos)) -> bool {
    a.0.x <= b.1.x && b.0.x <= a.1.x && a.0.y <= b.1.y && b.0.y <= a.1.y
}

/// Whether a floor of `size` has a room for each of `stairs`, wherever its central room is drawn:
/// each clear of that room and of the corridors' lines, with a cell to spare round it, and no two
/// in one quarter.
pub(super) fn takes((w, h): (i32, i32), stairs: &[Pos], p: &MinsterParams) -> bool {
    let (b, [ox, oy]) = (p.centre[1], p.centre_offset);
    let clear = |s: &Pos| {
        let (x, y) = ((s.x - w / 2).abs() - ox, (s.y - h / 2).abs() - oy);
        x >= 4 && y >= 4 && (x >= 2 * b + 4 || y >= b + 3)
    };
    let quarter = |s: &Pos| (s.x > w / 2, s.y > h / 2);
    let alone = |(i, s): (usize, &Pos)| stairs[..i].iter().all(|o| quarter(o) != quarter(s));
    stairs.iter().all(clear) && stairs.iter().enumerate().all(alone)
}

/// The cells round a stair that its room keeps free of walls.
fn hall(stair: Pos) -> (Pos, Pos) {
    grown((stair, stair), 1)
}

/// The plan of a floor and what was decided about it.
struct Plan {
    /// The stairs it was given, the `<` first.
    stairs: Vec<Pos>,
    rooms: Vec<Room>,
    /// Pillars: single cells of wall standing in a cloister's arcade.
    pillars: Vec<Pos>,
    /// The cloisters' garths, corners inclusive.
    garths: Vec<(Pos, Pos)>,
    /// The middle of the central room, where its altar stands.
    centre: Pos,
    width: i32,
    /// The entrances of the vaults stamped, each with the way out.
    vault_doors: Vec<(Pos, Dir)>,
    /// Passages through the rock, each from a part no door could join to the core into a room
    /// joined to it (`join_plan`), cell by cell.
    tunnels: Vec<Vec<Pos>>,
    /// Whether the east end lies lower (else the west end).
    low_east: bool,
}

impl Plan {
    /// How low `p` lies on the plan's slope: 0 at the high end, 100 at the low end.
    fn slope(&self, p: Pos) -> i32 {
        let x = if self.low_east {
            p.x
        } else {
            self.width - 1 - p.x
        };
        (x * 100 / (self.width - 1)).clamp(0, 100)
    }

    fn room_at(&self, p: Pos) -> Option<usize> {
        self.rooms.iter().position(|r| r.contains(p))
    }

    /// Whether `p` is laid as floor: a room's, not a pillar.
    fn floor_at(&self, p: Pos) -> bool {
        self.rooms.iter().any(|r| r.floor(p)) && !self.pillars.contains(&p)
    }

    fn in_garth(&self, p: Pos) -> bool {
        self.garths.iter().any(|g| inside(*g, p))
    }
}

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &MinsterParams,
) -> Option<()> {
    let stones = Stones::resolve(canvas)?;
    let stairs = voronoi::given_stairs((canvas.width(), canvas.height()), needs, given)?;
    let mut plan = lay_out(canvas, rng, (needs, stairs), p)?;
    if rng.chance(p.vault_chance) {
        place_random(canvas, rng, &mut plan);
    }
    let doors = join_plan(canvas, rng, &mut plan, p);
    carve(canvas, &plan);
    voronoi::place_stairs(canvas, needs, given);
    for (a, b, at, door) in doors {
        open_as(canvas, &mut plan, (a, b), at, door);
    }
    dig(canvas, &mut plan);
    join_vaults(canvas, &mut plan)?;
    furnish(canvas, rng, &plan, stones, p);
    fall(canvas, rng, &mut plan, stones, p.ruin);
    drown(canvas, rng, &plan, stones, p);
    rejoin(canvas, &plan, stones)?;
    let up_room = plan.room_at(plan.stairs[0])?;
    light(canvas, rng, &plan, (up_room, stones), p);
    patrols(canvas, rng, &plan, up_room, needs);
    if let Some(key) = needs.key {
        lock_stores(canvas, rng, &plan, up_room, (key, p.max_locked));
    }
    special_rooms(canvas, rng, &plan, up_room);
    Some(())
}

/// The central room, the corridors, the named vaults, and the quarters' rooms (module docs,
/// steps 1 and 2); `None` when the floor is too small or a named vault fits no quarter.
fn lay_out(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, stairs): (Needs, Vec<Pos>),
    p: &MinsterParams,
) -> Option<Plan> {
    let (w, h) = (canvas.width(), canvas.height());
    let [least, most] = p.centre;
    let b = rng.range(least, most);
    let a = 2 * b + 1;
    let [ox, oy] = p.centre_offset;
    let (cx, cy) = (w / 2 + rng.range(-ox, ox), h / 2 + rng.range(-oy, oy));
    let round = rng.chance(50);
    let (top, bottom) = (2 + rng.range(1, 3), h - 3 - rng.range(1, 3));
    let (west, east) = (2 + rng.range(3, 5), w - 3 - rng.range(3, 5));
    if top + 3 > cy - b || bottom - 3 < cy + b || west + 3 > cx - a || east - 3 < cx + a {
        return None;
    }
    let centre = (Pos::new(cx - a, cy - b), Pos::new(cx + a, cy + b));
    let mut rooms = vec![
        Room {
            round,
            ..Room::new(Kind::Centre, centre)
        },
        Room::new(
            Kind::Corridor,
            (Pos::new(cx - 1, top), Pos::new(cx + 1, cy)),
        ),
        Room::new(
            Kind::Corridor,
            (Pos::new(cx, cy - 1), Pos::new(east, cy + 1)),
        ),
        Room::new(
            Kind::Corridor,
            (Pos::new(cx - 1, cy), Pos::new(cx + 1, bottom)),
        ),
        Room::new(
            Kind::Corridor,
            (Pos::new(west, cy - 1), Pos::new(cx, cy + 1)),
        ),
    ];
    let quarters = [
        (Pos::new(2, 2), Pos::new(cx - 3, cy - 3)),
        (Pos::new(cx + 3, 2), Pos::new(w - 3, cy - 3)),
        (Pos::new(cx + 3, cy + 3), Pos::new(w - 3, h - 3)),
        (Pos::new(2, cy + 3), Pos::new(cx - 3, h - 3)),
    ];
    // What the division goes round, per quarter: the central room with its walls first.
    let mut holes: Vec<Vec<(Pos, Pos)>> = vec![vec![grown(centre, 1)]; 4];
    let stair = quarters.map(|q| stairs.iter().copied().find(|s| inside(q, *s)));
    // What a vault and a garth with their walls keep off.
    let taken = |holes: &[Vec<(Pos, Pos)>], q: usize| -> Vec<(Pos, Pos)> {
        (holes[q].iter().copied())
            .chain(stair[q].map(hall))
            .collect()
    };
    let mut vault_doors = Vec::new();
    for v in vault::named(canvas, needs.vaults) {
        let all = vault::spots(canvas, v);
        let spots: Vec<Vec<Pos>> = (0..4)
            .map(|q| {
                let taken = taken(&holes, q);
                (all.iter().copied())
                    .filter(|at| {
                        let room = grown(bounds(v, *at), 1);
                        inside(quarters[q], room.0)
                            && inside(quarters[q], room.1)
                            && !taken.iter().any(|h| overlaps(*h, room))
                    })
                    .collect()
            })
            .collect();
        let holding: Vec<usize> = (0..4).filter(|&q| !spots[q].is_empty()).collect();
        let q = *rng.pick(&holding)?;
        let at = *rng.pick(&spots[q])?;
        vault_doors.extend(vault::stamp(canvas, v, at));
        holes[q].push(grown(bounds(v, at), 1));
    }
    let mut plan = Plan {
        low_east: stairs[0].x < w / 2,
        stairs,
        rooms: Vec::new(),
        pillars: Vec::new(),
        garths: Vec::new(),
        centre: Pos::new(cx, cy),
        width: w,
        vault_doors,
        tunnels: Vec::new(),
    };
    let mut last = None;
    for (q, quarter) in quarters.into_iter().enumerate() {
        let mut g = rng.index(p.grains.len());
        if last == Some(g) && p.grains.len() > 1 && !rng.chance(20) {
            g = (g + 1 + rng.index(p.grains.len() - 1)) % p.grains.len();
        }
        last = Some(g);
        if let Some(cloister) = garth(rng, quarter, &taken(&holes, q), p.garth_chance) {
            lay_cloister(&mut plan, &mut rooms, cloister, q);
            holes[q].push(grown(cloister, 1));
        }
        let mut boxes = Vec::new();
        divide(rng, quarter, p.grains[g], (&holes[q], stair[q]), &mut boxes);
        rooms.extend(boxes.into_iter().map(|b| Room {
            quarter: Some(q),
            ..Room::new(Kind::Store, b)
        }));
    }
    plan.rooms = rooms;
    Some(plan)
}

/// Where a garth's cloister lies in `quarter`, if the quarter is large enough and draws one: a
/// random spot with its walls clear of `holes`.
fn garth(
    rng: &mut Rng,
    quarter: (Pos, Pos),
    holes: &[(Pos, Pos)],
    chance: u32,
) -> Option<(Pos, Pos)> {
    let (cw, ch) = CLOISTER;
    let (min, max) = quarter;
    let spots: Vec<(Pos, Pos)> = (min.y..=max.y - ch + 1)
        .flat_map(|y| (min.x..=max.x - cw + 1).map(move |x| Pos::new(x, y)))
        .map(|at| (at, Pos::new(at.x + cw - 1, at.y + ch - 1)))
        .filter(|b| !holes.iter().any(|h| overlaps(*h, grown(*b, 1))))
        .collect();
    if spots.is_empty() || !rng.chance(chance) {
        return None;
    }
    rng.pick(&spots).copied()
}

/// The cloister walk `walk` in quarter `q`: the arcade, a ring of pillars every other cell two
/// in from its walls, round the garth.
fn lay_cloister(plan: &mut Plan, rooms: &mut Vec<Room>, walk: (Pos, Pos), q: usize) {
    let (r0, r1) = grown(walk, -2);
    for p in cells((r0, r1)) {
        let rim = p.x == r0.x || p.x == r1.x || p.y == r0.y || p.y == r1.y;
        if rim && (p.x - r0.x + p.y - r0.y) % 2 == 0 {
            plan.pillars.push(p);
        }
    }
    plan.garths.push(grown(walk, -3));
    rooms.push(Room {
        quarter: Some(q),
        ..Room::new(Kind::Cloister, walk)
    });
}

/// Cuts `area` into rooms by recursive division: round each of `holes` (boxes the rooms keep
/// out of, walls included) by cuts along its edges, then by random cuts until the rooms are
/// within the grain (`least` to `most` columns wide; rows about half, at least three). A piece
/// under three cells either way is left as rock. No cut touches the [`hall`] of `stair`, which
/// lies clear of the holes, so one of the cuts round a hole always misses it.
fn divide(
    rng: &mut Rng,
    (min, max): (Pos, Pos),
    [least, most]: [i32; 2],
    (holes, stair): (&[(Pos, Pos)], Option<Pos>),
    out: &mut Vec<(Pos, Pos)>,
) {
    let (w, h) = (max.x - min.x + 1, max.y - min.y + 1);
    if w < 3 || h < 3 {
        return;
    }
    let stair = stair.filter(|s| inside((min, max), *s));
    let misses = |&(vertical, at): &(bool, i32)| {
        stair.is_none_or(|s| (if vertical { s.x } else { s.y } - at).abs() > 1)
    };
    let cut = if let Some(&(h0, h1)) = holes.iter().find(|hole| overlaps(**hole, (min, max))) {
        let cuts: Vec<(bool, i32)> = [
            (min.x < h0.x, (true, h0.x)),
            (h1.x < max.x, (true, h1.x)),
            (min.y < h0.y, (false, h0.y)),
            (h1.y < max.y, (false, h1.y)),
        ]
        .into_iter()
        .filter_map(|(may, cut)| may.then_some(cut))
        .filter(misses)
        .collect();
        // A cut runs across the whole piece: one that leaves a side under three cells thick
        // would leave that strip as rock beyond the hole too, cutting rooms off; take one that
        // does not, if there is one.
        let thick = |&(vertical, at): &(bool, i32)| match vertical {
            true => at - min.x >= 3 && max.x - at >= 3,
            false => at - min.y >= 3 && max.y - at >= 3,
        };
        let good: Vec<(bool, i32)> = cuts.iter().copied().filter(thick).collect();
        let cuts = if good.is_empty() { cuts } else { good };
        // Nothing to cut: the piece lies in the hole.
        let Some(&cut) = rng.pick(&cuts) else {
            return;
        };
        cut
    } else {
        let (rows_least, rows_most) = (((least + 1) / 2 + 1).max(3), (most / 2 + 1).max(3));
        let across = w > most && w > 2 * least;
        let down = h > rows_most && h > 2 * rows_least;
        let vertical = match (across, down) {
            (false, false) => {
                out.push((min, max));
                return;
            }
            // The way it is further over its grain.
            (true, true) => w * rows_most >= h * most,
            (across, _) => across,
        };
        let ats = match vertical {
            true => min.x + least..=max.x - least,
            false => min.y + rows_least..=max.y - rows_least,
        };
        let cuts: Vec<(bool, i32)> = ats.map(|at| (vertical, at)).filter(misses).collect();
        let Some(&cut) = rng.pick(&cuts) else {
            out.push((min, max));
            return;
        };
        cut
    };
    let (a, b) = match cut {
        (true, at) => (
            (min, Pos::new(at - 1, max.y)),
            (Pos::new(at + 1, min.y), max),
        ),
        (false, at) => (
            (min, Pos::new(max.x, at - 1)),
            (Pos::new(min.x, at + 1), max),
        ),
    };
    divide(rng, a, [least, most], (holes, stair), out);
    divide(rng, b, [least, most], (holes, stair), out);
}

/// The box `v` covers with its top-left corner at `at`.
fn bounds(v: &Vault, at: Pos) -> (Pos, Pos) {
    (at, Pos::new(at.x + v.width() - 1, at.y + v.height() - 1))
}

/// Whether `v` at `at` keeps two cells away from the plan's core and the stairs' rooms.
fn clear_of_core(plan: &Plan, v: &Vault, at: Pos) -> bool {
    let b = grown(bounds(v, at), 2);
    let kept = |r: &&Room| r.kind.is_core() || plan.stairs.iter().any(|s| r.contains(*s));
    (plan.rooms.iter().filter(kept)).all(|r| !overlaps(r.bounds(), b))
}

/// Stamps one random vault at a random spot, if it fits there clear of the core, and leaves out
/// the rooms it comes within two cells of.
fn place_random(canvas: &mut Canvas, rng: &mut Rng, plan: &mut Plan) {
    for v in vault::shuffled(canvas, rng) {
        let v = vault::turned(v, rng);
        let (max_x, max_y) = (
            canvas.width() - 2 - v.width(),
            canvas.height() - 2 - v.height(),
        );
        if max_x < 2 || max_y < 2 {
            continue;
        }
        let at = Pos::new(rng.range(2, max_x), rng.range(2, max_y));
        if vault::fits(canvas, &v, at) && clear_of_core(plan, &v, at) {
            let covered = grown(bounds(&v, at), 2);
            (plan.rooms).retain(|r| r.kind.is_core() || !overlaps(r.bounds(), covered));
            let doors = vault::stamp(canvas, &v, at);
            plan.vault_doors.extend(doors);
            return;
        }
    }
}

/// A door the plan decided: the two rooms, the wall cell with the way from the first into the
/// second, and what stands in it.
type Door = (usize, usize, (Pos, Dir), TerrainId);

/// Two rooms one wall apart, with the cells a door between them may take.
type Pair = (usize, usize, Vec<(Pos, Dir)>);

/// Decides the doors (module docs, step 4), leaves out the rooms no door can join to the core,
/// and gives each room in a quarter its kind.
fn join_plan(canvas: &Canvas, rng: &mut Rng, plan: &mut Plan, p: &MinsterParams) -> Vec<Door> {
    let n = plan.rooms.len();
    let spine = |i: usize| plan.rooms[i].kind.is_spine();
    // Every pair of rooms (not both of the spine) one wall apart, with the cells a door may take.
    let mut pairs: Vec<Pair> = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            if spine(i) && spine(j) {
                continue;
            }
            let spots: Vec<(Pos, Dir)> = (plan.rooms[i].shared_wall(&plan.rooms[j]).into_iter())
                .filter(|&(at, out)| {
                    !plan.floor_at(at)
                        && plan.floor_at(at.step(out))
                        && plan.floor_at(at.step(out.opposite()))
                })
                .collect();
            if !spots.is_empty() {
                pairs.push((i, j, spots));
            }
        }
    }
    let mut sets: Vec<usize> = (0..n).map(|i| if spine(i) { CENTRE } else { i }).collect();
    let mut doors: Vec<(usize, usize, (Pos, Dir))> = Vec::new();
    let join = |sets: &mut Vec<usize>, k: usize, rng: &mut Rng| {
        let (i, j, ref spots) = pairs[k];
        let at = spots[rng.index(spots.len())];
        let (a, b) = (root(sets, i), root(sets, j));
        sets[a.max(b)] = a.min(b);
        (i, j, at)
    };
    // The spanning tree within the quarters.
    let mut order: Vec<usize> = (0..pairs.len())
        .filter(|&k| !spine(pairs[k].0) && !spine(pairs[k].1))
        .collect();
    rng.shuffle(&mut order);
    for k in order {
        let (i, j, _) = pairs[k];
        if root(&mut sets, i) != root(&mut sets, j) {
            doors.push(join(&mut sets, k, rng));
        }
    }
    // One to three doors from each quarter onto each corridor beside it.
    for q in 0..4 {
        for c in [NORTH, EAST, SOUTH, WEST] {
            let mut onto: Vec<usize> = (0..pairs.len())
                .filter(|&k| pairs[k].0 == c && plan.rooms[pairs[k].1].quarter == Some(q))
                .collect();
            rng.shuffle(&mut onto);
            for k in onto.into_iter().take(rng.range(1, 3) as usize) {
                doors.push(join(&mut sets, k, rng));
            }
        }
    }
    // A part cut off from the core (by a vault, a garth, or the central room) gets a door onto
    // it if it can; else a passage through the rock into the nearest room joined to it; else
    // (shut in by vaults and the edge) it is left as rock.
    let mut kept = vec![true; n];
    let mut tunnels = Vec::new();
    for i in 0..n {
        if root(&mut sets, i) == CENTRE {
            continue;
        }
        let part = root(&mut sets, i);
        let ways: Vec<usize> = (0..pairs.len())
            .filter(|&k| {
                let (a, b) = (root(&mut sets, pairs[k].0), root(&mut sets, pairs[k].1));
                (a == part && b == CENTRE) || (a == CENTRE && b == part)
            })
            .collect();
        if let Some(&k) = rng.pick(&ways) {
            doors.push(join(&mut sets, k, rng));
        } else if let Some(path) = tunnel(canvas, plan, &mut sets, part) {
            tunnels.push(path);
            sets[part] = CENTRE;
        } else {
            for (j, keep) in kept.iter_mut().enumerate() {
                if root(&mut sets, j) == part {
                    *keep = false;
                }
            }
        }
    }
    // Loops: now and then a door between two rooms of a quarter that have none.
    for &(i, j, ref spots) in &pairs {
        if spine(i) || spine(j) || !kept[i] || !kept[j] {
            continue;
        }
        if doors.iter().any(|&(a, b, _)| (a, b) == (i, j)) {
            continue;
        }
        let near_door = |at: Pos| {
            (doors.iter()).any(|&(a, b, (d, _))| {
                [a, b].iter().any(|r| [i, j].contains(r)) && d.chebyshev(at) <= 1
            })
        };
        let free: Vec<(Pos, Dir)> = (spots.iter().copied())
            .filter(|(at, _)| !near_door(*at))
            .collect();
        if free.is_empty() || !rng.chance(p.loop_chance) {
            continue;
        }
        doors.push((i, j, free[rng.index(free.len())]));
    }
    // Leave out what was cut off, and number the rest again.
    let mut index = vec![usize::MAX; n];
    let mut rooms = Vec::new();
    for (i, room) in std::mem::take(&mut plan.rooms).into_iter().enumerate() {
        if kept[i] {
            index[i] = rooms.len();
            rooms.push(room);
        }
    }
    plan.rooms = rooms;
    plan.tunnels = tunnels;
    // (A part left out takes its own doors, and a cloister its arcade and garth, with it: a
    // pillar left in the rock would fall to rubble no way reaches.)
    let rooms = &plan.rooms;
    (plan.pillars).retain(|p| rooms.iter().any(|r| r.contains(*p)));
    (plan.garths).retain(|g| rooms.iter().any(|r| r.contains(g.0)));
    let doors: Vec<(usize, usize, (Pos, Dir))> = (doors.into_iter())
        .filter(|&(a, b, _)| kept[a] && kept[b])
        .map(|(a, b, at)| (index[a], index[b], at))
        .collect();
    let depth = depths(plan.rooms.len(), &doors);
    name_rooms(rng, plan, &doors);
    // A door is of the room it leads into from the core.
    (doors.into_iter())
        .map(|(a, b, at)| {
            let into = match (depth[a], depth[b]) {
                (da, db) if da > db => a,
                (da, db) if db > da => b,
                _ if plan.rooms[a].kind.is_core() => b,
                _ => a,
            };
            (a, b, at, door_for(canvas, rng, plan.rooms[into].kind))
        })
        .collect()
}

/// The cheapest passage through the rock from the floor of `part` (a set of `sets`) into a room
/// joined to the core, as a vault entrance's (`join_vaults`); `None` if there is none.
fn tunnel(canvas: &Canvas, plan: &Plan, sets: &mut [usize], part: usize) -> Option<Vec<Pos>> {
    let of: Vec<usize> = (0..plan.rooms.len()).map(|j| root(sets, j)).collect();
    let floors = |set: usize| {
        (plan.rooms.iter().zip(&of))
            .filter(move |(_, s)| **s == set)
            .flat_map(|(r, _)| r.cells())
            .filter(|p| plan.floor_at(*p))
    };
    let starts: Vec<(Pos, u32)> = floors(part).map(|p| (p, 0)).collect();
    let cost = |p: Pos| {
        if !canvas.is_inner(p) || canvas.is_stamped(p) {
            None
        } else if plan.floor_at(p) {
            Some(1)
        } else {
            Some(3)
        }
    };
    let goal = |p: Pos| {
        plan.floor_at(p) && (plan.rooms.iter().zip(&of)).any(|(r, s)| *s == CENTRE && r.floor(p))
    };
    let (w, h) = (canvas.width(), canvas.height());
    cheapest_path(w, h, &starts, cost, goal, 2)
}

/// The set `i` belongs to (a union–find root), halving the path.
fn root(sets: &mut [usize], mut i: usize) -> usize {
    while sets[i] != i {
        sets[i] = sets[sets[i]];
        i = sets[i];
    }
    i
}

/// Doors from the spine (the first five rooms) to each room, by `doors`.
fn depths(n: usize, doors: &[(usize, usize, (Pos, Dir))]) -> Vec<u32> {
    let mut depth = vec![u32::MAX; n];
    let mut queue = std::collections::VecDeque::new();
    for (i, d) in depth.iter_mut().enumerate().take(WEST + 1) {
        *d = 0;
        queue.push_back(i);
    }
    while let Some(i) = queue.pop_front() {
        for &(a, b, _) in doors {
            let next = match (a == i, b == i) {
                (true, _) => b,
                (_, true) => a,
                _ => continue,
            };
            if depth[next] == u32::MAX {
                depth[next] = depth[i] + 1;
                queue.push_back(next);
            }
        }
    }
    depth
}

/// The kinds of a quarter's rooms (module docs, step 4): by their doors onto a corridor and
/// their size.
fn name_rooms(rng: &mut Rng, plan: &mut Plan, doors: &[(usize, usize, (Pos, Dir))]) {
    let onto_spine = |i: usize| {
        (doors.iter()).any(|&(a, b, _)| {
            (a == i && plan.rooms[b].kind.is_spine()) || (b == i && plan.rooms[a].kind.is_spine())
        })
    };
    let outer: Vec<bool> = (0..plan.rooms.len()).map(onto_spine).collect();
    let mut halls = [None; 4];
    for (i, room) in plan.rooms.iter().enumerate() {
        let (w, h) = room.size();
        let Some(q) = room.quarter else { continue };
        if room.kind == Kind::Cloister || outer[i] || w < 7 || h < 5 {
            continue;
        }
        if halls[q].is_none_or(|j: usize| w * h > plan.rooms[j].size().0 * plan.rooms[j].size().1) {
            halls[q] = Some(i);
        }
    }
    let halls: Vec<usize> = (halls.into_iter().flatten())
        .filter(|_| rng.chance(50))
        .collect();
    for (i, room) in plan.rooms.iter_mut().enumerate() {
        if room.quarter.is_none() || room.kind == Kind::Cloister {
            continue;
        }
        room.kind = if halls.contains(&i) {
            Kind::ChapterHouse
        } else if outer[i] {
            match rng.below(20) {
                0..9 => Kind::Chapel,
                9..15 => Kind::Tomb,
                15..18 => Kind::Store,
                _ => Kind::Ossuary,
            }
        } else {
            match rng.below(10) {
                0..6 => Kind::Store,
                6..9 => Kind::Tomb,
                _ => Kind::Ossuary,
            }
        };
    }
}

/// Lays the rooms' floors (the central room round if it is), leaving the pillars standing.
fn carve(canvas: &mut Canvas, plan: &Plan) {
    let (floor, void) = (canvas.pal.floor, canvas.pal.void);
    for room in &plan.rooms {
        for p in room.cells() {
            if room.floor(p) {
                canvas.set(p, floor);
            }
        }
    }
    for p in &plan.pillars {
        canvas.set(*p, void);
    }
}

/// Opens `at` (a wall cell) between rooms `a` and `b` as `terrain`, `out` the way from `a`.
fn open_as(
    canvas: &mut Canvas,
    plan: &mut Plan,
    (a, b): (usize, usize),
    (at, out): (Pos, Dir),
    terrain: TerrainId,
) {
    canvas.set(at, terrain);
    plan.rooms[a].doors.push((at, out));
    plan.rooms[b].doors.push((at, out.opposite()));
}

/// The door a room of `kind` has: stores shut (where the monks hid things: the branch's secret
/// doors and locks), tombs shut or open, chapels open or a bare arch.
fn door_for(canvas: &Canvas, rng: &mut Rng, kind: Kind) -> TerrainId {
    let pal = canvas.pal;
    match kind {
        Kind::Store => pal.door_closed,
        Kind::Tomb if rng.chance(50) => pal.door_closed,
        Kind::Tomb | Kind::ChapterHouse => pal.door_open,
        Kind::Chapel if rng.chance(50) => pal.door_open,
        _ => pal.floor,
    }
}

/// Digs the plan's passages through the rock (`join_plan`): where one leaves or comes into a
/// room is one of its doors.
fn dig(canvas: &mut Canvas, plan: &mut Plan) {
    let (floor, void) = (canvas.pal.floor, canvas.pal.void);
    for path in plan.tunnels.clone() {
        for pair in path.windows(2) {
            let [from, to] = [pair[0], pair[1]];
            if canvas.get(to) == void {
                canvas.set(to, floor);
            }
            let Some(way) = Dir::ALL.into_iter().find(|d| from.step(*d) == to) else {
                continue;
            };
            if let Some(i) = plan.room_at(from)
                && !plan.rooms[i].contains(to)
            {
                plan.rooms[i].doors.push((to, way));
            }
            if let Some(i) = plan.room_at(to)
                && !plan.rooms[i].contains(from)
            {
                plan.rooms[i].doors.push((from, way.opposite()));
            }
        }
    }
}

/// Joins each vault entrance to the plan by the cheapest passage through the rock; `None` if
/// one cannot be.
fn join_vaults(canvas: &mut Canvas, plan: &mut Plan) -> Option<()> {
    let (floor, void) = (canvas.pal.floor, canvas.pal.void);
    for (door, out) in plan.vault_doors.clone() {
        let cost = |p: Pos| {
            if !canvas.is_inner(p) || canvas.is_stamped(p) {
                None
            } else if canvas.get(p) == void {
                Some(3)
            } else if canvas.get(p) == floor {
                Some(1)
            } else {
                None
            }
        };
        let start = door.step(out);
        let goal = |p: Pos| canvas.get(p) == floor && !canvas.is_stamped(p);
        let (w, h) = (canvas.width(), canvas.height());
        let path = cheapest_path(w, h, &[(start, 0)], cost, goal, 2)?;
        for pair in path.windows(2) {
            canvas.set(pair[0], floor);
            // Where the passage comes into a room is one of its doors.
            if let Some(i) = plan.room_at(pair[1])
                && !plan.rooms[i].contains(pair[0])
            {
                let into = Dir::ALL.into_iter().find(|d| pair[1].step(*d) == pair[0])?;
                plan.rooms[i].doors.push((pair[0], into));
            }
        }
    }
    Some(())
}

/// Free plain floor cells of `room`, none just inside a door, in row order.
fn free_cells(canvas: &Canvas, room: &Room) -> Vec<Pos> {
    (room.cells())
        .filter(|p| canvas.is_free_floor(*p) && room.door_fronts().all(|f| f != *p))
        .collect()
}

/// The record of the altar laid at `at`: its kind and faith by the level's weights and
/// `altar_faith` (a draw only when they give more than one altar, `special::roll_altar`); and
/// its glow.
fn lay_altar(canvas: &mut Canvas, rng: &mut Rng, at: Pos) {
    let (weights, faith) = canvas.altar_odds;
    let table = canvas.content.altar_table(&weights, faith);
    let altar = match table.as_slice() {
        [(only, _)] => *only,
        _ => super::special::roll_altar(canvas, rng),
    };
    if let Some(glow) = canvas.content.altar_glow(&altar) {
        canvas.lights.insert(at, glow);
    }
    canvas.altars.insert(at, altar);
}

/// The canvas before its stairs, its ways counted from the central room (`place.rs`).
struct FromCentre<'a, 'c>(&'a Canvas<'c>, Pos);

impl Placing for FromCentre<'_, '_> {
    fn size(&self) -> (i32, i32) {
        Placing::size(self.0)
    }
    fn arrival(&self) -> Option<Pos> {
        Some(self.1)
    }
    fn passable(&self, p: Pos) -> bool {
        Placing::passable(self.0, p)
    }
    fn has_locks(&self) -> bool {
        Placing::has_locks(self.0)
    }
    fn unlocked(&self, p: Pos) -> bool {
        Placing::unlocked(self.0, p)
    }
    fn kept(&self, p: Pos) -> bool {
        Placing::kept(self.0, p)
    }
}

/// Stands `terrain` (a blocking fitting) at `at` in `room`, or the nearest free cell of the room
/// where it cuts no way (`place::blocking`); nowhere if there is none.
fn stand(canvas: &mut Canvas, plan: &Plan, room: &Room, at: Pos, terrain: TerrainId) {
    if !canvas.is_free_floor(at) {
        return;
    }
    let allowed =
        |q: Pos| room.contains(q) && canvas.is_free_floor(q) && room.door_fronts().all(|f| f != q);
    if let Some(to) = place::blocking(&FromCentre(canvas, plan.centre), at, allowed) {
        canvas.set(to, terrain);
    }
}

/// The fittings (module docs, step 5); more tombs stand open the more ruin.
fn furnish(canvas: &mut Canvas, rng: &mut Rng, plan: &Plan, stones: Stones, p: &MinsterParams) {
    let ruin = p.ruin;
    if rng.chance(p.altar_chance) {
        canvas.set(plan.centre, stones.altar);
        lay_altar(canvas, rng, plan.centre);
    }
    for room in &plan.rooms {
        if room.kind.is_core() {
            continue;
        }
        let (w, h) = room.size();
        let (back, along) = room.back();
        let clear = |p: Pos| room.door_fronts().all(|f| f != p);
        match room.kind {
            Kind::Chapel => {
                if clear(back) && rng.chance(60) {
                    stand(canvas, plan, room, back, stones.statue);
                }
            }
            Kind::Tomb => {
                for p in room.cells() {
                    let (dx, dy) = (p.x - room.min.x, p.y - room.min.y);
                    let row = dx % 2 == 1 && dy % 2 == 1 && dx < w - 1 && dy < h - 1;
                    if row && room.door_fronts().all(|f| f.chebyshev(p) > 1) {
                        let open = rng.chance((20 + ruin / 2) as u32);
                        let tomb = if open { stones.open_tomb } else { stones.tomb };
                        stand(canvas, plan, room, p, tomb);
                    }
                }
            }
            Kind::Ossuary => {
                let (min, max) = grown(room.bounds(), 1);
                for p in cells((min, max)) {
                    if !room.contains(p)
                        && canvas.get(p) == canvas.pal.void
                        && !canvas.is_stamped(p)
                    {
                        canvas.set(p, stones.bones);
                    }
                }
            }
            Kind::ChapterHouse => {
                if w >= 5 && h >= 5 && clear(room.center()) {
                    stand(canvas, plan, room, room.center(), canvas.pal.void);
                }
                // Statues at the two ends of its back wall.
                let ends = match along {
                    Dir::E => [Pos::new(room.min.x, back.y), Pos::new(room.max.x, back.y)],
                    _ => [Pos::new(back.x, room.min.y), Pos::new(back.x, room.max.y)],
                };
                for at in ends {
                    if clear(at) {
                        stand(canvas, plan, room, at, stones.statue);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The ruin (module docs, step 6; `ruin.rs`): a room a wall of which fell is open some other
/// way than its doors.
fn fall(canvas: &mut Canvas, rng: &mut Rng, plan: &mut Plan, stones: Stones, ruin: i32) {
    let rooms: Vec<(Pos, Pos)> = plan.rooms.iter().map(Room::bounds).collect();
    let outer: Vec<bool> = plan.rooms.iter().map(|r| !r.kind.is_core()).collect();
    let site = ruin::Site {
        rooms: &rooms,
        outer: &outer,
        pillars: &plan.pillars,
        courts: &plan.garths,
    };
    let breached = ruin::lay(canvas, rng, &site, stones.ruin, ruin);
    for (room, fell) in plan.rooms.iter_mut().zip(breached) {
        room.breached |= fell;
    }
}

/// The flood (module docs, step 7).
fn drown(canvas: &mut Canvas, rng: &mut Rng, plan: &Plan, stones: Stones, p: &MinsterParams) {
    let flood = p.flood;
    let (culvert_flood, drain_flood, deep_margin) = (p.culvert_flood, p.drain_flood, p.deep_margin);
    let (floor, deep) = (canvas.pal.floor, canvas.pal.deep_water);
    // How low each cell of a room lies: its place on the slope, its room's tilt, a little
    // unevenness.
    let mut low: Grid<Option<(i32, bool)>> = Grid::new(canvas.width(), canvas.height(), None);
    for room in &plan.rooms {
        let tilt = rng.range(-12, 12);
        for p in room.cells().filter(|p| room.floor(*p)) {
            let basin = room.kind.basin() || plan.in_garth(p);
            low.set(p, Some((plan.slope(p) + tilt + rng.range(0, 6), basin)));
        }
    }
    // The culvert down the east–west corridor to the low end, and the sunk drain past its end.
    if flood >= culvert_flood {
        let (cx, cy) = (plan.centre.x, plan.centre.y);
        let (end, dir) = match plan.low_east {
            true => (plan.rooms[EAST].max.x, Dir::E),
            false => (plan.rooms[WEST].min.x, Dir::W),
        };
        let (step, _) = dir.delta();
        let arm = (end - cx).abs();
        let length = (arm * (flood - 20) / 80).clamp(4, arm);
        for k in 0..length {
            let p = Pos::new(end - step * k, cy);
            if canvas.get(p) == floor {
                canvas.set(p, stones.running);
                canvas.flow.insert(p, Flow::new(dir, 100));
            }
        }
        if flood >= drain_flood {
            for k in 1..=3 {
                for y in cy - 1..=cy + 1 {
                    let p = Pos::new(end + step * k, y);
                    if canvas.is_inner(p)
                        && canvas.get(p) == canvas.pal.void
                        && !canvas.is_stamped(p)
                    {
                        canvas.set(p, deep);
                    }
                }
            }
        }
    }
    // Broken drains: deep pits in chapels and tombs.
    if flood >= drain_flood {
        let pits: Vec<&Room> = (plan.rooms.iter())
            .filter(|r| matches!(r.kind, Kind::Chapel | Kind::Tomb) && r.size().0 >= 4)
            .collect();
        for _ in 0..(flood - 40) / 25 {
            let Some(room) = rng.pick(&pits) else { break };
            let at = Pos::new(
                rng.range(room.min.x + 1, room.max.x - 2),
                rng.range(room.min.y + 1, (room.max.y - 2).max(room.min.y + 1)),
            );
            for p in [at, at.step(Dir::E), at.step(Dir::S), at.step(Dir::SE)] {
                if room.contains(p) && canvas.get(p) == floor && !canvas.is_stamped(p) {
                    canvas.set(p, deep);
                }
            }
        }
    }
    // Shallow where the floor lies low enough, deep where lower still and no shore.
    let mut deeps = Vec::new();
    for p in canvas.cells() {
        let Some(Some((lies, basin))) = low.get(p).copied() else {
            continue;
        };
        if canvas.get(p) != floor || canvas.is_stamped(p) || lies <= 100 - flood {
            continue;
        }
        canvas.set(p, stones.shallow);
        if basin && lies > 100 + deep_margin - flood {
            deeps.push(p);
        }
    }
    let wet = |canvas: &Canvas, q: Pos| {
        let t = canvas.get(q);
        let def = canvas.content.terrain(t);
        t == stones.shallow
            || t == deep
            || t == stones.running
            || (!def.walkable && !def.is_closed_door() && def.opens_to.is_none())
    };
    let inland: Vec<Pos> = (deeps.into_iter())
        .filter(|p| Dir::ALL.iter().all(|d| wet(canvas, p.step(*d))))
        .collect();
    for p in inland {
        canvas.set(p, deep);
    }
}

/// Joins again every walkable cell (module docs, step 7): while one is cut off from the central
/// room without swimming, the cheapest way to it through deep water is made shallow. `None` if
/// something stays cut off.
fn rejoin(canvas: &mut Canvas, plan: &Plan, stones: Stones) -> Option<()> {
    let (w, h) = (canvas.width(), canvas.height());
    let root = (plan.rooms[CENTRE].cells()).find(|p| canvas.is_passable(*p))?;
    for _ in 0..64 {
        let reached = flood(w, h, [root], |p| canvas.is_passable(p));
        let cut = |p: Pos| canvas.is_passable(p) && !reached[p];
        if !canvas.cells().any(cut) {
            return Some(());
        }
        let starts: Vec<(Pos, u32)> = (canvas.cells())
            .filter(|p| reached[*p])
            .map(|p| (p, 0))
            .collect();
        let deep = canvas.pal.deep_water;
        let cost = |p: Pos| {
            if canvas.is_passable(p) {
                Some(1)
            } else if canvas.get(p) == deep && !canvas.is_stamped(p) {
                Some(4)
            } else {
                None
            }
        };
        let path = cheapest_path(w, h, &starts, cost, cut, 0)?;
        for p in path {
            if canvas.get(p) == deep {
                canvas.set(p, stones.shallow);
            }
        }
    }
    None
}

/// A few lights: the arrival room's, candles by some chapels' statues and the altar, a sconce
/// in a corner of a few side rooms (fewer the higher the water), and a lamp or two over the
/// central room's dry floor. A candlestick or sconce stands only where it cuts no way.
fn light(
    canvas: &mut Canvas,
    rng: &mut Rng,
    plan: &Plan,
    (up_room, stones): (usize, Stones),
    p: &MinsterParams,
) {
    let flood = p.flood;
    let lit = (p.lit_chance - flood / 3).max(5) as u32;
    let free = |canvas: &Canvas, room: &Room, at: Pos| {
        room.contains(at)
            && canvas.is_free_floor(at)
            && room.door_fronts().all(|d| d != at)
            && !place::cuts(canvas, at)
    };
    for (i, room) in plan.rooms.iter().enumerate() {
        if room.kind.is_core() && i != up_room {
            continue;
        }
        if i != up_room && !rng.chance(lit) {
            continue;
        }
        // Candles beside a chapel's statue; else a sconce in a corner; else a lamp.
        let fitting = (room.kind == Kind::Chapel)
            .then(|| (room.cells()).find(|p| canvas.get(*p) == stones.statue))
            .flatten();
        let beside = fitting.and_then(|f| {
            [
                f.step(Dir::W),
                f.step(Dir::E),
                f.step(Dir::N),
                f.step(Dir::S),
            ]
            .into_iter()
            .find(|p| free(canvas, room, *p))
        });
        if let Some(p) = beside {
            canvas.set(p, stones.candles);
            continue;
        }
        let corners = [
            room.min,
            Pos::new(room.max.x, room.min.y),
            room.max,
            Pos::new(room.min.x, room.max.y),
        ];
        let first = rng.index(4);
        let corner = (0..4)
            .map(|k| corners[(first + k) % 4])
            .find(|c| free(canvas, room, *c));
        if let Some(c) = corner {
            canvas.set(c, canvas.pal.sconce);
        } else if let Some(&p) = rng.pick(&free_cells(canvas, room)) {
            canvas.lights.insert(p, canvas.pal.lamp);
        }
    }
    // Candles either side of the altar.
    let centre = &plan.rooms[CENTRE];
    if canvas.altars.contains_key(&plan.centre) && rng.chance(lit * 2) {
        for p in [plan.centre.step(Dir::W), plan.centre.step(Dir::E)] {
            if free(canvas, centre, p) {
                canvas.set(p, stones.candles);
            }
        }
    }
    // A lamp or two over the central room's dry floor.
    let lamps = if flood < 50 { 2 } else { 1 };
    let dry: Vec<Pos> = (centre.cells())
        .filter(|p| centre.floor(*p) && canvas.is_free_floor(*p))
        .collect();
    for _ in 0..lamps {
        if let Some(&p) = rng.pick(&dry) {
            canvas.lights.insert(p, canvas.pal.lamp);
        }
    }
}

/// One to three creatures (the branch's `creatures`, if any) walking back and forth across side
/// rooms other than the arrival room.
fn patrols(canvas: &mut Canvas, rng: &mut Rng, plan: &Plan, up_room: usize, needs: Needs) {
    if needs.creatures.is_empty() {
        return;
    }
    let mut candidates: Vec<usize> = (0..plan.rooms.len())
        .filter(|&i| i != up_room && !plan.rooms[i].kind.is_core())
        .collect();
    rng.shuffle(&mut candidates);
    for i in candidates.into_iter().take(rng.range(1, 3) as usize) {
        let Some(&creature) = rng.pick(needs.creatures) else {
            return;
        };
        let room = &plan.rooms[i];
        let k = room.size().0 - 1;
        let route = (std::iter::repeat_n(Dir::E, k.max(0) as usize))
            .chain(std::iter::repeat_n(Dir::W, k.max(0) as usize))
            .collect();
        canvas.add_patrol(creature, Pos::new(room.min.x, room.center().y), route);
    }
}

/// Locks up to `max_locked` stores and tombs with one door and no fallen wall (not the
/// arrival room, none with stairs) with the lock `key` opens, and leaves the key on free floor
/// in a room not locked, as a floor of rooms does.
fn lock_stores(
    canvas: &mut Canvas,
    rng: &mut Rng,
    plan: &Plan,
    up_room: usize,
    (key, max_locked): (ObjectId, usize),
) {
    let lock = match canvas.content.object(key).key {
        Some(Key::Lock(ref id)) => Lock::new(Some(id)),
        _ => Lock::new(None),
    };
    let stairs = [canvas.up, canvas.down];
    let mut dead_ends: Vec<usize> = (0..plan.rooms.len())
        .filter(|&i| {
            let room = &plan.rooms[i];
            i != up_room
                && matches!(room.kind, Kind::Store | Kind::Tomb)
                && room.doors.len() == 1
                && !room.breached
                && !stairs.iter().flatten().any(|p| room.contains(*p))
        })
        .collect();
    rng.shuffle(&mut dead_ends);
    let count = rng.range(0, max_locked as i32) as usize;
    let locked: Vec<usize> = dead_ends.into_iter().take(count).collect();
    if locked.is_empty() {
        return;
    }
    let open: Vec<usize> = (0..plan.rooms.len())
        .filter(|i| !locked.contains(i) && !free_cells(canvas, &plan.rooms[*i]).is_empty())
        .collect();
    let Some(&i) = rng.pick(&open) else {
        return;
    };
    let Some(&at) = rng.pick(&free_cells(canvas, &plan.rooms[i])) else {
        return;
    };
    canvas.objects.insert(at, vec![Stack::one(key)]);
    for i in locked {
        let (door, _) = plan.rooms[i].doors[0];
        canvas.set(door, canvas.pal.door_closed);
        canvas.locks.insert(door, lock.clone());
    }
}

/// Side rooms but the arrival room may be special, as on a rooms floor: the room with its walls
/// and doors.
fn special_rooms(canvas: &mut Canvas, rng: &mut Rng, plan: &Plan, up_room: usize) {
    let budget = special::budget(canvas, rng);
    let spots: Vec<special::Spot> = (plan.rooms.iter().enumerate())
        .filter(|&(i, room)| !room.kind.is_core() && i != up_room)
        .map(|(_, room)| special::Spot {
            min: room.min.step(Dir::NW),
            max: room.max.step(Dir::SE),
            cells: room.cells().filter(|p| canvas.is_walkable(*p)).count(),
        })
        .collect();
    special::fill_rooms(canvas, rng, budget, &spots);
}

#[cfg(test)]
#[path = "minster_plan_tests.rs"]
mod plan_tests;
