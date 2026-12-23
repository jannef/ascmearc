//! Statues named from the graveyard (`graveyard.rs`): one name a statue, the most recent first,
//! never twice on a floor, the same every time, and out of the state hash. And the departed on
//! the showcase mausoleum's plinths (`graves.rs`): the oldest first, never the dead nor
//! the petrified, never a victory, the epitaphs cycling, down the chain, never opening a way
//! down, out of the state hash, and kept by a save.

use crate::test_support::{rig_level, scene, wear};
use crate::world::levels::travel::instantiate_level;
use crate::world::*;
use std::collections::BTreeMap;

/// The builtin content with a rooms branch peopled by basilisks among hobgoblins, every draw dread
/// (so a basilisk is drawn, and its statues laid), and a scenario starting on its floor.
fn content() -> Arc<Content> {
    let branch = "[[dungeon]]\nid = \"lair\"\nname = \"Lair\"\ndepth = 1\n\
         [dungeon.level]\ngenerator = { kind = \"voronoi\" }\n\
         size = [80, 40]\ndanger = 16\npopulation = [\"basilisk\", \"hobgoblin_legionnaire\"]\n\
         dread_one_in = 1\nspawn = { every = \"1m\", chance = 100 }\n";
    (scene("").file("data/dungeons/zz_lair.toml", branch))
        .file(
            "scenarios/lair.toml",
            "name = \"Lair\"\nstart_level = \"lair:1\"\nhp = 1000\n",
        )
        .content()
}

/// One turned to stone: only these name statues.
fn fallen(name: &str, race: &str) -> Fallen {
    Fallen {
        name: name.into(),
        race: race.into(),
        petrified: true,
        death: "Turned to stone".into(),
        ..Fallen::default()
    }
}

fn names(w: &World) -> Vec<Option<String>> {
    let (level, _) = w.ground_truth();
    (level.statues().values())
        .map(|s| s.name.as_ref().map(|f| f.words(w.content())))
        .collect()
}

/// A run on the lair's floor with at least `n` statues, and its seed.
fn with_statues(content: &Arc<Content>, n: usize) -> (u64, World) {
    let enough = |_: u64, l: &crate::content::LevelTemplate| l.statues.len() >= n;
    let (seed, _) = rig_level(content, ("showcase", "lair:1"), None, enough);
    let w = World::new(content.clone(), "lair", Some(seed)).expect("world");
    assert!(w.ground_truth().0.statues().len() >= n, "the premise");
    (seed, w)
}

/// The petrified Brakka (twice), Tamsin, and Wynn, the oldest; and Osk, the most recent, who was
/// not turned to stone (a gravestone's).
fn four_dead() -> Vec<Fallen> {
    let osk = Fallen {
        petrified: false,
        death: "Killed by a kobold".into(),
        ..fallen("Osk", "halfling")
    };
    vec![
        osk,
        fallen("Brakka", "dwarf"),
        fallen("Brakka", "dwarf"),
        fallen("Tamsin", "elf"),
        fallen("Wynn", "no_such_race"),
    ]
}

#[test]
fn a_floor_s_statues_take_the_petrified_names_each_once() {
    let (_, mut w) = with_statues(&content(), 3);
    w.set_graveyard(four_dead(), Vec::new());
    let mut named: Vec<String> = names(&w).into_iter().flatten().collect();
    named.sort_unstable();
    let once = [
        "Brakka the dwarf",
        "Tamsin the elf",
        "Wynn the no_such_race",
    ];
    assert_eq!(named, once);
}

#[test]
fn the_most_recent_petrified_come_first_when_statues_are_few() {
    let (_, mut w) = with_statues(&content(), 1);
    let count = w.ground_truth().0.statues().len();
    // As many of the dead as statues and one more: the oldest has none.
    let dead = (0..=count).map(|n| fallen(&format!("Hero{n}"), "elf"));
    w.set_graveyard(dead.collect(), Vec::new());
    let mut named: Vec<String> = names(&w).into_iter().flatten().collect();
    named.sort_unstable();
    let mut want: Vec<String> = (0..count).map(|n| format!("Hero{n} the elf")).collect();
    want.sort_unstable();
    assert_eq!(named, want);
}

#[test]
fn the_statues_names_are_out_of_the_hash_and_the_same_every_time() {
    let content = content();
    let (seed, mut w) = with_statues(&content, 3);
    let hash = w.state_hash();
    w.set_graveyard(four_dead(), Vec::new());
    assert_eq!(w.state_hash(), hash);
    let mut again = World::new(content, "lair", Some(seed)).expect("world");
    again.set_graveyard(four_dead(), Vec::new());
    assert_eq!(names(&again), names(&w));
}

#[test]
fn a_level_made_later_is_named_and_a_save_keeps_the_names() {
    let content = content();
    let (seed, w) = with_statues(&content, 1);
    let shown_unnamed = names(&w);
    assert!(
        shown_unnamed.iter().all(Option::is_none),
        "no graveyard, no names"
    );
    // Given before the floor is made: the floor is made with it (here made again, the player
    // alone kept).
    let mut w = World::new(content.clone(), "lair", Some(seed)).expect("world");
    let current = w.state.current_level.clone();
    w.state.levels.remove(&current);
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    w.set_graveyard(vec![fallen("Brakka", "dwarf")], Vec::new());
    let template = crate::world::levels::travel::level_template(
        &content,
        ("showcase", seed),
        &current,
        (None, &Default::default()),
    )
    .expect("the floor")
    .into_owned();
    instantiate_level(&mut w.state, &content, &mut w.lights, &template);
    assert_eq!(names(&w).iter().flatten().count(), 1);
    // A save keeps the list and the names.
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.graveyard(), w.graveyard());
    assert_eq!(names(&loaded), names(&w));
}

#[test]
fn the_player_sees_whom_a_named_statue_is_of() {
    let content = content();
    let (_, mut w) = with_statues(&content, 1);
    w.set_graveyard(vec![fallen("Brakka", "dwarf")], Vec::new());
    let level = w.state.current();
    let (&at, _) = (level.statues.iter())
        .find(|(_, s)| s.name.is_some())
        .expect("a named statue");
    let lantern = crate::object::Stack::one(content.object_id("lantern").expect("lantern"));
    let player = w.state.player;
    wear(&mut w, player, lantern);
    w.apply(&Action::UseTool);
    // The player beside it, on open ground (a statue has open ground all about it).
    w.state.actors.get_mut(&player).expect("player").pos = at.step(crate::geom::Dir::E);
    // Their lantern's light comes along as the state is read again.
    let w = World::from_state(content.clone(), (*w.state).clone()).expect("restored");
    let view = w.perception();
    assert!(view.statue_at(at).is_some(), "seen");
    let fallen = view.statue_name(at).expect("named");
    assert_eq!(fallen.words(&content), "Brakka the dwarf");
}

/// One who left by ending row `ending`, as the app gives them: the record in its words.
fn departed(name: &str, ending: &str) -> Departed {
    Departed {
        name: name.into(),
        race: "human".into(),
        class: "warrior".into(),
        ending: ending.into(),
        record: match ending {
            "the_cart_road" => "Left the showcase by the cart road, empty-handed.".into(),
            _ => String::new(),
        },
        score: None,
    }
}

/// `n` who left by the cart road (a loss), the most recent first: `D<n-1>` ... `D0`.
fn many_departed(n: usize) -> Vec<Departed> {
    (0..n)
        .rev()
        .map(|i| departed(&format!("D{i}"), "the_cart_road"))
        .collect()
}

/// The words cut on level `level`'s graves and plinths, by cell, in English.
fn cut(w: &World, level: &str) -> BTreeMap<Pos, String> {
    let words = |arg| crate::messages::english_arg(w.content(), arg, "bare");
    (w.state.levels[level].graves.iter())
        .map(|(&p, arg)| (p, words(arg)))
        .collect()
}

/// The showcase mausoleum's burial ground.
fn mausoleum(content: &Content) -> crate::content::Burial {
    (content.level("mausoleum").and_then(|l| l.burial.clone())).expect("the mausoleum")
}

/// The id of the terrain at `p` on level `level`.
fn terrain_at(w: &World, level: &str, p: Pos) -> String {
    w.content()
        .terrain(w.state.levels[level].terrain[p])
        .id
        .clone()
}

#[test]
fn the_departed_stand_oldest_first_on_the_plinths_and_the_dead_lie_in_the_graves() {
    let mut w = crate::test_support::world("mausoleum");
    let hash = w.state_hash();
    let burial = mausoleum(w.content());
    assert_eq!((burial.plinths.len(), burial.places.len()), (12, 4));
    // The most recent first: Dun's row is no row; Bea won (a victory is never a statue).
    let gone = vec![
        departed("Dun", "no_such_row"),
        departed("Cyn", "the_cart_road"),
        departed("Bea", "stonebiters_road"),
        departed("Ann", "the_cart_road"),
    ];
    let dead = vec![
        Fallen {
            petrified: false,
            death: "Killed by a kobold".into(),
            ..fallen("Osk", "halfling")
        },
        fallen("Tamsin", "elf"),
    ];
    w.set_graveyard(dead, gone);
    let words = cut(&w, "mausoleum");
    let [first, second, third] = [0, 1, 2].map(|i| burial.plinths[i]);
    assert_eq!(terrain_at(&w, "mausoleum", first), "departed_statue");
    assert_eq!(terrain_at(&w, "mausoleum", second), "departed_statue");
    assert_eq!(terrain_at(&w, "mausoleum", third), "empty_plinth");
    // The oldest first, each with the next line.
    assert_eq!(
        words[&first],
        "Here stands Ann the human warrior, firm as stone at last, which they were not on the \
         cart road."
    );
    assert_eq!(
        words[&second],
        "Cyn the human warrior, who left the showcase by the cart road, empty-handed. The stone, \
         at least, will stay."
    );
    assert!(!words.contains_key(&third), "{words:?}");
    // The dead in the graves, never on a plinth; the petrified in neither.
    let plot = burial.places[0];
    assert_eq!(terrain_at(&w, "mausoleum", plot), "gravestone");
    assert!(words[&plot].starts_with("Here lies Osk"), "{words:?}");
    assert_eq!(terrain_at(&w, "mausoleum", burial.places[1]), "grave_plot");
    let all = words.values().cloned().collect::<Vec<_>>().join("\n");
    for name in ["Tamsin", "Bea", "Dun"] {
        assert!(!all.contains(name), "{name}: {all}");
    }
    for p in &burial.places {
        let text = words.get(p).map_or("", String::as_str);
        assert!(!text.contains("Ann") && !text.contains("Cyn"), "{text}");
    }
    // Decoration: out of the state hash.
    assert_eq!(w.state_hash(), hash, "the departed are not hashed");
    // Look mode reads a statue's words as a grave's, once seen.
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").pos = second.step(crate::geom::Dir::S);
    let w = World::from_state(w.content().clone(), (*w.state).clone()).expect("restored");
    let view = w.perception();
    let read = view.epitaph(second).expect("seen and read");
    let read = crate::messages::english_arg(w.content(), read, "bare");
    assert!(read.starts_with("Cyn"), "{read}");
}

#[test]
fn the_epitaphs_cycle_and_those_past_the_last_plinth_are_not_shown() {
    let mut w = crate::test_support::world("mausoleum");
    let burial = mausoleum(w.content());
    let lines = burial.departed_epitaphs.len();
    w.set_graveyard(Vec::new(), many_departed(burial.plinths.len() + 3));
    let words = cut(&w, "mausoleum");
    let opening = |i: usize| {
        let line = &burial.departed_epitaphs[i % lines];
        line.split("{name}").next().unwrap_or("").to_string()
    };
    for (n, p) in burial.plinths.iter().enumerate() {
        let text = &words[p];
        assert!(text.contains(&format!("D{n} ")), "{n}: {text}");
        assert!(text.starts_with(&opening(n)), "{n}: {text}");
    }
    let all = words.values().cloned().collect::<Vec<_>>().join("\n");
    let past = format!("D{} ", burial.plinths.len());
    assert!(!all.contains(&past), "{all}");
    // None of them opens the way down: only the dead do.
    let way = burial.stairs.as_ref().expect("a way down").pos;
    assert_eq!(terrain_at(&w, "mausoleum", way), "floor");
}

#[test]
fn the_departed_fill_the_chain_down_and_never_open_its_way() {
    // A crypt below the mausoleum, with two plinths and a plot.
    let content = (scene("").file(
        "campaigns/showcase/levels/mausoleum_crypt.toml",
        r#"name = "Test crypt"
map = '''
#####
#<PP#
#G..#
#####
'''
[burial]
chain = "mausoleum"
depth = 1
departed_epitaphs = ["Below: {name}."]
[legend]
"P" = "empty_plinth"
"G" = "grave_plot"
"<" = { terrain = "stairs_up", to = "mausoleum" }
"#,
    ))
    .content();
    let mut w = World::new(content.clone(), "mausoleum", None).expect("world");
    let crypt = (content
        .level("mausoleum_crypt")
        .and_then(|l| l.burial.clone()))
    .expect("crypt");
    let above = mausoleum(&content);
    w.set_graveyard(Vec::new(), many_departed(above.plinths.len() + 1));
    // The mausoleum full of statues, its way down still shut: the departed open nothing.
    let way = above.stairs.as_ref().expect("a way down").pos;
    assert_eq!(terrain_at(&w, "mausoleum", way), "floor");
    // The crypt made as the run reaches it: the next of them on its first plinth, in its words.
    let template = content.level("mausoleum_crypt").expect("crypt").clone();
    instantiate_level(&mut w.state, &content, &mut w.lights, &template);
    let words = cut(&w, "mausoleum_crypt");
    let next = format!("Below: D{} the human warrior.", above.plinths.len());
    assert_eq!(words[&crypt.plinths[0]], next);
    assert!(!words.contains_key(&crypt.plinths[1]), "{words:?}");
    // The dead fill the graves above, and that opens the way down.
    let dead: Vec<Fallen> = (0..above.places.len())
        .map(|i| Fallen {
            petrified: false,
            ..fallen(&format!("F{i}"), "elf")
        })
        .collect();
    w.set_graveyard(dead, many_departed(1));
    assert_eq!(terrain_at(&w, "mausoleum", way), "stairs_down");
    assert!(cut(&w, "mausoleum_crypt").is_empty());
}

#[test]
fn a_save_keeps_the_departed_and_their_statues() {
    let mut w = crate::test_support::world("mausoleum");
    w.set_graveyard(Vec::new(), many_departed(3));
    let content = w.content().clone();
    let loaded = crate::save::decode(&crate::save::encode(&w), content).expect("loads");
    assert_eq!(loaded.departed(), w.departed());
    assert_eq!(cut(&loaded, "mausoleum"), cut(&w, "mausoleum"));
    assert_eq!(loaded.state_hash(), w.state_hash());
    let plinth = mausoleum(w.content()).plinths[2];
    assert_eq!(terrain_at(&loaded, "mausoleum", plinth), "departed_statue");
}
