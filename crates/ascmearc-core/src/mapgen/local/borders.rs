//! **Land borders**: where the squares of two lands meet, the lands interleave across a
//! band, never along the square line. Each land's `give` (`data/lands.toml`) is how far it gives
//! in to another, in cells: the softer land (the larger give) sets the
//! band's width, and the band lies on both sides of the line, each square entered as far as its
//! land's share of the two gives, so the harder land holds its ground. A cell's place in the band
//! is a world field (`[borders]`' octaves, spread about its middle) with a hash of the cell on
//! top (its `jitter`, scaled by the harder's give over the softer's): the border wanders with the
//! field, and where the lands give alike it is a mix of single cells that thins out across the
//! band, while a much harder land keeps a crisp, ragged edge. The mountains (and the volcano)
//! are never entered, their square rock in every cell: their rock reaches as far as their own
//! give into the land beside them, the mountain's foot. Water, the pass, and the map's
//! rim take part in no border.
//!
//! A column's border (between squares side by side) is decided with the squares of the cell's
//! row, a row's with those of its column; a cell both would take goes to the one it lies further
//! past the border of, so the square across a corner takes none. [`lands`] is the one answer: what a cell is, from the seed, the map, and the place
//! alone, so both squares of an edge agree, and the generator (`cover.rs`), forage, and
//! fletching read the same ([`land_at`]).

use super::noise::World;
use crate::content::{Content, FieldLevels, Fill, Lands, Landscape, LevelTemplate, TerrainId};
use crate::geom::Pos;
use crate::grid::Grid;

/// What a square of the map is made as, at its borders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Made {
    /// A land and its ground (a road's square, a location's, a river's, or a crossing's: the land
    /// of most of its neighbours, `super::road_land`).
    Land(Landscape, TerrainId),
    /// The mountains or the volcano: rock.
    Rock,
}

/// A square and the eight around it, by offset: what each is made as (`None`: water, the pass,
/// off the map).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Around([[Option<Made>; 3]; 3]);

impl Around {
    /// The squares around overworld cell `pos` of `map`, and its own.
    pub fn of(content: &Content, map: &LevelTemplate, pos: Pos) -> Self {
        let mut around = Self::default();
        for (dy, row) in (-1..=1).zip(&mut around.0) {
            for (dx, made) in (-1..=1).zip(row) {
                *made = made_as(content, map, Pos::new(pos.x + dx, pos.y + dy));
            }
        }
        around
    }

    fn at(&self, dx: i32, dy: i32) -> Option<Made> {
        self.0[(dy + 1) as usize][(dx + 1) as usize]
    }
}

/// The world-field levels square `pos` of `map` is made with: its land's, or a mountain's own;
/// `None` for a square [`made_as`] nothing.
pub(super) fn levels(content: &Content, map: &LevelTemplate, pos: Pos) -> Option<FieldLevels> {
    match made_as(content, map, pos)? {
        Made::Land(l, _) => Some(content.lands().get(l)?.levels),
        Made::Rock => content.terrain(*map.terrain.get(pos)?).levels,
    }
}

/// What square `pos` of `map` is made as (module docs).
fn made_as(content: &Content, map: &LevelTemplate, pos: Pos) -> Option<Made> {
    let def = content.terrain(*map.terrain.get(pos)?);
    match content.fill_at(map, pos) {
        Some(Fill::Rock) => return Some(Made::Rock),
        Some(Fill::Water | Fill::Pass(_)) => return None,
        _ => {}
    }
    match (def.landscape, def.local) {
        (Some(l), Some(ground)) if content.lands().get(l).is_some() => Some(Made::Land(l, ground)),
        _ => {
            let (l, ground) = super::road_land(content, map, pos);
            Some(Made::Land(l, ground?))
        }
    }
}

/// How far `made` gives in to another land, in columns.
fn give(lands: &Lands, made: Made) -> i32 {
    match made {
        Made::Land(l, _) => lands.get(l).map_or(0, |d| d.give),
        Made::Rock => lands.mountains().give,
    }
}

/// What each of the `w`×`h` cells from `world`'s origin is (module docs): all inside the one
/// square of `size` cells `around` is centred on.
pub(super) fn lands(
    content: &Content,
    around: &Around,
    world: World,
    size: (i32, i32),
    (w, h): (i32, i32),
) -> Grid<Option<Made>> {
    let own = around.at(0, 0);
    let all = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
    if all
        .into_iter()
        .all(|(dx, dy)| around.at(dx, dy).is_none_or(|m| Some(m) == own))
    {
        return Grid::new(w, h, own);
    }
    let lands = content.lands();
    let octaves = &lands.borders().octaves;
    let fields = [
        world.field("border_x", w, h, octaves),
        world.field("border_y", w, h, octaves),
    ];
    let hashes = ["border_jx", "border_jy"].map(|name| world.hashes(name, (w, h), 1001));
    let mut made = Grid::new(w, h, own);
    for y in 0..h {
        for x in 0..w {
            let p = Pos::new(x, y);
            let i = (y * w + x) as usize;
            let (cx, cy) = world.cell(p);
            // The neighbour across each axis that takes the cell, and how far past its border.
            let mut taken = [(0, 0); 2];
            for (axis, (c, n)) in [(cx, size.0), (cy, size.1)].into_iter().enumerate() {
                let o = c.rem_euclid(n);
                let (side, t) = if o < n / 2 { (-1, o) } else { (1, n - 1 - o) };
                let other = match axis {
                    0 => around.at(side, 0),
                    _ => around.at(0, side),
                };
                let hash = hashes[axis][i];
                let place = (side, 2 * t + 1, n / 2 - 2);
                if let Some(past) = beyond(lands, (own, other), place, (fields[axis][p], hash)) {
                    taken[axis] = (side, past);
                }
            }
            let ((dx, x_past), (dy, y_past)) = (taken[0], taken[1]);
            made[p] = match x_past >= y_past {
                true => around.at(dx, 0),
                false => around.at(0, dy),
            };
        }
    }
    made
}

/// How far past the border (in half cells, 1 or more) a cell of square `own` lies if the square
/// `other` beyond its side `side` (-1: west or north) takes it, lying `u` half cells from the
/// line, neither square entered past `most` cells (short of its middle, where the next border
/// begins), its field `field` and hash `hash` (0 to 1000); `None` if it does not.
fn beyond(
    lands: &Lands,
    (own, other): (Option<Made>, Option<Made>),
    (side, u, most): (i32, i32, i32),
    (field, hash): (i32, i32),
) -> Option<i32> {
    let (Some(own), Some(other)) = (own, other) else {
        return None;
    };
    if own == other {
        return None;
    }
    // The line's two squares, west or north first, so both sides read one border.
    let (a, b) = if side < 0 { (other, own) } else { (own, other) };
    let (ga, gb) = (give(lands, a), give(lands, b));
    // The softer land's give; the mountains' own against a land (their rock's reach).
    let width = match (a, b) {
        (Made::Rock, _) => ga,
        (_, Made::Rock) => gb,
        _ => ga.max(gb),
    };
    // How far `b` reaches into `a`, and `a` into `b`: each its share of the band.
    let into_a = match (a, b) {
        (Made::Rock, _) => 0,
        (_, Made::Rock) => width,
        _ => width * ga / (ga + gb).max(1),
    };
    let (into_a, into_b) = (into_a.min(most), (width - into_a).min(most));
    let borders = lands.borders();
    let jitter = borders.jitter * ga.min(gb) / ga.max(gb).max(1);
    // Spread about the middle and folded back where it overshoots, so it never rests at an end.
    let n = 500 + (field - 500) * borders.spread / 100 + (hash - 500) * jitter / 500;
    let n = 1000 - (n.rem_euclid(2000) - 1000).abs();
    // In half cells from the line, `b`'s side positive: the cell, and the border.
    let at = if side < 0 { u } else { -u };
    let border = 2 * (into_a + into_b) * n / 1000 - 2 * into_a;
    let past = if side > 0 {
        at - border
    } else {
        border - at + 1
    };
    (past > 0).then_some(past)
}

/// The land of world cell `at` of the map `map` for the run with `seed` (module docs): its
/// square's, or a neighbour's across a border; `None` on water, rock, and the pass, and off the
/// map. What forage searches and where wood is free.
pub(crate) fn land_at(
    content: &Content,
    map: &LevelTemplate,
    seed: u64,
    at: Pos,
) -> Option<Landscape> {
    let (w, h) = super::SIZE;
    let square = Pos::new(at.x.div_euclid(w), at.y.div_euclid(h));
    let around = Around::of(content, map, square);
    let world = World { seed, origin: at };
    match lands(content, &around, world, super::SIZE, (1, 1))[Pos::new(0, 0)]? {
        Made::Land(l, _) => Some(l),
        Made::Rock => None,
    }
}

#[cfg(test)]
#[path = "borders_tests.rs"]
mod tests;
