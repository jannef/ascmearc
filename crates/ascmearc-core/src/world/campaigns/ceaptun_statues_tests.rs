//! The winners' statues on Cēaptūn's square (#3224) and in the reeve's five cellars below it
//! (#3225; `docs/design/winners-statues.md` §3 to §6): twenty-one pedestals either side of the
//! north-south road across the square (#3300), the head one where the north road comes onto it; the first winner ever on the head pedestal whatever came after, the rest by
//! score on the others (the highest first, a winner without a score below every scored one, ties
//! the oldest first) and on down the cellars, thirty a cellar; each statue keeping its words;
//! only winners; a way down that opens only when the winners outnumber the pedestals down to it,
//! none below the fifth cellar, so past it the lowest scores are not shown; and all of it out of
//! the state hash and kept by a save.

use crate::action::parse_actions;
use crate::content::{Burial, ContentFiles};
use crate::replay::Replay;
use crate::test_support::run as act;
use crate::world::*;
use std::sync::LazyLock;

/// The head pedestal, beside the north road where it comes onto the square.
const HEAD: Pos = Pos::new(44, 11);
/// The way down to the cellars, in the south-east corner of the reeve's house.
const TRAPDOOR: Pos = Pos::new(63, 27);
/// The chain: the square, then the reeve's cellars, the deepest last.
const CHAIN: [&str; 6] = [
    "ceaptun",
    "ceaptun_cellar_01",
    "ceaptun_cellar_02",
    "ceaptun_cellar_03",
    "ceaptun_cellar_04",
    "ceaptun_cellar_05",
];
/// The win over Beorggeat, and its record as the app gives it in English.
const OVER: (&str, &str) = (
    "over_beorggeat",
    "Left the Ascmearc over Beorggeat with the ducal ring.",
);
/// A phrase of each line of the square's words, in their order.
const LINES: [&str; 3] = [
    "Cēaptūn remembers",
    "did what the reeve could not",
    "this one it gave back",
];

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// A run in Cēaptūn given the graveyard's dead and departed.
fn town_with(content: &Arc<Content>, fallen: Vec<Fallen>, departed: Vec<Departed>) -> World {
    let mut w = World::new(content.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    w.set_graveyard(fallen, departed);
    w
}

fn town(departed: Vec<Departed>) -> World {
    town_with(&CONTENT, Vec::new(), departed)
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

/// Winners `Victor0` (the first) to `Victor{n-1}` (the last), the most recent first as the
/// graveyard gives them, `Victor{k}` scoring `score(k)`.
fn scored(n: usize, score: impl Fn(usize) -> Option<u32>) -> Vec<Departed> {
    (0..n)
        .rev()
        .map(|k| Departed {
            score: score(k),
            ..departed(&format!("Victor{k}"), OVER)
        })
        .collect()
}

/// The winners' numbers on the first `n` other pedestals, in row order.
fn standing(w: &World, n: usize) -> Vec<Option<usize>> {
    (burial().victor_plinths.iter().take(n))
        .map(|p| words(w, *p).as_deref().and_then(winner))
        .collect()
}

/// `n` winners, the most recent first: `Victor0` won first, `Victor{n-1}` last.
fn winners(n: usize) -> Vec<Departed> {
    (0..n)
        .rev()
        .map(|i| departed(&format!("Victor{i}"), OVER))
        .collect()
}

fn burial() -> &'static Burial {
    burial_of("ceaptun")
}

fn burial_of(level: &str) -> &'static Burial {
    (CONTENT.level(level).and_then(|l| l.burial.as_ref())).expect("a burial ground")
}

/// The words cut on the pedestal at `p`, in English.
fn words(w: &World, p: Pos) -> Option<String> {
    words_in(w, "ceaptun", p)
}

/// The words cut on the pedestal at `p` of level `level`, in English.
fn words_in(w: &World, level: &str, p: Pos) -> Option<String> {
    let arg = w.state.levels[level].graves.get(&p)?;
    Some(crate::messages::english_arg(w.content(), arg, "bare"))
}

/// The winners' numbers on level `level`'s pedestals, in row order.
fn standing_in(w: &World, level: &str) -> Vec<Option<usize>> {
    (burial_of(level).victor_plinths.iter())
        .map(|p| words_in(w, level, *p).as_deref().and_then(winner))
        .collect()
}

/// The number of the winner whose words these are: `k` for `Victor{k}`.
fn winner(text: &str) -> Option<usize> {
    let at = text.find("Victor")? + "Victor".len();
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn terrain(w: &World, p: Pos) -> &str {
    let level = &w.state.levels["ceaptun"];
    w.content().terrain(level.terrain[p]).id.as_str()
}

#[test]
fn twenty_one_bare_pedestals_on_the_square_the_head_one_by_the_north_road() {
    let b = burial();
    assert_eq!(b.first_plinth, Some(HEAD));
    // Every other cell either side of the road (x 45 and 46).
    let sides = |west: i32| (west..=44).step_by(2).chain((47..=55).step_by(2));
    let north = sides(34).filter(|&x| x != HEAD.x);
    let south = sides(36);
    let others: Vec<Pos> = (north.map(|x| Pos::new(x, 11)))
        .chain(south.map(|x| Pos::new(x, 20)))
        .collect();
    assert_eq!(b.victor_plinths, others, "row order");
    assert!(b.places.is_empty() && b.plinths.is_empty());
    let w = town(Vec::new());
    for p in others.iter().chain([&HEAD]) {
        assert_eq!(terrain(&w, *p), "empty_pedestal", "{p}");
        assert_eq!(words(&w, *p), None, "{p}");
    }
}

#[test]
fn the_first_winner_stands_on_the_head_pedestal_however_many_came_after() {
    for n in [1, 22, 200] {
        let w = town(winners(n));
        assert_eq!(terrain(&w, HEAD), "victor_statue", "{n}");
        let on_head = words(&w, HEAD).expect("words");
        assert!(
            on_head.contains("Victor0 the human warrior"),
            "{n}: {on_head}"
        );
    }
}

#[test]
fn the_highest_score_stands_on_the_first_other_pedestal_and_the_first_winner_on_the_head() {
    // The first winner scores least of all, and keeps the head pedestal.
    let scores = [1, 10, 40, 20, 30];
    let w = town(scored(5, |k| Some(scores[k])));
    assert!(words(&w, HEAD).expect("words").contains("Victor0 "));
    assert_eq!(standing(&w, 5), [Some(2), Some(4), Some(3), Some(1), None]);
}

#[test]
fn a_winner_without_a_score_stands_below_every_scored_one_and_ties_go_oldest_first() {
    let scores = [Some(9), None, Some(5), Some(5), None];
    let w = town(scored(5, |k| scores[k]));
    assert_eq!(standing(&w, 5), [Some(2), Some(3), Some(1), Some(4), None]);
}

#[test]
fn with_the_square_full_the_lowest_score_has_no_place_on_it() {
    // Twenty-two winners, each later one scoring less: the last has no place on the square.
    let w = town(scored(22, |k| Some(1000 - k as u32)));
    let others = &burial().victor_plinths;
    assert_eq!(words(&w, others[0]).as_deref().and_then(winner), Some(1));
    assert_eq!(words(&w, others[19]).as_deref().and_then(winner), Some(20));
    let shown =
        (others.iter().chain([&HEAD])).filter_map(|p| words(&w, *p).as_deref().and_then(winner));
    assert!(!shown.into_iter().any(|k| k == 21));
}

#[test]
fn a_statue_keeps_its_words_as_newer_winners_push_it_along() {
    for n in [5, 9, 21] {
        let w = town(winners(n));
        for p in (burial().victor_plinths.iter()).chain([&HEAD]) {
            let Some(text) = words(&w, *p) else { continue };
            let k = winner(&text).expect("a winner's number");
            assert!(text.contains(LINES[k % LINES.len()]), "{n}, {k}: {text}");
            if k.is_multiple_of(LINES.len()) {
                assert!(
                    text.contains("who left the Ascmearc over Beorggeat with the ducal ring."),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn only_winners_stand_on_the_pedestals() {
    let dead = vec![Fallen {
        name: "Tamsin".into(),
        race: "elf".into(),
        class: "bard".into(),
        petrified: false,
        death: "Killed by a kobold in Fyrdelf 3".into(),
    }];
    let others = vec![
        departed(
            "Coward",
            (
                "the_road_home",
                "Left the Ascmearc over Beorggeat without the ring.",
            ),
        ),
        departed("Nobody", ("no_such_ending", "")),
    ];
    let w = town_with(&CONTENT, dead, others);
    for p in (burial().victor_plinths.iter()).chain([&HEAD]) {
        assert_eq!(terrain(&w, *p), "empty_pedestal", "{p}");
        assert_eq!(words(&w, *p), None, "{p}");
    }
    // The exile stands there too: a victory by another road.
    let exile = departed(
        "Wynn",
        (
            "the_ring_in_exile",
            "Left the Ascmearc, where the last duke still holds his court, with the ducal ring.",
        ),
    );
    let w = town(vec![exile]);
    assert!(words(&w, HEAD).is_some_and(|t| t.contains("Wynn ")));
}

#[test]
fn the_statues_are_out_of_the_hash_and_a_replay_verifies_without_them() {
    let bare = town(Vec::new());
    let mut w = town(winners(200));
    assert_eq!(w.state_hash(), bare.state_hash());
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:N*3 wait*3 move:S*3").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies with no graveyard");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn a_save_keeps_the_statues() {
    let w = town(winners(30));
    let loaded = crate::save::decode(&crate::save::encode(&w), CONTENT.clone()).expect("loads");
    for p in (burial().victor_plinths.iter()).chain([&HEAD]) {
        assert_eq!(words(&loaded, *p), words(&w, *p), "{p}");
        assert_eq!(terrain(&loaded, *p), terrain(&w, *p), "{p}");
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// Where level `level`'s open way down leads: its stairs and their link (`None` while shut).
fn way_down_of<'w>(w: &'w World, level: &str) -> Option<&'w str> {
    let at = burial_of(level).stairs.as_ref().expect("a way down").pos;
    let state = &w.state.levels[level];
    let link = (state.record.stairs.iter()).find(|s| s.pos == at)?;
    assert!(w.content().terrain(state.terrain[at]).stairs.is_some());
    link.to.as_deref()
}

/// Whether the reeve's way down is open: its roofed stairs, and a link to the first cellar.
fn way_down(w: &World) -> Option<&str> {
    let to = way_down_of(w, "ceaptun")?;
    let level = &w.state.levels["ceaptun"];
    assert_eq!(terrain(w, TRAPDOOR), "cellar_stairs");
    assert!(
        w.content().terrain(level.terrain[TRAPDOOR]).roofed,
        "under the roof"
    );
    Some(to)
}

/// The run in Cēaptūn given `departed`, gone to level `level` of the chain.
fn in_level(departed: Vec<Departed>, level: &str) -> World {
    let mut w = town(departed);
    if level != "ceaptun" {
        w.travel(level, None).expect("the cellar");
    }
    w
}

#[test]
fn below_the_square_are_five_quiet_cellars_of_thirty_pedestals() {
    assert_eq!(CONTENT.burial_chain("ceaptun"), CHAIN);
    let square = burial().stairs.as_ref().expect("the reeve's way down");
    assert_eq!(
        (square.pos, square.to.as_deref()),
        (TRAPDOOR, Some(CHAIN[1]))
    );
    for (depth, id) in CHAIN.iter().enumerate().skip(1) {
        let b = burial_of(id);
        assert_eq!(usize::from(b.depth), depth, "{id}");
        assert_eq!(b.victor_plinths.len(), 30, "{id}");
        assert!(
            b.places.is_empty() && b.plinths.is_empty(),
            "{id}: winners only"
        );
        assert_eq!(b.first_plinth, None, "{id}");
        let level = CONTENT.level(id).expect("the level");
        assert!(level.spawning.is_none(), "{id}: no danger");
        assert!(level.creatures.is_empty(), "{id}: nobody");
        let up = (level.stairs.iter()).find(|s| s.to.as_deref() == Some(CHAIN[depth - 1]));
        assert!(up.is_some(), "{id}: stairs up to the level above");
        let down = b.stairs.as_ref().map(|s| s.to.as_deref());
        match CHAIN.get(depth + 1) {
            Some(next) => assert_eq!(down, Some(Some(*next)), "{id}"),
            None => assert_eq!(down, None, "{id}: the deepest has no way down"),
        }
    }
}

#[test]
fn the_victors_way_down_opens_only_when_the_winners_outnumber_the_pedestals() {
    let full = town(winners(21));
    assert_eq!(way_down(&full), None, "21 winners fill the square");
    assert_eq!(terrain(&full, TRAPDOOR), "plank_floor");
    assert_eq!(way_down(&town(winners(22))), Some(CHAIN[1]));
}

#[test]
fn each_cellars_way_down_opens_one_winner_past_its_last_pedestal() {
    for depth in 1..CHAIN.len() - 1 {
        let id = CHAIN[depth];
        let full = 21 + 30 * depth;
        assert_eq!(way_down_of(&in_level(winners(full), id), id), None, "{id}");
        let past = in_level(winners(full + 1), id);
        assert_eq!(way_down_of(&past, id), Some(CHAIN[depth + 1]), "{id}");
    }
}

#[test]
fn the_dead_never_open_the_victors_way_down() {
    let dead = (0..100)
        .map(|i| Fallen {
            name: format!("Dead{i}"),
            race: "human".into(),
            class: "warrior".into(),
            petrified: false,
            death: String::new(),
        })
        .collect();
    let w = town_with(&CONTENT, dead, Vec::new());
    assert_eq!(way_down(&w), None);
}

#[test]
fn the_twenty_second_winner_stands_in_the_first_cellar_down_the_reeves_trapdoor() {
    // Each later winner scores less: the last has no place on the square.
    let mut w = town(scored(22, |k| Some(1000 - k as u32)));
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").pos = TRAPDOOR;
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, CHAIN[1]);
    let mut first = vec![Some(21)];
    first.resize(30, None);
    assert_eq!(standing_in(&w, CHAIN[1]), first);
}

#[test]
fn the_cellars_hold_the_next_scores_after_the_square_the_highest_first() {
    // Each later winner scores more, the first least: the square holds the twenty newest, the
    // first cellar the thirty before them, the second the rest down to the second winner.
    let mut w = town(scored(80, |k| Some(k as u32)));
    assert!(words(&w, HEAD).expect("words").contains("Victor0 "));
    w.travel(CHAIN[1], None).expect("the first cellar");
    let first: Vec<_> = (30..=59).rev().map(Some).collect();
    assert_eq!(standing_in(&w, CHAIN[1]), first);
    w.travel(CHAIN[2], None).expect("the second cellar");
    let mut second: Vec<_> = (1..=29).rev().map(Some).collect();
    second.push(None);
    assert_eq!(standing_in(&w, CHAIN[2]), second);
}

#[test]
fn a_statue_in_the_cellars_keeps_its_line_as_newer_winners_push_it_down() {
    for n in [60, 90] {
        let mut w = town(winners(n));
        for id in &CHAIN[1..4] {
            w.travel(id, None).expect("the cellar");
            let lines = &burial_of(id).departed_epitaphs;
            for p in &burial_of(id).victor_plinths {
                let Some(text) = words_in(&w, id, *p) else {
                    continue;
                };
                let k = winner(&text).expect("a winner's number");
                let line = (lines[k % lines.len()]
                    .replace("{name}", &format!("Victor{k} the human warrior")))
                .replace(
                    "{ending}",
                    "left the Ascmearc over Beorggeat with the ducal ring.",
                );
                assert_eq!(text, line, "{n}, {id}, {k}");
            }
        }
    }
}

#[test]
fn past_the_fifth_cellar_the_lowest_scores_are_not_shown_and_never_the_first() {
    // The first winner scores least of all; every later one less than the one before.
    let mut w = town(scored(200, |k| {
        Some(if k == 0 { 0 } else { 1000 - k as u32 })
    }));
    let mut shown: Vec<usize> = (burial().victor_plinths.iter().chain([&HEAD]))
        .filter_map(|p| words(&w, *p).as_deref().and_then(winner))
        .collect();
    for id in &CHAIN[1..] {
        w.travel(id, None).expect("the cellar");
        shown.extend(standing_in(&w, id).into_iter().flatten());
    }
    shown.sort_unstable();
    assert_eq!(shown, (0..=170).collect::<Vec<_>>());
    let deepest = &w.state.levels[CHAIN[5]].record.stairs;
    assert!(
        deepest.iter().all(|s| s.to.as_deref() == Some(CHAIN[4])),
        "the fifth cellar leads only up: {deepest:?}"
    );
}

#[test]
fn the_cellars_statues_are_out_of_the_hash() {
    let bare = in_level(Vec::new(), CHAIN[3]);
    let full = in_level(winners(200), CHAIN[3]);
    assert_eq!(full.state_hash(), bare.state_hash());
}
