//! The initial population of a generated floor: a floor whose branch
//! gives a danger is laid down full, its creatures drawn by the danger from the branch's
//! population, now and then a stray from the generic creature list or one from deeper
//! ([`danger::draw`]).
//!
//! How many: the branch's `population_count` for the floor's walkable cells
//! ([`crate::content::danger::Count::for_cells`]: by default 35 per 1000, 25 to 80), counted apart
//! for each chunk of a floor over several, as its spawners count, on top of
//! the generator's own patrols. Everything comes from the level's own stream
//! [`Rng::population`] (`population/<level id>`), drawn after its loot and before its gear, so
//! the map, traps, secrets, and loot are the same with any population. Per creature: its type,
//! its cell, and its route. The cell is one a creature may stand on
//! ([`LevelTemplate::free_for`]), outside a sanctuary or a teeming den (its sleepers come on top,
//! `den.rs`), and at least [`AWAY`] steps on foot from every staircase (the player arrives
//! on one; [`ascmearc_floors::search::walks`]: eight ways round walls, through doors and secret doors, so
//! a creature behind a wall near a stair is not near it), and never in a floor keeper's lair
//! ([`lair`]): what stands there is what its map puts there; the route is a short out-and-back walk
//! over cells as free (no door, no trap), else
//! the creature keeps a post. A unique type comes once a run: not
//! if the run has met it, and once on the floor. The creatures roll their gear afterwards with
//! the rest ([`crate::gear::arm`]).
//!
//! A vault's monster pools ([`VaultMonsters`]) are drawn the same way, just before it, each from
//! its pool on the cells its legend marks, from their own stream [`Rng::vault_monsters`]. They
//! come on top of the count, and the spawner's cap does not count them
//! ([`LevelTemplate::outside_cap`]). A marked cell is left to them whether it is drawn or not,
//! but a hidden trap may lie on one (the traps come first, the same with any creatures): it stays
//! empty. A pool whose map writes its `route` has none on it, nor on the cells the route walks
//! from any marked cell (`hide_traps` keeps off them). A pool's draws take its `status`, walk its
//! `route` (a walk is drawn regardless, so the stream is the same), and the first placed carries
//! its `carry` ([`leave_unborne`] lays it down when no one was).

use super::place::Thing;
use super::{Visit, out_and_back};
use crate::chunk::Chunk;
use crate::content::danger::{self, Spawning};
use crate::content::{
    Content, CreatureId, CreatureSpawn, LevelTemplate, MonsterPool, VaultMonsters,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::light::Area;
use crate::object::add_to_pile;
use crate::rng::Rng;
use ascmearc_floors::search::{band, walks};
use std::collections::{BTreeMap, BTreeSet};

/// The fewest steps on foot ([`ascmearc_floors::search::walks`]) between a staircase and a creature
/// of the initial population.
pub const AWAY: u32 = 8;

/// Lays the initial population of generated level `template` down: `danger` its danger,
/// `spawning` its branch's rules, `visit` whom it is made for (the uniques they have met), and
/// `monsters` the monster pools its vaults stamped, `stamped` the cells its vaults stamped.
pub(super) fn populate(
    template: &mut LevelTemplate,
    content: &Content,
    seed: u64,
    (danger, spawning): (u8, &Spawning),
    (visit, monsters, stamped): (&Visit, &[VaultMonsters], &Grid<bool>),
) {
    if danger == 0 {
        return;
    }
    let mut rng = Rng::population(seed, &template.id);
    // A hidden cave's floor is left out: its dead are its own (`hidden_cave.rs`), and the
    // floor's count the same with it or without.
    let hidden = |p: Pos| template.in_room(content, p, |e| e.cave.is_some());
    let size = (template.terrain.width(), template.terrain.height());
    let lies = crate::content::lies(Chunk::new(0, 0), size);
    let mut walkable: BTreeMap<Chunk, u32> = BTreeMap::new();
    for (p, t) in template.terrain.iter() {
        if content.terrain(*t).walkable && !hidden(p) {
            let c = Chunk::of(Pos::new(lies.x + p.x, lies.y + p.y));
            *walkable.entry(c).or_default() += 1;
        }
    }
    let count: u32 = (walkable.values())
        .map(|n| spawning.count.for_cells(*n))
        .sum();
    // Kept clear: a sanctuary (shunned) and every room that keeps its own (a den's sleepers come on
    // top, `den.rs`; a hoard is unguarded until it seals, `world/fixtures/hoard.rs`; a hidden
    // cave's dead are its own).
    let shunned = |p: Pos| template.in_room(content, p, |e| e.shunned || e.keeps_its_own());
    let free_of = |p: Pos| {
        !template.traps.contains_key(&p)
            && !template.lights.contains_key(&p)
            && !template.shops.iter().any(|s| s.contains(p))
            && !shunned(p)
    };
    let near = near_stairs(template, content);
    let near_stairs = |p: Pos| near[p];
    let lair = lair(template, content, stamped);
    let vaults: BTreeSet<Pos> = monsters.iter().flat_map(|m| m.cells.clone()).collect();
    let mut cells: Vec<Pos> = (template.terrain.iter())
        .filter(|&(p, _)| template.free_for(Thing::Creature, p) && !shunned(p))
        .filter(|&(p, _)| !near_stairs(p) && !vaults.contains(&p) && !lair[p])
        .map(|(p, _)| p)
        .collect();
    let walks = |p: Pos| {
        template.terrain.get(p).is_some_and(|t| {
            let def = content.terrain(*t);
            def.walkable && !def.is_door()
        }) && free_of(p)
    };
    let mut met = visit.uniques.cloned().unwrap_or_default();
    let mut placed = Vec::new();
    let campaign = (content.branch_level(&template.id)).and_then(|(d, _)| d.campaign.as_deref());
    let mut vault_rng = Rng::vault_monsters(seed, &template.id);
    for group in monsters {
        let tagged = group.pool.types(content, campaign);
        let (own, generic) = match group.pool {
            MonsterPool::Level => (spawning.population.as_slice(), spawning.generic.as_slice()),
            MonsterPool::Tags(_) => (tagged.as_slice(), tagged.as_slice()),
        };
        let mut cells = group.cells.clone();
        cells.retain(|p| !template.traps.contains_key(p));
        // The first placed carries it.
        let mut carry = group.carry.clone();
        for _ in 0..group.count {
            if cells.is_empty() {
                break;
            }
            let own = content.candidates(own, &met);
            let generic = content.candidates(generic, &met);
            // A vault places what it places: no dread roll.
            let odds = &spawning.odds.without_dread();
            let Some(creature) = danger::draw(&mut vault_rng, &own, &generic, danger, odds) else {
                break;
            };
            let pos = cells.swap_remove(vault_rng.index(cells.len()));
            // A walk is drawn either way, so a pool's own route changes no draw after it.
            let walk = route_from(&mut vault_rng, pos, walks);
            let route = if group.route.is_empty() {
                walk
            } else {
                group.route.clone()
            };
            met_one(content, creature, &mut met);
            placed.push(CreatureSpawn {
                carry: std::mem::take(&mut carry),
                status: group.status.clone(),
                ..spawn_of(creature, pos, route)
            });
        }
    }
    let outside: BTreeSet<Pos> = placed.iter().map(|s| s.pos).collect();
    // The generic list holds no uniques: its candidates stay the same all the floor long.
    // Neutral animals weigh `odds.neutral` %.
    let odds = &spawning.odds;
    let generic = content.draw_candidates(&spawning.generic, &met, odds);
    for _ in 0..count {
        let own = content.draw_candidates(&spawning.population, &met, odds);
        let Some(creature) = danger::draw(&mut rng, &own, &generic, danger, odds) else {
            break;
        };
        if cells.is_empty() {
            break;
        }
        let pos = cells.swap_remove(rng.index(cells.len()));
        let route = route_from(&mut rng, pos, walks);
        met_one(content, creature, &mut met);
        placed.push(spawn_of(creature, pos, route));
    }
    // Then what the placed leave about them (`leavings.rs`), from the same stream.
    super::leavings::lay(template, content, &mut rng, (spawning, stamped), &placed);
    template.creatures.extend(placed);
    template.outside_cap = outside;
}

/// The cells fewer than [`AWAY`] steps on foot from a staircase of `template` or its way in (the
/// Skeul Hir's, a portal, is hidden): walking eight ways round walls, through doors (closed or
/// locked) and secret ones.
fn near_stairs(template: &LevelTemplate, content: &Content) -> Grid<bool> {
    let terrain = &template.terrain;
    let (w, h) = (terrain.width(), terrain.height());
    let ways = template.ways(content);
    let passable = |p: Pos| ways.passable(p);
    let mut near = Grid::new(w, h, false);
    let stairs = template.stairs.iter().map(|s| s.pos);
    let away = AWAY as i32 - 1;
    for from in stairs.chain(template.player_start) {
        for p in band(&walks(w, h, [from], passable), 0, away as u32) {
            near[p] = true;
        }
    }
    for p in (before_mouth(template, content, away).into_iter()).flat_map(Area::cells) {
        near[p] = true;
    }
    near
}

/// The cells of the lair of `template`'s keeper: of the `stamped`, those joined to the way down
/// that opens when it dies (`world/levels/layer_boss.rs`).
fn lair(template: &LevelTemplate, content: &Content, stamped: &Grid<bool>) -> Grid<bool> {
    let (w, h) = (template.terrain.width(), template.terrain.height());
    let mut lair = Grid::new(w, h, false);
    for (&way, hidden) in &template.hidden {
        let keeper = |s: &CreatureSpawn| content.creature(s.creature).id == hidden.id;
        if template.creatures.iter().any(keeper) {
            let joined = walks(w, h, [way], |p| stamped.get(p) == Some(&true));
            for p in band(&joined, 0, u32::MAX) {
                lair[p] = true;
            }
        }
    }
    lair
}

/// The cells from where one before an entrance's mouth would be kept from turning back to the map
/// (`world/levels/quick_leave.rs`), and `more` round them: straight through the rock too, as the
/// incorporeal come. Nobody is made there, awake or asleep.
pub(super) fn before_mouth(template: &LevelTemplate, content: &Content, more: i32) -> Option<Area> {
    let mouth = (template.player_start).filter(|_| content.is_entrance(&template.id))?;
    let (w, h) = (template.terrain.width(), template.terrain.height());
    Area::around([mouth], more + content.tuning().quick_leave.reach, w, h)
}

/// What no draw of a monster pool carries (none was placed: nothing at the danger, a hidden trap
/// on every cell, or a floor without danger) lies on its first cell, so the vault's lock keeps its
/// key ([`LevelTemplate::has_key_for`]). Called once the pools are drawn, or not.
pub(super) fn leave_unborne(
    template: &mut LevelTemplate,
    content: &Content,
    monsters: &[VaultMonsters],
) {
    for group in monsters {
        let borne = (template.creatures.iter()).any(|c| group.cells.contains(&c.pos));
        if group.carry.is_empty() || borne {
            continue;
        }
        let pile = template.objects.entry(group.cells[0]).or_default();
        add_to_pile(pile, &group.carry, content);
    }
}

/// A short out-and-back walk from `pos` over cells that `walks`, else a post (none).
pub(crate) fn route_from(rng: &mut Rng, pos: Pos, walks: impl Fn(Pos) -> bool) -> Vec<Dir> {
    let len = rng.range(4, 10);
    out_and_back(rng, pos, len, walks).unwrap_or_default()
}

/// A unique type just drawn leaves the draws after it.
fn met_one(content: &Content, creature: CreatureId, met: &mut BTreeSet<String>) {
    let def = content.creature(creature);
    if def.unique {
        met.insert(def.id.clone());
    }
}

/// A creature drawn for a generated floor: its gear is rolled with the rest.
pub(super) fn spawn_of(creature: CreatureId, pos: Pos, route: Vec<Dir>) -> CreatureSpawn {
    CreatureSpawn {
        creature,
        faction: None,
        alignment: None,
        npc: None,
        pos,
        route,
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: true,
        asleep: false,
        status: Vec::new(),
    }
}
