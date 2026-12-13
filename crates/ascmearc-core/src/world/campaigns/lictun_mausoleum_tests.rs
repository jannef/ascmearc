//! Līctūn's mausoleum (#2759; `docs/design/first-victory.md` §5.6): those who left the Ascmearc
//! over Beorggeat without the ring stand on its nineteen plinths as statues, the oldest first;
//! the dead are never there and the departed never in a grave; a victory is never a statue; the
//! six lines of words cycle; and all of it is out of the state hash and kept by a save.

use crate::content::{Burial, ContentFiles};
use crate::test_support::run as act;
use crate::world::*;
use std::sync::LazyLock;

/// The walk from the pass to the yard's cell.
const WALK: &str = "move:E*6 move:S*4 move:E";
/// The loss over Beorggeat, and its record as the app gives it in English.
const HOME: (&str, &str) = (
    "the_road_home",
    "Left the Ascmearc over Beorggeat without the ring.",
);
/// A phrase of each line of the mausoleum's words, in their order.
const LINES: [&str; 6] = [
    "braver in stone than ever in the flesh",
    "It does not run.",
    "sure of the road home",
    "a whole skin instead",
    "looked the march in the eye",
    "would not make a stand",
];

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// A run of the Ascmearc in the yard (put there from its cell), given the graveyard's dead and departed as it begins.
fn yard(fallen: Vec<Fallen>, departed: Vec<Departed>) -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    w.set_graveyard(fallen, departed);
    act(&mut w, WALK);
    // The yard as a level of its own (on the walk it is stamped in its square, `placed_tests.rs`).
    w.travel("lictun", None).expect("in the yard");
    w.perceive(&mut Vec::new());
    assert_eq!(w.state.current_level, "lictun");
    w
}

fn departed(name: &str, (ending, record): (&str, &str)) -> Departed {
    Departed {
        name: name.into(),
        race: "human".into(),
        class: "warrior".into(),
        ending: ending.into(),
        record: record.into(),
        score: None,
    }
}

/// `n` who went home, the most recent first: `Coward{n-1}` left first.
fn left(n: usize) -> Vec<Departed> {
    (0..n)
        .rev()
        .map(|i| departed(&format!("Coward{i}"), HOME))
        .collect()
}

fn burial() -> &'static Burial {
    (CONTENT.level("lictun").and_then(|l| l.burial.as_ref())).expect("a burial ground")
}

/// The words cut on each filled plinth, in English.
fn statues(w: &World) -> Vec<(Pos, String)> {
    let level = &w.state.levels["lictun"];
    (burial().plinths.iter())
        .filter_map(|p| level.graves.get(p).map(|arg| (*p, arg)))
        .map(|(p, arg)| (p, crate::messages::english_arg(w.content(), arg, "bare")))
        .collect()
}

fn terrain(w: &World, p: Pos) -> &str {
    CONTENT
        .terrain(w.state.levels["lictun"].terrain[p])
        .id
        .as_str()
}

#[test]
fn nineteen_empty_plinths_in_a_roofed_house_with_its_name_on_the_door() {
    let b = burial();
    let floor = CONTENT.terrain_id("flagged_floor").expect("the floor");
    assert!(CONTENT.terrain(floor).roofed);
    assert_eq!((b.plinths.len(), b.departed_epitaphs.len()), (19, 6));
    let w = yard(Vec::new(), Vec::new());
    for &p in &b.plinths {
        assert_eq!(terrain(&w, p), "empty_plinth", "{p}");
        assert!(!w.state.levels["lictun"].graves.contains_key(&p), "{p}");
        // Under the roof: it stands on the roofed floor.
        let level = CONTENT.level("lictun").expect("Līctūn");
        assert_eq!(level.ground.get(&p), Some(&floor), "{p}");
    }
    let level = CONTENT.level("lictun").expect("Līctūn");
    let door = (level.places.values())
        .find(|place| place.name == "the mausoleum")
        .expect("the mausoleum, named");
    let note = door.note.as_deref().unwrap_or_default();
    assert!(note.starts_with("Those who came for the ring"), "{note}");
}

#[test]
fn the_departed_stand_oldest_first_and_the_dead_never_on_a_plinth() {
    let dead = vec![
        Fallen {
            name: "Brakka".into(),
            race: "dwarf".into(),
            class: "warrior".into(),
            petrified: true,
            death: "Turned to stone".into(),
        },
        Fallen {
            name: "Tamsin".into(),
            race: "elf".into(),
            class: "bard".into(),
            petrified: false,
            death: "Killed by a kobold in Fyrdelf 3".into(),
        },
    ];
    let w = yard(dead, vec![departed("Ricsige", HOME), departed("Æsc", HOME)]);
    let plinths = &burial().plinths;
    assert_eq!(
        statues(&w),
        vec![
            (
                plinths[0],
                "Here standeth Æsc the human warrior, braver in stone than ever in the flesh."
                    .to_string()
            ),
            (
                plinths[1],
                "Ricsige the human warrior, who left the Ascmearc over Beorggeat without the \
                 ring. The town raised this stone. It does not run."
                    .to_string()
            ),
        ]
    );
    assert_eq!(
        (terrain(&w, plinths[0]), terrain(&w, plinths[2])),
        ("departed_statue", "empty_plinth")
    );
    // The dead lie in the plots, the departed in none of them.
    let level = &w.state.levels["lictun"];
    let graves: Vec<String> = (burial().places.iter())
        .filter_map(|p| level.graves.get(p))
        .map(|arg| crate::messages::english_arg(w.content(), arg, "bare"))
        .collect();
    assert_eq!(graves.len(), 1, "Tamsin's; Brakka is a statue of stone");
    assert!(graves[0].contains("Tamsin"));
    // The player reads one from beside it.
    let mut w = w;
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").pos = plinths[0].step(Dir::S);
    w.perceive(&mut Vec::new());
    let read = (w.perception().epitaph(plinths[0]))
        .map(|a| crate::messages::english_arg(w.content(), a, "bare"));
    assert_eq!(read, Some(statues(&w)[0].1.clone()));
}

#[test]
fn a_victory_or_an_unknown_ending_is_never_a_statue() {
    let won = vec![
        departed("Ealdred", ("over_beorggeat", "")),
        departed("Wynn", ("the_ring_in_exile", "")),
        departed("Nobody", ("no_such_ending", "")),
    ];
    let w = yard(Vec::new(), won);
    assert!(statues(&w).is_empty());
    for &p in &burial().plinths {
        assert_eq!(terrain(&w, p), "empty_plinth", "{p}");
    }
}

#[test]
fn the_words_cycle_and_those_past_the_last_plinth_are_not_shown() {
    let w = yard(Vec::new(), left(25));
    let cut = statues(&w);
    assert_eq!(cut.len(), 19, "every plinth, and no more");
    for (n, (_, words)) in cut.iter().enumerate() {
        assert!(words.contains(&format!("Coward{n} ")), "{n}: {words}");
        assert!(words.contains(LINES[n % LINES.len()]), "{n}: {words}");
    }
    let shown = |name: &str| (cut.iter()).any(|(_, words)| words.contains(name));
    assert!(!shown("Coward19 ") && !shown("Coward24 "));
    // A full mausoleum opens no way down: only the dead do that.
    let at = burial().stairs.as_ref().expect("a way down").pos;
    assert!(
        w.state.levels["lictun"]
            .record
            .stairs
            .iter()
            .all(|s| s.pos != at)
    );
}

#[test]
fn the_departed_are_out_of_the_hash_and_a_save_keeps_them() {
    let full = yard(Vec::new(), left(25));
    assert_eq!(full.state_hash(), yard(Vec::new(), Vec::new()).state_hash());
    let loaded = crate::save::decode(&crate::save::encode(&full), CONTENT.clone()).expect("loads");
    assert_eq!(statues(&loaded), statues(&full));
    assert_eq!(loaded.state_hash(), full.state_hash());
    // Given after the yard was made: stood the same as made with them, and taken away, undone.
    let mut late = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut late, WALK);
    late.travel("lictun", None).expect("in the yard");
    late.perceive(&mut Vec::new());
    late.set_graveyard(Vec::new(), left(25));
    assert_eq!(late.state.levels["lictun"], full.state.levels["lictun"]);
    late.set_graveyard(Vec::new(), Vec::new());
    assert_eq!(
        late.state.levels["lictun"],
        yard(Vec::new(), Vec::new()).state.levels["lictun"]
    );
}
