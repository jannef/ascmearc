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
//! two lines join at one node; a brook's node is smoothed toward the river it runs into, never the
//! river's toward the brook.
//!
//! A **brook** is a river the map lets one wade across (its river squares' terrain walkable; a
//! crossing has no say): its band is narrow and shallow (`water.rs`). A hand-made level placed on the surface with a **watercourse**
//! (`content::Watercourse`, #3602: running water off two edges of its map) is the course of the
//! river that runs into its square: the square is a cross-section of its own, its flow the way the
//! watercourse leaves, a brook's or a river's as what runs into it, and the course runs straight
//! along the watercourse from [`LEAD`] cells out of its end in, through the level, to as far out
//! of its end out, and on from there, those ends **held** where the level's map puts them (the
//! band does not wind there, `water.rs`), so the river runs on through the level as its own
//! water (Cēaptūn's mill race). It is all a pure function of the content and the map, made again
//! for every square (the fall is made once per run, `fall.rs`; a course is cheap, a few hundred
//! squares).

use super::placed::fits;
use crate::content::{Content, Fill, LevelTemplate, centred};
use crate::geom::{Dir, Pos};
use std::collections::{BTreeMap, BTreeSet};

/// How many times the nodes are smoothed along the course.
const SMOOTH: usize = 3;

/// A straight piece of a course, in world cells, `from` upstream to `to` downstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::mapgen) struct Segment {
    pub from: (i32, i32),
    pub to: (i32, i32),
    /// A brook's: its band narrow and shallow.
    pub brook: bool,
    /// Whether `from` and `to` are held at a placed level's watercourse end.
    pub held: (bool, bool),
}

impl Segment {
    /// A piece no longer than world cell `p`: its distance is the cell's.
    pub fn point(p: (i32, i32)) -> Self {
        Self {
            from: p,
            to: p,
            brook: false,
            held: (false, false),
        }
    }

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
        let races = races(content, map, (w, h));
        let race = |p: Pos| races.get(&p);
        let river =
            |p: Pos| matches!(fill(p), Some(Fill::River | Fill::Crossing(_))) || race(p).is_some();
        // A river's square one wades across (a crossing's or a watercourse's square has no say).
        let brook = |p: Pos| {
            (fill(p) == Some(Fill::River))
                .then(|| map.terrain.get(p).map(|t| content.terrain(*t).walkable))
                .flatten()
        };
        let flow = |p: Pos| map.flow.get(&p).map(|f| f.dir.delta());
        // A square's flow: its arrow's, a watercourse's the way it leaves, or a crossing's the
        // arrows around it summed.
        let flow_at = |p: Pos| match race(p) {
            Some(r) => r.way.delta(),
            None => flow(p).unwrap_or_else(|| {
                (Dir::ALL.iter().filter_map(|d| flow(p.step(*d))))
                    .fold((0, 0), |(x, y), (dx, dy)| (x + dx, y + dy))
            }),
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
                if down[i] == Some(b) || down[j] == Some(*a) || race(*a).or(race(b)).is_some() {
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
        // A section's watercourse, and whether it is a brook's: its river squares all wadeable.
        let held: BTreeMap<usize, Race> = (squares.iter().enumerate())
            .filter_map(|(i, p)| Some((section[i], *race(*p)?)))
            .collect();
        let mut brooks: BTreeMap<usize, bool> = BTreeMap::new();
        for (i, p) in squares.iter().enumerate() {
            if let Some(wade) = brook(*p) {
                *brooks.entry(section[i]).or_insert(true) &= wade;
            }
        }
        let centre = |p: Pos| (i64::from(p.x * w + w / 2), i64::from(p.y * h + h / 2));
        let mut sums: BTreeMap<usize, (i64, i64, i64)> = BTreeMap::new();
        for (i, p) in squares.iter().enumerate() {
            // A watercourse's node is fixed between its ends.
            let (x, y) = match race(*p) {
                Some(r) => (
                    i64::from(r.into.0 + r.out.0) / 2,
                    i64::from(r.into.1 + r.out.1) / 2,
                ),
                None => centre(*p),
            };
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
        // A watercourse is what runs into it.
        for (a, b) in &links {
            if held.contains_key(b) {
                let upstream = brooks.get(a).copied().unwrap_or(false);
                *brooks.entry(*b).or_insert(true) &= upstream;
            }
        }
        let brook = |s: &usize| brooks.get(s).copied().unwrap_or(false);
        // A brook running in never pulls a river's line.
        let mut joined: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &(a, b) in &links {
            for (s, o) in [(a, b), (b, a)] {
                if brook(&s) || !brook(&o) {
                    joined.entry(s).or_default().push(o);
                }
            }
        }
        for _ in 0..SMOOTH {
            node = (node.iter())
                .map(|(s, at)| {
                    if held.contains_key(s) {
                        return (*s, *at);
                    }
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
        // Into a watercourse's lead in, on from its lead out, and through it, straight along the
        // level's water.
        let mut segments: Vec<Segment> = (links.iter())
            .map(|(a, b)| Segment {
                from: held.get(a).map_or(point(node[a]), |r| r.lead.1),
                to: held.get(b).map_or(point(node[b]), |r| r.lead.0),
                brook: brook(a),
                held: (held.contains_key(a), held.contains_key(b)),
            })
            .collect();
        for (s, r) in &held {
            let through = [r.lead.0, r.into, r.out, r.lead.1];
            segments.extend(through.windows(2).map(|w| Segment {
                from: w[0],
                to: w[1],
                brook: brook(s),
                held: (true, true),
            }));
        }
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
            if held.contains_key(&s) {
                continue;
            }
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
                    brook: brook(&s),
                    held: (false, false),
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
                    brook: brook(&s),
                    held: (false, false),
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

/// How far a watercourse's course runs straight on beyond the level's edge, in cells.
const LEAD: i32 = 8;

/// A placed level's watercourse on the world: the world cells of its end in and its end out, the
/// way it leaves, and the cells [`LEAD`] beyond each end, out from the level's edge.
#[derive(Clone, Copy, Debug)]
struct Race {
    into: (i32, i32),
    out: (i32, i32),
    way: Dir,
    lead: ((i32, i32), (i32, i32)),
}

/// The watercourses (`content::Watercourse`) of the levels placed on the surface `map` is the
/// overworld of, each by its square, where they lie when the level is stamped in a `size` square
/// (none for a level it does not fit, which is not stamped).
fn races(content: &Content, map: &LevelTemplate, size: (i32, i32)) -> BTreeMap<Pos, Race> {
    let world = content
        .level_campaign(&map.id)
        .and_then(|c| content.world_of(c));
    (world.into_iter().flat_map(|w| w.levels()))
        .filter_map(|(c, id)| {
            let level = content.level(id).filter(|l| fits(l, size))?;
            let watercourse = content.watercourse(id, level).ok()??;
            let at = centred(size, (level.terrain.width(), level.terrain.height()));
            let cell = |e: Pos| (c.x * size.0 + at.x + e.x, c.y * size.1 + at.y + e.y);
            let lead = |(side, e): (Dir, Pos)| {
                let (dx, dy) = side.delta();
                cell(Pos::new(e.x + LEAD * dx, e.y + LEAD * dy))
            };
            let race = Race {
                into: cell(watercourse.into.1),
                out: cell(watercourse.out.1),
                way: watercourse.out.0,
                lead: (lead(watercourse.into), lead(watercourse.out)),
            };
            Some((Pos::new(c.x, c.y), race))
        })
        .collect()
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
