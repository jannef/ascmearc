//! Potions: drunk through the Consume action (`eat:`), each kind through its
//! one path; known by a word and their type's colour until drunk or identified; marks; Thrifty
//! drinker and Nose for draughts; the content checks.

use crate::character::CharacterSpec;
use crate::test_support::{
    CONTENT as BUILTIN, Scene, afflict, carried, draws, refused_files, refuses, run, said, scene,
    severity,
};
use crate::world::*;

/// The test content: a lit hall, the player at `@` carrying `pack` (a scenario's `carry`), a
/// potion of healing lying at `p` and two loaves of bread at `b`; `more` adds or replaces files.
fn potion_hall(pack: &str, more: &[(&str, &str)]) -> Scene {
    let mut place = scene("##########\n#@pb.....#\n##########")
        .legend('p', "objects = [\"potion_of_healing\"]")
        .legend('b', "objects = [\"bread*2\"]")
        .without_decipher()
        .start(&format!("carry = {pack}"));
    for (path, text) in more {
        place = place.file(path, text);
    }
    place
}

fn world(pack: &str) -> World {
    potion_hall(pack, &[]).seed(7).world()
}

fn id(w: &World, object: &str) -> ObjectId {
    w.content.object_id(object).expect("object")
}

/// A fixture potion, `odd`, red, of the drink `drink` (its lines of `[object.drink]`).
pub(super) fn odd_potion(drink: &str) -> String {
    format!(
        "[[object]]\nid = \"odd\"\nname = \"odd potion\"\nplural = \"odd potions\"\n\
         glyph = \"!\"\nfg = \"#c83c3c\"\nclass = \"potions\"\nmaterials = [\"glass\"]\n\
         weight = 250\nvalue = 1\nstackable = true\n\n[object.drink]\ncolour = \"red\"\n\
         {drink}\n"
    )
}

/// The content with [`odd_potion`] of `drink` loads.
pub(super) fn drink_loads(drink: &str) {
    let odd = scene("").file("data/objects/odd.toml", &odd_potion(drink));
    odd.load().unwrap_or_else(|e| panic!("{drink}: {e}"));
}

/// Each row `(drink, message)`: [`odd_potion`] of `drink` is refused, and the loader says
/// `message`.
pub(super) fn drinks_refused(rows: &[(&str, &str)]) {
    let path = "data/objects/odd.toml";
    let files: Vec<_> = (rows.iter())
        .map(|(drink, says)| (path, odd_potion(drink), *says))
        .collect();
    refused_files(&files);
}

#[test]
fn a_potion_of_healing_heals_at_once_in_a_turn_and_is_used_up() {
    let mut w = world("[\"potion_of_healing*2\"]");
    w.player_mut().hp = 1;
    let before = w.state.time;
    run(&mut w, "eat:a");
    assert!(w.state.player().hp > 1, "healed");
    assert!(w.state.time > before, "a turn passed");
    assert_eq!(carried(&w, "potion_of_healing"), 1);
    let lines = said(&w);
    assert!(
        lines.iter().any(|m| m == "You feel your wounds close."),
        "{lines:?}"
    );
}

#[test]
fn healing_never_goes_past_the_maximum_and_greater_healing_stops_bleeding() {
    let mut w = world("[\"potion_of_greater_healing\", \"potion_of_full_healing\"]");
    let max = w.state.player().max_hp();
    let me = w.state.player;
    afflict(&mut w, me, "bleeding", 2);
    run(&mut w, "eat:a");
    assert_eq!(w.state.player().hp, max);
    assert!(severity(&w, w.state.player, "bleeding").is_none());
    afflict(&mut w, me, "poisoned", 3);
    run(&mut w, "eat:a");
    assert!(
        severity(&w, w.state.player, "poisoned").is_none(),
        "full healing draws poison out"
    );
}

#[test]
fn an_antidote_cures_poison_and_cure_disease_every_disease() {
    let mut w = world("[\"potion_of_antidote\", \"potion_of_cure_disease\"]");
    let me = w.state.player;
    afflict(&mut w, me, "poisoned", 5);
    run(&mut w, "eat:a");
    assert!(severity(&w, w.state.player, "poisoned").is_none());
    let player = w.state.player;
    let rot = w.content.disease_id("filth_fever").expect("filth fever");
    assert!(w.infect(player, rot, None));
    assert!(!w.state.player().rare().diseases.is_empty());
    run(&mut w, "eat:a");
    assert!(
        w.state.player().rare().diseases.is_empty(),
        "every disease ends"
    );
}

#[test]
fn a_potion_of_mana_gives_mana_back() {
    let spec: CharacterSpec = "human,wizard".parse().expect("a character");
    let content = potion_hall("[\"potion_of_mana\"]", &[]).content();
    let mut w = World::with_character(content, "scene", Some(7), Some(&spec)).expect("world");
    let max = w.state.player().max_mana();
    assert!(max > 0);
    w.player_mut().mana = 0;
    run(&mut w, "eat:a");
    assert!(w.state.player().mana > 0);
    assert!(w.state.player().mana <= max);
}

#[test]
fn a_murky_draught_sickens_and_gives_no_marks() {
    let mut w = world("[\"murky_draught\"]");
    run(&mut w, "eat:a");
    assert!(severity(&w, w.state.player, "poisoned").is_some());
    let lines = said(&w);
    assert!(lines.iter().any(|m| m == "You feel sick."), "{lines:?}");
    let marks = w.state.player().rare().stat_marks;
    assert!(crate::stats::Stat::ALL.iter().all(|&s| marks[s] == 0));
}

/// One mark gained for each its drink names, a second potion's on top.
#[test]
fn a_potion_gives_its_marks_by_count() {
    let mut w = world("[\"potion_of_healing*2\"]");
    let drink = w.content.object(id(&w, "potion_of_healing")).drink.clone();
    let [(stat, count)] = drink.expect("a drink").marks[..] else {
        panic!("one stat's marks");
    };
    for drunk in 1..=2 {
        run(&mut w, "eat:a");
        let marks = w.state.player().rare().stat_marks[stat];
        assert_eq!(marks, drunk * i32::from(count));
    }
}

#[test]
fn a_floor_potion_is_drunk_where_it_lies_and_food_is_still_eaten() {
    let mut w = world("[]");
    run(&mut w, "move:E eat:floor:a");
    let here = w.player_pos();
    assert!(w.state.current().objects_at(here).is_empty(), "drunk");
    let lines = said(&w);
    assert!(
        lines.iter().any(|m| m.starts_with("You drink the ")),
        "{lines:?}"
    );
    // Bread is a meal, as before.
    run(&mut w, "move:E eat:floor:a");
    let here = w.player_pos();
    assert_eq!(
        w.state.current().objects_at(here)[0].count,
        1,
        "{:?}",
        said(&w)
    );
}

#[test]
fn what_is_neither_food_nor_a_potion_is_refused_with_no_time() {
    let mut w = world("[\"dagger\"]");
    refuses(&mut w, "eat:a", "You cannot consume a dagger.");
}

#[test]
fn an_unknown_potion_shows_a_word_and_its_type_colour_until_drunk() {
    let mut w = world("[\"potion_of_healing*2\", \"murky_draught\"]");
    let healing = id(&w, "potion_of_healing");
    let word = w.labels.get(healing).expect("a label").to_string();
    let name = w.lore().describe(&w.state.player().inventory[0]);
    assert_eq!(name, format!("2 {word} red potions"));
    assert_eq!(
        w.lore().fg(&w.state.player().inventory[0]),
        w.content.object(healing).fg,
        "the type's own colour"
    );
    run(&mut w, "eat:a");
    let lines = said(&w);
    assert!(
        lines.contains(&format!("You drink the {word} red potion.")),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"It is a potion of healing.".to_string()),
        "{lines:?}"
    );
    assert!(w.state.known_scrolls.contains(&healing));
    assert_eq!(
        w.lore().describe(&w.state.player().inventory[0]),
        "a potion of healing"
    );
    // The draught is still unknown.
    let murky = id(&w, "murky_draught");
    assert!(w.lore().label(murky).is_some());
}

#[test]
fn every_potion_type_has_its_own_word() {
    assert!(own_words(&BUILTIN) > 0);
}

/// How many potion types `content` has, each with a word drawn for it that no other has.
fn own_words(content: &Content) -> usize {
    let labels = crate::scroll_label::Labels::draw(content, 7);
    let mut words = BTreeSet::new();
    for def in content.object_defs().iter().filter(|d| d.drink.is_some()) {
        let word = labels.get(content.object_id(&def.id).expect("itself"));
        let word = word.unwrap_or_else(|| panic!("{}: no word", def.id));
        assert!(words.insert(word), "{}: {word} again", def.id);
    }
    words.len()
}

#[test]
fn the_scroll_of_identify_identifies_a_potion_type() {
    let mut w = world("[\"scroll_of_identify\", \"potion_of_mana\"]");
    let mana = id(&w, "potion_of_mana");
    w.state.known_scrolls.insert(id(&w, "scroll_of_identify"));
    run(&mut w, "read:a:b");
    assert!(w.state.known_scrolls.contains(&mana), "{:?}", said(&w));
}

#[test]
fn the_witch_knows_her_kit_potion() {
    let spec: CharacterSpec = "human,witch".parse().expect("a character");
    let w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let potion = (w.state.player().inventory.iter())
        .find(|s| w.content.object(s.object).drink.is_some())
        .expect("a potion in her kit");
    assert!(w.lore().label(potion.object).is_none());
}

#[test]
fn thrifty_drinker_keeps_potions_by_its_chance_and_draws_only_when_held() {
    // Without the talent, a cure (no dice) draws nothing from the gameplay stream.
    let mut w = world("[\"potion_of_antidote*3\"]");
    let rng = draws(&w);
    run(&mut w, "eat:a");
    assert_eq!(draws(&w), rng);
    assert_eq!(carried(&w, "potion_of_antidote"), 2);
    // With it, at a sure chance, the potion is kept.
    let sure = "[[talent]]\nid = \"thrifty_drinker\"\nname = \"Thrifty drinker\"\n\
                tree = \"delver\"\ndescription = \"x\"\n\
                effects = [{ kind = \"potion_kept\", chance = 100 }]\nsystems = [\"potions\"]\n";
    let mut w = potion_hall(
        "[\"potion_of_antidote*3\"]",
        &[("data/talents/thrifty_drinker.toml", sure)],
    )
    .seed(7)
    .world();
    w.player_takes("thrifty_drinker", None);
    run(&mut w, "eat:a");
    assert_eq!(carried(&w, "potion_of_antidote"), 3);
    assert!(
        said(&w).contains(&"There is enough left in the flask for another draught.".to_string())
    );
    assert!(
        w.state
            .known_scrolls
            .contains(&id(&w, "potion_of_antidote"))
    );
}

#[test]
fn content_refuses_a_potion_with_another_kinds_fields_or_a_split_colour() {
    drinks_refused(&[
        (
            "kind = \"mana\"\ndice = \"1d4\"\ncures = [\"clear_head\"]",
            "a mana has no `cures`",
        ),
        ("kind = \"heal\"", "a heal needs `dice`"),
        ("kind = \"harm\"\ndice = \"1\"", "a harm names its `status`"),
        (
            "kind = \"heal\"\ndice = \"1d4\"\nmarks = { luck = 5 }",
            "names no stat `luck`",
        ),
    ]);
    let white = odd_potion("kind = \"heal\"\ndice = \"1d4\"").replace("#c83c3c", "#ffffff");
    let said = scene("").file("data/objects/odd.toml", &white).refusal();
    assert!(said.contains("one colour, one fg"), "{said}");
}

/// Too few words for the potion types is the author's: the draw tells the labels apart.
#[test]
fn a_few_words_are_enough_for_all_the_potions() {
    let labels = "name = \"{label} {colour} potion\"\nplural = \"{label} {colour} potions\"\n\
                  fg = \"#c0c0c0\"\nsyllables = [1, 1]\n\
                  parts = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\", \"h\"]\n";
    let few = scene("").file("data/potion_labels.toml", labels);
    assert!(own_words(&few.content()) > 8, "more potions than words");
}

/// Forgetful draught: what a potion gives is doubled, from the same roll.
#[test]
fn a_forgetful_drinkers_potion_gives_twice_as_much() {
    let healed = |gift: bool| {
        let mut w = world("[\"potion_of_healing\"]");
        if gift {
            w.player_takes("forgetful_draught", None);
        }
        let player = w.state.player;
        w.player_mut().hp = 1;
        let points = w.potion_gives(player, 7);
        run(&mut w, "eat:a");
        (points, w.state.player().hp > 1)
    };
    assert_eq!(healed(false), (7, true));
    assert_eq!(healed(true), (14, true));
}
