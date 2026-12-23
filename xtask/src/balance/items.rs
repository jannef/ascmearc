// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The item probes: what loot, purses,
//! and creature gear make, over many draws of each seed's own streams. Each sample is one seed's
//! share (of its finds, purses, or arms), so the table's mean is the share over all of them.
//!
//! - `loot_magic_cursed`: magic and rare floor finds at item levels 1, 4, 8, and 12 that are
//!   cursed (`docs/dev/items.md`: rare, never none);
//! - `loot_own_material_l1`, `_l5`: floor finds that may be made of another material (gems
//!   aside) made of their own (the base material dominates);
//! - `purse_drop_gem_l1`, `_l8`: a creature's drop purse holding a gem;
//! - `loot_set_ring_l5`, `loot_set_weapon_l5`: rings and weapons found set with a gem;
//! - `gear_skeleton_bronze_arms`: a skeleton warrior's rolled arms made of bronze, its tribe's
//!   favoured material.

use super::{Probe, Unit};
use ascmearc_simulation::content::{Content, CreatureId};
use ascmearc_simulation::gear;
use ascmearc_simulation::magic::LootGrade;
use ascmearc_simulation::magic::loot::{self, Finder, Origin, Spec};
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::rng::Rng;
use ascmearc_simulation::wealth::{PurseSpec, Source, purse};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Finds, purses, or rolls one seed's sample makes.
const DRAWS: u32 = 200;

pub(super) fn probes() -> Vec<Probe> {
    let mut all = vec![percent("loot_magic_cursed", cursed)];
    for level in [1, 5] {
        all.push(percent(
            &format!("loot_own_material_l{level}"),
            move |c, s| own_material(c, s, level),
        ));
    }
    for level in [1, 8] {
        all.push(percent(&format!("purse_drop_gem_l{level}"), move |c, s| {
            purse_gem(c, s, level)
        }));
    }
    for (id, object) in [("ring", "gold_ring"), ("weapon", "long_sword")] {
        all.push(percent(&format!("loot_set_{id}_l5"), move |c, s| {
            set_with_gem(c, s, object)
        }));
    }
    all.push(percent("gear_skeleton_bronze_arms", bronze_arms));
    all
}

fn percent(id: &str, share: impl Fn(&Arc<Content>, u64) -> Option<f64> + 'static) -> Probe {
    Probe {
        id: id.into(),
        unit: Unit::Percent,
        sample: Box::new(share),
    }
}

/// The share of `items` that are `wanted`, `None` when there are none.
fn share<T>(items: &[T], wanted: impl Fn(&T) -> bool) -> Option<f64> {
    let hits = items.iter().filter(|i| wanted(i)).count();
    (!items.is_empty()).then(|| hits as f64 / items.len() as f64)
}

/// `DRAWS` floor finds at item level `level` (cycling through `levels` when given), at least of
/// `grade`, from seed `seed`'s stream `label`, with no luck and no unique of the drop pool.
fn finds(content: &Content, seed: u64, label: &str, levels: &[u8], grade: LootGrade) -> Vec<Stack> {
    let mut rng = Rng::stream(seed, label);
    let pool: BTreeSet<String> = (content.uniques().filter(|u| u.pool))
        .map(|u| u.id.clone())
        .collect();
    (0..DRAWS as usize)
        .filter_map(|i| {
            let spec = Spec::new(Origin::Floor, levels[i % levels.len()]).grade(grade);
            loot::find(
                content.view(""),
                &spec,
                &Finder::NONE,
                &mut pool.clone(),
                &mut rng,
            )
        })
        .collect()
}

/// Whether `stack` rolled a cursed affix, read off its save form (the curse is ground truth the
/// rules read; the probe reads the stack as a save would).
fn is_cursed(content: &Content, stack: &Stack) -> bool {
    let json = serde_json::to_value(stack).unwrap_or_default();
    let affixes = json["rare"]["magic"]["affixes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    affixes.iter().any(|a| {
        (a["id"].as_str())
            .and_then(|id| content.affixes().get(id))
            .is_some_and(|def| def.cursed)
    })
}

fn cursed(content: &Arc<Content>, seed: u64) -> Option<f64> {
    let found = finds(
        content,
        seed,
        "balance/curses",
        &[1, 4, 8, 12],
        LootGrade::Magic,
    );
    share(&found, |s| is_cursed(content, s))
}

fn own_material(content: &Arc<Content>, seed: u64, level: u8) -> Option<f64> {
    let label = format!("balance/materials/{level}");
    let found: Vec<Stack> = finds(content, seed, &label, &[level], LootGrade::Any)
        .into_iter()
        .filter(|s| content.object(s.object).made_of(0).len() > 1 && s.gem(content).is_none())
        .collect();
    share(&found, |s| {
        s.parts(content)[0].material == content.object(s.object).material()
    })
}

fn purse_gem(content: &Arc<Content>, seed: u64, level: u8) -> Option<f64> {
    let spec = PurseSpec::of(content, Source::Drop, level, None);
    let mut rng = Rng::stream(seed, &format!("balance/purses/{level}"));
    let purses: Vec<Vec<Stack>> = (0..DRAWS)
        .map(|_| purse(content, &spec, &Finder::NONE, rng.fork()))
        .collect();
    share(&purses, |p| p.iter().any(|s| s.gem(content).is_some()))
}

/// Among `DRAWS` × 5 finds at item level 5, those of `object`'s class: the share set with a gem.
fn set_with_gem(content: &Arc<Content>, seed: u64, object: &str) -> Option<f64> {
    let class = content.object(content.object_id(object)?).class;
    let found: Vec<Stack> = (0..5)
        .flat_map(|i| {
            finds(
                content,
                seed,
                &format!("balance/ornaments/{i}"),
                &[5],
                LootGrade::Any,
            )
        })
        .filter(|s| content.object(s.object).class == class)
        .collect();
    share(&found, |s| {
        s.gem(content).is_none() && s.parts(content).iter().any(|p| p.gem.is_some())
    })
}

/// `DRAWS` / 10 skeleton warriors' gear at item level 3: the share of their arms (what has an
/// attack) made of bronze.
fn bronze_arms(content: &Arc<Content>, seed: u64) -> Option<f64> {
    let skeleton: CreatureId = content.creature_id("skeleton_warrior")?;
    let bronze = content.material_id("bronze")?;
    let mut rng = Rng::gear(seed, "balance/skeleton");
    let made: Vec<Stack> = (0..DRAWS / 10)
        .flat_map(|_| gear::roll(content, &mut rng, skeleton, 3).items)
        .filter(|s| content.object(s.object).attack.is_some())
        .collect();
    share(&made, |s| s.parts(content)[0].material == bronze)
}
