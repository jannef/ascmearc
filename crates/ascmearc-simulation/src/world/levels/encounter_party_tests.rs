//! Parties met again (`encounter_party.rs`): a band keeps its losses, recruits, and grows with the
//! player, wherever it is drawn; any other party stays where it was left.

use crate::test_support::walk::settle;
use crate::test_support::{rig, run, said, scene};
use crate::world::people::slain::slain;
use crate::world::test_actors::{afflict, level_to_spent, stand_and_look};
use crate::world::*;

/// Four kobolds, a band; three hermits, none.
const TABLE: &str = r#"
[[table]]
id = "wilds"
[[table.entry]]
id = "band"
name = "a band of kobolds"
weight = 1
grows = true
talk_past = true
group = [{ creature = "kobold", count = "4" }]
shout = [{ by = "kobold", first = ["Mine!"], known = ["You again!"] }]
[[table.entry]]
id = "hermits"
name = "some hermits"
weight = 1
stance = "peaceful"
group = [{ creature = "hermit", count = "3" }]
"#;

/// A run of `scenario` whose player is of level 9; a band knows them two levels better, takes
/// seven days a recruit, and leaves its road to rest for four.
fn start(scenario: &str) -> World {
    let mut w = scene("")
        .without_weather()
        .without_hunger()
        .file("campaigns/showcase/data/encounters/test.toml", TABLE)
        .world_of(scenario);
    let band = w.content.meetings().expect("the rules").band;
    assert_eq!(
        (band.known, band.recruit_days.get(), band.rest_days),
        (2, 7, 4)
    );
    level_to_spent(&mut w, 9);
    w
}

/// The living members of `entry`'s parties.
fn members(w: &World, entry: &str) -> Vec<ActorId> {
    (w.state.actors.values())
        .filter(|a| w.party_of(a.id) == Some(entry))
        .map(|a| a.id)
        .collect()
}

/// `days` pass, and the player, on the map `east` cells from where they were, meets `entry` and
/// goes to it.
fn meets(w: &mut World, entry: &str, days: u64, east: i32) -> Vec<ActorId> {
    let square = crate::chunk::Chunk::of(w.player_pos());
    if w.state.current_level != "overworld" {
        let _ = w.travel("overworld", Some(Pos::new(square.x + east, square.y)));
    }
    if days > 0 {
        run(w, &format!("skip:{}h", days * 24));
    }
    let answer = if entry == "band" { "fight" } else { "hail" };
    run(w, &format!("meet:{entry}:met encounter:{answer}"));
    members(w, entry)
}

/// The highest level a member of `band` is of.
fn level_of(w: &World, band: &[ActorId]) -> u8 {
    (band.iter().map(|&id| w.level_of(id)).max()).expect("a band")
}

/// A band of four, met on the map and left with two of them dead.
fn halved(w: &mut World) -> Vec<ActorId> {
    let mut band = meets(w, "band", 0, 0);
    assert_eq!(band.len(), 4);
    band.split_off(2).into_iter().for_each(|id| slain(w, id));
    band
}

#[test]
fn a_band_met_again_has_its_survivors_a_recruit_a_week_and_two_levels_on_the_player() {
    let mut w = start("world");
    let survivors = halved(&mut w);
    let grown = level_of(&w, &survivors);
    assert_eq!(grown, 9, "a new band is of the player's level");
    w.state.actors.get_mut(&survivors[0]).expect("it").hp = 1;
    let band = meets(&mut w, "band", 14, 1);
    assert_eq!((band.len(), &band[..2]), (4, &survivors[..]));
    let hurt = &w.state.actors[&survivors[0]];
    assert_eq!(hurt.hp, hurt.max_hp(), "healed");
    let at = w.player_pos();
    for id in &band {
        assert!(w.state.actors[id].pos.chebyshev(at) < 20);
    }
    assert_eq!(level_of(&w, &band), 11);
    assert!(said(&w).iter().any(|l| l.contains("You remember them")));
}

#[test]
fn a_band_that_was_met_is_not_met_again_for_some_days() {
    let mut w = start("world");
    let survivors = halved(&mut w);
    assert_eq!(meets(&mut w, "band", 3, 1), survivors);
    let at = w.player_pos();
    assert!((survivors.iter()).all(|id| w.state.actors[id].pos.chebyshev(at) > 20));
    assert_eq!(meets(&mut w, "band", 1, 1), survivors);
    let at = w.player_pos();
    assert!((survivors.iter()).all(|id| w.state.actors[id].pos.chebyshev(at) < 20));
}

/// An ogre leads the kobolds.
#[test]
fn a_band_whose_leader_is_dead_is_no_stronger_for_it() {
    let table = TABLE.replacen(
        "count = \"4\" }]",
        "count = \"3\" }, { creature = \"ogre\", count = \"1\" }]",
        1,
    );
    let mut w = scene("")
        .without_weather()
        .without_hunger()
        .file("campaigns/showcase/data/encounters/test.toml", &table)
        .world_of("world");
    level_to_spent(&mut w, 20);
    let band = meets(&mut w, "band", 0, 0);
    let ogre = (band.iter()).max_by_key(|&&id| w.level_of(id)).copied();
    slain(&mut w, ogre.expect("the ogre"));
    let kobold = members(&w, "band")[0];
    let before = w.level_of(kobold);
    let left = meets(&mut w, "band", 4, 1);
    assert_eq!(level_of(&w, &left), before + 2, "two levels, no more");
}

#[test]
fn a_week_brings_one_recruit_once() {
    let mut w = start("world");
    halved(&mut w);
    assert_eq!(meets(&mut w, "band", 7, 1).len(), 3);
    assert_eq!(meets(&mut w, "band", 4, 1).len(), 3);
}

#[test]
fn a_wiped_out_bands_road_rests_and_then_a_new_one_comes() {
    let mut w = start("world");
    let first = meets(&mut w, "band", 0, 0);
    // Long after they met: the days count from its end.
    run(&mut w, "skip:240h");
    first.iter().for_each(|&id| slain(&mut w, id));
    assert!(meets(&mut w, "band", 3, 1).is_empty(), "nobody comes");
    let new = meets(&mut w, "band", 1, 0);
    assert!(!new.is_empty() && level_of(&w, &new) == 9, "strangers");
}

#[test]
fn any_other_party_is_met_again_only_where_it_was_left() {
    let mut w = start("world");
    let first = meets(&mut w, "hermits", 0, 0);
    assert_eq!(meets(&mut w, "hermits", 14, 0), first);
    assert_eq!(meets(&mut w, "hermits", 14, 1).len(), 6, "others");
}

#[test]
fn a_band_left_far_off_or_underground_sets_out_again_on_the_walk() {
    for level in ["world:0", "vast"] {
        let mut w = start("walk");
        settle(&mut w);
        let at = w.player_pos();
        w.travel("vast", None).expect("a cave");
        w.travel("world:0", Some(at)).expect("back on the walk");
        run(&mut w, "meet:band");
        let band = members(&w, "band");
        for &id in &band {
            w.cross_to(id, level, Pos::new(5, 5));
        }
        run(&mut w, "meet:band");
        assert!(!band.is_empty() && members(&w, "band") == band, "{level}");
        for id in &band {
            let a = &w.state.actors[id];
            assert!(a.level == "world:0" && a.pos.chebyshev(at) <= 50, "{level}");
        }
    }
}

#[test]
fn a_band_is_met_once_one_of_them_and_the_player_know_of_each_other() {
    let mut w = start("walk");
    settle(&mut w);
    run(&mut w, "meet:band");
    let id = members(&w, "band")[0];
    let (key, pos, turn) = (
        w.state.actors[&id].key,
        w.state.actors[&id].pos,
        w.state.turn,
    );
    w.player_mut().noticed.insert(key, turn);
    stand_and_look(&mut w, pos.step(Dir::N));
    assert!(w.perception.shows(id));
    assert_eq!(w.state.parties[0].met, None, "only watched");
    let them = w.state.actors.get_mut(&id).expect("it");
    them.noticed.insert(ActorKey::PLAYER, turn);
    stand_and_look(&mut w, pos.step(Dir::N));
    assert_eq!(w.state.parties[0].met, Some(w.state.time));
}

#[test]
fn one_who_follows_the_player_is_no_longer_of_the_band() {
    let mut w = start("walk");
    settle(&mut w);
    run(&mut w, "meet:band");
    let band = members(&w, "band");
    let follows = |w: &mut World, id| {
        let ally = Ally {
            master: w.state.player,
            source: AllySource::Summoned { spell: None },
            order: Order::Follow,
            retinue: false,
            until: None,
            rooted: false,
        };
        let content = w.content.clone();
        w.state.actors.set_ally(&content, id, Some(ally));
    };
    follows(&mut w, band[0]);
    for &id in &band[1..] {
        w.cross_to(id, "vast", Pos::new(5, 5));
    }
    run(&mut w, "meet:band");
    for id in &band[1..] {
        assert_eq!(
            w.state.actors[id].level, "world:0",
            "it is about, the band is not"
        );
    }
    band[1..].iter().for_each(|&id| follows(&mut w, id));
    run(&mut w, "meet:band");
    assert_eq!(w.state.parties.len(), 1, "forgotten");
    assert!(
        band.iter().all(|&id| w.party_of(id).is_none()),
        "another came"
    );
}

/// Meets the band on the map, face to face, and answers `answer`, its `check` rigged to roll
/// `natural`.
fn met_and_answered(w: &mut World, answer: &str, check: &str, natural: i32) {
    run(w, "meet:band:met");
    rig(w, check, |r| crate::combat::roll_natural(r) == natural);
    run(w, &format!("encounter:{answer}"));
}

#[test]
fn a_band_got_away_from_on_the_map_is_known_when_met_again() {
    for (answer, check, natural) in [
        ("evade", "encounter/evade/player", crate::combat::HIGHEST),
        ("bluff", "talk_past/player", crate::combat::FUMBLE),
    ] {
        let mut w = start("world");
        let content = w.content.clone();
        let bluff = content.skill_id("bluff").expect("bluff");
        let trained = crate::skills::Trained {
            value: 50,
            marks: 0,
        };
        w.player_mut().edit(&content).skills = [(bluff, trained)].into_iter().collect();
        met_and_answered(&mut w, answer, check, natural);
        assert!(w.state.encounter.is_none() && w.action.opening.is_none());
        assert!(members(&w, "band").is_empty(), "{answer}: nobody is made");
        let band = meets(&mut w, "band", 4, 1);
        assert_eq!(
            (band.len(), level_of(&w, &band)),
            (4, 11),
            "{answer}: the four of them, two levels on the player"
        );
        assert!(said(&w).iter().any(|l| l.contains("You remember them")));
        assert_eq!(w.state.parties.len(), 1);
    }
}

#[test]
fn a_band_got_away_from_again_keeps_the_recruits_who_had_joined_it() {
    let mut w = start("world");
    halved(&mut w);
    // Two weeks on, two more are with them as they are given the slip.
    let square = crate::chunk::Chunk::of(w.player_pos());
    let _ = w.travel("overworld", Some(Pos::new(square.x + 1, square.y)));
    run(&mut w, "skip:336h");
    met_and_answered(
        &mut w,
        "evade",
        "encounter/evade/player",
        crate::combat::HIGHEST,
    );
    assert_eq!(meets(&mut w, "band", 4, 1).len(), 4);
}

/// Unseen, the band is not got away from: it never knew of the player.
#[test]
fn a_band_passed_by_unseen_is_not_known() {
    let mut w = start("world");
    run(&mut w, "meet:band:drop");
    rig(&mut w, "encounter/evade/player", |r| {
        crate::combat::roll_natural(r) == crate::combat::HIGHEST
    });
    run(&mut w, "encounter:evade");
    assert!(w.state.parties.is_empty());
    run(&mut w, "meet:band:drop encounter:ambush");
    assert_eq!(w.state.parties[0].met, None, "only lain in wait for");
}

/// The lines the band has shouted.
fn shouts(w: &World) -> Vec<String> {
    (w.messages().iter())
        .map(|m| m.text.clone())
        .filter(|m| m.contains(" shouts: "))
        .collect()
}

#[test]
fn one_of_a_band_shouts_once_as_it_sees_the_player_and_otherwise_once_it_knows_them() {
    let mut w = start("world");
    let band = meets(&mut w, "band", 0, 0);
    let first = "The kobold shouts: \"Mine!\"";
    assert_eq!(shouts(&w), [first]);
    run(&mut w, "wait*3");
    assert_eq!(shouts(&w), [first], "once");
    slain(&mut w, band[0]);
    meets(&mut w, "band", 4, 3);
    assert_eq!(shouts(&w), [first, "The kobold shouts: \"You again!\""]);
}

/// Who has noticed the player and can speak shouts, once the player sees them.
#[test]
fn a_band_shouts_only_when_seen_and_only_who_can_speak() {
    for (status, heard) in [(None, 1), (Some("silenced"), 0), (Some("sheeped"), 0)] {
        let mut w = start("walk");
        settle(&mut w);
        run(&mut w, "meet:band");
        let band = members(&w, "band");
        let (turn, pos) = (w.state.turn, w.state.actors[&band[0]].pos);
        for &id in &band {
            let them = w.state.actors.get_mut(&id).expect("it");
            them.noticed.insert(ActorKey::PLAYER, turn);
            if let Some(status) = status {
                afflict(&mut w, id, status, 1);
            }
        }
        let at = w.player_pos();
        stand_and_look(&mut w, at);
        assert!(band.iter().all(|&id| !w.perception.shows(id)));
        assert_eq!(shouts(&w).len(), 0, "out of sight");
        let keys: Vec<_> = (band.iter()).map(|id| w.state.actors[id].key).collect();
        for key in keys {
            w.player_mut().noticed.insert(key, turn);
        }
        stand_and_look(&mut w, pos.step(Dir::N));
        assert_eq!(shouts(&w).len(), heard, "{status:?}");
    }
}

#[test]
fn a_band_that_has_not_noticed_the_player_shouts_nothing() {
    let mut w = start("world");
    run(&mut w, "meet:band:drop encounter:ambush");
    assert_eq!(members(&w, "band").len(), 4);
    assert!(shouts(&w).is_empty());
}
