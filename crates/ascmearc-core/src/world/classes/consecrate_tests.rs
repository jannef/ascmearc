//! Consecrate's order (`world/classes/consecrate.rs`): an unholy room is lifted before the altar
//! in it; and which altars glow in sight.

use crate::alignment::{Alignment, Score};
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
    // No Spellcraft check after a cast: the rite always goes off.
    let mut files = crate::world::magic::caster_tests::files();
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
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().faith = Some(faith);
    me.rare_mut().alignment = Some(Score::new(lean));
    me.take_talent(&content, "consecrate", None);
    me.edit(&content).mana_base = 40;
    me.mana = 40;
    w
}

#[test]
fn an_unholy_room_is_lifted_before_the_altar_in_it() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"spark\" }",
        "mynster",
        true,
    );
    run(&mut w, "use:consecrate");
    assert!(said(
        &w,
        "A stillness settles over the room: it is consecrated."
    ));
    assert!(w.state.current().rooms().is_empty());
    let altar = w
        .state
        .current()
        .altar_at(ALTAR)
        .copied()
        .expect("a record");
    assert_eq!(altar.side, Alignment::Good, "not yet");
}

#[test]
fn a_spent_altar_and_one_without_a_record_glow_not() {
    for altar in [
        "{ terrain = \"spent_altar\", faith = \"mynster\" }",
        "{ terrain = \"altar\" }",
    ] {
        let w = priest(altar, "mynster", false);
        assert!(w.perception().altar_glows().is_empty(), "{altar}");
    }
}

#[test]
fn casting_consecrate_lifts_a_curse() {
    let mut w = priest("{ terrain = \"floor\" }", "mynster", true);
    // Known as a grimoire teaches it, not by the class row.
    w.player_forgets("consecrate");
    let spell = w.content.spell_id("consecrate").expect("the spell");
    w.player_mut()
        .spells
        .insert(spell, crate::skills::Trained::at(10));
    run(&mut w, "use:consecrate");
    assert!(w.state.current().rooms().is_empty());
}
