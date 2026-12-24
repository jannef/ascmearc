//! Līctūn's mausoleum: those who left the Ascmearc
//! over Beorggeat without the ring stand on its nineteen plinths as statues, the oldest first;
//! the dead are never there and the departed never in a grave; a victory is never a statue; the
//! six lines of words cycle; and all of it is out of the state hash and kept by a save.

use crate::content::Burial;
use crate::test_support::{
    QUIET as CONTENT, level_of, placed_cell, quiet, run as act, stand_and_look,
};
use crate::world::*;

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

/// A run of the Ascmearc in the yard, stamped in its square of the walk, given the graveyard's
/// dead and departed as it begins.
fn yard(fallen: Vec<Fallen>, departed: Vec<Departed>) -> World {
    let mut w = quiet("ascmearc");
    w.set_graveyard(fallen, departed);
    act(&mut w, WALK);
    w.travel("lictun", None).expect("in the yard");
    w.perceive(&mut Vec::new());
    assert_eq!(w.state.here().id, "lictun");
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

/// The words cut on each filled plinth, in English, by its cell.
fn statues(w: &World) -> Vec<(Pos, String)> {
    let level = level_of(w, "lictun");
    (plinths(w).into_iter())
        .filter_map(|p| level.graves.get(&p).map(|arg| (p, arg)))
        .map(|(p, arg)| (p, crate::messages::english_arg(w.content(), arg, "bare")))
        .collect()
}

/// The plinths' cells.
fn plinths(w: &World) -> Vec<Pos> {
    let map = burial().plinths.iter();
    map.map(|p| placed_cell(w, "lictun", *p)).collect()
}

fn terrain(w: &World, p: Pos) -> &str {
    CONTENT
        .terrain(level_of(w, "lictun").terrain[p])
        .id
        .as_str()
}

#[test]
fn the_departed_stand_as_statues_oldest_first() {
    let w = yard(Vec::new(), two_departed());
    let plinths = plinths(&w);
    let words = [
        "Here standeth Æsc the human warrior, braver in stone than ever in the flesh.",
        "Ricsige the human warrior, who left the Ascmearc over Beorggeat without the ring. The \
         town raised this stone. It does not run.",
    ];
    let want = [0, 1].map(|n| (plinths[n], words[n].to_string()));
    assert_eq!(statues(&w), want);
    let kinds = (terrain(&w, plinths[0]), terrain(&w, plinths[2]));
    assert_eq!(kinds, ("departed_statue", "empty_plinth"));
}

/// Two who went home, the most recent first.
fn two_departed() -> Vec<Departed> {
    vec![departed("Ricsige", HOME), departed("Æsc", HOME)]
}

#[test]
fn the_dead_lie_in_the_plots_and_the_departed_in_none() {
    let tamsin = Fallen {
        name: "Tamsin".into(),
        race: "elf".into(),
        class: "bard".into(),
        petrified: false,
        death: "Killed by a kobold in Fyrdelf 3".into(),
    };
    let w = yard(vec![tamsin], two_departed());
    assert_eq!(statues(&w).len(), 2, "the departed alone");
    let level = level_of(&w, "lictun");
    let graves: Vec<String> = (burial().places.iter())
        .filter_map(|p| level.graves.get(&placed_cell(&w, "lictun", *p)))
        .map(|arg| crate::messages::english_arg(w.content(), arg, "bare"))
        .collect();
    assert_eq!(graves.len(), 1, "{graves:?}");
    assert!(graves[0].contains("Tamsin"));
}

#[test]
fn a_statues_words_are_read_from_beside_it() {
    let mut w = yard(Vec::new(), two_departed());
    let (plinth, words) = statues(&w)[0].clone();
    stand_and_look(&mut w, plinth.step(Dir::S));
    let read = (w.perception().epitaph(plinth))
        .map(|a| crate::messages::english_arg(w.content(), a, "bare"));
    assert_eq!(read, Some(words));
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
    for p in plinths(&w) {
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
    let at = placed_cell(&w, "lictun", at);
    assert!(level_of(&w, "lictun").stairs().all(|s| s.pos != at));
}

#[test]
fn the_departed_are_out_of_the_hash_and_a_save_keeps_them() {
    let full = yard(Vec::new(), left(25));
    assert_eq!(full.state_hash(), yard(Vec::new(), Vec::new()).state_hash());
    let loaded = crate::save::decode(&crate::save::encode(&full), CONTENT.clone()).expect("loads");
    assert_eq!(statues(&loaded), statues(&full));
    assert_eq!(loaded.state_hash(), full.state_hash());
    // Given after the yard was made: stood the same as made with them, and taken away, undone.
    let mut late = quiet("ascmearc");
    act(&mut late, WALK);
    late.travel("lictun", None).expect("in the yard");
    late.perceive(&mut Vec::new());
    late.set_graveyard(Vec::new(), left(25));
    assert_eq!(level_of(&late, "lictun"), level_of(&full, "lictun"));
    late.set_graveyard(Vec::new(), Vec::new());
    assert_eq!(
        level_of(&late, "lictun"),
        level_of(&yard(Vec::new(), Vec::new()), "lictun")
    );
}
