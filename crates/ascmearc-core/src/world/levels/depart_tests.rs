//! Leaving by an ending (`depart.rs`): the showcase quarry's cart road, its rows met by what the
//! player carries and which uniques were slain, and a run that is over refusing every action.

use crate::action::Action;
use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::test_support::{run, said_text, world};
use crate::world::World;
use std::sync::Arc;

/// The cart road's cell in the quarry (`campaigns/showcase/levels/quarry.toml`).
const ROAD: Pos = Pos::new(3, 8);

/// The quarry run with the player moved onto `at`.
fn quarry_at(at: Pos) -> World {
    let mut w = world("quarry");
    put_player(&mut w, at);
    w
}

fn put_player(w: &mut World, at: Pos) {
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = at;
    w.perceive(&mut Vec::new());
}

/// The ids of the rows met where the player stands, best first.
fn here(w: &World) -> Vec<&str> {
    w.ending_here().iter().map(|e| e.id.as_str()).collect()
}

#[test]
fn depart_off_a_place_is_refused_with_no_time() {
    let mut w = world("quarry");
    let (turn, time, hash) = (w.state.turn, w.state.time, w.state_hash());
    assert!(here(&w).is_empty());
    assert_eq!(w.perception().departure(), None);
    let outcome = w.apply(&Action::Depart);
    assert!(!outcome.took_turn);
    assert_eq!((w.state.turn, w.state.time), (turn, time));
    assert!(w.ending().is_none() && !w.run_over());
    assert!(said_text(&w, "You see no way up here."));
    assert_ne!(w.state_hash(), hash, "only the message was added");
}

#[test]
fn without_the_unique_the_road_is_the_loss() {
    let mut w = quarry_at(ROAD);
    assert_eq!(here(&w), ["the_cart_road"]);
    let offered = w.perception().departure().map(|e| e.id.as_str());
    assert_eq!(offered, Some("the_cart_road"));
    let (turn, time) = (w.state.turn, w.state.time);
    w.apply(&Action::Depart);
    let ending = w.ending().expect("the run ended");
    assert_eq!(ending.id, "the_cart_road");
    assert_eq!((ending.turn, ending.time), (turn, time));
    assert_eq!(
        crate::test_support::place_text(&w, &ending.place),
        "The Quarry"
    );
    assert!(w.run_over() && w.death().is_none());
    assert_eq!(
        w.content.ending("the_cart_road").map(|e| e.outcome.id()),
        Some("loss")
    );
}

#[test]
fn carrying_stonebiter_is_the_victory() {
    // Stonebiter lies west of the start: picked up, then four steps west to the road.
    let mut w = world("quarry");
    run(&mut w, "move:W pickup move:W move:W move:W move:W");
    assert_eq!(w.player_pos(), ROAD);
    assert_eq!(here(&w), ["stonebiters_road", "the_cart_road"]);
    w.apply(&Action::Depart);
    assert_eq!(w.ending().map(|e| e.id.as_str()), Some("stonebiters_road"));
    let outcome = w.content.ending("stonebiters_road").map(|e| e.outcome.id());
    assert_eq!(outcome, Some("victory"));
}

/// The quarry's rows and two more on the road: with Stonebiter while the quarrel's maker lives,
/// and with it once she is slain.
fn with_deeds() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    let (path, text) = (files.table("endings"))
        .find(|(p, _)| p.ends_with("showcase/data/endings/quarry.toml"))
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .expect("the quarry's rows");
    let more = r#"
[[ending]]
id = "road_while_she_lives"
rank = 2
outcome = "victory"
level = "quarry"
at = "the cart road"
carries = "unique:stonebiter"
lives = ["quarrel_maker"]
title = "While she lives"
ask = "Leave while she lives?"
record = "Left while she lived."

[[ending]]
id = "road_she_slain"
rank = 3
outcome = "victory"
level = "quarry"
at = "the cart road"
carries = "unique:stonebiter"
slain = ["quarrel_maker"]
title = "She is slain"
ask = "Leave, she slain?"
record = "Left, she slain."
"#;
    files.insert(&path, &format!("{text}{more}"));
    Arc::new(Content::load(&files).expect("valid content"))
}

#[test]
fn slain_and_lives_choose_the_row() {
    let mut w = World::new(with_deeds(), "quarry", None).expect("a run");
    put_player(&mut w, ROAD);
    assert_eq!(
        here(&w),
        ["the_cart_road"],
        "no row needing Stonebiter without it"
    );
    let mut w = World::new(with_deeds(), "quarry", None).expect("a run");
    run(&mut w, "move:W pickup move:W move:W move:W move:W");
    assert_eq!(
        here(&w),
        ["road_while_she_lives", "stonebiters_road", "the_cart_road"]
    );
    w.state.quests.slay("quarrel_maker");
    assert_eq!(
        here(&w),
        ["road_she_slain", "stonebiters_road", "the_cart_road"]
    );
    w.apply(&Action::Depart);
    assert_eq!(w.ending().map(|e| e.id.as_str()), Some("road_she_slain"));
}

#[test]
fn an_overloaded_player_cannot_depart() {
    // Too much to move is too much to leave: refused as taking stairs is (`can_move`).
    let mut w = quarry_at(ROAD);
    let content = w.content.clone();
    let rock = w.content.object_id("rock").expect("rock");
    w.edit_player()
        .inventory
        .push(crate::object::Stack::new(rock, 1000), &content);
    let load = w.actor_load(w.state.player).expect("the player");
    assert_eq!(load.burden(), crate::burden::Burden::Overloaded);
    let (turn, time) = (w.state.turn, w.state.time);
    let outcome = w.apply(&Action::Depart);
    assert!(!outcome.took_turn && !w.run_over());
    assert_eq!((w.state.turn, w.state.time), (turn, time));
    assert!(said_text(&w, "You carry too much to move."));
}

#[test]
fn after_the_ending_nothing_happens() {
    let mut w = quarry_at(ROAD);
    w.apply(&Action::Depart);
    assert!(w.run_over());
    assert_eq!(w.perception().departure(), None, "nothing more is offered");
    let (turn, time, hash) = (w.state.turn, w.state.time, w.state_hash());
    for action in [
        Action::Wait,
        Action::Depart,
        Action::Move(crate::geom::Dir::E),
    ] {
        let outcome = w.apply(&action);
        assert!(!outcome.took_turn && outcome.events.is_empty());
    }
    assert_eq!((w.state.turn, w.state.time), (turn, time));
    assert_eq!(w.state_hash(), hash, "no actor moved, nothing was said");
}

#[test]
fn run_over_after_death_too() {
    // Killed outright, by drowning, with no fight to play through.
    let mut w = world("arena");
    assert!(!w.run_over());
    let player = w.state.player;
    let hp = w.state.player().hp;
    let harm = crate::world::combat::fight::Harm::Drowning;
    assert!(w.hurt(player, hp + 1, harm, &mut Vec::new()), "dead");
    assert!(w.run_over() && w.ending().is_none());
}

#[test]
fn the_save_keeps_the_ending() {
    let mut w = quarry_at(ROAD);
    w.apply(&Action::Depart);
    let back = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(back.ending(), w.ending());
    assert!(back.run_over());
    assert_eq!(back.state_hash(), w.state_hash());
}

/// A kitted run of `character` (a chosen one, with a story) in the quarry with `seed`.
fn kitted_quarry(character: &str, seed: u64) -> World {
    let spec: crate::character::CharacterSpec = character.parse().expect("a character");
    World::start_run(
        crate::test_support::CONTENT.clone(),
        "quarry",
        Some(seed),
        Some(&spec),
        Some("Wulf"),
        true,
    )
    .expect("a run")
}

/// The epilogue told as `w` ended, as the player reads it.
fn epilogue(w: &World) -> Vec<String> {
    let c = w.state.character.as_ref().expect("a character");
    let told = &w.ending().expect("ended").told;
    crate::background::retell_epilogue(&w.content, w.campaign(), c, told)
}

#[test]
fn leaving_tells_the_epilogue() {
    // A pinned sample per outcome: a loss on the cart road, and Stonebiter's victory. A pool
    // edit that moves a line fails here: read the new epilogue before pinning it.
    let mut w = kitted_quarry("dwarf,male,warrior", 3);
    put_player(&mut w, ROAD);
    w.apply(&Action::Depart);
    let ids: Vec<String> = w
        .ending()
        .expect("ended")
        .told
        .iter()
        .map(|t| t.id())
        .collect();
    assert_eq!(ids, ["crossing/empty_handed", "remembered/no_one_waiting"]);
    assert_eq!(
        epilogue(&w),
        [
            "You walked out of the quarry by the cart road with nothing to show for it, and \
             nobody stopped you.",
            // The opening story's `orphan` tag holds in the epilogue.
            "Nobody waited for you at the end of the road, as nobody had at its start.",
        ]
    );
    assert_eq!(w.perception().epilogue().len(), 2, "two paragraphs");
    let mut w = kitted_quarry("dwarf,male,warrior", 3);
    run(&mut w, "move:W pickup move:W move:W move:W move:W");
    w.apply(&Action::Depart);
    assert_eq!(w.ending().map(|e| e.id.as_str()), Some("stonebiters_road"));
    assert_eq!(
        epilogue(&w),
        [
            "You walked out of the quarry by the cart road with Stonebiter on your shoulder, and \
             the carters stood aside.",
            "Nobody waited for you at the end of the road, as nobody had at its start.",
        ]
    );
    // The scenario's own character, without a story, is told the epilogue too (no opening tags,
    // the chapters' default words).
    let mut plain = quarry_at(ROAD);
    assert!(
        plain
            .state
            .character
            .as_ref()
            .is_some_and(|c| c.story.is_empty())
    );
    plain.apply(&Action::Depart);
    let told: Vec<String> = plain
        .ending()
        .expect("ended")
        .told
        .iter()
        .map(|t| t.id())
        .collect();
    assert_eq!(told, ["crossing/empty_handed", "remembered/plain"]);
    assert_eq!(
        epilogue(&plain)[1],
        "Of home you said little, and of the quarry less."
    );
}

#[test]
fn a_replay_and_a_save_keep_the_epilogue() {
    let mut w = kitted_quarry("human,female,thief", 9);
    let mut replay = crate::replay::Replay::new(&w);
    for action in crate::action::parse_actions("move:W pickup move:W move:W move:W move:W depart")
        .expect("actions")
    {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let told = w.ending().expect("ended").told.clone();
    assert!(!told.is_empty());
    let (again, divergence) = replay
        .play(crate::test_support::CONTENT.clone())
        .expect("plays");
    assert!(divergence.is_none(), "{divergence:?}");
    assert_eq!(again.ending().map(|e| &e.told), Some(&told));
    assert_eq!(again.state_hash(), w.state_hash());
    let bytes = crate::save::encode(&w);
    let back = crate::save::decode(&bytes, w.content.clone()).expect("loads");
    assert_eq!(back.ending().map(|e| &e.told), Some(&told));
    // A save naming an epilogue line the content lacks is refused (saves are pinned).
    let mut files = ContentFiles::builtin();
    let id = format!("id = \"{}\"", told[0].line);
    files.edit_table("epilogue", |t| t.replace(&id, "id = \"renamed_line\""));
    let renamed = Arc::new(Content::load(&files).expect("valid"));
    let refused = crate::save::decode(&bytes, renamed)
        .err()
        .map(|e| e.to_string());
    let why = format!("story line `{}` is not in this content", told[0].id());
    assert!(refused.is_some_and(|e| e.contains(&why)));
}
