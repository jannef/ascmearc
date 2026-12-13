//! A town's outskirts (docs/design/ceaptun-chunks.md §3.3; #3300): the outdoor vaults a
//! `[[outskirts]]` row of `data/world.toml` names for a square beside a placed level (a town's
//! private houses), sited in the square as a steading sites its farm (`steading.rs`'s site: clear,
//! dry, level ground off the rim, near a road port), with the middle term measured to the middle
//! of the side that faces the town, so the houses lie towards it. Laid after the courses, before
//! anything grows. Only a clear site is used: a vault cannot shrink, and stamping on a blocked one
//! would lay its cells over a road or a stream; with none, the vault is left out of the attempt.
//! From each of its doors a track, one cell of dirt road, runs to the nearest road by the cheapest
//! way, as the steading's does. The square's record is the town's (`world/levels/surface.rs`).

use super::super::connect::cheapest_path;
use super::Setting;
use super::land::{Claim, Land};
use super::ports::Port;
use crate::content::Vault;
use crate::geom::Pos;

/// Sites and stamps each of `vaults` in the square (module docs), the town's square lying one
/// step of `toward` (each of x and y -1, 0, or 1) from it.
pub(super) fn lay(
    land: &mut Land,
    setting: &Setting,
    ports: &[Port],
    (vaults, toward): (&[&Vault], (i32, i32)),
) {
    let (w, h) = (land.width(), land.height());
    // The middle of the side (or the corner) facing the town.
    let to = Pos::new(
        (w / 2 + toward.0 * (w / 2)).min(w - 1),
        (h / 2 + toward.1 * (h / 2)).min(h - 1),
    );
    for vault in vaults {
        let size = (vault.width(), vault.height());
        let Some((at, true)) = super::steading::site(land, setting, ports, size, to) else {
            continue;
        };
        // A ring of open ground round it.
        for y in at.y - 1..=at.y + size.1 {
            for x in at.x - 1..=at.x + size.0 {
                land.claim_at_least(Pos::new(x, y), Claim::Clear);
            }
        }
        super::stamp(land, vault, at);
        for (door, out) in &vault.entrances {
            let from = Pos::new(at.x + door.x, at.y + door.y).step(*out);
            track(land, from);
        }
    }
}

/// Runs a track, one cell of dirt road, from `from` to the nearest road by the cheapest way
/// round whatever is laid for good, bridging a stream; never on the rim.
fn track(land: &mut Land, from: Pos) {
    let (w, h) = (land.width(), land.height());
    let k = land.kit;
    let road = |p: Pos| land.get(p) == Some(k.road);
    let cost = |p: Pos| {
        if land.on_edge(p) {
            return None;
        }
        if road(p) {
            return Some(1);
        }
        let t = land.get(p)?;
        if t == k.shallow_water {
            return Some(8);
        }
        if land.is_water(p) {
            return None;
        }
        match land.is_laid(p) {
            true => None,
            false => Some(3),
        }
    };
    let Some(path) = cheapest_path(w, h, &[(from, 0)], cost, road, 2) else {
        return;
    };
    for p in path {
        if land.get(p) != Some(k.road) && land.get(p) != Some(k.bridge) {
            super::road::pave(land, p, false);
        }
    }
}
