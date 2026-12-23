//! Shops in generated levels: last of all, after special rooms, with the
//! branch's `chance` (its `shops` table, else the shared one: `Canvas::shop_odds`) a rooms level
//! turns one room into a shop, at most one a level. Like special
//! rooms it draws from the level's map stream after everything else, so a level without a shop is
//! exactly the map it would be without them.
//!
//! The room is one with a single door (or doorway), not the arrival room, a vault, or a locked
//! room (a floor of rooms offers those, [`Candidate`]), with no stairs, nothing lying, no
//! special room, and no patrol in it.
//! Its kind and keeper's name are drawn uniformly; the keeper stands beside the cell inside the
//! door, so the way in stays free; a lamp hangs in the middle of the room; glass cases stand in
//! its corners, by its size; and its floor
//! is laid with stock: between the kind's least and most stacks (as many as there are free
//! cells), one a cell, first what its kind always lays out (`always`: the general store's
//! scrolls of identify), then each drawn from what it stocks by its loot `frequency` (100 for
//! what is never loot, `Shops::goods`), so a spell scroll of a low tier lies there more often
//! than one of a high tier, a stackable one in a bundle. Each is made as loot is at the item
//! level `data/rules/restock.toml` gives a level-1 player on a floor of this danger
//! (`Shops::lay_out`: its magic and an ornament, never another material), so a shop on a
//! dangerous floor lays out better goods, and a base item comes only once that item level
//! reaches its own; any other good within its band of item levels.

use super::Canvas;
use crate::content::ShopPlan;
use crate::geom::{Dir, Pos};
use crate::magic::loot::pick_weighted;
use crate::rng::Rng;

/// A room a floor of rooms offers for a shop: its interior corners (inclusive) and its one
/// door with the way out of it.
pub(super) struct Candidate {
    pub min: Pos,
    pub max: Pos,
    pub door: Pos,
    pub out: Dir,
}

impl Candidate {
    fn contains(&self, p: Pos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }

    /// Its interior, row by row.
    fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        let (min, max) = (self.min, self.max);
        (min.y..=max.y).flat_map(move |y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
    }

    /// Whether `p` lies in the room with its walls.
    fn walled(&self, p: Pos) -> bool {
        (self.min.x - 1..=self.max.x + 1).contains(&p.x)
            && (self.min.y - 1..=self.max.y + 1).contains(&p.y)
    }
}

/// Maybe makes one of `candidates` a shop (see the module docs).
pub(super) fn place(canvas: &mut Canvas, rng: &mut Rng, candidates: &[Candidate]) {
    let shops = canvas.content.shops();
    let Some(odds) = canvas.shop_odds else {
        return;
    };
    if !odds.generated() || !rng.chance(u32::from(odds.chance)) {
        return;
    }
    let fit: Vec<&Candidate> = candidates.iter().filter(|c| suits(canvas, c)).collect();
    let Some(&room) = rng.pick(&fit) else {
        return;
    };
    let kind = odds.kinds[rng.index(odds.kinds.len())];
    let keeper = rng.pick(&odds.names).cloned().unwrap_or_default();
    let front = room.door.step(room.out.opposite());
    let beside = match room.out {
        Dir::N | Dir::S => [Dir::W, Dir::E],
        _ => [Dir::N, Dir::S],
    };
    let Some(post) = (beside.iter())
        .map(|d| front.step(*d))
        .find(|p| room.contains(*p) && canvas.is_free_floor(*p))
    else {
        return;
    };
    light(canvas, room, front, post);
    stand_cases(canvas, room, front, post);
    let content = canvas.content;
    let made_at = content.restock().item_level(1, canvas.item_level, 0);
    let goods = shops.goods(content, kind, made_at);
    let mut cells: Vec<Pos> = (room.cells())
        .filter(|&p| p != front && p != post && canvas.is_free_floor(p))
        .collect();
    rng.shuffle(&mut cells);
    let (least, most) = shops.get(kind).items;
    let count = rng.range(i32::from(least), i32::from(most)) as usize;
    // What it always has first (the general store's scrolls of identify), then its goods drawn.
    let always = &shops.get(kind).always;
    for (i, &p) in cells.iter().take(count).enumerate() {
        let object = match always.get(i) {
            Some(&object) => object,
            None => match pick_weighted(rng, &goods) {
                Some(&object) => object,
                None => break,
            },
        };
        let stack = shops.lay_out(content, rng, object, made_at);
        canvas.objects.insert(p, vec![stack]);
    }
    let mut spawn = shops.keeper_spawn(kind, post);
    spawn.creature = odds.keeper;
    canvas.creatures.push(spawn);
    canvas.shops.push(ShopPlan {
        kind,
        keeper,
        min: room.min,
        max: room.max,
        post,
    });
}

/// Whether `room` may be a shop: no stairs or vault in it, nothing lying in it yet (a key left
/// there), no special room over it, and no creature starting or patrolling in it.
fn suits(canvas: &Canvas, room: &Candidate) -> bool {
    let (up, down) = (canvas.pal.stairs_up, canvas.pal.stairs_down);
    let plain = room.cells().all(|p| {
        let t = canvas.get(p);
        t != up && t != down && !canvas.is_stamped(p) && !canvas.objects.contains_key(&p)
    });
    let special = (canvas.rooms.iter()).any(|r| r.cells().into_iter().any(|p| room.walled(p)));
    let patrolled = (canvas.creatures.iter()).any(|c| c.pos.walk(&c.route).any(|p| room.walled(p)));
    plain && !special && !patrolled
}

/// A glass case in as many of the room's corners as its size calls for (`data/shops.toml`'s
/// `[places]`), where it closes no way (`place::blocking`); none beside the way in.
/// `world/people/goods.rs` fills them.
fn stand_cases(canvas: &mut Canvas, room: &Candidate, front: Pos, post: Pos) {
    let Some(case) = canvas.content.case_terrain() else {
        return;
    };
    let (min, max) = (room.min, room.max);
    let mut count = room.cells().count() / usize::from(canvas.content.shops().places.room.get());
    for p in [min, Pos::new(max.x, min.y), Pos::new(min.x, max.y), max] {
        let free = p.chebyshev(front) > 1 && p != post && canvas.is_free_floor(p);
        if count > 0 && free && super::place::blocking(&*canvas, p, |_| false).is_some() {
            canvas.set(p, case);
            count -= 1;
        }
    }
}

/// A shop is lit: a lamp hangs over the free cell nearest the middle of the room (the first in
/// row order among the nearest), never in the way in or on the keeper's post, so its goods and
/// its keeper are seen whatever the room's own torches light.
fn light(canvas: &mut Canvas, room: &Candidate, front: Pos, post: Pos) {
    let middle = Pos::new((room.min.x + room.max.x) / 2, (room.min.y + room.max.y) / 2);
    let lamp = (room.cells())
        .filter(|&p| p != front && p != post && canvas.is_free_floor(p))
        .min_by_key(|p| p.dist2(middle));
    if let Some(p) = lamp {
        canvas.lights.insert(p, canvas.pal.lamp);
    }
}
