//! A named character is one actor a run (#3254; `Actors::named`): a save with two actors of one
//! npc id is refused at load, and placing a second is refused; an encounter party's voice
//! (`EncounterEntry::npc`) is many actors' by design.

use crate::content::CreatureSpawn;
use crate::test_support::world;
use crate::world::{ActorId, World, WorldState};

/// The showcase's first two actors other than the player.
fn two_others(w: &World) -> [ActorId; 2] {
    let player = w.state.player;
    let others: Vec<ActorId> = (w.state.actors.keys().copied())
        .filter(|&id| id != player)
        .take(2)
        .collect();
    [others[0], others[1]]
}

/// The showcase saved with actors `ids` carrying npc id `npc`, and loaded again.
fn loaded_with(npc: &str) -> Result<World, crate::world::WorldError> {
    let w = world("showcase");
    let mut state = (*w.state).clone();
    for id in two_others(&w) {
        state.actors.get_mut(&id).expect("there").rare_mut().npc = Some(npc.into());
    }
    // Through a save, as a player's would come: the index is rebuilt as it loads.
    let saved = serde_json::to_string(&state).expect("saves");
    let state: WorldState = serde_json::from_str(&saved).expect("reads");
    World::from_state(w.content.clone(), state)
}

#[test]
fn a_save_with_two_actors_of_one_named_character_is_refused() {
    let Err(e) = loaded_with("someone") else {
        panic!("two actors of npc `someone` load");
    };
    assert!(e.to_string().contains("npc `someone`"), "{e}");
}

#[test]
fn an_encounter_voice_is_carried_by_any_number_of_actors() {
    assert!(loaded_with("road_folk").is_ok());
}

#[test]
#[should_panic(expected = "npc `someone` is actor")]
fn placing_a_second_actor_of_a_named_character_is_refused() {
    let mut w = world("showcase");
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("rat").expect("a rat"),
        faction: None,
        alignment: None,
        npc: Some("someone".to_string()),
        pos: w.player_pos(),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
}
