//! Terrain: the local and overworld terrain tables and how loud footsteps are on each.

use super::util::{Term, anchored, at_normal_pace, capital, glyph, yes};
use ascmearc_core::content::{ActionKind, BASE_TURN, Content, LevelKind, TerrainDef, price};
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("terrain-local.md", local_terrain),
    ("terrain-overworld.md", overworld_terrain),
    ("webs.md", webs),
    ("footsteps.md", footsteps),
];

/// The ids of the terrain the overworld map is drawn with (it has its own table).
fn overworld_ids(content: &Content) -> BTreeSet<String> {
    content
        .levels()
        .filter(|l| l.kind == LevelKind::Overworld)
        .flat_map(|l| l.terrain.cells().iter())
        .map(|t| content.terrain(*t).id.clone())
        .collect()
}

fn is_overworld_terrain(t: &TerrainDef, ids: &BTreeSet<String>) -> bool {
    t.travel_minutes.is_some() || t.landscape.is_some() || ids.contains(&t.id)
}

pub(super) fn local_terrain(content: &Content) -> String {
    let ids = overworld_ids(content);
    let step = content.action_costs().cost(ActionKind::Step);
    let mut out = String::from(
        "| Terrain | Glyph | Walk on it | Blocks sight | Step takes | Footsteps | Height (cells) \
         | Notes |\n|---|:---:|:---:|:---:|---:|:---:|:---:|---|\n",
    );
    for t in content
        .terrain_defs()
        .iter()
        .filter(|t| !is_overworld_terrain(t, &ids))
    {
        let step_time = if t.walkable || t.swim {
            at_normal_pace(t.step_price(step, LevelKind::Dungeon))
        } else if t.is_closed_door() {
            let open = content.action_costs().cost(ActionKind::OpenDoor);
            format!("{} (opens it)", at_normal_pace(price(open, BASE_TURN)))
        } else {
            "-".into()
        };
        let mut notes = Vec::new();
        if t.is_closed_door() {
            notes.push("door: walking into it opens it".to_string());
        }
        if t.swim {
            notes
                .push("you swim it, after being asked; only creatures that swim go in".to_string());
        }
        if let Some(sturdiness) = t.kicked_in {
            notes.push(format!(
                "kicked in, it breaks and is gone to the ground it stood on, leaving its \
                 [pieces](doors.md#a-broken-door) (sturdiness {sturdiness})"
            ));
        }
        if t.is_open_door() {
            notes.push("door: can be closed".to_string());
        }
        match t.stairs {
            Some(ascmearc_core::content::StairsDir::Down) => notes.push("stairs down".into()),
            Some(ascmearc_core::content::StairsDir::Up) => notes.push("stairs up".into()),
            None => {}
        }
        match (t.light, t.transparent) {
            (Some(_), true) => notes.push("gives light".into()),
            (Some(_), false) => notes.push("set in a wall: lights the open cells beside it".into()),
            (None, _) => {}
        }
        if t.breaks.is_some() {
            notes.push("can be dug through or blasted open".into());
        }
        if t.roofed {
            notes.push("roofed: no sun or sky light".into());
        }
        if t.plants {
            notes.push("things grow on it ([Bramble](spell-rules.md))".into());
        }
        if let Some(f) = t.freeze {
            notes.push(format!("freezes below {} °C", f.below));
        }
        if t.ice.is_some() {
            notes.push("ice on water: holds by its thickness".into());
        }
        if let Some(rules) = content.webs()
            && content.terrain_id(&t.id) == Some(rules.web)
        {
            notes.push("may catch who walks in ([Webs](#webs))".into());
        }
        if t.burn.is_some() {
            notes.push("burns ([Fire](fire.md))".into());
        } else if (content.terrain_defs().iter()).any(|d| {
            d.burn
                .is_some_and(|b| content.terrain(b.burning).id == t.id)
        }) {
            notes.push("on fire: burns who is in it ([Fire](fire.md))".into());
        }
        match t.muffle {
            // Seen through but set in a wall: it stops sound as the wall does.
            None if t.transparent => notes.push("blocks sound".into()),
            None => {}
            Some(0) if t.walkable || t.transparent => {}
            Some(0) => notes.push("lets sound through".into()),
            Some(m) => notes.push(format!("muffles sound by {m}")),
        }
        let footsteps = if t.walkable || t.swim {
            footsteps_text(t.step_noise)
        } else {
            "-".into()
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            anchored(Term::Terrain, &t.id, &capital(&t.name)),
            glyph(t.glyph),
            yes(t.walkable || t.is_closed_door()),
            yes(!t.transparent),
            step_time,
            footsteps,
            t.height,
            notes.join("; ")
        );
    }
    out
}

/// The webs' numbers (`data/rules/webs.toml`): the catch. Their fire is on the fire page's
/// table (`fire.rs`).
pub(super) fn webs(content: &Content) -> String {
    let Some(rules) = content.webs() else {
        return "Webs do nothing in this content.\n".into();
    };
    let status = content.status(rules.status);
    let mut sizes: Vec<String> = (content.sizes().iter().enumerate())
        .filter(|&(i, _)| rules.size_bonus(i) != 0)
        .map(|(i, s)| format!("{} {:+}", s.name, rules.size_bonus(i)))
        .collect();
    if sizes.is_empty() {
        sizes.push("none".into());
    }
    let mut home: Vec<String> = (content.creature_defs().iter())
        .filter(|c| rules.at_home.iter().any(|t| c.tags.contains(t)))
        .map(|c| c.name.clone())
        .collect();
    home.sort();
    let rows = [
        (
            "The catch check",
            format!(
                "2d12 + the better of Strength and Dexterity + Escape artist, against {}",
                rules.difficulty
            ),
        ),
        ("What size adds to it", sizes.join(", ")),
        (
            "Caught",
            format!("{} {} degrees", status.name, rules.severity),
        ),
        ("Never caught", capital(&home.join(", "))),
    ];
    let mut out = String::from("| Rule | Value |\n|---|---|\n");
    for (rule, value) in rows {
        let _ = writeln!(out, "| {rule} | {value} |");
    }
    out
}

/// How loud steps onto terrain are, in words.
fn footsteps_word(step_noise: u16) -> &'static str {
    match step_noise {
        0..=90 => "quiet",
        91..=109 => "normal",
        110..=199 => "loud",
        _ => "very loud",
    }
}

/// How loud steps onto terrain are, in words and exactly (`step_noise`: percent of the walker's
/// footsteps): `loud, 150%`.
fn footsteps_text(step_noise: u16) -> String {
    format!("{}, {step_noise}%", footsteps_word(step_noise))
}

/// Walkable dungeon and outdoor terrain on which steps are louder or quieter than normal, by how
/// loud, loudest first; the overworld is silent.
pub(super) fn footsteps(content: &Content) -> String {
    let ids = overworld_ids(content);
    let walked: Vec<&TerrainDef> = (content.terrain_defs().iter())
        .filter(|t| t.walkable && !is_overworld_terrain(t, &ids) && t.step_noise != 100)
        .collect();
    let mut levels: Vec<u16> = walked.iter().map(|t| t.step_noise).collect();
    levels.sort_unstable_by(|a, b| b.cmp(a));
    levels.dedup();
    let mut out = String::from("| Footsteps | Terrain |\n|---|---|\n");
    for level in levels {
        let names: Vec<String> = (walked.iter())
            .filter(|t| t.step_noise == level)
            .map(|t| t.name.clone())
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} |",
            capital(&footsteps_text(level)),
            capital(&names.join(", "))
        );
    }
    out
}

pub(super) fn overworld_terrain(content: &Content) -> String {
    let ids = overworld_ids(content);
    let step = content.action_costs().cost(ActionKind::Step);
    let mut out = String::from(
        "| Terrain | Glyph | Travel per step | Blocks sight | Local area (`>`) |\n\
         |---|:---:|---:|:---:|:---:|\n",
    );
    for t in content
        .terrain_defs()
        .iter()
        .filter(|t| is_overworld_terrain(t, &ids))
    {
        let travel = match t.travel_minutes {
            Some(_) => at_normal_pace(t.step_price(step, LevelKind::Overworld)),
            None => "impassable".to_string(),
        };
        let local = if t.stairs.is_some() {
            "location: `>` enters it"
        } else {
            yes(t.local.is_some())
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            capital(&t.name),
            glyph(t.glyph),
            travel,
            yes(!t.transparent),
            local
        );
    }
    out
}
