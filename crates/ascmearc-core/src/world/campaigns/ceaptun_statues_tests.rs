//! The winners' statues on Cēaptūn's square (#3224; `docs/design/winners-statues.md` §3 to §6):
//! twenty-one pedestals, the head one on the square's axis; the first winner ever on the head
//! pedestal whatever came after, the rest by score on the others (the highest first, a winner
//! without a score below every scored one, ties the oldest first); each statue keeping its
//! words; only winners; a victors' way down that opens only when the winners outnumber the
//! pedestals; and all of it out of the state hash and kept by a save.

use crate::action::parse_actions;
use crate::content::{Burial, ContentFiles};
use crate::replay::Replay;
use crate::world::*;
use std::sync::LazyLock;

/// The head pedestal, where the square's axis meets its north edge.
const HEAD: Pos = Pos::new(45, 11);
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
    (CONTENT.level("ceaptun").and_then(|l| l.burial.as_ref())).expect("a burial ground")
}

/// The words cut on the pedestal at `p`, in English.
fn words(w: &World, p: Pos) -> Option<String> {
    let arg = w.state.levels["ceaptun"].graves.get(&p)?;
    Some(crate::messages::english_arg(w.content(), arg, "bare"))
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
fn twenty_one_bare_pedestals_on_the_square_the_head_one_on_its_axis() {
    let b = burial();
    assert_eq!(b.first_plinth, Some(HEAD));
    let north = (35..=55).step_by(2).filter(|&x| x != HEAD.x);
    let south = (36..=54).step_by(2);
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
            "Left the Ascmearc with the ducal ring, the last duke still behind it.",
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

/// The town with a way down in the reeve's house and a cellar of two pedestals below it (the
/// cellars themselves are #3225's).
static WITH_CELLAR: LazyLock<Arc<Content>> = LazyLock::new(|| {
    const TOWN: &str = "campaigns/ascmearc/levels/ceaptun.toml";
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    let text = include_str!("../../../../../assets/campaigns/ascmearc/levels/ceaptun.toml");
    let (head, rest) = text.split_once("map = '''\n").expect("a map");
    let (map, tail) = rest.split_once("'''").expect("its end");
    let mut rows: Vec<Vec<char>> = map.lines().map(|r| r.chars().collect()).collect();
    assert_eq!(rows[27][63], 'p', "plank floor in the reeve's house");
    rows[27][63] = 'v';
    let map: String = rows
        .iter()
        .map(|r| r.iter().collect::<String>() + "\n")
        .collect();
    let tail = tail.replacen(
        "[legend]\n",
        "[legend]\n\"v\" = { terrain = \"plank_floor\", burial_stairs = \"cellar_stairs\" }\n",
        1,
    );
    files.insert(TOWN, &format!("{head}map = '''\n{map}'''{tail}"));
    files.insert(
        "campaigns/ascmearc/levels/ceaptun_cellar_01.toml",
        "name = \"Test cellar\"\nmap = '''\n#####\n#<VV#\n#####\n'''\n\n[burial]\n\
         chain = \"ceaptun\"\ndepth = 1\ndeparted_epitaphs = [\"{name}, who {ending}\"]\n\n\
         [legend]\n\"V\" = \"empty_pedestal\"\n\
         \"<\" = { terrain = \"stairs_up\", to = \"ceaptun\" }\n",
    );
    Arc::new(Content::load(&files).expect("the town with a cellar"))
});

/// Whether the reeve's way down is open: its stairs, and a link to the cellar.
fn way_down(w: &World) -> Option<&str> {
    let at = Pos::new(63, 27);
    let level = &w.state.levels["ceaptun"];
    let link = (level.record.stairs.iter()).find(|s| s.pos == at)?;
    assert_eq!(terrain(w, at), "cellar_stairs");
    assert!(
        w.content().terrain(level.terrain[at]).roofed,
        "under the roof"
    );
    link.to.as_deref()
}

#[test]
fn the_victors_way_down_opens_only_when_the_winners_outnumber_the_pedestals() {
    let at = |n| town_with(&WITH_CELLAR, Vec::new(), winners(n));
    let full = at(21);
    assert_eq!(way_down(&full), None, "21 winners fill the square");
    assert_eq!(terrain(&full, Pos::new(63, 27)), "plank_floor");
    assert_eq!(way_down(&at(22)), Some("ceaptun_cellar_01"));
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
    let w = town_with(&WITH_CELLAR, dead, Vec::new());
    assert_eq!(way_down(&w), None);
}
