// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The probes' fixture and the few ways they reach into a run: the content with a bare stone
//! room at three light levels and a walled-off pit, runs started there, actions as action text,
//! and actor changes made through the save's JSON (`World::state` out, `World::from_state` back:
//! the save format, no hook in the game).

use ascmearc_simulation::action::parse_actions;
use ascmearc_simulation::content::{Content, ContentFiles};
use ascmearc_simulation::world::{Actor, ActorId};
use ascmearc_simulation::{Pos, World, WorldState};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Where the player starts in every fixture level.
pub(super) const START: Pos = Pos::new(3, 5);

/// The fixture levels (each with a scenario of the same id): a 28 × 9 stone room at ambient
/// light 0, 50, and 100, and the lit room with the player walled into a one-cell closet, out of
/// everyone's sight and reach, for fights between creatures.
pub(super) const DARK: &str = "balance_dark";
pub(super) const DIM: &str = "balance_dim";
pub(super) const LIT: &str = "balance_lit";
pub(super) const PIT: &str = "balance_pit";

/// The built-in content and the fixture levels, the thief without Skulk.
pub(super) fn content() -> Result<Arc<Content>, String> {
    content_of(ascmearc_assets::files())
}

/// [`content`] of `files`.
pub(super) fn content_of(mut files: ContentFiles) -> Result<Arc<Content>, String> {
    for (id, ambient, closet) in [
        (DARK, 0, false),
        (DIM, 50, false),
        (LIT, 100, false),
        (PIT, 100, true),
    ] {
        files.insert(&format!("levels/{id}.toml"), &level(id, ambient, closet));
        files.insert(
            &format!("scenarios/{id}.toml"),
            &format!("name = \"{id}\"\nstart_level = \"{id}\"\nseed = 1\n"),
        );
    }
    super::fixtures::insert(&mut files);
    super::keeper::insert(&mut files);
    super::swim::insert(&mut files);
    super::hunger::insert(&mut files);
    // #2552's figures leave the thief's Skulk out: so does the fixture.
    // The class's table gives it as the run starts, so the class itself goes without it.
    let skulk = "    { level = 1, talent = \"skulk\" },\n";
    let mut found = false;
    files.edit_table("classes", |text| {
        found |= text.contains(skulk);
        text.replacen(skulk, "", 1)
    });
    if !found {
        return Err(
            "the balance fixture: the thief's Skulk is no longer where rig.rs looks".into(),
        );
    }
    Content::load(&files)
        .map(Arc::new)
        .map_err(|e| format!("the balance fixture does not load: {e}"))
}

/// The room's level file: 30 × 11 with its walls, the player at [`START`], walled in when
/// `closet`.
fn level(id: &str, ambient: u8, closet: bool) -> String {
    let mut rows: Vec<Vec<char>> = (0..11)
        .map(|y| {
            (0..30)
                .map(|x| {
                    if x == 0 || x == 29 || y == 0 || y == 10 {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect()
        })
        .collect();
    if closet {
        for (x, y) in [
            (2, 4),
            (3, 4),
            (4, 4),
            (2, 5),
            (4, 5),
            (2, 6),
            (3, 6),
            (4, 6),
        ] {
            rows[y][x] = '#';
        }
    }
    rows[START.y as usize][START.x as usize] = '@';
    let map: String = rows
        .iter()
        .map(|r| r.iter().collect::<String>() + "\n")
        .collect();
    format!(
        "name = \"{id}\"\nambient = [{ambient}, {ambient}, {ambient}, 0]\nmap = '''\n{map}'''\n\
         [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n"
    )
}

/// A run of fixture `scenario` with seed `seed`, the player `spec` ("human,thief") with
/// their starting kit.
pub(super) fn start(content: &Arc<Content>, scenario: &str, seed: u64, spec: &str) -> World {
    let spec = spec.parse().expect("a character spec");
    World::start_run(
        content.clone(),
        scenario,
        Some(seed),
        Some(&spec),
        None,
        true,
    )
    .expect("a fixture run starts")
}

/// Applies `text` (action text, `docs/dev/cli.md`), one action at a time.
pub(super) fn act(world: &mut World, text: &str) {
    for action in parse_actions(text).expect("action text") {
        world.apply(&action);
    }
}

/// `world` with its actors changed by `edit`, through the save's JSON.
pub(super) fn edit(world: World, edit: impl FnOnce(&mut BTreeMap<ActorId, Actor>)) -> World {
    let content = world.content().clone();
    let mut state = serde_json::to_value(world.state()).expect("the state serializes");
    let mut actors: BTreeMap<ActorId, Actor> =
        serde_json::from_value(state["actors"].take()).expect("the actors");
    // What is derived of each is made as a world loads; the edit reads it first.
    for actor in actors.values_mut() {
        actor.rebuild(&content);
    }
    edit(&mut actors);
    state["actors"] = serde_json::to_value(&actors).expect("the actors serialize");
    let state: WorldState = serde_json::from_value(state).expect("the state");
    World::from_state(content, state).expect("the edited state loads")
}

/// The actor on the player's level standing at `at`.
pub(super) fn at(world: &World, at: Pos) -> Option<ActorId> {
    world.ground_truth().1.find(|a| a.pos == at).map(|a| a.id)
}

/// Actor `id`, if it is still on the player's level.
pub(crate) fn actor(world: &World, id: ActorId) -> Option<&Actor> {
    world.ground_truth().1.find(|a| a.id == id)
}

/// Every creature but the player at its plain grade and full hit points (a summoned creature
/// may roll a grade: the probes measure the type).
pub(super) fn ungrade(content: &Content, actors: &mut BTreeMap<ActorId, Actor>, player: ActorId) {
    for a in actors.values_mut().filter(|a| a.id != player) {
        a.edit(content).grade = 0;
        a.hp = a.max_hp();
    }
}
