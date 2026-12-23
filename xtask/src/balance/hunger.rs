// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The hunger probes: a level-1 warrior, as rolled (height and
//! build vary by seed), a master of Swim carrying only their weapon, plays the reference mix on a lit track of its own until a mark: per 20
//! actions, 5 blows at a training dummy, 12 steps and a stroke in deep water round the track,
//! and 2 waits. The sample is the actions taken (a stroke that makes no headway is one more).
//!
//! - From the start of a run to Hungry, a human and a halfling.
//! - The actions a loaf of bread's nutrition feeds a human: from the start until that much has
//!   burned.

use super::rig;
use super::{Probe, Unit};
use ascmearc_simulation::content::{Content, ContentFiles};
use ascmearc_simulation::equipment;
use ascmearc_simulation::hunger::Hunger;
use ascmearc_simulation::inventory::Inventory;
use ascmearc_simulation::skills::Trained;
use ascmearc_simulation::world::World;
use ascmearc_simulation::{Action, Dir, Pos};
use std::sync::Arc;

const TRACK: &str = "balance_track";

/// Where the warrior stands to strike the dummy, west of them.
const POST: Pos = Pos::new(2, 1);

/// The most actions a run takes before it does not count.
const MOST: u32 = 30_000;

/// The track: the dummy west of the post, a row east of it, and a row back with deep water at
/// its east end, so a lap is 6 steps east, one south-west into the water, a stroke west out of
/// it, 4 steps west, and one north to the post: 12 steps and a stroke.
pub(super) fn insert(files: &mut ContentFiles) {
    files.insert(
        "data/creatures/balance_dummy.toml",
        "[[creature]]\nid = \"balance_dummy\"\nname = \"training dummy\"\nglyph = \"D\"\n\
         fg = \"#806040\"\nweight = 30000\nfaction = \"peaceful\"\nbase_hp = 1000\n\
         training = { percent = 50, melee = 20, ranged = 40, breaks = 25 }\n",
    );
    files.insert(
        &format!("levels/{TRACK}.toml"),
        &format!(
            "name = \"{TRACK}\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             ##########\n#D@......#\n##.....~##\n##########\n'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"D\" = {{ terrain = \"floor\", creature = \"balance_dummy\" }}\n\
             \"~\" = {{ terrain = \"deep_water\" }}\n"
        ),
    );
    files.insert(
        &format!("scenarios/{TRACK}.toml"),
        &format!("name = \"{TRACK}\"\nstart_level = \"{TRACK}\"\nseed = 1\nhp = 1000\n"),
    );
}

pub(super) fn probes() -> Vec<Probe> {
    [
        ("hunger_hungry_human", "human,warrior", Mark::Hungry),
        ("hunger_bread_human", "human,warrior", Mark::Bread),
        ("hunger_hungry_halfling", "halfling,warrior", Mark::Hungry),
    ]
    .into_iter()
    .map(|(id, spec, mark)| Probe {
        id: id.into(),
        unit: Unit::Value,
        sample: Box::new(move |c, seed| actions(c, seed, spec, mark)),
    })
    .collect()
}

/// Where a run stops.
#[derive(Clone, Copy)]
enum Mark {
    /// The player is Hungry.
    Hungry,
    /// A loaf of bread's nutrition has burned since the start.
    Bread,
}

/// The player's nutrition.
fn nutrition(w: &World) -> i32 {
    let me = rig::actor(w, w.player_id()).expect("the player");
    me.rare().satiation.expect("the player hungers").nutrition
}

/// The actions warrior `spec` takes on the track from the start of a run with `seed` to `mark`;
/// `None` past [`MOST`].
fn actions(content: &Arc<Content>, seed: u64, spec: &str, mark: Mark) -> Option<f64> {
    // A master swimmer with only their weapon, so a stroke is the mix's one stroke and no load
    // weighs on the work (a warrior in mail drowns in time, however well trained).
    let w = rig::start(content, TRACK, seed, spec);
    let player = w.player_id();
    let swim = content.skill_id("swim")?;
    let mut w = rig::edit(w, |actors| {
        let me = actors.get_mut(&player).expect("the player");
        let mut all: Vec<_> = me.skills.iter().filter(|(s, _)| *s != swim).collect();
        all.push((
            swim,
            Trained {
                value: 100,
                marks: 0,
            },
        ));
        // Its weapon in hand, nothing else: blows take the weapon's time, unburdened.
        let main = content.slot_id("main_hand").expect("a main hand");
        let weapon = (me.inventory.equipment().get(main)).map(|i| me.inventory.stacks()[i].clone());
        let mut inventory =
            Inventory::new(weapon.into_iter().collect(), Default::default(), content);
        if let Some(object) = inventory.stacks().first().map(|s| s.object) {
            inventory.put_on(&equipment::slots_taken(content, object, main), 0, content);
        }
        let mut edit = me.edit(content);
        edit.skills = all.into_iter().collect();
        edit.inventory = inventory;
    });
    let bread = content.object_id("bread").map(|b| content.object(b))?;
    let loaf = i32::try_from(bread.food?.nutrition).ok()?;
    let start = nutrition(&w);
    let done = |w: &World| match mark {
        Mark::Hungry => (w.perception().own_hunger()).is_some_and(|h| h <= Hunger::Hungry),
        Mark::Bread => start - nutrition(w) >= loaf,
    };
    let mut taken = 0u32;
    let mut act = |w: &mut World, action: Action| {
        w.apply(&action);
        taken += 1;
        done(w).then_some(f64::from(taken))
    };
    let lap: Vec<Action> = [Dir::W; 5]
        .into_iter()
        .chain([Dir::E; 6])
        .chain([Dir::SW])
        .map(Action::Move)
        .collect();
    for _ in 0..MOST / 20 {
        for action in &lap {
            if let Some(n) = act(&mut w, action.clone()) {
                return Some(n);
            }
        }
        // Strokes west until out of the water (at most a few).
        let water = w.player_pos();
        for _ in 0..20 {
            if let Some(n) = act(&mut w, Action::Move(Dir::W)) {
                return Some(n);
            }
            if w.player_pos() != water {
                break;
            }
        }
        for action in [Dir::W, Dir::W, Dir::W, Dir::W, Dir::N].map(Action::Move) {
            if let Some(n) = act(&mut w, action) {
                return Some(n);
            }
        }
        for _ in 0..2 {
            if let Some(n) = act(&mut w, Action::Wait) {
                return Some(n);
            }
        }
        if w.player_pos() != POST {
            return None;
        }
    }
    None
}
