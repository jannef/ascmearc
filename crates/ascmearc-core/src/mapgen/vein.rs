//! Ore veins (#1390; `docs/dev/mapgen.md`, `docs/dev/digging.md`): now and then a branch's floor
//! has a few wall sections of an ore, drawn in its colour, which always give it to a miner
//! (`world/crafting/mine.rs`). `data/mining.toml`'s `[veins]` table says how often (`chance`, percent of
//! floors) and how many (`count`); an ore row's `vein` its colour and size. Which ore is drawn by
//! the mining table's weights at the floor's danger, the branch's `ores` allow-list kept
//! ([`crate::content::MiningRules::vein_table`]), so the precious ores lie deeper and mithril and
//! adamantium only very deep.
//!
//! Laid once the floor is otherwise finished, from its own stream `veins/<level id>`
//! ([`Rng::veins`]), so a floor without veins is exactly its old self and one with them differs
//! only in those walls. Draws, in order: the chance; the count; then per vein its ore, its first
//! cell (a wall the open ground touches, so a vein shows), its size, and its growth (a random cell
//! of it, a random side) through rock, walls and the solid rock behind them alike: a vein runs on
//! into the rock, bared as it is dug. A vein never takes a vault's cell, a cell on the level's
//! edge, a secret door (which looks like the wall it was hidden in, and was a door before: so the
//! veins are the same with the secret doors or without them), or the ring round a special room
//! (a sealed room's breach is one of its walls), but a hidden cave's: round it only its breach is
//! kept off (docs/design/level-generators.md §4, rule 2), so a vein may run in its walls, and
//! mining one is one more way in.
//!
//! **Hidden caves** (`hidden_cave.rs`) lead a miner to them, after the floor's own veins, from the
//! same stream, so a floor without them draws exactly what it drew before: per cave, whether the
//! floor has veins or not, one vein started in a wall of the main cave beside the breach and grown
//! along that wall away from it (its ore and size, a start among those walls, then per cell one
//! among the walls on from its tip that touch the main cave, each farther from the breach), so
//! whoever follows the ore ends at the hollow wall; then the cave's own veins (`cave.veins`), each
//! of an ore drawn `cave.richer` dangers deeper, started in one of its walls and grown as any.
//!
//! A mines floor (`mines.rs`, #2689) lays its own veins along its lodes, where they are left in
//! the rock: a vein starts on a wall of a lode and grows only through the lode's cells, so the ore
//! lies at the ends and the sides of the stopes, where a miner would look. The draws are the same;
//! a hidden cave's veins are laid as on any floor.

use super::hidden_cave::{Hollow, Hollows};
use super::{CARDINALS, Palette};
use crate::content::{Content, LevelPlan, LevelTemplate, MaterialId, MiningRules, TerrainId};
use crate::geom::Dir;
use crate::geom::Pos;
use crate::grid::Grid;
use crate::magic::loot::pick_weighted;
use crate::rng::Rng;

/// Tries at growing a vein, per cell it should have, before it stays smaller.
const TRIES_PER_CELL: usize = 8;

/// Lays the floor's veins, if its stream says it has any, and its hidden caves' (the module docs).
pub(super) fn lay(
    template: &mut LevelTemplate,
    content: &Content,
    (seed, pal): (u64, Palette),
    (plan, danger): (&LevelPlan, u32),
    (stamped, lodes, hollows): (&Grid<bool>, &[Pos], Option<&Hollows>),
) {
    // A floor of walls nothing breaks has none (`walls`, docs/design/level-generators.md §5.1).
    let Some(rules) = content.mining().filter(|_| plan.walls.is_none()) else {
        return;
    };
    let Some(veins) = rules.veins else {
        return;
    };
    let mut rng = Rng::veins(seed, &template.id);
    let ores: Option<Vec<MaterialId>> = (plan.ores.as_ref())
        .map(|list| list.iter().filter_map(|m| content.material_id(m)).collect());
    let ores = ores.as_deref();
    let (w, h) = (template.terrain.width(), template.terrain.height());
    let cave = |r: &crate::content::SpecialRoom| content.room_effect(r.effect).cave.is_some();
    let rooms: Vec<(crate::content::SpecialRoom, bool)> = (template.rooms.iter())
        .map(|r| (r.clone(), cave(r)))
        .collect();
    // A hidden cave's ring keeps only its breach off; every other room its whole ring.
    let near_room = |p: Pos| {
        (rooms.iter()).any(|(r, cave)| match cave {
            true => r.breach == Some(p),
            false => {
                p.x >= r.min.x - 1 && p.x <= r.max.x + 1 && p.y >= r.min.y - 1 && p.y <= r.max.y + 1
            }
        })
    };
    let secrets = template.secrets.clone();
    let rock = |terrain: &Grid<TerrainId>, p: Pos| {
        p.x > 0
            && p.y > 0
            && p.x < w - 1
            && p.y < h - 1
            && (terrain[p] == pal.wall || terrain[p] == pal.void)
            && !stamped.get(p).copied().unwrap_or(false)
            && !secrets.contains_key(&p)
            && !near_room(p)
    };
    // On a mines floor its own veins lie only in its lodes.
    let mut lode = Grid::new(w, h, lodes.is_empty());
    for p in lodes {
        lode.set(*p, true);
    }
    let floor_rock = |terrain: &Grid<TerrainId>, p: Pos| {
        lode.get(p).copied().unwrap_or(false) && rock(terrain, p)
    };
    let terrain = &mut template.terrain;
    if rng.chance(u32::from(veins.chance)) {
        let table = rules.vein_table(danger, ores);
        if !table.is_empty() {
            let count = rng.range(i32::from(veins.count[0]), i32::from(veins.count[1]));
            for _ in 0..count {
                // A vein starts in a wall, where it shows.
                let starts: Vec<Pos> = (0..h)
                    .flat_map(|y| (0..w).map(move |x| Pos::new(x, y)))
                    .filter(|&p| terrain[p] == pal.wall && floor_rock(terrain, p))
                    .collect();
                if !grow(terrain, &mut rng, (rules, &table), &starts, &floor_rock) {
                    break;
                }
            }
        }
    }
    let Some(hollows) = hollows else {
        return;
    };
    let Some(cave) = hollows.cave(content) else {
        return;
    };
    let table = rules.vein_table(danger, ores);
    let richer = rules.vein_table(danger + u32::from(cave.richer), ores);
    for hollow in hollows.caves() {
        lead(
            terrain,
            content,
            &mut rng,
            (rules, &table),
            (hollow, pal),
            &rock,
        );
        let [least, most] = cave.veins;
        for _ in 0..rng.range(i32::from(least), i32::from(most)) {
            let starts: Vec<Pos> = (hollow.walls.iter().copied())
                .filter(|&p| rock(terrain, p))
                .collect();
            if !grow(terrain, &mut rng, (rules, &richer), &starts, &rock) {
                break;
            }
        }
    }
}

/// A vein of an ore drawn from `table`, started at one of `starts` and grown through cells `rock`
/// takes (the module docs' draws). `false` when no vein can be laid (no ore, or no start): the
/// caller lays no more. A rock chunk's veins grow the same way (`fill.rs`).
pub(super) fn grow(
    terrain: &mut Grid<TerrainId>,
    rng: &mut Rng,
    (rules, table): (&MiningRules, &[(usize, u32)]),
    starts: &[Pos],
    rock: &impl Fn(&Grid<TerrainId>, Pos) -> bool,
) -> bool {
    let Some(&row) = pick_weighted(rng, table) else {
        return false;
    };
    let Some(vein) = rules.finds[row].vein else {
        return true;
    };
    if starts.is_empty() {
        return false;
    }
    let start = starts[rng.index(starts.len())];
    let size = rng.range(i32::from(vein.size[0]), i32::from(vein.size[1])) as usize;
    let mut cells = vec![start];
    terrain[start] = vein.terrain;
    for _ in 0..size * TRIES_PER_CELL {
        if cells.len() >= size {
            break;
        }
        let from = cells[rng.index(cells.len())];
        let p = from.step(CARDINALS[rng.index(CARDINALS.len())]);
        if rock(terrain, p) {
            terrain[p] = vein.terrain;
            cells.push(p);
        }
    }
    true
}

/// The vein that leads to `hollow`'s breach (the module docs): along the main cave's wall beside
/// it, away from it.
fn lead(
    terrain: &mut Grid<TerrainId>,
    content: &Content,
    rng: &mut Rng,
    (rules, table): (&MiningRules, &[(usize, u32)]),
    (hollow, pal): (&Hollow, Palette),
    rock: &impl Fn(&Grid<TerrainId>, Pos) -> bool,
) {
    let Some(&row) = pick_weighted(rng, table) else {
        return;
    };
    let Some(vein) = rules.finds[row].vein else {
        return;
    };
    // A wall of the main cave: it touches walkable ground that is no cave's floor.
    let cave = |p: Pos| hollow.walls.contains(&p) || hollow.floor().any(|q| q == p);
    let faces = |terrain: &Grid<TerrainId>, p: Pos| {
        terrain[p] == pal.wall
            && rock(terrain, p)
            && Dir::ALL
                .iter()
                .map(|d| p.step(*d))
                .any(|q| !cave(q) && terrain.get(q).is_some_and(|t| content.terrain(*t).walkable))
    };
    let breach = hollow.breach;
    let starts: Vec<Pos> = (CARDINALS.iter().map(|d| breach.step(*d)))
        .filter(|&p| faces(terrain, p))
        .collect();
    let size = rng.range(i32::from(vein.size[0]), i32::from(vein.size[1])) as usize;
    let Some(&start) = rng.pick(&starts) else {
        return;
    };
    terrain[start] = vein.terrain;
    let mut tip = start;
    for _ in 1..size {
        let steps = |p: Pos| (p.x - breach.x).abs() + (p.y - breach.y).abs();
        let away = |p: Pos| steps(p) > steps(tip);
        let on: Vec<Pos> = (CARDINALS.iter().map(|d| tip.step(*d)))
            .filter(|&p| faces(terrain, p) && away(p))
            .collect();
        let Some(&next) = rng.pick(&on) else {
            break;
        };
        terrain[next] = vein.terrain;
        tip = next;
    }
}
