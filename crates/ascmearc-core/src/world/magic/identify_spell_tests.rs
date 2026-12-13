//! Identify, the spell (#592): the scroll of identify casts it and
//! teaches it; cast for mana it asks for a stack the caster carries (`use:identify:c`), and its
//! cost is its own, a large one, refused without the mana, no time taken.

use crate::ability::{Ability, Aim};
use crate::content::{Rarity, SpellId};
use crate::item_list::ItemList;
use crate::magic::{Affix, Magic};
use crate::test_support::{last, run};
use crate::world::*;

/// The pack: a, two scrolls of identify.
const PACK: &str = "carry = [\"scroll_of_identify*2\"]";

/// A lit hall, the player with `mana` mana.
fn world(mana: u16) -> World {
    let mut files = super::caster_tests::files();
    files.insert(
        "levels/hall.toml",
        "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n#####\n#@..#\n#####\n'''\n\
         [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
    );
    files.insert(
        "scenarios/hall.toml",
        &format!("name = \"Hall\"\nstart_level = \"hall\"\nhp = 500\nmana = {mana}\n{PACK}\n"),
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "hall", Some(3)).expect("world");
    let identify = w.content.object_id("scroll_of_identify").expect("identify");
    w.state.known_scrolls.insert(identify);
    w
}

/// An unidentified magic ring, put at the end of the pack; its position.
fn ring(w: &mut World) -> usize {
    let content = w.content.clone();
    let id = w.content.object_id("silver_ring").expect("ring");
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: "of_the_mule".into(),
            tier: 1,
            value: 1,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    w.edit_player()
        .inventory
        .push(Stack::with_magic(id, 1, magic), &content)
}

fn spell(w: &World) -> SpellId {
    w.content.spell_id("identify").expect("Identify")
}

#[test]
fn identify_costs_its_own_large_mana_whatever_its_level() {
    let w = world(100);
    let content = &w.content;
    let rules = content.spell_rules().expect("the cost table");
    let def = content.spell(spell(&w));
    assert_eq!((def.difficulty, def.mana), (14, Some(60)));
    // Neither its difficulty nor the shape changes it; armour adds its share.
    assert_eq!(rules.mana(def, 0), 60);
    assert_eq!(rules.mana(def, 10), 66);
    assert!(def.aims_item() && !def.aimed());
}

#[test]
fn casting_identify_with_too_little_mana_is_refused_with_no_time() {
    let mut w = world(59);
    let id = spell(&w);
    w.player_mut()
        .spells
        .insert(id, crate::skills::Trained::at(10));
    let on = ring(&mut w);
    let before = w.state.time;
    let action = format!("use:identify:{}", crate::action::position_text(on));
    let out = run(&mut w, &action);
    assert!(!out[0].took_turn);
    assert_eq!(w.state.time, before);
    assert_eq!(w.state.player().mana, 59);
    assert_eq!(last(&w), "You have too little mana.");
    assert!(!w.state.player().inventory[on].is_identified());
    // The abilities menu greys it out for the same reason.
    let own = w.perception().abilities();
    let row = own.iter().find(|a| a.ability == Ability::Spell(id));
    assert_eq!(
        row.and_then(|a| a.unavailable),
        Some(crate::ability::Unavailable::NoMana)
    );
}

#[test]
fn casting_identify_names_a_stack_and_spends_its_mana() {
    let mut w = world(100);
    let id = spell(&w);
    w.player_mut()
        .spells
        .insert(id, crate::skills::Trained::at(10));
    assert_eq!(
        Ability::Spell(id).aim(&w.content),
        Aim::Item(ItemList::Identify)
    );
    let layer = crate::dump::parse_layers("abilities").expect("layer")[0];
    let rows = crate::dump::layer_rows(&w, layer);
    assert!(
        rows.contains(&"Identify (spell): an item you carry".to_string()),
        "{rows:?}"
    );
    let on = ring(&mut w);
    assert_eq!(
        Ability::Spell(id).action_on(&w.content, on),
        Some(Action::CastOn("identify".into(), on))
    );
    // Without a stack it asks for one, no time, no mana.
    let out = run(&mut w, "use:identify");
    assert!(!out[0].took_turn);
    assert!(last(&w).starts_with("Cast it on what?"), "{}", last(&w));
    let out = run(&mut w, &Action::CastOn("identify".into(), on).to_string());
    assert!(out[0].took_turn);
    assert_eq!(w.state.player().mana, 40);
    assert!(w.state.player().inventory[on].is_identified());
    assert!(last(&w).starts_with("This is a silver ring of the Mule"));
    assert_eq!(w.state.player().inventory[0].count, 2, "no scroll used");
    // Known now: refused, no mana spent.
    w.player_mut().mana = 100;
    let out = run(&mut w, &Action::CastOn("identify".into(), on).to_string());
    assert!(!out[0].took_turn);
    assert_eq!(w.state.player().mana, 100);
    assert!(
        last(&w).starts_with("You already know what"),
        "{}",
        last(&w)
    );
}

#[test]
fn the_grimoire_of_identify_teaches_identify() {
    let mut w = world(100);
    let content = w.content.clone();
    // Decipher script 200: `study` +22, so the check cannot fail.
    let decipher = w.content.skill_id("decipher_script").expect("skill");
    w.edit_player().skills.add(decipher, 200);
    let id = spell(&w);
    assert!(!w.state.player().knows_spell(&w.content, id));
    let grimoire = w.content.object_id("grimoire_of_identify").expect("object");
    w.edit_player()
        .inventory
        .push(Stack::new(grimoire, 1), &content);
    let at = w.state.player().inventory.len() - 1;
    let studies = w.perception().studies();
    assert!(
        studies.iter().any(|s| s.item == at && s.spell == id),
        "the read list tells its chance"
    );
    let out = run(
        &mut w,
        &format!("read:{}", crate::action::position_text(at)),
    );
    assert!(out[0].took_turn);
    assert!(w.state.player().knows_spell(&w.content, id), "{}", last(&w));
    let left = (w.state.player().inventory.iter()).filter(|s| s.object == grimoire);
    assert_eq!(left.count(), 0, "the grimoire crumbled");
}

#[test]
fn a_scroll_of_identify_tells_which_stack_it_identified_and_only_when_it_told_something() {
    let mut w = world(0);
    let at = ring(&mut w);
    let letter = (b'a' + at as u8) as char;
    let read = format!("read:a:{letter}");
    let outcomes = run(&mut w, &read);
    let identified = |o: &Outcome| {
        (o.events.iter()).find_map(|e| match e {
            Event::Identified { item } => Some(*item),
            _ => None,
        })
    };
    assert_eq!(identified(&outcomes[0]), Some(at));
    // Known now: the read is refused and says nothing of an identification.
    let again = run(&mut w, &read);
    assert_eq!(identified(&again[0]), None);
    // The dev identify is no cast.
    let at = ring(&mut w);
    let letter = (b'a' + at as u8) as char;
    let dev = run(&mut w, &format!("identify:{letter}"));
    assert_eq!(identified(&dev[0]), None);
}
