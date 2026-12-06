// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The everyday classes' probes (#2931 moved them here from core's `world/classes` tests; the
//! rules are those tests'):
//!
//! - **Investing** (`world/classes/invest.rs`): a warrior in Cēaptūn puts 1000 gold with Factor
//!   Wulfrun and leaves it a year (51 weeks); the samples are the year's growth and whether the
//!   year lost, with no quest done and with every quest done (the largest bonus), and the same
//!   for a merchant, whose Shrewd investor adds to every week (`_shrewd`).
//! - **The aristocrat's stipend** (`world/classes/stipend.rs`): an aristocrat rises from level 1
//!   to 60 a level at a time; the sample is the share of the 59 level-ups that put a find by,
//!   plain and with Landed noble.

use super::rig;
use super::{Probe, Unit};
use ascmearc_core::World;
use ascmearc_core::character::CharacterSpec;
use ascmearc_core::content::{Content, Factor};
use std::sync::Arc;

/// The cell west of Factor Wulfrun in her office, in Cēaptūn.
const BESIDE_THE_PARTNER: &str = "71,26";

/// The weeks in the year the probe leaves the stake (360 days, as the old test's year).
const WEEKS: u32 = 360 / 7;

pub(super) fn probes() -> Vec<Probe> {
    let mut probes = Vec::new();
    let cases = [
        (false, false, ""),
        (true, false, "_all_quests"),
        (false, true, "_shrewd"),
        (true, true, "_all_quests_shrewd"),
    ];
    for (all_done, shrewd, suffix) in cases {
        probes.push(Probe {
            id: format!("invest_year_growth{suffix}"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| year(c, seed, all_done, shrewd)),
        });
        probes.push(Probe {
            id: format!("invest_year_lost{suffix}"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| {
                year(c, seed, all_done, shrewd).map(|g| if g < 0.0 { 1.0 } else { 0.0 })
            }),
        });
    }
    for (landed, id) in [(false, "stipend_find"), (true, "stipend_find_landed_noble")] {
        probes.push(Probe {
            id: id.into(),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| finds(c, seed, landed)),
        });
    }
    probes
}

/// The stake in hundredths of a coin, from the `progress` dump's row (`invest 98.00 gold, ...`).
fn stake(w: &World) -> Option<u64> {
    let row = w.invest_row()?;
    let gold = row.strip_prefix("invest ")?.split(' ').next()?;
    let (whole, cents) = gold.split_once('.')?;
    Some(whole.parse::<u64>().ok()? * 100 + cents.parse::<u64>().ok()?)
}

/// A year's growth of a stake of 1000 gold (0.05: five percent), every quest of the content
/// marked done if `all_done`, a merchant's (Shrewd investor) if `shrewd`, else a warrior's;
/// `None` if the stake was never made.
fn year(content: &Arc<Content>, seed: u64, all_done: bool, shrewd: bool) -> Option<f64> {
    let character = if shrewd {
        "human,male,merchant"
    } else {
        "human,male,warrior"
    };
    let mut w = World::start_run(
        content.clone(),
        "ceaptun",
        Some(seed),
        Some(&character.parse().ok()?),
        None,
        true,
    )
    .ok()?;
    if all_done {
        w = done(w);
    }
    rig::act(
        &mut w,
        &format!("goto:{BESIDE_THE_PARTNER} wish:gold_coin:1000 ask:E:invest_1000"),
    );
    let start = stake(&w)?;
    rig::act(&mut w, &format!("skip:{}h", u64::from(WEEKS) * 7 * 24));
    Some(stake(&w)? as f64 / start as f64 - 1.0)
}

/// `w` with every quest of its content done once, through the save's JSON (the quest bonus
/// counts the partner's town's and the partner's own: the rest add nothing).
fn done(w: World) -> World {
    let content = w.content().clone();
    let mut state = serde_json::to_value(w.state()).expect("the state serializes");
    let records: serde_json::Map<String, serde_json::Value> = (content.quests().iter())
        .map(|q| {
            let record = serde_json::json!({ "stage": "done", "completed": 1 });
            (q.id.clone(), record)
        })
        .collect();
    state["quests"]["records"] = serde_json::Value::Object(records);
    let state = serde_json::from_value(state).expect("the state");
    World::from_state(content, state).expect("the edited state loads")
}

/// The finds the stipend holds (its items), from the save's JSON.
fn held(w: &World) -> usize {
    let state = serde_json::to_value(w.state()).expect("the state serializes");
    state["stipend"]["items"].as_array().map_or(0, Vec::len)
}

/// The share of an aristocrat's level-ups from 2 to 60 that put a find by, with Landed noble if
/// `landed`.
fn finds(content: &Arc<Content>, seed: u64, landed: bool) -> Option<f64> {
    let mut spec: CharacterSpec = "human,male,aristocrat".parse().ok()?;
    if landed {
        spec = with_landed_noble(content, spec)?;
    }
    let mut w = World::start_run(
        content.clone(),
        rig::LIT,
        Some(seed),
        Some(&spec),
        None,
        true,
    )
    .ok()?;
    let factor = Factor::of(content, Some(&spec));
    let (mut found, mut rises) = (0u32, 0u32);
    for level in 2..=60 {
        let more = content.experience().threshold_for(level, factor) - w.player_xp();
        let before = held(&w);
        // Each level's choices spent, so the next level may come.
        rig::act(&mut w, &format!("xp:{more} levelup:auto"));
        if w.player_level() != level {
            return None;
        }
        found += u32::from(held(&w) > before);
        rises += 1;
    }
    Some(f64::from(found) / f64::from(rises))
}

/// `spec` with Landed noble picked at creation and the other picks the first offered of
/// another tree (Landed noble's, heritage, offers nothing else that moves the stipend).
fn with_landed_noble(content: &Arc<Content>, spec: CharacterSpec) -> Option<CharacterSpec> {
    let book = content.talents();
    let heritage = book.tree_id("heritage")?;
    let draft = World::draft(content.clone(), rig::LIT, None, &spec).ok()?;
    let mut picks = vec!["landed_noble".to_string()];
    loop {
        let (left, offers) = draft.creation_offers(&picks).ok()?;
        if left == 0 {
            break;
        }
        let (id, ways) = offers
            .iter()
            .find(|(id, _)| book.get(*id).tree != heritage)?;
        picks.push(ascmearc_core::world::pick_text(
            &book.get(*id).id,
            ways[0].as_deref(),
        ));
    }
    Some(spec.with_talents(picks))
}
