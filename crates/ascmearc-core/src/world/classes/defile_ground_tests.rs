//! Defiled ground (`world/classes/defile_ground.rs`; the design `docs/design/defile.md` §4, §7.1,
//! R3): the cursed room's cells stop at a door and a wall, the whole level on the second use,
//! each refusal free, a town turned by it, the dead rising there, Consecrate lifting it,
//! `desecrate` once a level, an altar taken before the ground, and a save.

use crate::alignment::Score;
use crate::content::{ContentFiles, CreatureSpawn, LevelKind};
use crate::piety::Piety;
use crate::test_support::{run, said_text as said};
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

/// The built-in content with [`HALL`] (`header` added to its level file: an `effect`, a
/// `[[room]]`; `A` an altar cell by `altar`), edited by `edit` (on the files), and a human
/// priestess of `faith` at Neutral, piety 0, holding both rites with mana to spare.
fn priest_with(
    header: &str,
    altar: &str,
    faith: &str,
    edit: impl FnOnce(&mut ContentFiles),
) -> World {
    let mut files = ContentFiles::builtin();
    let map = if altar.is_empty() {
        HALL.to_string()
    } else {
        HALL.replacen("#.....@.#", "#....A@.#", 1)
    };
    let altar = if altar.is_empty() {
        String::new()
    } else {
        format!("\"A\" = {altar}\n")
    };
    // A `[[room]]` goes after the legend, a top-level key before the map.
    let (header, rooms) = match header.starts_with("[[") {
        true => ("", header),
        false => (header, ""),
    };
    files.insert(
        "levels/test_defile.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\n{header}map = '''\n{map}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"+\" = \"door_closed\"\n{altar}{rooms}"
        ),
    );
    files.insert(
        "scenarios/test_defile.toml",
        "name = \"T\"\nstart_level = \"test_defile\"\n\
         character = { race = \"human\", gender = \"female\", class = \"priest\" }\n",
    );
    edit(&mut files);
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_defile", None).expect("world");
    let faith = w.content.faiths().id(faith).expect("a faith");
    w.state.progress.piety.insert(faith, Piety::new(0));
    // Leaning one point to the faith's side: the rite is held by the sign of the alignment.
    let lean = match w.content.faith(faith).side {
        Some(crate::alignment::Alignment::Evil) => -1,
        _ => 1,
    };
    let me = w.player_mut();
    me.faith = Some(faith);
    me.alignment = Some(Score::new(lean));
    me.talents.take("consecrate", None);
    me.talents.take("defile", None);
    me.mana_base = 60;
    me.mana = 60;
    w
}

fn priest(header: &str) -> World {
    priest_with(header, "", "dark", |_| {})
}

/// How far the score has moved from the priest's start, a point to their faith's side.
fn score(w: &World) -> i32 {
    let me = w.state.player();
    let lean = match me.faith.and_then(|f| w.content.faith(f).side) {
        Some(crate::alignment::Alignment::Evil) => -1,
        _ => 1,
    };
    me.alignment.map_or(0, i32::from) - lean
}

fn dark_piety(w: &World) -> i32 {
    let dark = w.content.faiths().id("dark").expect("the Dark");
    (w.state.progress.piety.get(&dark)).map_or(0, |p| p.value())
}

fn cursed(w: &World) -> crate::content::RoomEffectId {
    w.content.room_effects().id("cursed").expect("cursed")
}

/// Defile is refused free: the line, no time, no mana, the level's rooms and effect unchanged.
fn refused(w: &mut World) {
    let level = w.state.current();
    let before = (level.rooms.len(), level.pervading);
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(w, "use:defile");
    assert!(
        said(w, "There is nothing here to defile."),
        "{:?}",
        w.messages()
    );
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
    let level = w.state.current();
    assert_eq!((level.rooms.len(), level.pervading), before);
}

#[test]
fn defile_curses_the_ground_up_to_a_wall_and_a_door() {
    let mut w = priest("");
    let (start, mana) = (w.state.time, w.state.player().mana);
    run(&mut w, "use:defile");
    assert!(said(&w, "You begin the dark rite."));
    assert!(
        said(&w, "The ground sours under your hands."),
        "{:?}",
        w.messages()
    );
    assert!(w.state.time.since(start) >= crate::time::Duration::minutes(1));
    assert_eq!(w.state.player().mana, mana - 15);
    let level = w.state.current();
    let [room] = level.rooms.as_slice() else {
        panic!("one room: {:?}", level.rooms);
    };
    assert_eq!(room.effect, cursed(&w));
    // Four steps west reach x 2; the door at (8, 2) and the room beyond it stay plain.
    assert_eq!(room.cells(), west_cells(2));
    assert!(!room.contains(Pos::new(8, 2)) && !room.contains(Pos::new(9, 2)));
    assert!(room.entered, "the player stands in it");
    assert_eq!(level.pervading, None);
    // Look mode names it.
    let named = w.perception().room(Pos::new(6, 3)).map(|r| r.name.clone());
    assert_eq!(named.as_deref(), Some("cursed room"));
}

#[test]
fn cursed_again_inside_it_the_whole_level_is_cursed_and_the_deed_counts_once() {
    let mut w = priest("");
    run(&mut w, "use:defile");
    // The first curse on the level: alignment's `desecrate` and the Dark's +8 (-50 from the
    // priest's -1, diminished by a thousandth and rounded toward 0: -49).
    assert_eq!(score(&w), -49);
    assert_eq!(dark_piety(&w), 8);
    assert!(w.state.current().desecrated);
    run(&mut w, "use:defile");
    assert!(
        said(&w, "The curse runs out through the whole place."),
        "{:?}",
        w.messages()
    );
    assert_eq!(w.state.current().pervading, Some(cursed(&w)));
    assert_eq!(w.state.current().rooms.len(), 1, "the room stays");
    assert_eq!((score(&w), dark_piety(&w)), (-49, 8), "once a level");
    // A level a whole curse covers is refused.
    refused(&mut w);
}

#[test]
fn defile_is_refused_where_it_cannot_curse() {
    // In a special room of another kind.
    refused(&mut priest(
        "[[room]]\neffect = \"shadowed\"\narea = [1, 1, 7, 4]\n",
    ));
    // On a level a whole effect covers (cursed ground is the second test's).
    refused(&mut priest("effect = \"draining\"\n"));
    // On the overworld.
    let mut w = priest("");
    w.state.current_mut().kind = LevelKind::Overworld;
    refused(&mut w);
    // Inside an unholy room made by the level, it curses the level.
    let mut w = priest("[[room]]\neffect = \"haunted\"\narea = [1, 1, 7, 4]\n");
    run(&mut w, "use:defile");
    assert!(said(&w, "The curse runs out through the whole place."));
}

#[test]
fn cursing_a_towns_ground_turns_the_town() {
    let mut w = priest_with("", "", "dark", |files| {
        files.insert(
            "data/towns/test_town.toml",
            "[[town]]\nid = \"test_town\"\nname = \"Testwīc\"\nlevels = [\"test_defile\"]\nfaction = \"peaceful\"\n",
        );
    });
    // It asks first (the town's line only); bare ground elsewhere asks nothing.
    let defile = crate::ability::Ability::Class(crate::content::ClassActive::Defile);
    let asked = w.perception().rite_question(defile);
    assert_eq!(
        asked.map(|q| (q.ground, q.other, q.town)),
        Some((true, false, true))
    );
    assert_eq!(priest("").perception().rite_question(defile), None);
    run(&mut w, "use:defile");
    assert!(
        said(&w, "The ground sours under your hands."),
        "{:?}",
        w.messages()
    );
    assert!(
        said(&w, "Test will not forgive this."),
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
    w.player_mut().faith = Some(mynster);
    w.player_mut().alignment = Some(Score::new(1));
    run(&mut w, "use:consecrate");
    assert!(said(
        &w,
        "A stillness settles over the room: it is consecrated."
    ));
    assert!(w.state.current().rooms.is_empty());
    assert!(w.risings().is_empty());
}

#[test]
fn an_altar_is_taken_before_the_ground() {
    let mut w = priest_with("", "{ terrain = \"spent_altar\" }", "dark", |_| {});
    run(&mut w, "use:defile");
    assert!(
        said(&w, "The altar is the Dark's now."),
        "{:?}",
        w.messages()
    );
    assert!(w.state.current().rooms.is_empty(), "no curse yet");
    // With the altar the Dark's, the next rite curses the ground.
    run(&mut w, "use:defile");
    assert!(said(&w, "The ground sours under your hands."));
    assert_eq!(w.state.current().rooms.len(), 1);
}

#[test]
fn the_ground_and_its_reach_are_data() {
    let mut w = priest_with("", "", "dark", |files| {
        files.replace_in_table("prayer", "ground = \"cursed\"", "ground = \"draining\"");
        files.replace_in_table("prayer", "reach = 4", "reach = 2");
    });
    run(&mut w, "use:defile");
    let [room] = w.state.current().rooms.as_slice() else {
        panic!("one room");
    };
    assert_eq!(Some(room.effect), w.content.room_effects().id("draining"));
    assert_eq!(room.cells(), west_cells(4));
}

#[test]
fn defiled_ground_is_saved() {
    let mut w = priest("");
    run(&mut w, "use:defile");
    let json = serde_json::to_string(&w.state).expect("saves");
    let back: WorldState = serde_json::from_str(&json).expect("loads");
    let level = &back.levels["test_defile"];
    assert_eq!(level.rooms, w.state.current().rooms);
    assert!(level.desecrated);
}
