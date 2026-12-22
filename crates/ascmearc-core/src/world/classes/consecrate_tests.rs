//! Consecrate's order (`world/classes/consecrate.rs`): an unholy room is lifted before the altar
//! in it; and which altars glow in sight.

use crate::alignment::{Alignment, Score};
use crate::test_support::{run, said_text as said};
use crate::world::faith::sacrifice_tests::{ALTAR, chapel};
use crate::world::*;

/// The [`chapel`] with its altar written `altar`, the whole
/// chapel a cursed room with `cursed`, and a human priest of `faith` at Neutral who holds
/// Consecrate with mana to spare.
fn priest(altar: &str, faith: &str, cursed: bool) -> World {
    // The rite always goes off.
    let mut chapel = chapel(altar).without_miscasts();
    if cursed {
        chapel = chapel.level("[[room]]\neffect = \"cursed\"\narea = [0, 0, 10, 5]");
    }
    let mut w = chapel.character("human,priest").world();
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
    let mut w = priest("terrain = \"altar\", faith = \"spark\"", "mynster", true);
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
        "terrain = \"spent_altar\", faith = \"mynster\"",
        "terrain = \"altar\"",
    ] {
        let w = priest(altar, "mynster", false);
        assert!(w.perception().altar_glows().is_empty(), "{altar}");
    }
}

#[test]
fn casting_consecrate_lifts_a_curse() {
    let mut w = priest("terrain = \"floor\"", "mynster", true);
    // Known as a grimoire teaches it, not by the class row.
    w.player_forgets("consecrate");
    let spell = w.content.spell_id("consecrate").expect("the spell");
    w.player_mut()
        .spells
        .insert(spell, crate::skills::Trained::at(10));
    run(&mut w, "use:consecrate");
    assert!(w.state.current().rooms().is_empty());
}
