//! Caves grown from the regions the rooms use (#4061): the stairs are given,
//! and every step finds what it needs by construction. The rock and its caves are [`Rock`]'s,
//! which knows nothing of the game; this asks for them and puts them on the canvas.
//!
//! 1. Every cave asks for a number of cells: the stairs' first, then more, on points that fall
//!    anywhere, until they ask for the floor's `cover`.
//! 2. A hand-made room takes one of the points and stands on the nearest spot clear of the stairs,
//!    rather off the way between them.
//! 3. The regions push each other, the caves grow in them towards each other, and what has not met
//!    is dug, the entrances of the hand-made rooms too.
//! 4. On a floor that is `one_way`, only the caves on the way between the stairs and those beside
//!    it are kept, and no cell is ever opened that would close a ring.
//! 5. Each region is worn into its style, one of those the floor names ([`Rock::wear`]).

use super::{Rect, Stands, given_stairs, hand_made, place_stairs};
use crate::content::{CavesParams, StairsDir};
use crate::geom::{Dir, Pos};
use crate::mapgen::stairs::Given;
use crate::mapgen::{Canvas, Needs, caves, vault};
use crate::rng::Rng;
use ascmearc_floors::noise;
use ascmearc_floors::regions::{self, NOBODY};
use ascmearc_floors::rock::{LEAST, Rock};
use ascmearc_floors::search::walks;

pub(in crate::mapgen) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &CavesParams,
) -> Option<()> {
    let (mut rock, doors) = lay_out(canvas, rng, (needs, given), p)?;
    rock.join()?;
    for (door, out) in doors {
        rock.open(door.step(out))?;
    }
    let size = (canvas.width(), canvas.height());
    let smooth = noise::field(|n| rng.below(n), size, &[(4, 1)]);
    rock.wear((&smooth, noise::MAX), |n| rng.below(n));
    let floor = canvas.pal.floor;
    for q in rock.cells(|c| c != NOBODY) {
        canvas.set(q, floor);
    }
    place_stairs(canvas, needs, given);
    Some(())
}

/// The floor that always stands, whatever a branch's own generator needs: one hall over the whole
/// floor, the vaults it names free in it with floor all round them, so nothing is ever cut off. Its
/// stairs are the ones it is given, else one anywhere and the `>` where the walk is longest.
pub(in crate::mapgen) fn open(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, Option<&Given>),
) -> Option<()> {
    let size = (canvas.width(), canvas.height());
    let vaults = vault::named(canvas, needs.vaults);
    let sizes: Vec<_> = vaults.iter().map(|v| (v.width(), v.height())).collect();
    let stairs = given.map_or(Vec::new(), |g| [g.up.as_slice(), &g.down].concat());
    let stands = Stands::new(size, &sizes);
    let boxes = stands.beside(&stairs)?;
    for q in canvas.cells() {
        if canvas.is_inner(q) && !boxes.iter().any(|b| b.contains(q)) {
            canvas.set(q, canvas.pal.floor);
        }
    }
    for (v, b) in vaults.iter().zip(boxes) {
        vault::stamp(canvas, v, Pos::new(b.x, b.y));
    }
    if let Some(given) = given {
        place_stairs(canvas, needs, given);
        return Some(());
    }
    let roomy = |canvas: &Canvas| -> Vec<Pos> {
        let cells = canvas.cells();
        cells.filter(|q| canvas.is_open_area(*q)).collect()
    };
    let up = *rng.pick(&roomy(canvas))?;
    canvas.place_stairs(up, StairsDir::Up);
    if needs.down {
        let walk = walks(size.0, size.1, [up], |q| canvas.is_passable(q));
        let far = roomy(canvas).into_iter().max_by_key(|q| walk[*q])?;
        canvas.place_stairs(far, StairsDir::Down);
    }
    Some(())
}

/// The caves in the rock as they have grown, not yet joined, and the entrances of the hand-made
/// rooms, which stand on the canvas. `None` for stairs a floor cannot take or a named vault with no
/// spot, which `stairs.rs` never gives.
fn lay_out<'a>(
    canvas: &mut Canvas<'a>,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &CavesParams,
) -> Option<(Rock<'a>, Vec<(Pos, Dir)>)> {
    if p.one_way {
        // One with two would open a second route.
        canvas.vaults.retain(|v| v.entrances.len() == 1);
    }
    let size = (canvas.width(), canvas.height());
    let stairs = given_stairs(size, needs, given)?;
    let ask = |rng: &mut Rng| {
        let cells = (rng.weighted(&p.sizes, |s| s.0)).map_or((LEAST, LEAST), |s| s.1);
        rng.range(cells.0, cells.1)
    };
    let round: Vec<(Pos, i32)> = stairs.iter().map(|s| (*s, ask(rng))).collect();
    let mut free = canvas.inner_area() * p.cover / 100 - round.iter().map(|r| r.1).sum::<i32>();
    let mut points = Vec::new();
    while free > 0 {
        let cells = ask(rng);
        free -= cells;
        points.push((regions::anywhere(|n| rng.below(n), size), cells));
    }
    let at: Vec<Pos> = points.iter().map(|(at, _)| regions::cell(*at)).collect();
    let others = caves::random_vaults(rng, p);
    let made = hand_made(canvas, rng, (needs, &stairs), (others, &at))?;
    let boxes: Vec<Rect> = made.iter().map(|(_, r)| *r).collect();
    for b in &boxes {
        let near = |i: &usize| regions::distance(regions::cell(points[*i].0), b.middle());
        if let Some(taken) = (0..points.len()).min_by_key(near) {
            points.remove(taken);
        }
    }
    let blobs = noise::field(|n| rng.below(n), size, &[(4, 1)]);
    let content = canvas.content;
    let nets: Vec<_> = (p.styles.iter())
        .map(|&(weight, style)| (weight, &content.cave_style(style).net))
        .collect();
    let asked = (round.as_slice(), boxes.as_slice(), points);
    let mut rock = Rock::new(asked, (&blobs, noise::MAX), (&nets, |n| rng.below(n)))?;
    let mut doors = Vec::new();
    for ((v, _), b) in made.iter().zip(&rock.boxes) {
        doors.extend(vault::stamp(canvas, v, Pos::new(b.x, b.y)));
    }
    rock.link(if p.one_way { 0 } else { p.loops }, |n| rng.below(n));
    if p.one_way {
        rock.one_way();
    }
    rock.grow(p.pull);
    Some((rock, doors))
}

#[cfg(test)]
#[path = "caves_tests.rs"]
mod tests;
