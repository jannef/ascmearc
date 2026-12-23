//! Caves grown from the regions the rooms use (`growth = "regions"`, #4061): the stairs are given,
//! and every step finds what it needs by construction. The rock and its caves are [`Rock`]'s
//! (`rock.rs`), which knows nothing of the game; this asks for them and puts them on the canvas.
//!
//! 1. Every cave asks for a number of cells: the stairs' first, then more, on points that fall
//!    anywhere, until they ask for the floor's `cover`.
//! 2. A hand-made room takes one of the points and stands on the nearest spot clear of the stairs,
//!    rather off the way between them.
//! 3. The regions push each other, the caves grow in them towards each other, and what has not met
//!    is dug, the entrances of the hand-made rooms too.
//! 4. On a floor that is `one_way`, only the caves on the way between the stairs and those beside
//!    it are kept, and no cell is ever opened that would close a ring.
//! 5. Each region is worn into its style, one of those the floor names (`wear.rs`).

use super::regions;
use super::rock::{LEAST, NOBODY, Rock};
use super::{Rect, given_stairs, hand_made};
use crate::content::{CavesParams, StairsDir};
use crate::geom::{Dir, Pos};
use crate::mapgen::local::noise;
use crate::mapgen::stairs::Given;
use crate::mapgen::{Canvas, Needs, caves, vault};
use crate::rng::Rng;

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
    let smooth = noise::field(rng, canvas.width(), canvas.height(), &[(4, 1)]);
    rock.wear((&smooth, noise::MAX), |n| rng.below(n));
    let floor = canvas.pal.floor;
    for q in rock.cells(|c| c != NOBODY) {
        canvas.set(q, floor);
    }
    let down: &[Pos] = if needs.down { &given.down } else { &[] };
    for (stairs, dir) in [
        (given.up.as_slice(), StairsDir::Up),
        (down, StairsDir::Down),
    ] {
        for s in stairs.iter().rev() {
            canvas.place_stairs(*s, dir);
        }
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
        points.push((regions::anywhere(rng, size), cells));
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
    let blobs = noise::field(rng, size.0, size.1, &[(4, 1)]);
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
