//! The dead of past runs, as statues' names (#1137, design
//! `docs/design/monster-dread.md` §9.5) and on gravestones (#1258,
//! `world/fixtures/graves.rs`); and those who left by an ending that was a loss, as statues on a
//! burial ground's plinths (design `docs/design/first-victory.md` §5.6).
//!
//! The app keeps the graveyard file (every character who has died or left, `crates/ascmearc/src/
//! graveyard.rs`); the core never reads it. When a run begins the app gives the run all of
//! the dead, the most recent first, each with whether they were turned to stone and how they
//! died in words, and the departed whose ending was a loss, the most recent first
//! ([`World::set_graveyard`]), and the run keeps both lists in its state
//! (`WorldState::graveyard`), so a resumed run sees the lists it began with. Each level, as it is
//! made ([`name_statues`], from `travel.rs::instantiate_level`), names its statues from the
//! petrified among them: one name a statue, the most recent first, never twice on a floor;
//! which statue gets which is drawn from the level's own stream `statue-names/<level>` (the
//! level's seed), so nothing else drawn moves. Its gravestones draw from all of them
//! (`graves.rs`).
//!
//! **The names are decoration**: nothing of the rules reads one, and both the list and a
//! statue's name are left out of the state hash (`hash.rs::unhashed`), so a replay made on a
//! machine with another graveyard verifies. Saves keep them.

use crate::content::Content;
use crate::geom::Pos;
use crate::rng::Rng;
use crate::unhashed::unhashed_vec;
use crate::world::{LevelState, World, WorldState};
use serde::{Deserialize, Serialize};

pub use crate::statue::Fallen;

/// The dead and the departed of past runs, as the app gave them (module docs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graveyard {
    /// The dead, the most recent first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallen: Vec<Fallen>,
    /// Those who left by an ending that was a loss, the most recent first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub departed: Vec<Departed>,
}

impl Graveyard {
    /// For `skip_serializing_if`: decoration the state hash leaves out, and nothing when empty.
    pub(crate) fn unhashed(&self) -> bool {
        unhashed_vec(&self.fallen) && unhashed_vec(&self.departed)
    }
}

/// One character of a past run who left the campaign by an ending that was a loss, as a statue
/// on a plinth names them ("Brakka the dwarf warrior") and what its epitaph says of how they
/// left (`world/fixtures/graves.rs`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Departed {
    /// The character's name.
    pub name: String,
    /// Their race, by id (`dwarf`); one this content lacks is named by its id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub race: String,
    /// Their class, by id (`warrior`); one this content lacks is named by its id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// The ending row they took, by id (`Content::ending`): one this content lacks, or a
    /// victory, stands on no plinth.
    pub ending: String,
    /// The row's `record` in the app's words ("Left the showcase by the cart road,
    /// empty-handed."); empty when not given, and the row's line is said instead.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub record: String,
    /// The run's score (`PerceptionView::own_score`), by which the winners stand
    /// (`world/fixtures/graves.rs`); `None` for a record written before the score.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
}

impl Departed {
    /// "Brakka the dwarf warrior", as a grave names one of the dead ([`Fallen::grave_name`]).
    pub fn grave_name(&self, content: &Content) -> crate::lang::Arg {
        let as_fallen = Fallen {
            name: self.name.clone(),
            race: self.race.clone(),
            class: self.class.clone(),
            ..Fallen::default()
        };
        as_fallen.grave_name(content)
    }
}

impl World {
    /// The run's dead of past runs, and those who left by an ending that was a loss, each the
    /// most recent first (module docs): the app's, read from the graveyard file as the run
    /// begins. The statues of the levels made already are named now, and their graves and
    /// plinths filled again, as each level made later will be. All of it is out of the state
    /// hash.
    pub fn set_graveyard(&mut self, fallen: Vec<Fallen>, departed: Vec<Departed>) {
        self.state.graveyard = Graveyard { fallen, departed };
        let ids: Vec<String> = self.state.levels.keys().cloned().collect();
        for id in ids {
            name_statues(&mut self.state, &self.content, &id);
            super::graves::bury(&mut self.state, &self.content, &id);
        }
    }

    /// The run's dead of past runs, as given by [`World::set_graveyard`].
    pub fn graveyard(&self) -> &[Fallen] {
        &self.state.graveyard.fallen
    }

    /// The departed of past runs whose ending was a loss, as given by
    /// [`World::set_graveyard`].
    pub fn departed(&self) -> &[Departed] {
        &self.state.graveyard.departed
    }
}

/// Names the unnamed statues of level `id` from the run's graveyard (module docs).
pub(in crate::world) fn name_statues(state: &mut WorldState, content: &Content, id: &str) {
    let seed = state.level_seed(content, id);
    let Some(level) = state.levels.get_mut(id) else {
        return;
    };
    name_in(level, &state.graveyard, (id, seed));
}

/// [`name_statues`] for hand-made level `id` stamped in a square of the surface, in `part` (the
/// square made apart, before it is stamped: `world/levels/surface.rs`).
pub(in crate::world) fn name_statues_on(
    state: &WorldState,
    content: &Content,
    (id, part): (&str, &mut LevelState),
) {
    let seed = state.level_seed(content, id);
    name_in(part, &state.graveyard, (id, seed));
}

/// [`name_statues`] in `level`, level `id`'s, whose statue names draw from `seed`.
fn name_in(level: &mut LevelState, graveyard: &Graveyard, (id, seed): (&str, u64)) {
    if !graveyard.fallen.iter().any(|f| f.petrified) {
        return;
    }
    let named: Vec<&Fallen> = (level.statues.values())
        .filter_map(|s| s.name.as_ref())
        .collect();
    let mut names: Vec<&Fallen> = Vec::new();
    for fallen in graveyard.fallen.iter().filter(|f| f.petrified) {
        if !named.contains(&fallen) && !names.contains(&fallen) {
            names.push(fallen);
        }
    }
    let mut cells: Vec<Pos> = (level.statues.iter())
        .filter(|(_, s)| s.name.is_none())
        .map(|(&p, _)| p)
        .collect();
    if cells.is_empty() || names.is_empty() {
        return;
    }
    let mut rng = Rng::stream(seed, &format!("statue-names/{id}"));
    rng.shuffle(&mut cells);
    let names: Vec<Fallen> = names.into_iter().cloned().collect();
    for (p, fallen) in cells.into_iter().zip(names) {
        if let Some(statue) = level.statues.get_mut(&p) {
            statue.name = Some(fallen);
        }
    }
}
