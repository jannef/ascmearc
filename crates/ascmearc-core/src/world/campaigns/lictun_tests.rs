//! Līctūn, Cēaptūn's churchyard by the south road, and its crypts (#1258, #1682): the way in from
//! its map cell, its square of the walk, nobody but the sexton and nothing coming, Old Dudda's words, the
//! ten old graves and the forty plots, the run's dead laid oldest first (never the petrified), the
//! way down opening once a level is full, the crypts filled in turn, all out of the state hash and
//! kept by a save, and a replay verified without the graveyard.

use crate::action::parse_actions;
use crate::content::{Burial, ContentFiles, Stance};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

/// Līctūn's cell on the overworld, beside the south road.
const YARD_CELL: Pos = Pos::new(19, 32);
/// The chain's levels, the yard first.
const CHAIN: [&str; 21] = [
    "lictun",
    "lictun_crypt_01",
    "lictun_crypt_02",
    "lictun_crypt_03",
    "lictun_crypt_04",
    "lictun_crypt_05",
    "lictun_crypt_06",
    "lictun_crypt_07",
    "lictun_crypt_08",
    "lictun_crypt_09",
    "lictun_crypt_10",
    "lictun_crypt_11",
    "lictun_crypt_12",
    "lictun_crypt_13",
    "lictun_crypt_14",
    "lictun_crypt_15",
    "lictun_crypt_16",
    "lictun_crypt_17",
    "lictun_crypt_18",
    "lictun_crypt_19",
    "lictun_crypt_20",
];

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// A run of the Ascmearc on the yard's cell (put there, no time passing).
fn on_the_cell() -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, &format!("goto:{},{}", YARD_CELL.x, YARD_CELL.y));
    w
}

/// A run of the Ascmearc in the yard, given `graveyard` as the run begins: the yard made as a
/// level of its own (put there, as a run that starts in it has it), so its cells are its map's.
/// On the walk it is stamped in its square (`world/levels/placed_tests.rs`).
fn yard(graveyard: Vec<Fallen>) -> World {
    let mut w = on_the_cell();
    w.set_graveyard(graveyard, Vec::new());
    w.travel("lictun", None).expect("in the yard");
    w.perceive(&mut Vec::new());
    assert_eq!(w.state.current_level, "lictun");
    w
}

fn fallen(name: &str, race: &str, death: &str) -> Fallen {
    Fallen {
        name: name.into(),
        race: race.into(),
        class: "warrior".into(),
        petrified: false,
        death: death.into(),
    }
}

/// `n` of the dead, the most recent first: `Hero{n-1}` died first.
fn many(n: usize) -> Vec<Fallen> {
    (0..n)
        .rev()
        .map(|i| {
            fallen(
                &format!("Hero{i}"),
                "dwarf",
                "Killed by a kobold in Fyrdelf 3",
            )
        })
        .collect()
}

fn burial(level: &str) -> &'static Burial {
    CONTENT
        .level(level)
        .and_then(|l| l.burial.as_ref())
        .expect("a burial ground")
}

fn graves(w: &World, level: &str) -> BTreeMap<Pos, String> {
    let words = |arg| crate::messages::english_arg(w.content(), arg, "bare");
    (w.state.levels[level].graves.iter())
        .map(|(&p, arg)| (p, words(arg)))
        .collect()
}

/// Whether level `level`'s way down is open in `w`.
fn open(w: &World, level: &str) -> bool {
    let at = burial(level).stairs.as_ref().expect("a way down").pos;
    let state = &w.state.levels[level];
    state.record.stairs.iter().any(|s| s.pos == at)
        && CONTENT.terrain(state.terrain[at]).stairs.is_some()
}

/// Takes level `from`'s open way down.
fn go_down(w: &mut World, from: &str) {
    let at = burial(from).stairs.as_ref().expect("a way down").pos;
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").pos = at;
    act(w, "descend");
}

#[test]
fn stepping_onto_the_yards_cell_says_the_way_in_is_here() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    let north = YARD_CELL.step(Dir::N);
    act(&mut w, &format!("goto:{},{} move:S", north.x, north.y));
    assert_eq!(texts(&w).last().unwrap(), "The way into Līctūn is here.");
}

#[test]
fn descending_on_the_yards_cell_comes_down_in_its_square_of_the_walk() {
    let mut w = on_the_cell();
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
    assert_eq!(
        crate::chunk::Chunk::of(w.player_pos()),
        crate::chunk::Chunk::new(YARD_CELL.x, YARD_CELL.y)
    );
}

#[test]
fn arriving_in_the_yard_says_what_it_is() {
    let w = yard(Vec::new());
    assert!(
        texts(&w)
            .iter()
            .any(|l| l.starts_with("Līctūn, Cēaptūn's churchyard"))
    );
}

#[test]
fn the_yard_has_no_way_down_while_it_has_room() {
    let w = yard(Vec::new());
    assert!(
        w.state.current().record.stairs.is_empty(),
        "no way down yet"
    );
}

#[test]
fn nobody_but_the_sexton_and_nothing_comes() {
    let mut w = yard(Vec::new());
    let player = w.state.player;
    let others: Vec<ActorId> = (w.state.actors.values())
        .filter(|a| a.level == "lictun" && a.id != player)
        .map(|a| a.id)
        .collect();
    assert_eq!(others.len(), 1, "the sexton alone");
    let dudda = others[0];
    assert_eq!(w.state.actors[&dudda].rare().npc.as_deref(), Some("dudda"));
    assert_ne!(w.stance(dudda, player), Stance::Hostile);
    assert_eq!(w.danger("lictun"), 0, "nothing comes to the yard");
    assert!(
        w.topics(dudda).is_empty(),
        "no topics, no quest, no service"
    );
    // He talks: one of his lines.
    let at = w.state.actors[&dudda].pos;
    let id = w.state.player;
    let beside = (Dir::ALL.into_iter())
        .map(|d| at.step(d))
        .find(|&p| {
            let level = &w.state.levels["lictun"];
            CONTENT.terrain(level.terrain[p]).walkable && w.state.actor_at("lictun", p).is_none()
        })
        .expect("room beside him");
    w.state.actors.get_mut(&id).expect("player").pos = beside;
    w.perceive(&mut Vec::new());
    let to = (Dir::ALL.into_iter())
        .find(|d| beside.step(*d) == at)
        .expect("a way to him");
    let before = texts(&w).len();
    act(&mut w, &format!("chat:{to}"));
    assert!(
        texts(&w)[before].starts_with("Old Dudda says: \""),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn the_chain_is_the_yard_then_its_crypts_each_quiet_with_room_for_statues() {
    assert_eq!(CONTENT.burial_chain("lictun"), CHAIN);
    for (depth, id) in CHAIN.iter().enumerate() {
        let b = burial(id);
        assert_eq!((b.chain.as_str(), usize::from(b.depth)), ("lictun", depth));
        let level = CONTENT.level(id).expect("the level");
        assert!(level.spawning.is_none(), "{id}: no danger");
        assert!(level.creatures.len() <= 1, "{id}: nobody but the sexton");
        let stairs = b.stairs.as_ref().expect("a way down");
        assert_eq!(stairs.to.as_deref(), CHAIN.get(depth + 1).copied(), "{id}");
        if depth > 0 {
            assert!(
                (10..=40).contains(&b.places.len()),
                "{id}: {}",
                b.places.len()
            );
            assert!(b.statue_places.len() >= 4, "{id}: room for statues");
            let up = (level.stairs.iter()).find(|s| s.to.as_deref() == Some(CHAIN[depth - 1]));
            assert!(up.is_some(), "{id}: stairs up to the level above");
        }
    }
    let yard = burial("lictun");
    assert_eq!((yard.places.len(), yard.epitaphs.len()), (40, 10));
}

#[test]
fn ten_old_graves_and_forty_empty_plots_without_a_graveyard() {
    let w = yard(Vec::new());
    let cut = graves(&w, "lictun");
    let written: BTreeMap<Pos, String> = (burial("lictun").epitaphs.iter())
        .map(|(&p, (_, words))| (p, words.clone()))
        .collect();
    assert_eq!(cut, written, "the town's own, as written");
    assert!(
        cut.values()
            .any(|t| t.starts_with("Here lies Ælfric atte Welle"))
    );
    let level = &w.state.levels["lictun"];
    for p in &burial("lictun").places {
        assert_eq!(CONTENT.terrain(level.terrain[*p]).id, "grave_plot", "{p}");
    }
    assert!(!open(&w, "lictun"));
}

/// Three of the dead, the most recent first: Osk, Brakka (petrified), and Tamsin (no class).
fn three_dead() -> Vec<Fallen> {
    let mut dead = vec![
        fallen(
            "Osk",
            "halfling",
            "Killed by a goblin in Cealdhlāw 2, The Ascmearc",
        ),
        Fallen {
            petrified: true,
            death: "Turned to stone".into(),
            ..fallen("Brakka", "dwarf", "")
        },
        fallen("Tamsin", "elf", ""),
    ];
    dead[2].class = String::new();
    dead
}

#[test]
fn the_oldest_dead_takes_the_first_plot() {
    let w = yard(three_dead());
    let places = &burial("lictun").places;
    assert_eq!(
        graves(&w, "lictun")[&places[0]],
        "Here lies Tamsin the elf, taken before their time."
    );
}

#[test]
fn the_next_dead_takes_the_next_plot_in_the_words_of_their_death() {
    let w = yard(three_dead());
    let places = &burial("lictun").places;
    assert_eq!(
        graves(&w, "lictun")[&places[1]],
        "Here lies Osk the halfling warrior, killed by a goblin in Cealdhlāw 2, The Ascmearc."
    );
}

#[test]
fn the_petrified_take_no_plot() {
    let w = yard(three_dead());
    let places = &burial("lictun").places;
    let cut = graves(&w, "lictun");
    assert!(!cut.contains_key(&places[2]), "Brakka is a statue's");
    assert_eq!(cut.len(), burial("lictun").epitaphs.len() + 2);
}

#[test]
fn a_saves_graves_read_the_same_once_loaded() {
    let w = yard(three_dead());
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(graves(&loaded, "lictun"), graves(&w, "lictun"));
}

#[test]
fn a_filled_plot_is_a_gravestone_and_an_empty_one_stays_a_plot() {
    let w = yard(three_dead());
    let places = &burial("lictun").places;
    let level = &w.state.levels["lictun"];
    let at = |p: Pos| CONTENT.terrain(level.terrain[p]).id.as_str();
    assert_eq!((at(places[0]), at(places[1])), ("gravestone", "gravestone"));
    assert_eq!(at(places[2]), "grave_plot");
}

#[test]
fn the_player_reads_an_epitaph_beside_it() {
    let mut w = yard(three_dead());
    let places = &burial("lictun").places;
    let cut = graves(&w, "lictun");
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").pos = places[0].step(Dir::N);
    w.perceive(&mut Vec::new());
    assert_eq!(
        (w.perception().epitaph(places[0])).map(|a| crate::messages::english_arg(
            w.content(),
            a,
            "bare"
        )),
        Some(cut[&places[0]].clone())
    );
}

/// The graves' words on level `level`, in the order of its places.
fn names(w: &World, level: &str) -> Vec<String> {
    let cut = graves(w, level);
    (burial(level).places.iter())
        .filter_map(|p| cut.get(p).cloned())
        .collect()
}

/// How many of the dead fill the yard and every crypt above `level` in the chain.
fn above(level: &str) -> usize {
    (CHAIN.iter())
        .take_while(|id| **id != level)
        .map(|id| burial(id).places.len())
        .sum()
}

/// The yard with enough dead to fill it and every crypt but the deepest, and one more for that.
fn every_crypt_filled() -> World {
    yard(many(above(CHAIN[CHAIN.len() - 1]) + 1))
}

#[test]
fn with_one_plot_left_the_yard_has_no_way_down() {
    let places = burial("lictun").places.len();
    assert!(!open(&yard(many(places - 1)), "lictun"));
}

#[test]
fn a_full_yard_opens_the_way_down() {
    let places = burial("lictun").places.len();
    assert!(open(&yard(many(places)), "lictun"));
}

#[test]
fn a_full_yard_holds_the_oldest_dead_in_order() {
    let w = yard(many(burial("lictun").places.len() + 1));
    let in_yard = names(&w, "lictun");
    assert_eq!(in_yard.len(), burial("lictun").places.len());
    assert!(
        in_yard[0].starts_with("Here lies Hero0 the dwarf warrior,"),
        "{in_yard:?}"
    );
    let last = in_yard.len() - 1;
    assert!(
        in_yard[last].starts_with(&format!("Here lies Hero{last} ")),
        "{in_yard:?}"
    );
}

#[test]
fn a_petrified_one_among_the_dead_takes_no_place() {
    let mut dead = many(burial("lictun").places.len());
    dead.insert(
        5,
        Fallen {
            petrified: true,
            ..fallen("Stone", "dwarf", "Turned to stone")
        },
    );
    let w = yard(dead);
    assert!(open(&w, "lictun"));
    assert!(!(names(&w, "lictun").iter()).any(|n| n.contains("Stone")));
}

#[test]
fn down_from_a_full_yard_is_its_first_crypt() {
    let mut w = yard(many(burial("lictun").places.len()));
    go_down(&mut w, "lictun");
    assert_eq!(w.state.current_level, CHAIN[1]);
    assert!(
        texts(&w)
            .iter()
            .any(|t| t == "You descend the stairs to Līctūn crypt 1."),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn each_crypt_takes_the_dead_next_in_order_and_fills_before_the_next() {
    let mut w = every_crypt_filled();
    for id in &CHAIN[1..CHAIN.len() - 1] {
        w.travel(id, None).expect("the crypt");
        let here = names(&w, id);
        assert_eq!(here.len(), burial(id).places.len(), "{id}");
        assert!(
            here[0].starts_with(&format!("Here lies Hero{} ", above(id))),
            "{id}: {here:?}"
        );
        assert!(open(&w, id), "{id} full");
    }
}

#[test]
fn a_crypts_graves_are_cut_in_its_own_words() {
    let mut w = every_crypt_filled();
    for id in &CHAIN[1..CHAIN.len() - 1] {
        w.travel(id, None).expect("the crypt");
        let words = burial(id)
            .epitaph
            .as_deref()
            .unwrap_or("Here lies {name}, {death}.");
        let tail = &words[words.find("{death}").expect("{death}") + "{death}".len()..];
        let here = names(&w, id);
        assert!(here[0].ends_with(tail), "{id}: {here:?}");
    }
}

#[test]
fn a_filled_crypts_graves_are_all_cut() {
    let mut w = yard(many(above(CHAIN[2])));
    w.travel(CHAIN[1], None).expect("the first crypt");
    let level = &w.state.levels[CHAIN[1]];
    for p in &burial(CHAIN[1]).places {
        assert!(CONTENT.terrain(level.terrain[*p]).grave, "{p} filled");
    }
}

#[test]
fn the_deepest_crypt_takes_whoever_is_left() {
    let mut w = every_crypt_filled();
    let deepest = CHAIN[CHAIN.len() - 1];
    w.travel(deepest, None).expect("the deepest");
    let last = names(&w, deepest);
    assert_eq!(last.len(), 1);
    assert!(last[0].starts_with(&format!("Here lies Hero{} ", above(deepest))));
}

#[test]
fn the_deepest_crypts_way_down_never_opens() {
    let mut w = yard(many(CHAIN.iter().map(|id| burial(id).places.len()).sum()));
    let deepest = CHAIN[CHAIN.len() - 1];
    w.travel(deepest, None).expect("the deepest");
    assert!(!open(&w, deepest), "the deepest's way down leads nowhere");
}

#[test]
fn up_from_a_crypt_arrives_on_the_way_down_above() {
    let mut w = yard(many(burial("lictun").places.len()));
    go_down(&mut w, "lictun");
    act(&mut w, "ascend");
    assert_eq!(
        (w.state.current_level.as_str(), w.player_pos()),
        (
            "lictun",
            burial("lictun").stairs.as_ref().expect("way down").pos
        )
    );
}

#[test]
fn the_dead_are_out_of_the_state_hash() {
    let full = yard(many(45));
    assert!(open(&full, "lictun"));
    assert_eq!(full.state_hash(), yard(Vec::new()).state_hash());
}

#[test]
fn the_same_dead_are_laid_the_same_every_time() {
    assert_eq!(
        graves(&yard(many(45)), "lictun"),
        graves(&yard(many(45)), "lictun")
    );
}

/// The yard made with none of the dead, and then given `n` (as a replay's dump gives them).
fn given_late(n: usize) -> World {
    let mut late = on_the_cell();
    late.travel("lictun", None).expect("in the yard");
    late.perceive(&mut Vec::new());
    late.set_graveyard(many(n), Vec::new());
    late
}

#[test]
fn given_after_the_yard_was_made_they_are_laid_as_if_made_with_it() {
    assert_eq!(
        given_late(45).state.levels["lictun"],
        yard(many(45)).state.levels["lictun"]
    );
}

#[test]
fn a_save_keeps_the_dead_laid() {
    let late = given_late(45);
    let loaded = crate::save::decode(&crate::save::encode(&late), CONTENT.clone()).expect("loads");
    assert_eq!(loaded.state.levels["lictun"], late.state.levels["lictun"]);
}

#[test]
fn a_save_with_the_dead_hashes_the_same_once_loaded() {
    let late = given_late(45);
    let loaded = crate::save::decode(&crate::save::encode(&late), CONTENT.clone()).expect("loads");
    assert_eq!(loaded.state_hash(), late.state_hash());
}

#[test]
fn given_none_again_the_yard_is_as_made_without_them() {
    let mut late = given_late(45);
    late.set_graveyard(Vec::new(), Vec::new());
    assert!(!open(&late, "lictun"));
    assert_eq!(
        late.state.levels["lictun"],
        yard(Vec::new()).state.levels["lictun"]
    );
}

#[test]
fn the_yard_on_arrival() {
    let w = yard(many(3));
    let rows = dump::layer_rows(&w, Layer::View).join("\n");
    insta::with_settings!({ snapshot_path => "../../snapshots" }, {
        insta::assert_snapshot!("lictun_arrival", rows);
    });
}

#[test]
fn a_run_to_the_yard_replays_exactly_under_any_graveyard() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    w.set_graveyard(many(50), Vec::new());
    let mut replay = Replay::new(&w);
    let actions = format!(
        "goto:{},{} descend move:E*3 wait*5 move:E*12",
        YARD_CELL.x, YARD_CELL.y
    );
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    // The yard's way down is open where it is stamped on the walk.
    let at = burial("lictun").stairs.as_ref().expect("a way down").pos;
    let at = crate::test_support::placed_cell(&w, "lictun", at);
    assert!(
        w.state.current().stairs_at(at).is_some(),
        "open on the walk"
    );
    // Verified with no graveyard at all.
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
