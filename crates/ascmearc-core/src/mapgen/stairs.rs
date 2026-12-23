//! Where a branch puts the stairs of the floors that are given them (`voronoi` floors, and caves
//! grown from regions): placing
//! stairs is never that generator's job (the owner). Two floors share the stair between them, so
//! a stair stands at the same cell of both, and its place is a function of the seed, the branch,
//! and which two floors it joins.
//!
//! **Boundary** *b* lies between floors *b* and *b + 1*; boundary 0 is the first floor's way out.
//! From the last boundary up, [`open`] keeps the cells a stair may stand on: those from which the
//! floor below has a cell left for its own way down, far enough off, with a spot beside the two for
//! every vault the floor names. Then the stairs are drawn from the first boundary down, each among
//! the cells its boundary keeps that suit the stair before it. So no draw ever leads into a corner,
//! and a branch with no such cells is refused as it loads ([`check`]).

use super::voronoi::{self, Stands};
use crate::content::{Content, DungeonDef};
use crate::geom::Pos;
use crate::rng::Rng;

/// The stairs a floor is given, the one the player arrives by first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Given {
    pub up: Vec<Pos>,
    pub down: Vec<Pos>,
}

/// The stairs of floor `depth` of `def` in a run of `seed`; `None` for a floor of a kind that
/// places its own.
pub(crate) fn of_floor(
    content: &Content,
    seed: u64,
    def: &DungeonDef,
    depth: u32,
) -> Option<Given> {
    given(content, def, depth)?;
    let open = open(content, def);
    let mut at: Vec<Pos> = Vec::new();
    for (b, cells) in (0..).zip(&open).take(depth as usize + 1) {
        let suited: Vec<Pos> = match given(content, def, b) {
            Some(floor) => (cells.iter().copied())
                .filter(|p| floor.suits(&[at[b as usize - 1], *p]))
                .collect(),
            None => cells.clone(),
        };
        let mut rng = Rng::stream(seed, &format!("stairs/{}/{b}", def.id));
        // Only a boundary between floors that place their own has no cells: nobody asks for it.
        at.push(rng.pick(&suited).copied().unwrap_or(Pos::new(0, 0)));
    }
    Some(Given {
        up: vec![at[depth as usize - 1]],
        down: at.get(depth as usize).copied().into_iter().collect(),
    })
}

/// Refuses a branch with a floor whose stairs and named vaults never fit together.
pub(crate) fn check(content: &Content, def: &DungeonDef) -> Result<(), String> {
    let mut floors = (1..=def.depth)
        .filter(|d| given(content, def, *d).is_some())
        .peekable();
    if floors.peek().is_some() && (def.endless.is_some() || def.portal.is_some()) {
        return Err(
            "a floor made from regions is given its stairs, and no endless or portal branch \
                    gives any"
                .into(),
        );
    }
    let open = open(content, def);
    match floors.find(|d| open[*d as usize - 1].is_empty()) {
        Some(depth) => Err(format!(
            "floor {depth} has no room for its stairs {} cells apart (`[stairs]` in \
             data/generators.toml) and a spot beside them for every vault it names, or a floor \
             below it has none",
            given(content, def, depth).map_or(0, |f| f.apart)
        )),
        None => Ok(()),
    }
}

/// A floor that is given its stairs.
struct Floor {
    size: (i32, i32),
    /// How the vaults it names may stand.
    vaults: Stands,
    /// The least distance between its stairs.
    apart: i32,
}

/// Floor `depth`, if it is given its stairs.
fn given(content: &Content, def: &DungeonDef, depth: u32) -> Option<Floor> {
    let plan = (def.plan(depth)).filter(|p| p.generator.is_given_stairs())?;
    let size = (plan.width, plan.height);
    let vaults = plan.vaults.iter().filter_map(|v| content.vault(v));
    let vaults: Vec<_> = vaults.map(|v| (v.width(), v.height())).collect();
    Some(Floor {
        size,
        vaults: Stands::new(size, &vaults),
        apart: match plan.generator.is_one_way() {
            true => size.0 * 2 / 3,
            false => content.stairs_params().apart,
        },
    })
}

impl Floor {
    /// Whether it takes `stairs`: far enough apart, with a spot for its vaults.
    fn suits(&self, stairs: &[Pos]) -> bool {
        (stairs.windows(2)).all(|s| s[0].chebyshev(s[1]) >= self.apart)
            && self.vaults.beside(stairs).is_some()
    }
}

/// The cells each boundary of `def` keeps (module docs), from boundary 0; none where no floor
/// beside it is given its stairs.
fn open(content: &Content, def: &DungeonDef) -> Vec<Vec<Pos>> {
    let last = def.depth + u32::from(def.leads_down(def.depth));
    let mut open: Vec<Vec<Pos>> = Vec::new();
    for b in (0..last).rev() {
        let (above, below) = (given(content, def, b), given(content, def, b + 1));
        // The cells both floors have for a stair.
        let size = (above.iter().chain(&below))
            .map(|f| f.size)
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)));
        let next = open.last();
        open.push(
            (size.into_iter().flat_map(voronoi::stair_cells))
                .filter(|p| match (&below, next) {
                    (Some(floor), Some(next)) => next.iter().any(|q| floor.suits(&[*p, *q])),
                    (Some(floor), None) => floor.suits(&[*p]),
                    (None, _) => true,
                })
                .collect(),
        );
    }
    open.reverse();
    open
}

#[cfg(test)]
#[path = "stairs_tests.rs"]
mod tests;
