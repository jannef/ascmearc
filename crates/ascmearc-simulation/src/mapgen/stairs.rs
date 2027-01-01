//! Where a branch puts its floors' stairs: placing them is never a generator's job (the owner).
//! Two floors share the stair between them, so a stair stands on one cell of both, and its
//! place is a function of the seed, the branch, and which two floors it joins. A tower's and a
//! castle's come from the site their floors share; the others', and a castle's no site passes for
//! (each floor an open hall), are drawn, on the world's grid as
//! the branch lies on it, counted from its entrance's chunk ([`LevelPlan::lies`]):
//!
//! **Boundary** *b* lies between floors *b* and *b + 1*, counted from the first (an entrance is the
//! first, `mouth.rs`); boundary 0 is the first floor's way out.
//! From the last boundary up, [`Stack::open`] keeps the cells a stair may stand on: those from
//! which the floor below has a cell left for its own way down, far enough off, with a spot beside
//! the two for every vault the floor names. Then the stairs are drawn from the first boundary down,
//! each among the cells its boundary keeps that suit the stair before it. So no draw ever leads
//! into a corner, and a branch with no such cells is refused as it loads ([`check`]). The entrance
//! stands over boundary 0; a hand-made level below the last floor has the last boundary's one cell,
//! and an entrance drawn by hand boundary 1's.
//!
//! A floor of an endless branch shares no stair, as every one leads to a floor that has never been:
//! it is drawn as a branch of its own, one floor deep. A Pit's floors share theirs within the Pit.

use super::castle::site::castle_site;
use super::minster;
use super::voronoi::{self, Stands};
use crate::chunk::{Chunk, chunks_of};
use crate::content::{Content, DungeonDef, Generator, LevelPlan, MARGIN, StairsDir, lies};
use crate::geom::Pos;
use crate::rng::Rng;
use ascmearc_floors::Rect;

/// The stairs a floor is given, the one the player arrives by first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Given {
    pub up: Vec<Pos>,
    pub down: Vec<Pos>,
}

/// The stairs of floor `id` in a run of `seed` (an endless floor's own); `None` for no floor.
pub(crate) fn of_floor(content: &Content, seed: u64, id: &str) -> Option<Given> {
    let (def, depth, plan) = super::floor_plan(content, seed, id)?;
    let branch = id.rsplit_once(':')?.0;
    if def.endless.is_none() || depth == 0 {
        let mut floors = of_branch(content, seed, (def, branch));
        return floors.swap_remove((depth - def.first()) as usize);
    }
    let drawn = draw(
        seed,
        branch,
        &Stack::alone(given(content, def, (depth, plan), false)?),
    );
    Some(Given {
        up: vec![on_floor(plan, drawn[0])],
        down: vec![on_floor(plan, drawn[1])],
    })
}

/// The stairs of every floor of bounded `def`, a Pit's too (`branch`: its own id), in a run of
/// `seed`, as [`of_floor`] gives each.
pub(crate) fn of_branch(
    content: &Content,
    seed: u64,
    (def, branch): (&DungeonDef, &str),
) -> Vec<Option<Given>> {
    let site = castle_site(content, seed, def);
    let drawn = draw(seed, branch, &Stack::of(content, def, site.is_some()));
    let floor = |depth: u32| {
        let plan = def.plan(depth)?;
        let map = plan.map.as_deref().and_then(|map| content.level(map));
        let (up, down) = match &plan.generator {
            _ if let Some(map) = map => (map.player_start?, Some(map.stairs.first()?.pos)),
            Generator::Castle(_) if let Some(site) = &site => {
                let (way_in, on) = site.stairs(depth);
                (way_in, def.leads_down(depth).then_some(on))
            }
            Generator::Tower(_) => {
                let (down, up) = def.tower.as_ref()?.stairs_at(depth)?;
                (up, Some(down))
            }
            _ => {
                let b = (depth - def.first()) as usize;
                let on = drawn.get(b + 1).map(|p| on_floor(plan, *p));
                (on_floor(plan, drawn[b]), on)
            }
        };
        Some(Given {
            up: vec![up],
            down: down.into_iter().collect(),
        })
    };
    def.depths().map(floor).collect()
}

/// Cell `p` of the branch's grid on the floor of `plan`.
fn on_floor(plan: &LevelPlan, p: Pos) -> Pos {
    let lies = plan.lies();
    Pos::new(p.x - lies.x, p.y - lies.y)
}

/// The cell of each boundary of `stack`, from boundary 0, by the streams of `name`.
fn draw(seed: u64, name: &str, stack: &Stack) -> Vec<Pos> {
    let mut at: Vec<Pos> = Vec::new();
    for (b, cells) in stack.open(usize::MAX).iter().enumerate() {
        let above = b
            .checked_sub(1)
            .and_then(|above| stack.floors[above].as_ref());
        let suited: Vec<Pos> = match above {
            Some(floor) => (cells.iter().copied())
                .filter(|p| floor.suits([at[b - 1], *p]))
                .collect(),
            None => cells.clone(),
        };
        let mut rng = Rng::stream(seed, &format!("stairs/{name}/{b}"));
        // Only a boundary between floors of a site has no cells: nobody asks for it.
        at.push(rng.pick(&suited).copied().unwrap_or(Pos::new(0, 0)));
    }
    at
}

/// Refuses a branch with a floor whose stairs and named vaults never fit together.
pub(crate) fn check(content: &Content, def: &DungeonDef) -> Result<(), String> {
    // An endless branch's: its entrance and the one floor that is every floor.
    for depth in def.first() + 1..=def.depth {
        let lies = |d| def.plan(d).map(LevelPlan::lies);
        if let (Some(above), Some(below)) = (lies(depth - 1), lies(depth))
            && !chunks_of(below).any(|c| chunks_of(above).any(|o| o == c))
        {
            return Err(format!(
                "floor {depth} shares no chunk with the floor above it, so no stair joins them"
            ));
        }
    }
    // The first floor shut, with at most `most` cells kept a boundary.
    let stacked = |most: usize| {
        let stack = Stack::of(content, def, false);
        let open = stack.open(most);
        let mut floors = (def.first()..).zip(stack.floors.iter().zip(&open));
        floors.find_map(|(depth, (floor, cells))| {
            let apart = floor.as_ref()?.apart;
            cells.is_empty().then_some((depth, apart))
        })
    };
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
            let shut = plans.find_map(|p| {
                let floor = given(content, def, p, false)?;
                let apart = floor.apart;
                (Stack::alone(floor).open(most)[0].is_empty()).then_some((p.0, apart))
            });
            // Its entrance's stairs are drawn as a bounded branch's.
            shut.or_else(|| def.entrance.then(|| stacked(most)).flatten())
        } else {
            stacked(most)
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
    /// Where it lies on the grid its branch's stairs are drawn on.
    lies: Rect,
    /// How the vaults it names may stand.
    vaults: Stands,
    /// The least distance between its stairs.
    apart: i32,
}

/// Floors whose stairs are drawn together.
struct Stack<'a> {
    /// From the first down, each if it is given its stairs.
    floors: Vec<Option<Floor<'a>>>,
    /// Whether the last has a way down.
    on: bool,
    /// The cells of the entrance's square the way out may stand on, where the first floor lies
    /// under it, or those near the mouth of one on the land.
    mouth: Option<Rect>,
    /// The way down's cell, where the `<` of a hand-made level below has it.
    foot: Option<Pos>,
    /// The cell of the entrance's `>`, where it is drawn by hand.
    head: Option<Pos>,
}

/// The floor of `def` at a depth with its plan, if its stairs are drawn: not a tower's, a
/// hand-drawn entrance's, nor a castle's that is `sited`. A boss's stands round its lair.
fn given<'a>(
    content: &Content,
    def: &DungeonDef,
    (depth, plan): (u32, &'a LevelPlan),
    sited: bool,
) -> Option<Floor<'a>> {
    let hall = matches!(plan.generator, Generator::Castle(_)) && !sited;
    if plan.map.is_some() || (!plan.generator.is_given_stairs() && !hall) {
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
        lies: plan.lies(),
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
    fn suits<const N: usize>(&self, stairs: [Pos; N]) -> bool {
        let stairs = stairs.map(|s| Pos::new(s.x - self.lies.x, s.y - self.lies.y));
        (stairs.windows(2)).all(|s| s[0].chebyshev(s[1]) >= self.apart)
            && self.vaults.beside(&stairs).is_some()
            && match self.generator {
                Generator::Minster(p) => minster::takes((self.lies.w, self.lies.h), &stairs, p),
                _ => true,
            }
    }
}

impl<'a> Stack<'a> {
    fn alone(floor: Floor<'a>) -> Self {
        Self {
            floors: vec![Some(floor)],
            on: true,
            mouth: None,
            foot: None,
            head: None,
        }
    }

    /// `def`'s, its castle floors among them unless they are `sited`.
    fn of(content: &Content, def: &'a DungeonDef, sited: bool) -> Self {
        let entrance = Chunk::new(0, 0);
        let over = def
            .plan(def.first())
            .is_some_and(|p| chunks_of(p.lies()).any(|c| c == entrance));
        // The level at the bottom lies centred in the last floor's chunk (`content/plan.rs`).
        let foot = || {
            let (last, bottom) = (def.plan(def.depth)?, content.level(def.bottom.as_deref()?)?);
            let up = bottom.way(StairsDir::Up, &def.level_id(def.depth))?;
            let at = lies(
                last.chunk,
                (bottom.terrain.width(), bottom.terrain.height()),
            );
            Some(Pos::new(at.x + up.x, at.y + up.y))
        };
        let head = || {
            let entrance = def.plan(0)?;
            let on = content.level(entrance.map.as_deref()?)?.stairs.first()?.pos;
            let lies = entrance.lies();
            Some(Pos::new(lies.x + on.x, lies.y + on.y))
        };
        Self {
            floors: def
                .depths()
                .map(|d| given(content, def, (d, def.plan(d)?), sited))
                .collect(),
            on: def.leads_down(def.depth),
            mouth: match def.entrance {
                true => super::mouth::way_in(content, def),
                false => over.then(|| entrance.cells().grown(-MARGIN)),
            },
            foot: foot(),
            head: head(),
        }
    }

    /// The cells each boundary keeps (module docs), from boundary 0; none where no floor beside
    /// it is given its stairs. The first `most` a boundary: cells it does keep, though fewer than
    /// all may leave the one above none.
    fn open(&self, most: usize) -> Vec<Vec<Pos>> {
        let floors = &self.floors;
        let mut open: Vec<Vec<Pos>> = Vec::new();
        for b in (0..floors.len() + usize::from(self.on)).rev() {
            let above = b.checked_sub(1).and_then(|above| floors[above].as_ref());
            let below = floors.get(b).and_then(Option::as_ref);
            // The cells both floors have for a stair.
            let common = (above.iter().chain(&below))
                .map(|f| voronoi::stair_cells(f.lies))
                .chain(self.mouth.filter(|_| b == 0))
                .reduce(|a, b| a.common(&b));
            let next = open.last();
            // Two opposite corners of the box round the cells below: as none of those lies farther
            // off than both, a cell near both is not tried with each.
            let corners = next.map(|next| {
                let cells = || next.iter().copied();
                [
                    cells().reduce(|a, b| Pos::new(a.x.min(b.x), a.y.min(b.y))),
                    cells().reduce(|a, b| Pos::new(a.x.max(b.x), a.y.max(b.y))),
                ]
            });
            open.push(
                (common.into_iter().flat_map(Rect::cells))
                    .filter(|p| b < floors.len() || self.foot.is_none_or(|foot| foot == *p))
                    .filter(|p| b != 1 || self.head.is_none_or(|head| head == *p))
                    .filter(|p| match (below, next) {
                        // A cell the floor takes for no stair is not tried with each cell below.
                        (Some(floor), Some(next)) => {
                            (corners.iter().flatten().flatten())
                                .any(|q| p.chebyshev(*q) >= floor.apart)
                                && floor.suits([*p])
                                && next.iter().any(|q| floor.suits([*p, *q]))
                        }
                        (Some(floor), None) => floor.suits([*p]),
                        (None, _) => true,
                    })
                    .take(most)
                    .collect(),
            );
        }
        open.reverse();
        open
    }
}

#[cfg(test)]
#[path = "stairs_tests.rs"]
mod tests;
