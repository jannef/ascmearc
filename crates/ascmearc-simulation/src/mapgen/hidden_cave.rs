//! Hidden caves: small caves sealed in the rock beside
//! a caves or mines floor, and now and then a chain of them, for the player who digs.
//! Each is a sealed special room of the effect with a `cave` (`hidden_cave`, `sealed = "dig"`):
//! its floor and the walls round it are the room's cells, its one thin wall its breach, so every
//! rule of a sealed room holds (validation lets it go unreached for a sound breach; traps, the
//! population, and the spawner keep out; a search beside the breach finds the hollow wall; a
//! pick, a rod of digging, or a blast opens it).
//!
//! **Placing** ([`place`]), once the floor is valid, from its own stream `hidden_caves/<level
//! id>`, so a floor without them is exactly its old self: the chance, then the count (the kind's
//! `hidden_caves`, `content/generator.rs`); per cave, up to [`TRIES`] starts, each:
//!
//! 1. a start drawn among the deep rock: cells at least [`DEEP`] (Chebyshev) from any open cell,
//!    the level's edge, a vault's cell, a special room's (an earlier cave's too), or a hidden way;
//! 2. its size, and a pocket grown from it by `ascmearc_floors::growth` on a grid of its own
//!    round the start, through deep rock only, so two cells of rock stay between it and the open
//!    ground; a pocket short of the least size is given up;
//! 3. one arm grown from the pocket (a walk, no draw) through rock at least two from open ground
//!    to the nearest cell from which, straight on, one rock cell and then a cell reached from the
//!    `<` lie: that rock cell is the breach (4-adjacent to the reached ground and to the arm's
//!    tip: `breach_fault`'s one wall); none within [`MAX_ARM`] steps, and the start is given up;
//! 4. with `system` percent, one to three more pockets, each grown from the deepest rock two cells
//!    beyond the last pocket's floor (a draw among the deepest), joined to it by the one-cell
//!    squeeze between, and kept a cell of rock from the cave's floor elsewhere; one short of the
//!    least size ends the chain.
//!
//! Then its floor is carved, the rock round it walled (as `build_walls` faces open ground),
//! `fungus` percent of its floor laid as glowing fungus (a draw a cell), and its light crystals
//! stood at dead ends that cut nothing (a count, then a cell each). A floor that would no longer
//! validate keeps none of its caves.
//!
//! **What they hold**, each step after the floor's own of its kind, so the rest of the floor is
//! the same with or without them: the loot ([`fill_loot`], from the level's loot stream after the
//! special rooms' own loot: per pocket a count, then per cell its cell and its find, the first
//! pocket's of magic grade, the further ones' rare), the dead ([`fill_dead`], from this step's
//! stream after the population: per cave a count, then per creature its type by weight among
//! those at or under the floor's danger and its cell), and in the last pocket of a chain its
//! treasure ([`fill_treasure`], from this step's stream, `treasury::lay`'s draws). Last,
//! cracks lead to each breach ([`crack`], from its own stream `cracks/<level id>`: per cave how
//! many cells, `cave.cracks`, then each cell): the main cave's wall beside the breach, on away from
//! it, so whoever follows the cracks ends at the hollow wall.

use super::connect;
use super::place::Thing;
use super::{CARDINALS, Loot, Palette, Visit};
use crate::content::{
    Cave, Content, CreatureId, HiddenCaves, LevelPlan, LevelTemplate, RoomEffectId, SpecialRoom,
    TerrainId,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::magic::{LootCell, LootGrade};
use crate::object::add_to_pile;
use crate::rng::Rng;
use ascmearc_floors::growth::{self, Branching};
use ascmearc_floors::search;
use std::collections::{BTreeSet, VecDeque};

/// Starts tried for a cave before it is given up.
const TRIES: usize = 6;
/// How far (Chebyshev) a pocket's floor keeps from open ground: two cells of rock between.
const DEEP: u32 = 3;
/// The longest arm a pocket grows to its breach.
const MAX_ARM: u32 = 24;
/// The most pockets a chain adds behind the first.
const MAX_MORE: i32 = 3;

/// A floor's hidden caves, as placed: what the later steps fill.
pub(super) struct Hollows {
    /// This step's stream, carried on to the dead and the treasure.
    rng: Rng,
    effect: RoomEffectId,
    /// The dead they may hold: the branch's `hidden_caves.dead`, else the effect's dwellers.
    dead: Vec<(CreatureId, u32)>,
    caves: Vec<Hollow>,
}

/// One hidden cave.
struct Hollow {
    /// Its pockets' floor, the first with its arm, each later one with the squeeze to it.
    pockets: Vec<Vec<Pos>>,
    /// The wall that opens it.
    breach: Pos,
    /// Its walls (the room's cells that are not floor), the breach too.
    walls: Vec<Pos>,
}

impl Hollow {
    /// Its floor: every pocket's cells.
    fn floor(&self) -> impl Iterator<Item = Pos> + '_ {
        self.pockets.iter().flatten().copied()
    }
}

impl Hollows {
    /// What the caves hold besides their dead.
    fn cave(&self, content: &Content) -> Option<Cave> {
        content.room_effect(self.effect).cave
    }
}

/// Places the hidden caves of generated level `template` of plan `plan` (see the module docs);
/// `stamped` marks its vaults' cells. `None`: it has none.
pub(super) fn place(
    template: &mut LevelTemplate,
    content: &Content,
    (seed, pal): (u64, Palette),
    plan: &LevelPlan,
    stamped: &Grid<bool>,
) -> Option<Hollows> {
    // A floor of walls nothing breaks has none (`walls`).
    let params = plan
        .generator
        .hidden_caves()
        .filter(|_| plan.walls.is_none())?;
    let effects = content.room_effects();
    let effect = (0..effects.defs().len())
        .filter_map(|i| u8::try_from(i).ok().map(RoomEffectId))
        .find(|&id| effects.get(id).cave.is_some())?;
    let def = content.room_effect(effect);
    let mut rng = Rng::stream(seed, &format!("hidden_caves/{}", template.id));
    if !rng.chance(params.chance) {
        return None;
    }
    let count = rng.range(params.count.0, params.count.1);
    let reached = template.ways(content).reached(template.player_start?);
    let before = template.clone();
    let mut caves = Vec::new();
    for _ in 0..count {
        let depth = depth(template, pal, stamped);
        let map = Map {
            template,
            content,
            pal,
            stamped,
            reached: &reached,
            depth: &depth,
        };
        let starts = starts(&map, params.size.0);
        let Some(dug) = (0..TRIES).find_map(|_| dig(&map, &mut rng, params, &starts)) else {
            continue;
        };
        caves.push(carve(template, content, pal, &mut rng, (effect, dug)));
    }
    if caves.is_empty() {
        return None;
    }
    if connect::validate(template, content).is_err() {
        *template = before;
        return None;
    }
    let dead = if params.dead.is_empty() {
        def.dwellers
            .as_ref()
            .map(|d| d.types.clone())
            .unwrap_or_default()
    } else {
        (params.dead.iter()).map(|&(c, w)| (c.id(), w)).collect()
    };
    Some(Hollows {
        rng,
        effect,
        dead,
        caves,
    })
}

/// The level as the placing step reads it.
struct Map<'a> {
    template: &'a LevelTemplate,
    content: &'a Content,
    pal: Palette,
    stamped: &'a Grid<bool>,
    /// The cells reached from the `<`, as `connect::validate` reaches them.
    reached: &'a Grid<bool>,
    /// How far (Chebyshev) each cell is from open ground ([`depth`]).
    depth: &'a Grid<u32>,
}

impl Map<'_> {
    fn deep(&self, p: Pos, least: u32) -> bool {
        self.depth.get(p).is_some_and(|d| *d >= least)
    }

    fn void(&self, p: Pos) -> bool {
        self.template.terrain.get(p) == Some(&self.pal.void)
    }

    fn in_room(&self, p: Pos) -> bool {
        (self.template.rooms.iter()).any(|r| r.contains(p))
            || self.template.shops.iter().any(|s| s.contains(p))
    }

    /// Whether `b` may be a breach with `r` the reached cell beyond it: a wall that breaks (rock
    /// now, walled once the cave is), off the edge, no vault's, room's, or secret door's; `r`
    /// walkable, reached, and nothing's (no staircase, hidden way, vault, room, or shop).
    fn mouth(&self, b: Pos, r: Pos) -> bool {
        let t = &self.template;
        let (w, h) = (t.terrain.width(), t.terrain.height());
        let inner = b.x > 0 && b.y > 0 && b.x < w - 1 && b.y < h - 1;
        // Rock now, the palette's wall once the cave is walled: a wall that breaks.
        let breaks = |p: Pos| {
            (t.terrain.get(p)).is_some_and(|&id| id == self.pal.void || id == self.pal.wall)
                && self.content.terrain(self.pal.wall).breaks.is_some()
        };
        let walkable =
            |p: Pos| (t.terrain.get(p)).is_some_and(|&id| self.content.terrain(id).walkable);
        let stamped = |p: Pos| self.stamped.get(p).copied().unwrap_or(true);
        inner
            && breaks(b)
            && !stamped(b)
            && !self.in_room(b)
            && !t.secrets.contains_key(&b)
            && self.reached.get(r) == Some(&true)
            && walkable(r)
            && !stamped(r)
            && !self.in_room(r)
            && !t.stairs.iter().any(|s| s.pos == r)
            && !t.hidden.contains_key(&r)
    }
}

/// How far (Chebyshev) each cell of `template` is from the nearest cell that is not plain rock
/// (open ground, any terrain but the palette's rock and walls), on the level's edge, a vault's,
/// a special room's or a shop's, or a hidden way: 0 on those.
fn depth(template: &LevelTemplate, pal: Palette, stamped: &Grid<bool>) -> Grid<u32> {
    let terrain = &template.terrain;
    let (w, h) = (terrain.width(), terrain.height());
    let mut blocked = Grid::new(w, h, false);
    for room in &template.rooms {
        for p in room.cells() {
            blocked.set(p, true);
        }
    }
    for p in template.hidden.keys() {
        blocked.set(*p, true);
    }
    let out = terrain.iter().filter(|&(p, t)| {
        let edge = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
        let open = *t != pal.void && *t != pal.wall;
        let shop = template.shops.iter().any(|s| s.contains(p));
        edge || open || stamped[p] || blocked[p] || shop
    });
    search::walks(w, h, out.map(|(p, _)| p), |_| true)
}

/// A cave found room for, not yet carved.
struct Dug {
    pockets: Vec<Vec<Pos>>,
    breach: Pos,
}

/// One start of a cave (module docs, steps 1 to 4); `None` when it is given up.
fn dig(map: &Map, rng: &mut Rng, params: &HiddenCaves, starts: &[Pos]) -> Option<Dug> {
    let start = *rng.pick(starts)?;
    let (least, most) = params.size;
    let tip = Branching {
        tip: params.tip_weight,
    };
    let size = rng.range(least, most);
    let first = pocket(map, rng, (start, size, tip), &|_| false);
    if first.len() < usize::try_from(least).unwrap_or(0) {
        return None;
    }
    let (arm, breach) = arm(map, &first)?;
    let mut pockets = vec![[first, arm].concat()];
    if rng.chance(params.system) {
        for _ in 0..rng.range(1, MAX_MORE) {
            let Some(next) = further(map, rng, &pockets, (least, most, tip)) else {
                break;
            };
            pockets.push(next);
        }
    }
    Some(Dug { pockets, breach })
}

/// Where a pocket may start: the deep rock (at least [`DEEP`] from open ground) in stretches of
/// deep rock (4-connected) of at least `least` cells, in row order.
fn starts(map: &Map, least: i32) -> Vec<Pos> {
    let (w, h) = (map.depth.width(), map.depth.height());
    let deep = |p: Pos| map.deep(p, DEEP) && map.void(p);
    let least = usize::try_from(least).unwrap_or(0);
    let mut starts: Vec<Pos> = (search::pieces(w, h, deep, &CARDINALS).into_iter())
        .filter(|cells| cells.len() >= least)
        .flatten()
        .collect();
    starts.sort_by_key(|p| (p.y, p.x));
    starts
}

/// A pocket of up to `size` cells grown from `start` through deep rock not `kept` (branching
/// growth on a grid round the start). Its cells in row order.
fn pocket(
    map: &Map,
    rng: &mut Rng,
    (start, size, tip): (Pos, i32, Branching),
    kept: &dyn Fn(Pos) -> bool,
) -> Vec<Pos> {
    let r = 6 + size / 4;
    let (ox, oy) = (start.x - r, start.y - r);
    let mut open = Grid::new(2 * r + 1, 2 * r + 1, false);
    open.set(Pos::new(r, r), true);
    let can_open = |p: Pos| {
        let g = Pos::new(p.x + ox, p.y + oy);
        map.deep(g, DEEP) && map.void(g) && !kept(g)
    };
    let more = usize::try_from(size - 1).unwrap_or(0);
    growth::grow(&mut open, can_open, more, tip, |n| rng.below(n));
    (open.iter())
        .filter(|(_, o)| **o)
        .map(|(p, _)| Pos::new(p.x + ox, p.y + oy))
        .collect()
}

/// The arm from `pocket` to its breach (module docs, step 3): its cells, from the pocket out, and
/// the breach. A walk, no draw.
fn arm(map: &Map, pocket: &[Pos]) -> Option<(Vec<Pos>, Pos)> {
    let terrain = &map.template.terrain;
    let (w, h) = (terrain.width(), terrain.height());
    let mut from: Grid<Option<Pos>> = Grid::new(w, h, None);
    let mut seen = Grid::new(w, h, false);
    let mut queue = VecDeque::new();
    for &p in pocket {
        seen.set(p, true);
        queue.push_back((p, 0));
    }
    while let Some((c, len)) = queue.pop_front() {
        let mouth = CARDINALS
            .iter()
            .map(|d| (c.step(*d), c.step(*d).step(*d)))
            .find(|&(b, r)| map.mouth(b, r));
        if let Some((breach, _)) = mouth {
            let mut path = Vec::new();
            let mut at = c;
            while let Some(prev) = from[at] {
                path.push(at);
                at = prev;
            }
            path.reverse();
            return Some((path, breach));
        }
        if len >= MAX_ARM {
            continue;
        }
        for d in CARDINALS {
            let n = c.step(d);
            if seen.get(n) == Some(&false) && map.deep(n, 2) && map.void(n) {
                seen.set(n, true);
                from.set(n, Some(c));
                queue.push_back((n, len + 1));
            }
        }
    }
    None
}

/// The next pocket of a chain behind `pockets`' last (module docs, step 4): the squeeze, then its
/// cells; `None` when there is no room for it or it grows short of the least size.
fn further(
    map: &Map,
    rng: &mut Rng,
    pockets: &[Vec<Pos>],
    (least, most, tip): (i32, i32, Branching),
) -> Option<Vec<Pos>> {
    let floor: BTreeSet<Pos> = pockets.iter().flatten().copied().collect();
    let near = |p: Pos| {
        Dir::ALL
            .iter()
            .map(|d| p.step(*d))
            .chain([p])
            .any(|q| floor.contains(&q))
    };
    let last = pockets.last()?;
    let mut pairs: Vec<(Pos, Pos)> = Vec::new();
    for &l in last {
        for d in CARDINALS {
            let (q, s) = (l.step(d), l.step(d).step(d));
            if map.void(q) && map.deep(q, 2) && !floor.contains(&q) && map.deep(s, DEEP) && !near(s)
            {
                pairs.push((q, s));
            }
        }
    }
    pairs.sort();
    pairs.dedup();
    let deepest = pairs.iter().map(|&(_, s)| map.depth[s]).max()?;
    pairs.retain(|&(_, s)| map.depth[s] == deepest);
    let &(squeeze, start) = rng.pick(&pairs)?;
    let size = rng.range(least, most);
    let grown = pocket(map, rng, (start, size, tip), &near);
    if grown.len() < usize::try_from(least).unwrap_or(0) {
        return None;
    }
    Some([vec![squeeze], grown].concat())
}

/// Carves `dug` into `template` as a cave of `effect` (module docs): floor, walls, fungus,
/// crystals, and its room.
fn carve(
    template: &mut LevelTemplate,
    content: &Content,
    pal: Palette,
    rng: &mut Rng,
    (effect, dug): (RoomEffectId, Dug),
) -> Hollow {
    let floor: BTreeSet<Pos> = dug.pockets.iter().flatten().copied().collect();
    let mut ring = BTreeSet::new();
    for &p in &floor {
        template.terrain.set(p, pal.floor);
        for d in Dir::ALL {
            let q = p.step(d);
            if !floor.contains(&q) {
                ring.insert(q);
            }
        }
    }
    for &q in &ring {
        if template.terrain.get(q) == Some(&pal.void) {
            template.terrain.set(q, pal.wall);
        }
    }
    let cave = content.room_effect(effect).cave;
    if let Some(cave) = cave {
        for &p in &floor {
            if rng.chance(u32::from(cave.fungus)) {
                lay(template, content, pal, (p, pal.fungus));
            }
        }
        if let Some(crystal) = content.terrain_id("crystal") {
            let [least, most] = cave.crystals;
            for _ in 0..rng.range(i32::from(least), i32::from(most)) {
                let walkable: Vec<Pos> = (floor.iter().copied())
                    .filter(|&p| content.terrain(template.terrain[p]).walkable)
                    .collect();
                let ends: Vec<Pos> = (walkable.iter().copied())
                    .filter(|&p| dead_end(&walkable, p))
                    .filter(|&p| p.chebyshev(dug.breach) > 1)
                    .filter(|&p| super::special::joined(&walkable, p))
                    .collect();
                let Some(&at) = rng.pick(&ends) else { break };
                lay(template, content, pal, (at, crystal));
            }
        }
    }
    let mut cells: Vec<Pos> = floor.iter().chain(&ring).copied().collect();
    cells.sort();
    let mut room = SpecialRoom::blob(effect, cells);
    room.breach = Some(dug.breach);
    template.rooms.push(room);
    Hollow {
        pockets: dug.pockets,
        breach: dug.breach,
        walls: ring.into_iter().collect(),
    }
}

/// Whether `p` has exactly one 4-neighbour among `cells`.
fn dead_end(cells: &[Pos], p: Pos) -> bool {
    CARDINALS
        .iter()
        .filter(|d| cells.contains(&p.step(**d)))
        .count()
        == 1
}

/// Sets `p` to terrain `t`, keeping the ground under a feature (`crate::ground::keep`).
fn lay(template: &mut LevelTemplate, content: &Content, pal: Palette, (p, t): (Pos, TerrainId)) {
    let old = template.terrain[p];
    crate::ground::keep(
        content,
        (&mut template.ground, || Some(pal.floor)),
        p,
        (old, t),
    );
    template.terrain.set(p, t);
}

/// The cells of `cells` where a find or one of the dead may lie ([`LevelTemplate::free_for`]),
/// in row order.
fn free(template: &LevelTemplate, cells: &[Pos]) -> Vec<Pos> {
    let mut free: Vec<Pos> = (cells.iter().copied())
        .filter(|&p| template.free_for(Thing::Laid, p))
        .collect();
    free.sort();
    free
}

/// Cracks the walls that lead to each cave's breach (the module docs), never one of a vault's
/// (`stamped`), a secret door's, or another room's.
pub(super) fn crack(
    template: &mut LevelTemplate,
    content: &Content,
    (seed, pal): (u64, Palette),
    hollows: &Hollows,
    stamped: &Grid<bool>,
) {
    let (Some(cave), Some(cracked)) = (hollows.cave(content), content.terrain_id("cracked_wall"))
    else {
        return;
    };
    let mut rng = Rng::stream(seed, &format!("cracks/{}", template.id));
    let (w, h) = (template.terrain.width(), template.terrain.height());
    for hollow in &hollows.caves {
        let breach = hollow.breach;
        let inside = |p: Pos| hollow.walls.contains(&p) || hollow.floor().any(|q| q == p);
        // A wall of the main cave: it touches walkable ground that is not this cave's.
        let faces = |t: &LevelTemplate, p: Pos| {
            let near = |r: &SpecialRoom| {
                r.breach != Some(breach)
                    && p.x >= r.min.x - 1
                    && p.x <= r.max.x + 1
                    && p.y >= r.min.y - 1
                    && p.y <= r.max.y + 1
            };
            t.terrain.get(p) == Some(&pal.wall)
                && p.x > 0
                && p.y > 0
                && p.x < w - 1
                && p.y < h - 1
                && !stamped[p]
                && !t.secrets.contains_key(&p)
                && !t.rooms.iter().any(near)
                && (Dir::ALL.iter().map(|d| p.step(*d))).any(|q| {
                    !inside(q) && (t.terrain.get(q)).is_some_and(|&id| content.terrain(id).walkable)
                })
        };
        let steps = |p: Pos| (p.x - breach.x).abs() + (p.y - breach.y).abs();
        let mut tip = breach;
        let [least, most] = cave.cracks;
        for _ in 0..rng.range(i32::from(least), i32::from(most)) {
            let on: Vec<Pos> = (CARDINALS.iter().map(|d| tip.step(*d)))
                .filter(|&p| steps(p) > steps(tip) && faces(template, p))
                .collect();
            let Some(&next) = rng.pick(&on) else { break };
            template.terrain[next] = cracked;
            tip = next;
        }
    }
}

/// Lays the caves' finds (module docs) from the level's loot stream, for the finder `visit`
/// describes.
pub(super) fn fill_loot(
    template: &mut LevelTemplate,
    content: &Content,
    hollows: &Hollows,
    (loot, visit): (&mut Loot, &Visit),
) {
    let Some(cave) = hollows.cave(content) else {
        return;
    };
    let Loot { rng, taken } = loot;
    let level = template.item_level;
    for hollow in &hollows.caves {
        for (k, pocket) in hollow.pockets.iter().enumerate() {
            let grade = if k == 0 {
                LootGrade::Magic
            } else {
                LootGrade::Rare
            };
            let [least, most] = cave.finds;
            for _ in 0..rng.range(i32::from(least), i32::from(most)) {
                let cells = free(template, pocket);
                let Some(&at) = rng.pick(&cells) else { break };
                let cell = LootCell {
                    grade,
                    classes: Vec::new(),
                };
                let found = cell.roll(
                    content.view(visit.campaign),
                    rng,
                    level,
                    (&visit.finder, taken),
                );
                add_to_pile(template.objects.entry(at).or_default(), &found, content);
            }
        }
    }
}

/// Sets the caves' dead on their floor (module docs) at or under `danger`.
pub(super) fn fill_dead(
    template: &mut LevelTemplate,
    content: &Content,
    hollows: &mut Hollows,
    danger: u32,
) {
    let Some(dwellers) = content.room_effect(hollows.effect).dwellers.as_ref() else {
        return;
    };
    let types: Vec<(CreatureId, u32)> = (hollows.dead.iter().copied())
        .filter(|(c, w)| {
            let def = content.creature(*c);
            *w > 0 && u32::from(def.level) <= danger && !def.unique
        })
        .collect();
    if types.is_empty() {
        return;
    }
    let rng = &mut hollows.rng;
    let [least, most] = dwellers.count;
    for hollow in &hollows.caves {
        let floor: Vec<Pos> = hollow.pockets.concat();
        for _ in 0..rng.range(i32::from(least), i32::from(most)) {
            let Some(&(creature, _)) = rng.weighted(&types, |(_, w)| *w) else {
                break;
            };
            let cells = free(template, &floor);
            let Some(&pos) = rng.pick(&cells) else { break };
            template
                .creatures
                .push(super::population::spawn_of(creature, pos, Vec::new()));
        }
    }
}

/// Lays the effect's treasure in the last pocket of every chain (module docs), the finder
/// `visit` describes reaching it, none of it a unique of the drop pool among `taken`.
pub(super) fn fill_treasure(
    template: &mut LevelTemplate,
    content: &Content,
    hollows: &mut Hollows,
    (visit, taken): (&Visit, &mut BTreeSet<String>),
    (plan, stamped): (&LevelPlan, &Grid<bool>),
) {
    let Some(treasure) = content.room_effect(hollows.effect).treasure else {
        return;
    };
    let traps = super::treasury::fixture_traps(content, plan);
    for hollow in &hollows.caves {
        let Some(last) = hollow.pockets.last().filter(|_| hollow.pockets.len() > 1) else {
            continue;
        };
        let Some(room) = (template.rooms.iter())
            .find(|r| r.breach == Some(hollow.breach))
            .cloned()
        else {
            continue;
        };
        let free: Vec<Pos> = (super::treasury::floor(template, &room).into_iter())
            .filter(|p| last.contains(p))
            .collect();
        let rng = &mut hollows.rng;
        let hoard = (&traps[..], visit, &mut *taken);
        let treasure = (&room, free, treasure);
        super::treasury::lay(template, content, rng, treasure, hoard, stamped);
    }
}
