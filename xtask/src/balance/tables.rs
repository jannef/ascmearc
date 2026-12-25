// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The table probes (core's tests of its tables and rolls check each rule on rigged draws): what
//! the danger draw, creature gear, the weather, the temperature, a new character, a kit, and the
//! game's sounds come to over many seeds, through core's public API.

use super::{Probe, Unit};
use ascmearc_simulation::World;
use ascmearc_simulation::burden::Burden;
use ascmearc_simulation::character::CharacterSpec;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::content::danger::{self, Candidate};
use ascmearc_simulation::magic::Rarity;
use ascmearc_simulation::rng::Rng;
use ascmearc_simulation::stats::Stat;
use ascmearc_simulation::time::{DAY, GameTime};
use ascmearc_simulation::weather::{self, BLOCK, SHIFT, Weather};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The draws each seed makes where a sample is a share.
const DRAWS: u32 = 100;

/// A probe of a share: each seed's sample is the share of `draws` it makes that say yes.
fn share(id: &str, draws: impl Fn(&Arc<Content>, u64) -> Option<Vec<bool>> + 'static) -> Probe {
    Probe {
        id: id.into(),
        unit: Unit::Percent,
        sample: Box::new(move |c, seed| {
            let seen = draws(c, seed)?;
            let yes = seen.iter().filter(|&&s| s).count();
            (!seen.is_empty()).then(|| yes as f64 / seen.len() as f64)
        }),
    }
}

/// A probe of one yes or no a seed.
fn each(id: &str, sample: impl Fn(&Arc<Content>, u64) -> Option<bool> + 'static) -> Probe {
    Probe {
        id: id.into(),
        unit: Unit::Percent,
        sample: Box::new(move |c, seed| sample(c, seed).map(|s| if s { 1.0 } else { 0.0 })),
    }
}

/// The barrow's (`cealdhlaw`) own folk, its generic list, and its odds, as its floors draw.
fn barrow(c: &Content) -> (Vec<Candidate>, Vec<Candidate>, danger::Odds) {
    let s = (c.dungeon("cealdhlaw").and_then(|d| d.spawning.as_ref())).expect("cealdhlaw");
    let once = BTreeSet::new();
    (
        c.candidates(&s.population, &once),
        c.candidates(&s.generic, &once),
        s.odds,
    )
}

/// [`DRAWS`] draws of the barrow at danger 5, from seed `seed`, each told by `what`.
fn barrow_draws(
    c: &Content,
    seed: u64,
    what: impl Fn(&Content, &[Candidate], ascmearc_simulation::content::CreatureId) -> bool,
) -> Option<Vec<bool>> {
    let (own, generic, odds) = barrow(c);
    let mut rng = Rng::stream(seed, "danger");
    (0..DRAWS)
        .map(|_| danger::draw(&mut rng, &own, &generic, 5, &odds).map(|t| what(c, &own, t)))
        .collect()
}

/// A start of `character` with `seed` on the default date (11 Darkening 1444).
fn start(c: &Content, character: &str, seed: u64) -> Option<ascmearc_simulation::character::Start> {
    let spec: CharacterSpec = character.parse().ok()?;
    let today = GameTime::from_calendar(1444, 11, 11, 8, 0)?;
    spec.start(c, seed, today).ok()
}

/// How burdened the character of `seed` starts on the shipped world's scenario, with their kit,
/// their story's things, and the scenario's own: the races and classes in turn, a pair a seed;
/// `None` for a pair the rules refuse.
fn burden(c: &Arc<Content>, seed: u64) -> Option<Burden> {
    let (races, classes) = (c.races().offered().collect::<Vec<_>>(), c.classes());
    let n = usize::try_from(seed).ok()?;
    let race = &races[n / classes.len() % races.len()];
    let pair = format!("{},{}", race.id, classes[n % classes.len()].id);
    let spec: CharacterSpec = pair.parse().ok()?;
    let w = World::start_run(c.clone(), "world", Some(seed), Some(&spec), None, true).ok()?;
    Some(w.perception().own_load().burden())
}

/// The weather of block `k` (at its middle, past any shift of its start) in the run of `seed`.
fn block_weather(c: &Content, seed: u64, k: u64) -> Weather {
    let t = GameTime::from_seconds(k * BLOCK + SHIFT);
    weather::weather_at(seed, t, c.climate(), None)
}

/// A year's blocks, from seed `seed`, each told by `what`.
fn year(c: &Content, seed: u64, what: Weather) -> Option<Vec<bool>> {
    Some(
        (0..360 * 8)
            .map(|k| block_weather(c, seed, k) == what)
            .collect(),
    )
}

/// The day's mean temperature over month `month` (1 to 12) of seed `seed`'s weather, in tenths.
fn month_mean(c: &Content, seed: u64, month: u32) -> Option<i64> {
    let first = GameTime::from_calendar(1444, month, 1, 0, 0)?;
    let tenths: Vec<i64> = (0..30 * 24)
        .map(|h| {
            let t = GameTime::from_seconds(first.seconds() + h * DAY / 24);
            i64::from(
                ascmearc_simulation::temperature::outdoors(seed, t, c.climate(), None).tenths(),
            )
        })
        .collect();
    Some(tenths.iter().sum::<i64>() / tenths.len() as i64)
}

/// Whether a race's optional skill `skill` came to a `character` of seed `seed`: trained in it
/// (no class or race of theirs grants it otherwise).
fn trained(c: &Content, character: &str, skill: &str, seed: u64) -> Option<bool> {
    let id = c.skill_id(skill)?;
    Some(start(c, character, seed)?.skills.value(id).is_some())
}

pub(super) fn probes() -> Vec<Probe> {
    vec![
        share("danger_stray_barrow", |c, seed| {
            barrow_draws(c, seed, |_, own, t| {
                !own.iter().any(|o| danger::member(*o, 5) == t)
            })
        }),
        share("danger_out_of_depth_barrow", |c, seed| {
            barrow_draws(c, seed, |c, _, t| c.creature(t).level > 5)
        }),
        share("danger_dread_barrow", |c, seed| {
            barrow_draws(c, seed, |c, _, t| c.creature(t).dread)
        }),
        share("gear_racial_weapon_orc_warrior", |c, seed| {
            gear(c, seed, "orc_warrior", &[])
        }),
        share("gear_arrows_orc_archer", |c, seed| {
            gear(c, seed, "orc_archer", &["arrow"])
        }),
        share("gear_crossbow_and_bolts_duergar_crossbowman", |c, seed| {
            gear(c, seed, "duergar_crossbowman", &["crossbow", "bolt"])
        }),
        share("weather_clear_year", |c, seed| {
            year(c, seed, Weather::Clear)
        }),
        share("weather_heavy_rain_year", |c, seed| {
            year(c, seed, Weather::HeavyRain)
        }),
        share("weather_changes_per_block", |c, seed| {
            let w: Vec<Weather> = (0..360 * 8).map(|k| block_weather(c, seed, k)).collect();
            Some(w.windows(2).map(|p| p[0] != p[1]).collect())
        }),
        share("weather_jumps_per_change", |c, seed| {
            let w: Vec<Weather> = (0..360 * 8).map(|k| block_weather(c, seed, k)).collect();
            let index = |w: Weather| Weather::ALL.iter().position(|&a| a == w).unwrap_or(0);
            Some(
                (w.windows(2).filter(|p| p[0] != p[1]))
                    .map(|p| index(p[0]).abs_diff(index(p[1])) > 1)
                    .collect(),
            )
        }),
        each("temperature_frostmere_below_freezing", |c, seed| {
            month_mean(c, seed, 1).map(|t| t < 0)
        }),
        each("temperature_emberheat_above_18", |c, seed| {
            month_mean(c, seed, 7).map(|t| t > 180)
        }),
        each("character_dwarf_jewelcraft", |c, seed| {
            trained(c, "dwarf,warrior", "jewelcraft", seed)
        }),
        each("character_merchant_bluff", |c, seed| {
            trained(c, "elf,merchant", "bluff", seed)
        }),
        each("character_half_elf_bluff", |c, seed| {
            trained(c, "half_elf,warrior", "bluff", seed)
        }),
        each("character_weak_stat", |c, seed| {
            let s = start(c, &random_character(c, seed), seed)?;
            Some(Stat::ALL.iter().any(|&stat| s.stats.score(stat) <= 8))
        }),
        each("character_strong_stat", |c, seed| {
            let s = start(c, &random_character(c, seed), seed)?;
            Some(Stat::ALL.iter().any(|&stat| s.stats.score(stat) >= 16))
        }),
        each("kit_aristocrat_rapier_magic", |c, seed| {
            let kit = start(c, "human,aristocrat", seed)?.kit;
            let rapier = c.object_id("rapier")?;
            let stack = kit.items.iter().find(|s| s.object == rapier)?;
            Some(stack.rarity() > Rarity::Normal)
        }),
        each("kit_starts_burdened", |c, seed| {
            Some(burden(c, seed)? == Burden::Burdened)
        }),
        each("kit_starts_strained", |c, seed| {
            Some(burden(c, seed)? >= Burden::Strained)
        }),
        share("sound_noise_held_at_every_rate", super::sound::held),
    ]
}

/// A race and class drawn for seed `seed` from all the content offers.
fn random_character(c: &Content, seed: u64) -> String {
    let mut rng = Rng::stream(seed, "balance/character");
    let races: Vec<_> = c.races().offered().collect();
    let race = &races[rng.index(races.len())].id;
    let class = &c.classes()[rng.index(c.classes().len())].id;
    format!("{race},{class}")
}

/// Over [`DRAWS`] gear rolls of creature `id` at item level 10 from seed `seed`: whether each
/// holds its racial weapon (no `with`), or every object of `with`.
fn gear(c: &Content, seed: u64, id: &str, with: &[&str]) -> Option<Vec<bool>> {
    let creature = c.creature_id(id)?;
    let weapon = c.creature(creature).gear.racial_weapon;
    let mut rng = Rng::stream(seed, "balance/gear");
    Some(
        (0..DRAWS)
            .map(|_| {
                let pack = ascmearc_simulation::gear::roll(c, &mut rng, creature, 10);
                let has = |o| pack.items.iter().any(|s| s.object == o);
                match with {
                    [] => weapon.is_some_and(has),
                    ids => ids.iter().all(|id| c.object_id(id).is_some_and(has)),
                }
            })
            .collect(),
    )
}
