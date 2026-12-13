//! A river's **course** on the world (#3433): the line its band runs along through the river's
//! squares (`water::Bands`), drawn from the map alone, so every square reads the same line.
//!
//! The maps draw a river two squares wide, its squares' arrows the way it flows (a bridge's or a
//! ford's square takes the flows around it). Each river square runs **down** to the neighbour
//! closest to its flow (on the map, a row and a column alike). Squares **side by side** across
//! the river are one cross-section: two squares beside each other (a side apart) neither of
//! which runs into the other, whose downs lie the same way apart or are one square (their
//! courses run on side by side, or meet). A cross-section's **node** is the middle of its
//! squares; the course is the lines from each node to the node its squares run down to, the nodes
//! smoothed [`SMOOTH`] times along those lines (each the mean of itself and the nodes it is
//! joined to), so the line turns gently where the map's squares step. A course with nowhere to
//! run on ends in the lake it runs into (a line to the lake square's middle), and one that rises
//! nowhere upstream comes out of the mountain or the map's edge behind it, or the lake it leaves.
//!
//! Where two rivers meet, the tributary's last cross-section runs down into the river's, so the
//! two lines join at one node. It is all a pure function of the map, made again for every square
//! (the fall is made once per run, `fall.rs`; a course is cheap, a few hundred squares).

use crate::content::{Content, Fill, LevelTemplate};
use crate::geom::{Dir, Pos};
use std::collections::{BTreeMap, BTreeSet};

/// How many times the nodes are smoothed along the course.
const SMOOTH: usize = 3;

/// A straight piece of a course, in world cells, `from` upstream to `to` downstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::mapgen) struct Segment {
    pub from: (i32, i32),
    pub to: (i32, i32),
}

impl Segment {
    /// How far world cell `p` lies from the segment, in tenths of a column (a row counts as
    /// two: on screen a cell is about twice as tall as it is wide).
    pub fn distance(&self, p: (i32, i32)) -> i32 {
        let screen = |(x, y): (i32, i32)| (i64::from(x), 2 * i64::from(y));
        let ((ax, ay), (bx, by), (px, py)) = (screen(self.from), screen(self.to), screen(p));
        let (vx, vy) = (bx - ax, by - ay);
        let length = vx * vx + vy * vy;
        let along = (px - ax) * vx + (py - ay) * vy;
        let (cx, cy) = if length == 0 || along <= 0 {
            (ax, ay)
        } else if along >= length {
            (bx, by)
        } else {
            (ax + vx * along / length, ay + vy * along / length)
        };
        let squared = (px - cx).pow(2) + (py - cy).pow(2);
        (100 * squared).isqrt() as i32
    }

    /// The way it runs on screen, columns across and rows counted twice.
    pub fn way(&self) -> (i32, i32) {
        (self.to.0 - self.from.0, 2 * (self.to.1 - self.from.1))
    }

    /// Whether it comes within `reach` cells (either way) of the `size` square whose top-left
    /// world cell is `origin`.
    fn near(&self, origin: Pos, (w, h): (i32, i32), reach: i32) -> bool {
        let (lo_x, hi_x) = (self.from.0.min(self.to.0), self.from.0.max(self.to.0));
        let (lo_y, hi_y) = (self.from.1.min(self.to.1), self.from.1.max(self.to.1));
        hi_x + reach >= origin.x
            && lo_x - reach < origin.x + w
            && hi_y + reach >= origin.y
            && lo_y - reach < origin.y + h
    }
}

/// The courses of every river of a map, for squares of one size.
pub(in crate::mapgen) struct Course {
    segments: Vec<Segment>,
}

impl Course {
    /// The courses of `map`'s rivers, its squares `size` cells.
    pub fn of(content: &Content, map: &LevelTemplate, (w, h): (i32, i32)) -> Self {
        let fill = |p: Pos| content.fill_at(map, p);
        let river = |p: Pos| matches!(fill(p), Some(Fill::River | Fill::Crossing(_)));
        let flow = |p: Pos| map.flow.get(&p).map(|f| f.dir.delta());
        // A square's flow: its arrow's, or a crossing's the arrows around it summed.
        let flow_at = |p: Pos| {
            flow(p).unwrap_or_else(|| {
                (Dir::ALL.iter().filter_map(|d| flow(p.step(*d))))
                    .fold((0, 0), |(x, y), (dx, dy)| (x + dx, y + dy))
            })
        };
        let squares: Vec<Pos> = (map.terrain.iter().map(|(p, _)| p))
            .filter(|p| river(*p))
            .collect();
        let index: BTreeMap<Pos, usize> =
            (squares.iter().enumerate()).map(|(i, p)| (*p, i)).collect();
        let down: Vec<Option<Pos>> = (squares.iter())
            .map(|p| ahead(*p, flow_at(*p), river))
            .collect();
        let down_of = |p: Pos| index.get(&p).and_then(|i| down[*i]);
        // Side by side across the river: one cross-section.
        let mut parent: Vec<usize> = (0..squares.len()).collect();
        for (i, a) in squares.iter().enumerate() {
            for d in [Dir::E, Dir::S] {
                let b = a.step(d);
                let Some(&j) = index.get(&b) else {
                    continue;
                };
                if down[i] == Some(b) || down[j] == Some(*a) {
                    continue;
                }
                let beside = match (down[i], down[j]) {
                    (Some(da), Some(db)) => {
                        let apart = (db.x - da.x, db.y - da.y);
                        apart == d.delta() || apart == (0, 0)
                    }
                    (None, None) => true,
                    _ => false,
                };
                if beside {
                    let (ra, rb) = (root(&mut parent, i), root(&mut parent, j));
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let section: Vec<usize> = (0..squares.len()).map(|i| root(&mut parent, i)).collect();
        let centre = |p: Pos| (i64::from(p.x * w + w / 2), i64::from(p.y * h + h / 2));
        let mut sums: BTreeMap<usize, (i64, i64, i64)> = BTreeMap::new();
        for (i, p) in squares.iter().enumerate() {
            let (x, y) = centre(*p);
            let sum = sums.entry(section[i]).or_insert((0, 0, 0));
            *sum = (sum.0 + x, sum.1 + y, sum.2 + 1);
        }
        let mut node: BTreeMap<usize, (i64, i64)> = (sums.into_iter())
            .map(|(s, (x, y, n))| (s, (x / n, y / n)))
            .collect();
        let links: BTreeSet<(usize, usize)> = (squares.iter().enumerate())
            .filter_map(|(i, p)| {
                let (a, b) = (section[i], section[index[&down_of(*p)?]]);
                (a != b).then_some((a, b))
            })
            .collect();
        let mut joined: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &(a, b) in &links {
            joined.entry(a).or_default().push(b);
            joined.entry(b).or_default().push(a);
        }
        for _ in 0..SMOOTH {
            node = (node.iter())
                .map(|(s, at)| {
                    let others = joined.get(s).map_or(&[][..], |v| &v[..]);
                    let (mut x, mut y) = *at;
                    for o in others {
                        x += node[o].0;
                        y += node[o].1;
                    }
                    let n = 1 + others.len() as i64;
                    (*s, (x / n, y / n))
                })
                .collect();
        }
        let point = |(x, y): (i64, i64)| (x as i32, y as i32);
        let mut segments: Vec<Segment> = (links.iter())
            .map(|(a, b)| Segment {
                from: point(node[a]),
                to: point(node[b]),
            })
            .collect();
        // The ends: into the lake it runs into; out of the lake, the mountain, or the map's
        // edge behind it.
        let lake = |p: Pos| fill(p) == Some(Fill::Water);
        let source =
            |p: Pos| lake(p) || map.terrain.get(p).is_none() || fill(p) == Some(Fill::Rock);
        let sends: BTreeSet<usize> = links.iter().map(|(a, _)| *a).collect();
        let gets: BTreeSet<usize> = links.iter().map(|(_, b)| *b).collect();
        let mut ended = BTreeSet::new();
        let mut rose = BTreeSet::new();
        for (i, p) in squares.iter().enumerate() {
            let s = section[i];
            let (fx, fy) = flow_at(*p);
            let at = point(node[&s]);
            if !sends.contains(&s)
                && !ended.contains(&s)
                && let Some(q) = ahead(*p, (fx, fy), lake)
            {
                ended.insert(s);
                segments.push(Segment {
                    from: at,
                    to: point(centre(q)),
                });
            }
            if !gets.contains(&s)
                && !rose.contains(&s)
                && let Some(q) = ahead(*p, (-fx, -fy), source)
            {
                rose.insert(s);
                segments.push(Segment {
                    from: point(centre(q)),
                    to: at,
                });
            }
        }
        Self { segments }
    }

    /// The pieces that come within `reach` cells of the `size` square whose top-left world cell
    /// is `origin`.
    pub fn near(&self, origin: Pos, size: (i32, i32), reach: i32) -> Vec<Segment> {
        (self.segments.iter().copied())
            .filter(|s| s.near(origin, size, reach))
            .collect()
    }
}

/// The root of `i`'s cross-section.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// The neighbour of `p` that `ok` takes and that lies closest to the way `flow` points (ahead
/// of `p`, never beside or behind it): a side before a corner where they lie as close, then in
/// the order of [`Dir::ALL`].
fn ahead(p: Pos, (fx, fy): (i32, i32), ok: impl Fn(Pos) -> bool) -> Option<Pos> {
    let mut best: Option<(i32, i32, Pos)> = None;
    for d in Dir::ALL {
        let (dx, dy) = d.delta();
        let dot = dx * fx + dy * fy;
        let q = p.step(d);
        if dot <= 0 || !ok(q) {
            continue;
        }
        let length = dx * dx + dy * dy;
        // Closer in angle: a larger dot² / length, compared across.
        let better = best.is_none_or(|(bd, bl, _)| {
            let (mine, theirs) = (dot * dot * bl, bd * bd * length);
            mine > theirs || (mine == theirs && length < bl)
        });
        if better {
            best = Some((dot, length, q));
        }
    }
    best.map(|(_, _, q)| q)
}
