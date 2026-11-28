//! Consecrate's second target (`world/classes/consecrate.rs`; the design `docs/design/prayer.md`
//! §8.1): an old altar re-dedicated to the player's faith (its record, its side, its glow, the
//! deed), a spent one woken, a hallowed and an unhallowed one refused free, and an unholy room
//! lifted before the altar in it.

use crate::alignment::{Alignment, Score};
use crate::content::{Altar, ContentFiles, Relation};
use crate::test_support::{run, said_text as said};
use crate::world::*;

/// A chapel with one altar at (5, 2), the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
###########
";

/// The altar.
const ALTAR: Pos = Pos::new(5, 2);

/// The built-in content with [`ROOM`], its altar written `altar` (a legend entry), the whole
/// chapel a cursed room with `cursed`, and a human priest of `faith` at Neutral who holds
/// Consecrate with mana to spare.
fn priest(altar: &str, faith: &str, cursed: bool) -> World {
    let mut files = ContentFiles::builtin();
    let room = match cursed {
        true => "[[room]]\neffect = \"cursed\"\narea = [0, 0, 10, 5]\n",
        false => "",
    };
    files.insert(
        "levels/test_chapel.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n{room}\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"A\" = {altar}\n"
        ),
    );
    files.insert(
        "scenarios/test_chapel.toml",
        "name = \"T\"\nstart_level = \"test_chapel\"\n\
         character = { race = \"human\", gender = \"female\", class = \"priest\" }\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_chapel", None).expect("world");
    let faith = w.content.faiths().id(faith).expect("a faith");
    let me = w.player_mut();
    me.faith = Some(faith);
    me.alignment = Some(Score::new(0));
    me.talents.take("consecrate", None);
    me.mana_base = 40;
    me.mana = 40;
    w
}

fn terrain(w: &World, id: &str) -> Option<crate::content::TerrainId> {
    w.content.terrain_id(id)
}

fn faith(w: &World, id: &str) -> crate::content::FaithId {
    w.content.faiths().id(id).expect("a faith")
}

/// The player's score with faith `id`: its entry, else where it rests.
fn piety(w: &World, id: &str) -> i32 {
    let f = faith(w, id);
    (w.state.progress.piety.get(&f)).map_or_else(|| w.piety_rest(f), |p| p.value())
}

#[test]
fn an_old_altar_is_given_to_the_priests_faith() {
    let mut w = priest(
        "{ terrain = \"altar\", side = \"unaligned\" }",
        "mynster",
        false,
    );
    let (start, alignment) = (w.state.time, w.state.player().alignment);
    let before = piety(&w, "mynster");
    run(&mut w, "use:consecrate");
    assert!(said(&w, "You kneel and pray to consecrate this place."));
    assert!(
        said(&w, "The altar is the Mynster's now."),
        "the altar's line"
    );
    assert!(w.state.time.since(start) >= crate::time::Duration::minutes(1));
    let mynster = faith(&w, "mynster");
    let altar = Altar {
        side: Alignment::Good,
        faith: Some(mynster),
        home: false,
    };
    let level = w.state.current();
    assert_eq!(
        level.altar_at(ALTAR),
        Some(&altar),
        "named, of the faith's side"
    );
    assert_eq!(level.terrain_at(ALTAR), terrain(&w, "altar"));
    let glow = w.content.altar_glow(&altar);
    assert!(glow.is_some());
    assert_eq!(level.lights.get(&ALTAR).copied(), glow, "the church's glow");
    assert!(w.state.player().alignment > alignment, "a good deed");
    // `dedicated_holy`: the Mynster's own 10, not the room's `consecrate`.
    assert_eq!(piety(&w, "mynster") - before, 10);
    // The gamble is gone: the priest's own altar now, and nothing left to consecrate.
    assert_eq!(
        w.content.altar_relation(Some(mynster), &altar),
        Relation::Own
    );
    let turn = w.state.turn;
    run(&mut w, "use:consecrate");
    assert!(said(&w, "There is nothing here to consecrate."));
    assert_eq!(w.state.turn, turn, "refused free");
}

#[test]
fn a_spent_altar_is_woken_for_a_wicked_faith_too() {
    // The ruined chapel's spent altar, the Mynster's, taken by a priestess of the Dark.
    let mut w = priest(
        "{ terrain = \"spent_altar\", faith = \"mynster\" }",
        "dark",
        false,
    );
    assert!(!w.state.current().lights.contains_key(&ALTAR), "cold");
    let (alignment, before) = (w.state.player().alignment, piety(&w, "dark"));
    run(&mut w, "use:consecrate");
    assert!(said(&w, "The altar is the Dark's now."));
    let dark = faith(&w, "dark");
    let level = w.state.current();
    let altar = level.altar_at(ALTAR).copied().expect("a record");
    assert_eq!((altar.side, altar.faith), (Alignment::Evil, Some(dark)));
    assert_eq!(
        level.terrain_at(ALTAR),
        terrain(&w, "altar"),
        "living again"
    );
    assert_eq!(
        level.lights.get(&ALTAR).copied(),
        w.content.altar_glow(&altar)
    );
    // `dedicated_dark`: the Dark is pleased (the wicked base's 8, not `consecrate`'s -15), and
    // the priestess strays toward evil.
    assert_eq!(piety(&w, "dark") - before, 8);
    assert!(w.state.player().alignment < alignment, "an evil deed");
}

#[test]
fn a_hallowed_or_unhallowed_altar_is_never_taken() {
    for (altar, faith) in [
        ("{ terrain = \"altar\", side = \"good\" }", "mynster"),
        ("{ terrain = \"altar\", side = \"evil\" }", "mynster"),
        ("{ terrain = \"altar\", faith = \"dark\" }", "mynster"),
        ("{ terrain = \"altar\", side = \"good\" }", "dark"),
    ] {
        let mut w = priest(altar, faith, false);
        let before = w.state.current().altar_at(ALTAR).copied();
        let (turn, mana) = (w.state.turn, w.state.player().mana);
        run(&mut w, "use:consecrate");
        assert!(said(&w, "There is nothing here to consecrate."), "{altar}");
        assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
        assert_eq!(w.state.current().altar_at(ALTAR).copied(), before);
    }
}

#[test]
fn an_unholy_room_is_lifted_before_the_altar_in_it() {
    let mut w = priest(
        "{ terrain = \"altar\", side = \"unaligned\" }",
        "mynster",
        true,
    );
    run(&mut w, "use:consecrate");
    assert!(said(
        &w,
        "A stillness settles over the room: it is consecrated."
    ));
    assert!(!said(&w, "The altar is the Mynster's now."));
    assert!(w.state.current().rooms.is_empty());
    let old = w
        .state
        .current()
        .altar_at(ALTAR)
        .copied()
        .expect("a record");
    assert_eq!((old.side, old.faith), (Alignment::Neutral, None), "not yet");
    // The next use takes the altar.
    run(&mut w, "use:consecrate");
    assert!(said(&w, "The altar is the Mynster's now."));
}

#[test]
fn a_rededicated_altar_is_saved() {
    let mut w = priest(
        "{ terrain = \"altar\", side = \"unaligned\" }",
        "mynster",
        false,
    );
    run(&mut w, "use:consecrate");
    let json = serde_json::to_string(&w.state).expect("saves");
    let back: WorldState = serde_json::from_str(&json).expect("loads");
    let level = &back.levels["test_chapel"];
    assert_eq!(level.altar_at(ALTAR), w.state.current().altar_at(ALTAR));
    assert_eq!(
        level.lights.get(&ALTAR),
        w.state.current().lights.get(&ALTAR)
    );
}
