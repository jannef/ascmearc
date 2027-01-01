//! A generated level made in two parts (docs/design/continuous-world.md §3.2):
//!
//! - its **terrain** ([`Terrain`], [`super::terrain`]): the cells, features, stamped vaults and
//!   their creatures, stairs, rooms, traps, and secrets, from the seed and the place
//!   alone, so a worker may make it ahead and a store may make it again. Of the run it reads
//!   only a [`Shape`]: what a floor remade on every visit asks (a Pit's, an endless branch's,
//!   which stay outside any world); every other level is the same for any shape.
//! - its **contents** ([`contents`]): the loot, the initial population, the dens and hoards, the
//!   chests, its creatures' gear, drawn from the run's [`Visit`] as it stands when the level is
//!   committed. Two levels committed one after the other: the second sees the first's unique as
//!   met. Each part draws from streams of its own, so the level is the one a single call made.

use super::local::{embed, paste};
use super::{
    Floor, Loot, Visit, chest, den, floor_plan, hidden_cave, hoard, place_loot, population,
    room_loot, treasury,
};
use crate::chunk::{Chunk, chunks_of};
use crate::content::{Content, LevelTemplate, Spawning, TerrainId};
use crate::geom::Pos;
use crate::grid::Grid;
use crate::magic::LootCell;
use ascmearc_floors::Rect;
use std::sync::Arc;

/// What of the run a level's terrain reads: the player's level, where a player-scaled danger
/// picks its vaults (for a Pit's floor, as the Pit was first entered:
/// `world/levels/pit.rs`), and whether the floor's layer boss is slain (no lair; a sealed Pit's
/// hall without its warden). [`Shape::default`] for a level made ahead of the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    pub player_level: u8,
    pub boss_slain: bool,
}

impl Shape {
    /// The shape level `id` takes for the player `visit` describes.
    pub fn of(content: &Content, id: &str, visit: &Visit) -> Self {
        let boss = (content.branch_level(id)).and_then(|(def, depth)| def.boss_at(depth));
        let slain = |b: &crate::content::LayerBoss| {
            let id = &content.creature(b.creature).id;
            visit.slain.is_some_and(|s| s.contains(id))
        };
        Shape {
            player_level: visit.player_level,
            boss_slain: boss.is_some_and(slain),
        }
    }
}

/// A generated level's terrain, before its contents are drawn ([`contents`]).
pub struct Terrain {
    seed: u64,
    template: LevelTemplate,
    /// Its vaults' and ruins' loot cells, rolled with the contents.
    loot: Vec<(Pos, LootCell)>,
    /// A branch floor's: what its contents are laid by.
    floor: Option<Kept>,
    /// A place's that lies in the world: the land, the rock, or the air of its chunks with the
    /// place in it, and its corner there.
    round: Option<Box<(Terrain, Pos)>>,
}

/// What a branch floor's contents need of its making.
struct Kept {
    /// Its vaults' cells.
    stamped: Grid<bool>,
    hollows: Option<hidden_cave::Hollows>,
    /// Whether it is the last attempt's open hall.
    fell_back: bool,
}

impl std::fmt::Debug for Terrain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Terrain")
            .field("id", &self.template.id)
            .finish_non_exhaustive()
    }
}

impl Terrain {
    /// A local area's terrain.
    pub(super) fn local(seed: u64, template: LevelTemplate, loot: Vec<(Pos, LootCell)>) -> Self {
        Self {
            seed,
            template,
            loot,
            floor: None,
            round: None,
        }
    }

    /// A branch floor's terrain.
    pub(super) fn floor(
        seed: u64,
        template: LevelTemplate,
        loot: Vec<(Pos, LootCell)>,
        (stamped, hollows, fell_back): (Grid<bool>, Option<hidden_cave::Hollows>, bool),
    ) -> Self {
        Self {
            seed,
            template,
            loot,
            floor: Some(Kept {
                stamped,
                hollows,
                fell_back,
            }),
            round: None,
        }
    }

    /// The place this is, laid at `at` in the rock or the air of its chunks, `round` it.
    pub(super) fn laid_in(self, content: &Content, mut round: Self, at: Pos) -> Self {
        // The place's own, for every cell of the chunks.
        round.template.floor = self.template.floor;
        round.template.ground_noise_pct = self.template.ground_noise_pct;
        paste(content, &mut round.template, &self.template, at);
        self.standing_in(round, at)
    }

    /// The place this is, `land` made with it at `at` (`local/placed.rs`).
    pub(super) fn standing_in(mut self, land: Self, at: Pos) -> Self {
        self.round = Some(Box::new((land, at)));
        self
    }

    /// The chunks it makes, counted from the top-left one, each with its cells row by row.
    pub(crate) fn chunks(&self) -> impl Iterator<Item = (Chunk, Arc<[TerrainId]>)> {
        let made = &self.whole().terrain;
        chunks_of(Rect::new(0, 0, made.width(), made.height()))
            .map(|c| (c, c.cells().cells().map(|p| made[p]).collect()))
    }

    /// All that was made: the level, in the land or the rock round it.
    pub(crate) fn whole(&self) -> &LevelTemplate {
        (self.round.as_ref()).map_or(&self.template, |laid| &laid.0.template)
    }

    /// The level's id.
    pub fn id(&self) -> &str {
        &self.template.id
    }

    /// The level as its terrain has it: no loot, no population yet.
    pub fn template(&self) -> &LevelTemplate {
        &self.template
    }

    /// Where the player arrives in it, in the cells of the square it lies in.
    pub(crate) fn start(&self) -> Option<Pos> {
        let start = self.template.player_start?;
        let at = (self.round.as_ref()).map_or(Pos::new(0, 0), |laid| laid.1);
        Some(Pos::new(start.x + at.x, start.y + at.y))
    }

    /// The floor's id and seed, if its branch's generator failed every attempt at it.
    pub(crate) fn fallback(&self) -> Option<(String, u64)> {
        let fell_back = self.floor.as_ref().is_some_and(|kept| kept.fell_back);
        fell_back.then(|| (self.template.id.clone(), self.seed))
    }

    /// The level, and the cells of its vaults if it is a branch's floor.
    pub(super) fn parts(&mut self) -> (&mut LevelTemplate, Option<&Grid<bool>>) {
        let stamped = self.floor.as_ref().map(|kept| &kept.stamped);
        (&mut self.template, stamped)
    }

    /// A branch floor's vault cells (`Canvas::stamped`), for tests that measure the floor as its
    /// generator did.
    #[cfg(test)]
    pub(super) fn stamped(&self) -> Option<&Grid<bool>> {
        self.floor.as_ref().map(|kept| &kept.stamped)
    }
}

/// The level `terrain` is, its contents drawn for the player `visit` describes: what is committed
/// to the run (the module docs).
pub fn contents(content: &Content, terrain: Terrain, visit: &Visit) -> LevelTemplate {
    let Terrain {
        seed,
        mut template,
        loot: cells,
        floor,
        round,
    } = terrain;
    let mut loot = Loot::new(seed, &template.id, visit);
    match floor {
        Some(kept) => fill_floor(
            content,
            (seed, &mut template),
            &cells,
            (kept, &mut loot),
            visit,
        ),
        None => place_loot(&mut template, content, &mut loot, &cells, (None, visit)),
    }
    crate::gear::arm(&mut template, content, (visit.campaign, seed));
    crate::animated::arm(&mut template, content, seed);
    match round.map(|laid| *laid) {
        Some((round, at)) => {
            // What lies round it finds the uniques the place has laid taken.
            let after = Visit {
                dropped: Some(&loot.taken),
                ..*visit
            };
            let mut round = contents(content, round, &after);
            // Again: the contents set a chest or a hoard on cells of it.
            paste(content, &mut round, &template, at);
            embed(round, &template, at)
        }
        None => template,
    }
}

/// A branch floor's contents, each from its own stream (`mapgen/mod.rs`'s module docs, step 5).
fn fill_floor(
    content: &Content,
    (seed, template): (u64, &mut LevelTemplate),
    cells: &[(Pos, LootCell)],
    (kept, loot): (Kept, &mut Loot),
    visit: &Visit,
) {
    let id = template.id.clone();
    let Some((_, _, plan)) = floor_plan(content, seed, &id) else {
        return;
    };
    let Kept {
        stamped,
        mut hollows,
        fell_back: _,
    } = kept;
    // The floor's level, and so its vaults' chests', is of this visit.
    template.item_level = content.item_level(&id, visit.player_level);
    // A lair made again is without those of its uniques already slain.
    template.creatures.retain(|spawn| {
        let def = content.creature(spawn.creature);
        !(def.unique && visit.slain.is_some_and(|slain| slain.contains(&def.id)))
    });
    for chest in template.chests.values_mut() {
        chest.level = template.item_level;
    }
    let floor = Floor {
        count: plan.loot,
        purse: plan.purse,
    };
    place_loot(template, content, loot, cells, (Some(floor), visit));
    let monsters = std::mem::take(&mut template.monsters);
    if let Some((rule, depth, spawning)) = content.spawning(&id) {
        let danger = rule.at(depth, visit.player_level);
        // The odds of this floor's own draws: its depth's `dread_one_in`.
        let odds = (content.draw_odds_at(&id)).unwrap_or(spawning.odds);
        let spawning = &Spawning {
            odds,
            ..spawning.clone()
        };
        let fill = (danger, spawning);
        let made_for = (visit, &monsters[..], &stamped);
        population::populate(template, content, seed, fill, made_for);
        den::fill(template, content, seed, fill, (visit, loot));
        hoard::fill(template, content, danger, (visit, loot));
    }
    population::leave_unborne(template, content, &monsters);
    room_loot::fill(template, content.view(visit.campaign), loot);
    if let Some(hollows) = &mut hollows {
        hidden_cave::fill_loot(template, content, hollows, (loot, visit));
        let danger = content.floor_danger(&id, visit.player_level);
        hidden_cave::fill_dead(template, content, hollows, danger);
    }
    let taken = &mut loot.taken;
    chest::fill_vaults(template, content, (seed, visit), taken);
    chest::fill(template, content, (seed, visit, taken), plan, &stamped);
    treasury::fill(template, content, (seed, visit, taken), (plan, &stamped));
    if let Some(hollows) = &mut hollows {
        let fill = (visit, &mut *taken);
        hidden_cave::fill_treasure(template, content, hollows, fill, (plan, &stamped));
    }
}
