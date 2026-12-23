//! Caves: the regions' (`voronoi/caves.rs`), round the stairs the floor is given and with its
//! vaults, and what every floor of caves gets once it is carved:
//!
//! 1. A few pools of shallow water, but on a one-way floor.
//! 2. Light: a lamp beside the up staircase, lamps scattered over about half of the 16×16 blocks,
//!    and patches of faintly glowing fungus.
//! 3. A few creatures patrolling out and back along random walks.
//! 4. Now and then a chamber away from the arrival is special (`special.rs`): a blob of floor.
//!
//! [`open`] is the last attempt's floor, whatever the generator.

use super::connect::distances;
use super::stairs::Given;
use super::{Canvas, Needs, out_and_back, special, voronoi};
use crate::content::CavesParams;
use crate::geom::{Dir, Pos};
use crate::rng::Rng;

// The tunables are [`CavesParams`] (`content/generator.rs`, `data/generators.toml`).

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &CavesParams,
) -> Option<()> {
    voronoi::caves::build(canvas, rng, (needs, given), p)?;
    furnish(canvas, rng, needs, (!p.one_way, p.lamp_block))
}

/// The last attempt's floor: one open hall (`voronoi::caves::open`), furnished as caves are.
pub(super) fn open(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, Option<&Given>),
) -> Option<()> {
    voronoi::caves::open(canvas, rng, (needs, given))?;
    let lamp_block = canvas.content.caves_params().lamp_block;
    furnish(canvas, rng, needs, (true, lamp_block))
}

fn furnish(
    canvas: &mut Canvas,
    rng: &mut Rng,
    needs: Needs,
    (wet, lamp_block): (bool, i32),
) -> Option<()> {
    if wet {
        pools(canvas, rng);
    }
    let up = canvas.up?;
    light(canvas, rng, up, lamp_block);
    patrols(canvas, rng, up, needs);
    special::cave_rooms(canvas, rng, up);
    Some(())
}

/// How many vaults a floor gets besides those it names.
pub(super) fn random_vaults(rng: &mut Rng, p: &CavesParams) -> usize {
    if rng.chance(p.vault_chance) {
        1 + usize::from(rng.chance(p.second_vault_chance))
    } else {
        0
    }
}

/// One to three pools of shallow water grown from random floor cells, none beside stairs that stand
/// already: the arrival's lamp needs dry floor there ([`light`]).
fn pools(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width(), canvas.height());
    let count = rng.range(1, 3) * ((w * h) / 7200).max(1);
    let stairs = [canvas.up, canvas.down];
    let dry = |canvas: &Canvas, p: Pos| {
        canvas.is_free_floor(p) && stairs.iter().flatten().all(|s| s.chebyshev(p) > 1)
    };
    for _ in 0..count {
        let seed = (0..30)
            .map(|_| Pos::new(rng.range(1, w - 2), rng.range(1, h - 2)))
            .find(|p| dry(canvas, *p));
        let Some(seed) = seed else { continue };
        let size = rng.range(5, 18);
        let mut frontier = vec![seed];
        let mut filled = 0;
        while filled < size && !frontier.is_empty() {
            let p = frontier.swap_remove(rng.index(frontier.len()));
            if !dry(canvas, p) {
                continue;
            }
            canvas.set(p, canvas.pal.water);
            filled += 1;
            frontier.extend(super::CARDINALS.map(|d| p.step(d)));
        }
    }
}

fn light(canvas: &mut Canvas, rng: &mut Rng, up: Pos, lamp_block: i32) {
    let lamp = canvas.pal.lamp;
    let mut beside: Vec<Pos> = Dir::ALL.iter().map(|d| up.step(*d)).collect();
    rng.shuffle(&mut beside);
    if let Some(p) = beside.into_iter().find(|p| canvas.is_free_floor(*p)) {
        canvas.lights.insert(p, lamp);
    }
    let (w, h) = (canvas.width(), canvas.height());
    for by in (0..h).step_by(lamp_block as usize) {
        for bx in (0..w).step_by(lamp_block as usize) {
            if !rng.chance(50) {
                continue;
            }
            for _ in 0..8 {
                let p = Pos::new(
                    (bx + rng.below(lamp_block as u32) as i32).min(w - 1),
                    (by + rng.below(lamp_block as u32) as i32).min(h - 1),
                );
                if canvas.is_free_floor(p) {
                    canvas.lights.insert(p, lamp);
                    break;
                }
            }
        }
    }
    let fungus = canvas.pal.fungus;
    for _ in 0..(w * h) / 600 {
        let p = Pos::new(rng.range(1, w - 2), rng.range(1, h - 2));
        if !canvas.is_free_floor(p) {
            continue;
        }
        canvas.set(p, fungus);
        for _ in 0..rng.below(4) {
            let q = p.step(Dir::ALL[rng.index(Dir::ALL.len())]);
            if canvas.is_free_floor(q) {
                canvas.set(q, fungus);
            }
        }
    }
}

/// Two to four creatures, away from the arrival point, walking out and back.
pub(super) fn patrols(canvas: &mut Canvas, rng: &mut Rng, up: Pos, needs: Needs) {
    if needs.creatures.is_empty() {
        return;
    }
    let (w, h) = (canvas.width(), canvas.height());
    let dist = distances(w, h, up, |p| canvas.is_passable(p));
    let want = rng.range(2, 4);
    let mut placed = 0;
    for _ in 0..60 {
        if placed == want {
            break;
        }
        let start = Pos::new(rng.range(1, w - 2), rng.range(1, h - 2));
        if !canvas.is_free_floor(start) || dist[start] == u32::MAX || dist[start] < 12 {
            continue;
        }
        let len = rng.range(4, 10);
        let Some(route) = out_and_back(rng, start, len, |p| canvas.is_walkable(p)) else {
            continue;
        };
        let Some(&creature) = rng.pick(needs.creatures) else {
            return;
        };
        if canvas.add_patrol(creature, start, route) {
            placed += 1;
        }
    }
}
