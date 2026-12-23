//! Escorts a quest places (`docs/dev/creatures.md` "Quests"): an escort quest's
//! `waits` ([`Waits`]) puts its escort, a creature of the type it names speaking the escort's
//! npc dialogue, on the named place `at` of level `level`, for a level that cannot name a unique
//! character itself (a generated floor: a vault holds no npc).
//!
//! [`place_waiting`] runs as a level is made (`travel.rs::instantiate_level`), as squares of the
//! surface come into focus (`surface.rs::load_around`), and as the quest is given
//! (`quest.rs::give`, for a level made before): for each active escort quest whose `waits` place
//! is made and in focus and whose escort is nowhere in the run yet, the escort is made there, on
//! the place's cell or the nearest free one. Once made it is an actor like any other, so it is
//! never made twice: its death fails the quest, and the quest done, it is no longer active.
//!
//! Nothing here draws from any stream.

use crate::content::{Content, CreatureSpawn, Goal, Speaker, Waits};
use crate::equipment::Equipment;
use crate::geom::Pos;
use crate::world::WorldState;
use crate::world::levels::surface::level_at;
use crate::world::levels::travel::make_creature;

/// Makes the escorts waiting on a place in focus that are not in the run yet (the module docs).
pub(in crate::world) fn place_waiting(state: &mut WorldState, content: &Content) {
    let campaign = state.campaign.clone();
    for (_, def) in content.view(&campaign).quests() {
        let Goal::Escort {
            escort,
            waits: Some(waits),
            ..
        } = &def.goal
        else {
            continue;
        };
        if !state.quests.is_active(def) {
            continue;
        }
        let Speaker::Npc(npc) = &content.dialogue(*escort).speaker else {
            continue;
        };
        // The one waiting once a run, wherever it is: by its npc id.
        if state.actors.named(npc).is_some() {
            continue;
        }
        let Some(pos) = spot(state, content, waits) else {
            continue;
        };
        let Some((on, _)) = level_at(state, content, &waits.level) else {
            continue;
        };
        let spawn = CreatureSpawn {
            creature: waits.creature,
            faction: None,
            alignment: None,
            npc: Some(npc.clone()),
            pos,
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Equipment::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        };
        make_creature(state, content, &on, &spawn);
    }
}

/// The cell `waits` puts its escort on: its place's, or the nearest walkable one no one stands
/// on (ring search, in row order); `None` if there is none, or the place is out of focus. On its
/// level as made: itself, or the surface where the level is stamped (`surface.rs::level_at`).
pub(super) fn spot(state: &WorldState, content: &Content, waits: &Waits) -> Option<Pos> {
    let (on, by) = level_at(state, content, &waits.level)?;
    let here = &state.levels[&on];
    let named = |places: &std::collections::BTreeMap<Pos, crate::content::Place>| {
        (places.iter())
            .find(|(_, p)| p.name == waits.at)
            .map(|(&at, _)| at)
    };
    let at = named(&here.places).or_else(|| {
        let at = content.level(&waits.level).and_then(|l| named(&l.places))?;
        Some(Pos::new(by.x + at.x, by.y + at.y))
    })?;
    // Put in focus on a world (`docs/design/continuous-world.md` §5.2).
    if !here.in_focus(at) {
        return None;
    }
    let free = |q: Pos| {
        here.in_focus(q) && here.is_walkable(content, q) && state.actor_at(&on, q).is_none()
    };
    let reach = here.focus_reach();
    (0..reach)
        .flat_map(|r| {
            (-r..=r).flat_map(move |dy| {
                (-r..=r)
                    .map(move |dx| Pos::new(at.x + dx, at.y + dy))
                    .filter(move |q| q.chebyshev(at) == r)
            })
        })
        .find(|&q| free(q))
}
