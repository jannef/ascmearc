//! The caves' stairs by walking distance (spec/07-generation.md "Far means far to walk"),
//! checked on the canvas, where the spots the stairs may take are still known.

use super::*;
use crate::content::Generator;
use crate::mapgen::Palette;
use crate::mapgen::connect::walks;
use crate::test_support::CONTENT;

/// The showcase's depths floor 5 grown by `growth` from `seed`'s first stream and given its pools
/// (steps 1, 2 and 4: no vaults), the canvas and stream as they reach the stairs, with the
/// parameters.
fn grown(seed: u64, growth: Growth) -> Option<(Canvas<'static>, Rng, CavesParams)> {
    let depth = 5;
    let depths = CONTENT.dungeon("depths").expect("depths");
    let plan = depths.plan(depth).expect("a floor");
    let Generator::Caves(p) = &plan.generator else {
        panic!("depths:{depth} is a caves floor");
    };
    let p = &CavesParams {
        growth,
        cover: 20,
        ..p.clone()
    };
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = depths.room_odds(depth).expect("odds");
    let mut canvas = Canvas::new(
        &CONTENT,
        pal,
        (odds, None),
        Vec::new(),
        (plan.width, plan.height),
    );
    let mut rng = Rng::map(seed, &format!("depths:{depth}"), 0);
    match p.growth {
        Growth::Automata => {
            noise(&mut canvas, &mut rng, p.rock);
            for _ in 0..p.smoothing {
                smooth(&mut canvas);
            }
            keep_largest_cave(&mut canvas, p.min_cave)?;
        }
        Growth::Branching => {
            branch(&mut canvas, &mut rng, p);
            keep_largest_cave(&mut canvas, p.cover)?;
        }
        Growth::Regions => unreachable!("it is given its stairs"),
    }
    pools(&mut canvas, &mut rng);
    Some((canvas, rng, p.clone()))
}

/// On both kinds of cave (grown by the automata, and by branching) the `>` stands on a
/// spot the kind accepts at least seven tenths as far to walk (eight ways, as `connect::walks`
/// counts) from the `<` as the farthest such spot: far is far on foot, not by the 4-way count
/// that takes a diagonal for two steps.
#[test]
fn the_way_down_is_far_to_walk_on_both_kinds_of_cave() {
    for growth in [Growth::Automata, Growth::Branching] {
        let mut checked = 0;
        for seed in 0..24 {
            let Some((mut canvas, mut rng, p)) = grown(seed, growth) else {
                continue;
            };
            let spot = |c: &Canvas, q: Pos| match p.growth {
                Growth::Automata => c.is_open_area(q),
                Growth::Branching => dead_end(c, q),
                Growth::Regions => unreachable!("it is given its stairs"),
            };
            let up = place_up(&mut canvas, &mut rng, spot).expect("a <");
            let (w, h) = (canvas.width(), canvas.height());
            let dist = walks(w, h, up, |q| canvas.is_passable(q));
            let farthest = (canvas.cells())
                .filter(|q| spot(&canvas, *q) && dist[*q] != u32::MAX)
                .map(|q| dist[q])
                .max()
                .expect("a spot for the >");
            place_down(&mut canvas, &mut rng, up, spot).expect("a >");
            let down = canvas.down.expect("a >");
            assert!(
                dist[down] * 10 >= farthest * 7,
                "{growth:?} seed {seed}: the > {} steps from the < of {farthest}",
                dist[down]
            );
            checked += 1;
        }
        assert!(checked > 0, "{growth:?}: no floor grown");
    }
}
