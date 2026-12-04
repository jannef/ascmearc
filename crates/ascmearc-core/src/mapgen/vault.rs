//! Stamping [vaults](crate::content::Vault) into generated levels.

use super::Canvas;
use crate::content::{CreatureSpawn, Turn, Vault, VaultMonsters};
use crate::geom::{Dir, Pos};
use crate::rng::Rng;
use std::borrow::Cow;

/// The vaults that may be stamped on the level ([`Vault::stamps_on`]) in a random order, but
/// those a branch level names ([`Vault::pinned`]): they are stamped only where named.
pub(super) fn shuffled<'c>(canvas: &Canvas<'c>, rng: &mut Rng) -> Vec<&'c Vault> {
    let mut vaults: Vec<&Vault> = (canvas.vaults.iter())
        .copied()
        .filter(|v| !v.pinned)
        .collect();
    rng.shuffle(&mut vaults);
    vaults
}

/// `vault` lying the way a random stamp finds it: any of the eight, drawn from `rng`. One that may
/// not turn ([`Vault::may_turn`]: a pinned vault, or `turns = false`) lies as its file draws it,
/// with no draw. Generators measure and stamp what this returns, so its size is the turned size.
pub(super) fn turned<'v>(vault: &'v Vault, rng: &mut Rng) -> Cow<'v, Vault> {
    if !vault.may_turn() {
        return Cow::Borrowed(vault);
    }
    match Turn::ALL[rng.index(Turn::ALL.len())] {
        Turn::NONE => Cow::Borrowed(vault),
        turn => Cow::Owned(vault.turned(turn)),
    }
}

/// The vaults `names` (a branch level's `vaults`, checked at load), in that order.
pub(super) fn named<'c>(canvas: &Canvas<'c>, names: &[String]) -> Vec<&'c Vault> {
    let vaults = canvas.content.vaults();
    (names.iter())
        .filter_map(|n| vaults.iter().find(|v| v.id() == n))
        .collect()
}

/// Every top-left corner where `vault` [`fits`], in row order.
pub(super) fn spots(canvas: &Canvas, vault: &Vault) -> Vec<Pos> {
    let (max_x, max_y) = (
        canvas.width() - 2 - vault.width(),
        canvas.height() - 2 - vault.height(),
    );
    (2..=max_y)
        .flat_map(|y| (2..=max_x).map(move |x| Pos::new(x, y)))
        .filter(|at| fits(canvas, vault, *at))
        .collect()
}

/// Whether `vault` with its top-left corner at `at` lies on untouched rock, with a ring of rock
/// around it, and away from the map's outer edge (so every entrance opens onto diggable rock).
pub(super) fn fits(canvas: &Canvas, vault: &Vault, at: Pos) -> bool {
    (at.y - 1..=at.y + vault.height()).all(|y| {
        (at.x - 1..=at.x + vault.width()).all(|x| {
            let p = Pos::new(x, y);
            canvas.is_inner(p) && canvas.get(p) == canvas.pal.void && !canvas.is_stamped(p)
        })
    })
}

/// Copies `vault` with its top-left corner at `at` (terrain, placed lights, altars, the flow of running
/// water, objects, traps, loot and monster pools to roll, locks on doors and chests, secret doors,
/// chests, named places with their notes, seal gates and stones of the run, and creatures with
/// their patrols) and
/// marks its cells stamped. Returns its entrances in level coordinates, each with the direction
/// leading out.
pub(super) fn stamp(canvas: &mut Canvas, vault: &Vault, at: Pos) -> Vec<(Pos, Dir)> {
    let offset = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    let template = &vault.template;
    for (p, t) in template.terrain.iter() {
        canvas.set(offset(p), *t);
        canvas.stamped.set(offset(p), true);
        // Its features and doors stand on the ground it names, else on its own floor.
        let named = (template.ground.get(&p).copied()).or(template.floor);
        let ground = (&mut canvas.ground, Some(canvas.pal.floor));
        crate::ground::stamp(canvas.content, ground, offset(p), *t, named);
    }
    for (p, light) in &template.lights {
        canvas.lights.insert(offset(*p), *light);
    }
    for (p, altar) in &template.altars {
        canvas.altars.insert(offset(*p), *altar);
    }
    for (p, flow) in &template.flow {
        canvas.flow.insert(offset(*p), *flow);
    }
    for (p, pile) in &template.objects {
        canvas.objects.insert(offset(*p), pile.clone());
    }
    for (p, trap) in &template.traps {
        canvas.traps.insert(offset(*p), *trap);
    }
    for (p, pool) in &template.loot {
        canvas.loot.push((offset(*p), pool.clone()));
    }
    for group in &template.monsters {
        canvas.monsters.push(VaultMonsters {
            cells: group.cells.iter().map(|p| offset(*p)).collect(),
            ..group.clone()
        });
    }
    for (p, lock) in &template.locks {
        canvas.locks.insert(offset(*p), lock.clone());
    }
    for (p, secret) in &template.secrets {
        canvas.secrets.insert(offset(*p), *secret);
    }
    for (p, chest) in &template.chests {
        canvas.chests.insert(offset(*p), chest.clone());
    }
    for (p, place) in &template.places {
        canvas.places.insert(offset(*p), place.clone());
    }
    // Its seals of the run (`content/seal_run.rs`).
    for (p, gate) in &template.seals.gates {
        canvas.seals.gates.insert(offset(*p), gate.clone());
    }
    for (p, stone) in &template.seals.stones {
        canvas.seals.stones.insert(offset(*p), stone.clone());
    }
    // A lair's way down lies hidden as floor until its boss dies (`world/levels/layer_boss.rs`).
    if let Some((p, stairs)) = vault.down {
        canvas.set(offset(p), canvas.pal.floor);
        canvas.lair = Some((offset(p), stairs));
    }
    for spawn in &template.creatures {
        canvas.creatures.push(CreatureSpawn {
            pos: offset(spawn.pos),
            ..spawn.clone()
        });
    }
    if vault.pinned {
        (canvas.named_doors).extend(vault.entrances.iter().map(|(p, _)| offset(*p)));
    }
    vault
        .entrances
        .iter()
        .map(|(p, out)| (offset(*p), *out))
        .collect()
}
