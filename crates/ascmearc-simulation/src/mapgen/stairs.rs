//! Where a branch puts its floors' stairs: placing them is never a generator's job (the owner),
//! though a mine still does. Two floors share the stair between them, so a stair stands at the
//! same cell of both, and its place is a function of the seed, the branch, and which two floors it
//! joins. A castle's and a tower's come from the site their floors share; the others' are drawn:
//!
//! **Boundary** *b* lies between floors *b* and *b + 1*; boundary 0 is the first floor's way out.
//! From the last boundary up, [`open`] keeps the cells a stair may stand on: those from which the
//! floor below has a cell left for its own way down, far enough off, with a spot beside the two for
//! every vault the floor names. Then the stairs are drawn from the first boundary down, each among
//! the cells its boundary keeps that suit the stair before it. So no draw ever leads into a corner,
//! and a branch with no such cells is refused as it loads ([`check`]).
//!
//! A floor of an endless branch shares no stair, as every one leads to a floor that has never been:
//! it is drawn as a branch of its own, one floor deep. A Pit's floors share theirs within the Pit.

use super::castle::site::castle_site;
use super::minster;
use super::voronoi::{self, Stands};
use crate::content::{Content, DungeonDef, Generator, LevelPlan};
use crate::geom::Pos;
use crate::rng::Rng;

/// The stairs a floor is given, the one the player arrives by first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Given {
    pub up: Vec<Pos>,
    pub down: Vec<Pos>,
}

/// The stairs of floor `id` in a run of `seed` (an endless floor's own); `None` for a mine, and a
/// castle no site passes for.
pub(crate) fn of_floor(content: &Content, seed: u64, id: &str) -> Option<Given> {
    let (def, depth, plan) = super::floor_plan(content, seed, id)?;
    let (up, down) = match &plan.generator {
        Generator::Castle(_) => {
            let (way_in, on) = castle_site(content, seed, def)?.stairs(depth);
            (way_in, def.leads_down(depth).then_some(on))
        }
        Generator::Tower(_) => {
            let (down, up) = def.tower.as_ref()?.stairs_at(depth)?;
            (up, Some(down))
        }
        _ => drawn(content, seed, id, (def, depth, plan))?,
    };
    Some(Given {
        up: vec![up],
        down: down.into_iter().collect(),
    })
}

/// [`of_floor`] where they are drawn: the way up, and the way down if there is one.
fn drawn(
    content: &Content,
    seed: u64,
    id: &str,
    (def, depth, plan): (&DungeonDef, u32, &LevelPlan),
) -> Option<(Pos, Option<Pos>)> {
    let floor = given(content, def, (depth, plan))?;
    let (floors, depth) = match def.endless {
        Some(_) => (vec![Some(floor)], 1),
        None => (of_branch(content, def), depth as usize),
    };
    let open = open(&floors, def.leads_down(def.depth), usize::MAX);
    let branch = id.rsplit_once(':')?.0;
    let mut at: Vec<Pos> = Vec::new();
    for (b, cells) in open.iter().enumerate().take(depth + 1) {
        let above = b.checked_sub(1).and_then(|above| floors[above].as_ref());
        let suited: Vec<Pos> = match above {
            Some(floor) => (cells.iter().copied())
                .filter(|p| floor.suits(&[at[b - 1], *p]))
                .collect(),
            None => cells.clone(),
        };
        let mut rng = Rng::stream(seed, &format!("stairs/{branch}/{b}"));
        // Only a boundary between floors that place their own has no cells: nobody asks for it.
        at.push(rng.pick(&suited).copied().unwrap_or(Pos::new(0, 0)));
    }
    Some((at[depth - 1], at.get(depth).copied()))
}

/// Refuses a branch with a floor whose stairs and named vaults never fit together.
pub(crate) fn check(content: &Content, def: &DungeonDef) -> Result<(), String> {
    // The first floor shut, with at most `most` cells kept a boundary.
    let shut = |most: usize| {
        if def.endless.is_some() {
            // Each plan by a depth that has it, and each lair, in rooms and in caves.
            let rows = (def.pinned_floors().into_iter())
                .chain([1])
                .chain(def.bosses.iter().map(|b| b.depth));
            let mut plans = rows.flat_map(|d| {
                let caves = def.caves_plan().filter(|_| !def.pinned(d));
                def.plan(d).into_iter().chain(caves).map(move |p| (d, p))
            });
            plans.find_map(|p| {
                let floor = given(content, def, p)?;
                let apart = floor.apart;
                (open(&[Some(floor)], true, most)[0].is_empty()).then_some((p.0, apart))
            })
        } else {
            let floors = of_branch(content, def);
            let open = open(&floors, def.leads_down(def.depth), most);
            let mut floors = (1..).zip(floors.iter().zip(&open));
            floors.find_map(|(depth, (floor, cells))| {
                let apart = floor.as_ref()?.apart;
                cells.is_empty().then_some((depth, apart))
            })
        }
    };
    // One cell a boundary, each suiting the one below, shows that every floor has some; without
    // it, all are looked at.
    let shut = shut(1).and_then(|_| shut(usize::MAX));
    match shut {
        Some((depth, apart)) => Err(format!(
            "floor {depth} has no room for its stairs {apart} cells apart (`[stairs]` in \
             data/generators.toml) and a spot beside them for every vault it names, or a floor \
             below it has none"
        )),
        None => Ok(()),
    }
}

/// A floor whose stairs are drawn.
struct Floor<'a> {
    generator: &'a Generator,
    size: (i32, i32),
    /// How the vaults it names may stand.
    vaults: Stands,
    /// The least distance between its stairs.
    apart: i32,
}

/// The floors of `def` from the first down, each if it is given its stairs.
fn of_branch<'a>(content: &Content, def: &'a DungeonDef) -> Vec<Option<Floor<'a>>> {
    (1..=def.depth)
        .map(|d| given(content, def, (d, def.plan(d)?)))
        .collect()
}

/// The floor of `def` at a depth with its plan, if it is given its stairs. A boss's stands round
/// its lair.
fn given<'a>(
    content: &Content,
    def: &DungeonDef,
    (depth, plan): (u32, &'a LevelPlan),
) -> Option<Floor<'a>> {
    if !plan.generator.is_given_stairs() {
        return None;
    }
    let size = (plan.width, plan.height);
    let named = match def.boss_at(depth) {
        Some(boss) => std::slice::from_ref(&boss.vault),
        None => plan.vaults.as_slice(),
    };
    let vaults = named.iter().filter_map(|v| content.vault(v));
    let vaults: Vec<_> = vaults.map(|v| (v.width(), v.height())).collect();
    Some(Floor {
        generator: &plan.generator,
        size,
        vaults: Stands::new(size, &vaults),
        apart: match plan.generator.is_one_way() {
            true => size.0 * 2 / 3,
            false => content.stairs_params().apart,
        },
    })
}

impl Floor<'_> {
    /// Whether it takes `stairs`: far enough apart, with a spot for its vaults, and where its
    /// generator has a room for each.
    fn suits(&self, stairs: &[Pos]) -> bool {
        (stairs.windows(2)).all(|s| s[0].chebyshev(s[1]) >= self.apart)
            && self.vaults.beside(stairs).is_some()
            && match self.generator {
                Generator::Minster(p) => minster::takes(self.size, stairs, p),
                _ => true,
            }
    }
}

/// The cells each boundary of a branch of `floors` keeps (module docs), from boundary 0; none
/// where no floor beside it is given its stairs. `on`: whether the last floor has a way down.
/// The first `most` a boundary: cells it does keep, though fewer than all may leave the one above
/// none.
fn open(floors: &[Option<Floor>], on: bool, most: usize) -> Vec<Vec<Pos>> {
    let mut open: Vec<Vec<Pos>> = Vec::new();
    for b in (0..floors.len() + usize::from(on)).rev() {
        let above = b.checked_sub(1).and_then(|above| floors[above].as_ref());
        let below = floors.get(b).and_then(Option::as_ref);
        // The cells both floors have for a stair.
        let size = (above.iter().chain(&below))
            .map(|f| f.size)
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)));
        let next = open.last();
        open.push(
            (size.into_iter().flat_map(voronoi::stair_cells))
                .filter(|p| match (below, next) {
                    // A cell the floor takes for no stair is not tried with each cell below.
                    (Some(floor), Some(next)) => {
                        floor.suits(&[*p]) && next.iter().any(|q| floor.suits(&[*p, *q]))
                    }
                    (Some(floor), None) => floor.suits(&[*p]),
                    (None, _) => true,
                })
                .take(most)
                .collect(),
        );
    }
    open.reverse();
    open
}

#[cfg(test)]
#[path = "stairs_tests.rs"]
mod tests;
