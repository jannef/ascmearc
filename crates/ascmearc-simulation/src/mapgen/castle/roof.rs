//! A climbing castle's roof (`climbs`, `content/dungeon.rs`): its top floor, under the open sky.
//! The site is the one every floor stands on, but nothing covers the bailey: the outer wall is a
//! parapet, over which one sees the land, and the wall passage, the inner wall, and the bailey are
//! one open roof. The towers stand on it as turrets under their own roofs (`tower_floor`), open
//! onto the roof wherever the passage ran into them; the floor's named vaults stand in the site's
//! plot, their entrances onto the roof (cut through a turret's wall where one stands before them);
//! a lamp hangs in the turret of the way in. The roof's one staircase is that way in, back down, in
//! the tower of the floor below's way on. No rooms, roles, ruin, or locks: the population, the
//! loot, and the traps come after, as on every floor.

use super::site::{BAILEY, CastleSite, INNER, NONE, OUTER, PASSAGE};
use super::stamp_vaults;
use crate::content::{StairsDir, tower};
use crate::mapgen::stairs::Given;
use crate::mapgen::{Canvas, Needs};
use crate::rng::Rng;

pub(in crate::mapgen) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given, site, depth): (Needs, &Given, &CastleSite, u32),
) -> Option<()> {
    let turret = canvas.content.terrain_id(tower::FLOOR)?;
    let parapet = canvas.content.terrain_id("parapet")?;
    let (open, void) = (canvas.pal.floor, canvas.pal.void);
    let (entrances, _) = stamp_vaults(canvas, rng, site, needs)?;
    let free = |canvas: &Canvas, p| !canvas.is_stamped(p) && canvas.is_inner(p);
    for p in canvas.cells() {
        let laid = match site.ring[p] {
            OUTER => parapet,
            PASSAGE | INNER | BAILEY => open,
            _ => continue,
        };
        if site.tower_at[p] == NONE && free(canvas, p) {
            canvas.set(p, laid);
        }
    }
    for t in &site.towers {
        for &p in &t.walls {
            if free(canvas, p) {
                canvas.set(p, void);
            }
        }
        for &p in &t.interior {
            canvas.set(p, turret);
        }
        for &(at, _) in t.openings.iter().chain(&t.faces) {
            if free(canvas, at) {
                canvas.set(at, open);
            }
        }
    }
    // An entrance that meets a turret's wall is cut through into it, as on every floor.
    for (e, out) in entrances {
        let mut q = e.step(out);
        let mut cut = 0;
        while ![open, turret].contains(&canvas.get(q)) {
            if cut == 5 || !free(canvas, q) {
                return None;
            }
            canvas.set(q, open);
            q = q.step(out);
            cut += 1;
        }
    }
    let up = given.up[0];
    if canvas.get(up) != turret {
        return None;
    }
    canvas.place_stairs(up, StairsDir::Up);
    let tower = &site.towers[*site.walk.get(depth as usize - 1)?];
    let lamp = (tower.interior.iter()).find(|&&p| p != up)?;
    canvas.lights.insert(*lamp, canvas.pal.lamp);
    Some(())
}
