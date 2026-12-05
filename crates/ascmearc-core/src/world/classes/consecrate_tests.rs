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
    // Leaning one point to the faith's side: the rite is held by the sign of the alignment.
    let lean = match w.content.faith(faith).side {
        Some(crate::alignment::Alignment::Evil) => -1,
        _ => 1,
    };
    let me = w.player_mut();
    me.faith = Some(faith);
    me.alignment = Some(Score::new(lean));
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

/// The player's score with faith `id`.
fn piety(w: &World, id: &str) -> i32 {
    w.piety_score(faith(w, id))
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
fn a_spent_altar_is_woken_for_the_priests_faith() {
    // A spent altar of the Dark's, woken by a sister of the Spark.
    let mut w = priest(
        "{ terrain = \"spent_altar\", faith = \"dark\" }",
        "spark",
        false,
    );
    assert!(!w.state.current().lights.contains_key(&ALTAR), "cold");
    run(&mut w, "use:consecrate");
    let spark = faith(&w, "spark");
    let level = w.state.current();
    let altar = level.altar_at(ALTAR).copied().expect("a record");
    assert_eq!((altar.side, altar.faith), (Alignment::Good, Some(spark)));
    assert_eq!(
        level.terrain_at(ALTAR),
        terrain(&w, "altar"),
        "living again"
    );
    assert_eq!(
        level.lights.get(&ALTAR).copied(),
        w.content.altar_glow(&altar)
    );
}

#[test]
fn a_wicked_or_unaligned_faith_takes_no_altar() {
    // Consecrate is the hallowed side's rite: a priestess of the Dark (wicked) or of the Frogs
    // (no side) does not hold it (`rite.rs`: a talent's `side`), so she wakes no spent altar and
    // takes no old one by it; the Dark is never credited `dedicated_dark` by it.
    for (altar, faith) in [
        ("{ terrain = \"spent_altar\", faith = \"mynster\" }", "dark"),
        ("{ terrain = \"altar\", side = \"unaligned\" }", "dark"),
        ("{ terrain = \"altar\", side = \"unaligned\" }", "frogs"),
    ] {
        let mut w = priest(altar, faith, false);
        let before = w.state.current().altar_at(ALTAR).copied();
        let (turn, piety_before) = (w.state.turn, piety(&w, faith));
        run(&mut w, "use:consecrate");
        assert!(!said(&w, "You kneel and pray to consecrate this place."));
        assert_eq!(w.state.turn, turn, "refused free");
        assert_eq!(w.state.current().altar_at(ALTAR).copied(), before);
        assert_eq!(piety(&w, faith), piety_before);
    }
}

#[test]
fn an_unhallowed_altar_is_an_attempt() {
    // A hallowed one is a flip within the side (`rite_tests.rs`); across the sides, or at a crude
    // altar, the rite is an attempt, won or lost, with a roll of divine wrath (`rite_price_tests.rs`).
    for altar in [
        "{ terrain = \"altar\", faith = \"howl\" }",
        "{ terrain = \"altar\", faith = \"dark\" }",
        // A crude altar, the Big Ones' (#2808): a god of no side, not the priest's.
        "{ terrain = \"altar\", faith = \"big_ones\" }",
    ] {
        let mut w = priest(altar, "mynster", false);
        let mana = w.state.player().mana;
        run(&mut w, "use:consecrate");
        assert!(w.state.player().mana < mana, "{altar}: begun");
        assert!(
            said(
                &w,
                "The altar's light flares, and holds. Its god has seen you."
            ) || said(
                &w,
                "The altar's light gutters, and its god turns on you as it goes."
            ),
            "{altar}: {:?}",
            w.messages()
        );
        assert_eq!(w.state.progress.wrath, 1, "{altar}");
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

#[test]
fn the_altar_in_sight_glows_as_its_kind_then_as_its_church() {
    // What the map draws as the altar's halo (`PerceptionView::altar_glows`): an old altar's
    // grey, then the Mynster's once given; a spent altar and a record-less one none.
    let mut w = priest(
        "{ terrain = \"altar\", side = \"unaligned\" }",
        "mynster",
        false,
    );
    let neutral = w.content.light_id("altar_neutral").expect("a light");
    assert_eq!(w.perception().altar_glows(), vec![(ALTAR, neutral)]);
    run(&mut w, "use:consecrate");
    let altar = w
        .state
        .current()
        .altar_at(ALTAR)
        .copied()
        .expect("a record");
    let church = w.content.altar_glow(&altar).expect("the Mynster's glow");
    assert_eq!(w.perception().altar_glows(), vec![(ALTAR, church)]);
    for altar in [
        "{ terrain = \"spent_altar\", faith = \"mynster\" }",
        "{ terrain = \"altar\" }",
    ] {
        let w = priest(altar, "mynster", false);
        assert!(w.perception().altar_glows().is_empty(), "{altar}");
    }
}
