//! Defiled ground (`world/classes/defile_ground.rs`): the cursed room's cells stop at a door and a wall, the whole level on the second use,
//! each refusal free, a town turned by it, the dead rising there, Consecrate lifting it,
//! `desecrate` on every use, an altar taken before the ground, and a save.

use crate::alignment::Score;
use crate::content::{CreatureSpawn, LevelKind};
use crate::piety::Piety;
use crate::test_support::{Scene, here_mut, run, scene, times_said};
use crate::world::*;

/// Two rooms joined by a door at (8, 2); the player at (6, 3), so the wall and the door stand
/// within four steps of them and the east room lies beyond both.
const HALL: &str = "\
###############
#.......#.....#
#.......+.....#
#.....@.#.....#
#.......#.....#
###############
";

/// The cells four steps reach from (6, 3): the west room's x 2 to 7, y 1 to 4.
fn west_cells(least_x: i32) -> Vec<Pos> {
    (least_x..=7)
        .flat_map(|x| (1..=4).map(move |y| Pos::new(x, y)))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// A human priestess of `faith` at Neutral, piety 0, in `hall`, holding both rites, which always
/// go off, with mana to spare.
fn priest_in(hall: Scene, faith: &str) -> World {
    let mut w = (hall.without_miscasts())
        .legend('+', "terrain = \"door_closed\"")
        .character("human,priest")
        .world();
    let faith = w.content.faiths().id(faith).expect("a faith");
    w.state.progress.piety.insert(faith, Piety::new(0));
    // Leaning one point to the faith's side: the rite is held by the sign of the alignment.
    let lean = match w.content.faith(faith).side {
        Some(crate::alignment::Alignment::Evil) => -1,
        _ => 1,
    };
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().faith = Some(faith);
    me.rare_mut().alignment = Some(Score::new(lean));
    me.take_talent(&content, "consecrate", None);
    me.take_talent(&content, "defile", None);
    me.edit(&content).mana_base = 60;
    me.mana = 60;
    w
}

fn priest(header: &str) -> World {
    priest_in(scene(HALL).level(header), "dark")
}

fn cursed(w: &World) -> crate::content::RoomEffectId {
    w.content.room_effects().id("cursed").expect("cursed")
}

/// Defile is refused free: the line, no time, no mana, the level's rooms and effect unchanged.
fn refused(w: &mut World) {
    let level = w.state.current();
    let before = (
        level.rooms().len(),
        level.record_at(Pos::new(0, 0)).pervading,
    );
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(w, "use:defile");
    assert!(
        times_said(w, "There is nothing here to defile.") > 0,
        "{:?}",
        w.messages()
    );
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
    let level = w.state.current();
    assert_eq!(
        (
            level.rooms().len(),
            level.record_at(Pos::new(0, 0)).pervading
        ),
        before
    );
}

#[test]
fn defile_curses_the_ground_up_to_a_wall_and_a_door() {
    let mut w = priest("");
    let (start, mana) = (w.state.time, w.state.player().mana);
    run(&mut w, "use:defile");
    assert!(times_said(&w, "You work the dark rite.") > 0);
    assert!(
        times_said(&w, "The ground sours under your hands.") > 0,
        "{:?}",
        w.messages()
    );
    assert!(w.state.time.since(start) >= crate::time::Duration::minutes(1));
    assert_eq!(w.state.player().mana, mana - 15);
    let level = w.state.current();
    let [room] = level.rooms() else {
        panic!("one room: {:?}", level.rooms());
    };
    assert_eq!(room.effect, cursed(&w));
    // Four steps west reach x 2; the door at (8, 2) and the room beyond it stay plain.
    assert_eq!(room.cells(), west_cells(2));
    assert!(!room.contains(Pos::new(8, 2)) && !room.contains(Pos::new(9, 2)));
    assert!(room.entered, "the player stands in it");
    assert_eq!(level.record_at(Pos::new(0, 0)).pervading, None);
    // Look mode names it.
    let named = w.perception().room(Pos::new(6, 3)).map(|r| r.name.clone());
    assert_eq!(named.as_deref(), Some("cursed room"));
}

#[test]
fn cursed_again_inside_it_the_whole_level_is_cursed() {
    let mut w = priest("");
    run(&mut w, "use:defile");
    run(&mut w, "use:defile");
    assert!(
        times_said(&w, "The curse runs out through the whole place.") > 0,
        "{:?}",
        w.messages()
    );
    assert_eq!(w.state.here().pervading, Some(cursed(&w)));
    assert_eq!(w.state.current().rooms().len(), 1, "the room stays");
    // A level a whole curse covers is refused.
    refused(&mut w);
}

#[test]
fn defiling_twice_on_a_level_moves_alignment_twice() {
    let mut w = priest("");
    run(&mut w, "use:defile");
    run(&mut w, "use:defile");
    let shift = w.content.alignment().shift.desecrate;
    let twice = Score::new(-1).shifted(shift).shifted(shift);
    assert_eq!(w.state.player().rare().alignment, Some(twice));
}

#[test]
fn defile_is_refused_where_it_cannot_curse() {
    // In a special room of another kind.
    refused(&mut priest(
        "[[room]]\neffect = \"sanctuary\"\narea = [1, 1, 7, 4]\n",
    ));
    // On the overworld.
    let mut w = priest("");
    here_mut(&mut w).kind = LevelKind::Overworld;
    refused(&mut w);
    // Inside an unholy room made by the level, it curses the level.
    let mut w = priest("[[room]]\neffect = \"cursed\"\narea = [1, 1, 7, 4]\n");
    run(&mut w, "use:defile");
    assert!(times_said(&w, "The curse runs out through the whole place.") > 0);
}

#[test]
fn cursing_a_towns_ground_turns_the_town() {
    let mut w = priest_in(
        scene(HALL).level("name = \"Test\"").file(
            "data/towns/test_town.toml",
            "[[town]]\nid = \"test_town\"\nname = \"Testwīc\"\nlevels = [\"scene\"]\n\
             faction = \"peaceful\"\n",
        ),
        "dark",
    );
    // It asks first; bare ground elsewhere asks nothing.
    let defile = crate::ability::Ability::Spell(w.content.spell_id("defile").expect("Defile"));
    assert!(w.perception().rite_turns_town(defile));
    assert!(!priest("").perception().rite_turns_town(defile));
    run(&mut w, "use:defile");
    assert!(
        times_said(&w, "The ground sours under your hands.") > 0,
        "{:?}",
        w.messages()
    );
    assert!(
        times_said(&w, "Test will not forgive this.") > 0,
        "{:?}",
        w.messages()
    );
    let peaceful = w.content().factions().id("peaceful");
    assert!((w.state.progress.turned_factions.iter()).any(|&f| Some(f) == peaceful));
}

#[test]
fn the_dead_rise_on_defiled_ground_and_consecrate_lifts_it() {
    let mut w = priest("");
    run(&mut w, "use:defile");
    // A rat killed on it is due to rise.
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("rat").expect("rat"),
        faction: None,
        alignment: None,
        npc: None,
        pos: Pos::new(3, 2),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let rat = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    let (now, mut events) = (w.state.time, Vec::new());
    w.dies(rat, None, None, now, &mut events);
    assert_eq!(w.risings().len(), 1);
    // A priestess of the Mynster, leaning good, consecrates it: the room is gone, nothing rises.
    let mynster = w.content.faiths().id("mynster").expect("the Mynster");
    w.state.progress.piety.insert(mynster, Piety::new(0));
    w.player_mut().rare_mut().faith = Some(mynster);
    w.player_mut().rare_mut().alignment = Some(Score::new(1));
    run(&mut w, "use:consecrate");
    assert!(times_said(&w, "A stillness settles over the room: it is consecrated.") > 0);
    assert!(w.state.current().rooms().is_empty());
    assert!(w.risings().is_empty());
}

#[test]
fn an_altar_is_taken_before_the_ground() {
    let hall = scene(&HALL.replacen("#.....@.#", "#....A@.#", 1));
    let altar = "terrain = \"altar\", faith = \"mynster\"";
    let mut w = priest_in(hall.legend('A', altar), "dark");
    run(&mut w, "use:defile");
    assert!(
        times_said(&w, "The altar's light changes. No god holds it now.") > 0,
        "{:?}",
        w.messages()
    );
    assert!(w.state.current().rooms().is_empty(), "no curse yet");
    // With the altar old, the next rite curses the ground.
    run(&mut w, "use:defile");
    assert!(times_said(&w, "The ground sours under your hands.") > 0);
    assert_eq!(w.state.current().rooms().len(), 1);
}

#[test]
fn the_reach_is_data() {
    let mut w = priest_in(scene(HALL).edit("prayer", "reach = 4", "reach = 2"), "dark");
    run(&mut w, "use:defile");
    let [room] = w.state.current().rooms() else {
        panic!("one room");
    };
    assert_eq!(room.cells(), west_cells(4));
}

#[test]
fn defiled_ground_is_saved() {
    let mut w = priest("");
    run(&mut w, "use:defile");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content.clone()).expect("loads");
    let rooms = loaded.state.current().rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms, w.state.current().rooms());
}
