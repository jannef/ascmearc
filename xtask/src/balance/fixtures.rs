// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The fixture probes (`world/fixtures`): what a level-1 human warrior meets at the dungeon's
//! fixtures, each its own small lit level, the warrior one step from the fixture.
//!
//! - A collapsed floor: one step onto its cracks; the sample is whether it gave way (the player
//!   is on the level below).
//! - An unstable room: one step into it; whether the player was warped elsewhere.
//! - A closed wooden door: one kick; whether it broke.
//! - An old altar: one prayer, its whole minute; whether the altar was spent (a prayer that
//!   blew it apart, or one cut short, does not count).

use super::rig;
use super::{Probe, Unit};
use ascmearc_core::Pos;
use ascmearc_core::content::Content;
use ascmearc_core::content::ContentFiles;
use std::sync::Arc;

/// The fixture levels, each the player starts on with a scenario of the same id: its map (the player at `@`), and the
/// lines after it (its rooms and legend).
const LEVELS: &[(&str, &str, &str)] = &[
    (
        COLLAPSE,
        "##########\n#@::::::>#\n##########\n",
        "[[room]]\neffect = \"collapsed\"\narea = [2, 0, 7, 2]\n[legend]\n\
         \":\" = \"cracked_floor\"\n\">\" = { terrain = \"stairs_down\", to = \"balance_cellar\" }\n",
    ),
    (
        "balance_cellar",
        "#######\n#<....#\n#######\n",
        "[legend]\n\"<\" = { terrain = \"stairs_up\", to = \"balance_collapse\" }\n",
    ),
    (
        UNSTABLE,
        "##########\n#@.......#\n##########\n",
        "[[room]]\neffect = \"unstable\"\narea = [2, 0, 9, 2]\n[legend]\n",
    ),
    (
        DOOR,
        "######\n#@+..#\n######\n",
        "[legend]\n\"+\" = \"door_closed\"\n",
    ),
    (
        ALTAR,
        "#######\n#.....#\n#..A..#\n#.@...#\n#######\n",
        "[[room]]\neffect = \"altar\"\narea = [0, 0, 6, 4]\nside = \"neutral\"\n[legend]\n\
         \"A\" = \"altar\"\n",
    ),
];

const COLLAPSE: &str = "balance_collapse";
const UNSTABLE: &str = "balance_unstable";
const DOOR: &str = "balance_door";
const ALTAR: &str = "balance_altar";

/// The warrior every probe here plays.
const WARRIOR: &str = "human,male,warrior";

/// Adds the fixture levels and their scenarios to `files`.
pub(super) fn insert(files: &mut ContentFiles) {
    for (id, map, rest) in LEVELS {
        files.insert(
            &format!("levels/{id}.toml"),
            &format!(
                "name = \"{id}\"\nambient = [120, 120, 120, 0]\nmap = '''\n{map}'''\n{rest}\
                 \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n"
            ),
        );
        // A level the player starts on has a scenario (the cellar is only fallen to).
        if !map.contains('@') {
            continue;
        }
        files.insert(
            &format!("scenarios/{id}.toml"),
            &format!("name = \"{id}\"\nstart_level = \"{id}\"\nseed = 1\n"),
        );
    }
}

pub(super) fn probes() -> Vec<Probe> {
    vec![
        Probe {
            id: "fixture_collapse_step_warrior1".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| Some(share(collapse_step(c, seed)))),
        },
        Probe {
            id: "fixture_unstable_step_warrior1".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| Some(share(unstable_step(c, seed)))),
        },
        Probe {
            id: "fixture_door_kick_warrior1".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| Some(share(door_kick(c, seed)))),
        },
        Probe {
            id: "fixture_altar_spent_warrior1".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| altar_spent(c, seed).map(share)),
        },
    ]
}

fn share(yes: bool) -> f64 {
    if yes { 1.0 } else { 0.0 }
}

/// Whether a step onto the cracks gave way.
fn collapse_step(content: &Arc<Content>, seed: u64) -> bool {
    let mut w = rig::start(content, COLLAPSE, seed, WARRIOR);
    rig::act(&mut w, "move:E");
    w.ground_truth().0.id() != COLLAPSE
}

/// Whether a step into the unstable room warped the player elsewhere.
fn unstable_step(content: &Arc<Content>, seed: u64) -> bool {
    let mut w = rig::start(content, UNSTABLE, seed, WARRIOR);
    rig::act(&mut w, "move:E");
    w.player_pos() != Pos::new(2, 1)
}

/// Whether a kick broke the door.
fn door_kick(content: &Arc<Content>, seed: u64) -> bool {
    let mut w = rig::start(content, DOOR, seed, WARRIOR);
    rig::act(&mut w, "kick:E");
    terrain(&w, Pos::new(2, 1)) != "door_closed"
}

/// Whether the prayer spent the altar: `None` when it did not end with the altar or its spent
/// terrain standing (blown apart) or the player alive.
fn altar_spent(content: &Arc<Content>, seed: u64) -> Option<bool> {
    let mut w = rig::start(content, ALTAR, seed, WARRIOR);
    rig::act(&mut w, "pray");
    if w.death().is_some() {
        return None;
    }
    match terrain(&w, Pos::new(3, 2)).as_str() {
        "spent_altar" => Some(true),
        "altar" => Some(false),
        _ => None,
    }
}

/// The id of the terrain at `p` on the player's level.
fn terrain(w: &ascmearc_core::World, p: Pos) -> String {
    let level = w.ground_truth().0;
    let t = level.terrain_at(p).expect("a cell of the level");
    w.content().terrain(t).id.clone()
}
