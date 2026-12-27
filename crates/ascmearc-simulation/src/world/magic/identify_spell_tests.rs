//! Identify, the spell: the scroll of identify casts it and
//! teaches it; cast for mana it asks for a stack the caster carries (`use:identify:c`), and its
//! cost is its own, a large one, refused without the mana, no time taken.

use crate::ability::{Ability, Aim};
use crate::content::SpellId;
use crate::item_list::ItemList;
use crate::test_support::{
    act, affixed, carried, gives, gives_stack, last, learn, refuses, scene, trained,
};
use crate::world::*;

/// The pack: a, two scrolls of identify.
const PACK: &str = "carry = [\"scroll_of_identify*2\"]";

/// A lit hall, the player with `mana` mana.
fn world(mana: u16) -> World {
    let mut w = scene("#####\n#@..#\n#####")
        .without_miscasts()
        .start(&format!("hp = 500\nmana = {mana}\n{PACK}"))
        .seed(3)
        .world();
    let identify = w.content.object_id("scroll_of_identify").expect("identify");
    w.state.known_scrolls.insert(identify);
    w
}

/// An unidentified magic ring, put at the end of the pack; its position.
fn ring(w: &mut World) -> usize {
    let ring = affixed(&w.content, "silver_ring", &[("of_the_mule", 1)]);
    gives_stack(w, ring)
}

fn spell(w: &World) -> SpellId {
    w.content.spell_id("identify").expect("Identify")
}

/// [`world`] knowing Identify, and an unidentified ring's place in the pack.
fn knowing(mana: u16) -> (World, usize) {
    let mut w = world(mana);
    learn(&mut w, "identify");
    let on = ring(&mut w);
    (w, on)
}

#[test]
fn identify_costs_the_mana_its_spell_names_and_armours_share() {
    let w = world(100);
    let content = &w.content;
    let rules = content.spell_rules();
    let def = content.spell(spell(&w));
    let own = i32::from(def.mana.expect("its own"));
    assert_eq!((rules.mana(def, 0), rules.mana(def, 100)), (own, 2 * own));
    let mut by_difficulty = def.clone();
    by_difficulty.mana = None;
    assert_ne!(rules.mana(&by_difficulty, 0), own);
    assert!(def.aims_item() && !def.aimed());
}

#[test]
fn casting_identify_with_too_little_mana_is_refused_with_no_time() {
    let (mut w, on) = knowing(100);
    let me = w.state.player();
    let cost = me.spell_cost(&w.content, w.content.spell(spell(&w)));
    w.player_mut().mana = cost - 1;
    let action = Action::CastOn("identify".into(), on);
    refuses(&mut w, action, "You have too little mana.");
    assert!(!w.state.player().inventory[on].is_identified());
    // The abilities menu greys it out for the same reason.
    let own = w.perception().abilities();
    let row = own.iter().find(|a| a.ability == Ability::Spell(spell(&w)));
    let why = row.and_then(|a| a.unavailable);
    assert_eq!(why, Some(crate::ability::Unavailable::NoMana));
}

#[test]
fn identify_is_aimed_at_a_stack() {
    let (mut w, on) = knowing(100);
    let ability = Ability::Spell(spell(&w));
    assert_eq!(ability.aim(&w.content), Aim::Item(ItemList::Identify));
    let cast = Action::CastOn("identify".into(), on);
    assert_eq!(ability.action_on(&w.content, on), Some(cast));
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Abilities);
    let row = "Identify (explore): an item you carry".to_string();
    assert!(rows.contains(&row), "{rows:?}");
    // Without a stack it asks for one.
    assert!(!act(&mut w, "use:identify").took_turn);
    assert!(last(&w).starts_with("Cast it on what?"), "{}", last(&w));
}

#[test]
fn casting_identify_names_a_stack_and_spends_its_mana() {
    let (mut w, on) = knowing(100);
    let (mana, cost) = {
        let me = w.state.player();
        (
            me.mana,
            me.spell_cost(&w.content, w.content.spell(spell(&w))),
        )
    };
    let cast = Action::CastOn("identify".into(), on);
    assert!(w.apply(&cast).took_turn);
    assert_eq!(w.state.player().mana, mana - cost);
    assert!(w.state.player().inventory[on].is_identified());
    assert!(last(&w).starts_with("This is a silver ring of the Mule"));
    assert_eq!(carried(&w, "scroll_of_identify"), 2, "no scroll used");
    // Known now: refused, no mana spent.
    w.player_mut().mana = mana;
    assert!(!w.apply(&cast).took_turn);
    assert_eq!(w.state.player().mana, mana);
    assert!(last(&w).starts_with("You already know what"));
}

#[test]
fn the_grimoire_of_identify_teaches_identify() {
    let mut w = world(100);
    // The check cannot fail at this value.
    trained(&mut w, "decipher_script", Some(200));
    let id = spell(&w);
    let item = gives(&mut w, "grimoire_of_identify", 1);
    let studies = w.perception().studies();
    assert!(studies.iter().any(|s| s.item == item && s.spell == id));
    assert!(w.apply(&Action::Read { item, target: None }).took_turn);
    assert!(w.state.player().knows_spell(&w.content, id), "{}", last(&w));
}
