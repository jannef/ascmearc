//! Songs as the Music skill's uses (#2792; `world/skills/song.rs`): anyone trained in Music
//! sings, whatever their class, every song whose `least` their Music has reached, and holds
//! Inspiration with Inspire; the untrained sing nothing; the bard only enhances the songs (Rousing
//! song makes Inspire cheaper, Virtuoso every song free), its enhancements stacking on the
//! skill's.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{ResourceId, SongCost, SongId};
use crate::replay::Replay;
use crate::stats::{PerStat, Stats};
use crate::test_support::{builtin, last, run};
use crate::world::classes::class_active_tests::reach;
use crate::world::combat::vitals_tests::train;
use crate::world::*;

/// A human of `class` (seed 7) in the showcase, with their kit, born under no sign, every score
/// 14, alone on the level, and 20 mana.
fn one(class: &str) -> World {
    let content = builtin();
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    let w = World::start_run(
        content.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut state = w.state().clone();
    state.character.as_mut().expect("a character").sign = None;
    let mut w = World::from_state(content, state).expect("restores");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    w.player_mut().mana = 20;
    w
}

fn song(w: &World, id: &str) -> SongId {
    w.content().songs().id(id).expect("a song")
}

fn inspiration(w: &World) -> ResourceId {
    w.content().resource_id("inspiration").expect("inspiration")
}

fn held(w: &World) -> Option<u16> {
    (w.state.player().rare().resources.get(inspiration(w))).map(|p| p.value)
}

/// The songs the abilities menu lists for the player, by id, with why each is unavailable.
fn listed(w: &World) -> Vec<(String, Option<Unavailable>)> {
    (w.perception().abilities().into_iter())
        .filter_map(|a| match a.ability {
            Ability::Song(id) => Some((w.content().songs().get(id).id.clone(), a.unavailable)),
            _ => None,
        })
        .collect()
}

/// The degrees of status `id` the player suffers (0: none).
fn degrees(w: &World, id: &str) -> u16 {
    let status = w.content().status_id(id).expect("a status");
    (w.state.player().effects.get(status)).map_or(0, |e| e.severity)
}

/// What song `id` costs the player now; `None` when they may not sing it.
fn cost(w: &World, id: &str) -> Option<Option<SongCost>> {
    let me = w.state.player();
    me.song(w.content(), song(w, id)).map(|s| s.cost)
}

#[test]
fn a_warrior_untrained_in_music_sings_nothing_and_holds_no_inspiration() {
    let mut w = one("warrior");
    let music = w.content().skill_id("music").expect("music");
    assert!(w.state.player().skills.get(music).is_none(), "untrained");
    run(&mut w, "wait");
    assert_eq!(listed(&w), []);
    assert_eq!(held(&w), None, "no song, no pool");
    for id in ["inspire", "lullaby"] {
        let turn = w.state.turn;
        run(&mut w, &format!("sing:{id}"));
        assert!(
            last(&w).starts_with("You have no such ability."),
            "{}",
            last(&w)
        );
        assert_eq!(w.state.turn, turn, "no time");
    }
}

#[test]
fn a_warrior_trained_in_music_sings_each_song() {
    let mut w = one("warrior");
    train(&mut w, "music", 50);
    run(&mut w, "wait");
    // Inspiration comes with Inspire, at its start.
    assert_eq!(held(&w), Some(0));
    let pool = inspiration(&w);
    assert_eq!(
        listed(&w),
        [
            ("inspire".to_string(), Some(Unavailable::Short(pool))),
            ("lullaby".to_string(), None),
        ]
    );
    // Inspire, paid in three inspiration as anyone pays it.
    w.player_mut().rare_mut().resources.set(pool, 3);
    let mana = w.state.player().mana;
    assert!(mana >= 6, "a warrior's mana: {mana}");
    let turn = w.state.turn;
    run(&mut w, "sing:inspire");
    assert!(w.state.turn > turn, "a song's time");
    assert_eq!((held(&w), w.state.player().mana), (Some(0), mana));
    assert_eq!(degrees(&w, "inspired"), 2, "one, and one for Music 50");
    // The Lullaby, for six mana.
    run(&mut w, "sing:lullaby");
    assert_eq!(last(&w), "You sing a lullaby.");
    assert_eq!(w.state.player().mana, mana - 6);
}

#[test]
fn the_lullaby_asks_for_music_50() {
    let mut w = one("warrior");
    train(&mut w, "music", 49);
    run(&mut w, "wait");
    let ids: Vec<String> = listed(&w).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["inspire"]);
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(&mut w, "sing:lullaby");
    assert!(
        last(&w).starts_with("You have no such ability."),
        "{}",
        last(&w)
    );
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana));
    train(&mut w, "music", 50);
    let ids: Vec<String> = listed(&w).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["inspire", "lullaby"]);
}

#[test]
fn a_bard_sings_from_level_1_and_its_talents_enhance_the_songs() {
    let mut w = one("bard");
    let pool = inspiration(&w);
    // Music from the class: Inspire and its pool from the first turn.
    assert_eq!(held(&w), Some(0));
    assert!(listed(&w).iter().any(|(id, _)| id == "inspire"));
    let three = Some(Some(SongCost::Resource(crate::content::ResourceCost {
        resource: pool,
        amount: 3,
    })));
    assert_eq!(cost(&w, "inspire"), three, "as anyone's");
    // Rousing song at 18: a point less.
    reach(&mut w, 18);
    let two = Some(Some(SongCost::Resource(crate::content::ResourceCost {
        resource: pool,
        amount: 2,
    })));
    assert_eq!(cost(&w, "inspire"), two);
    w.player_mut().rare_mut().resources.set(pool, 2);
    train(&mut w, "music", 50);
    run(&mut w, "sing:inspire");
    assert_eq!((held(&w), degrees(&w, "inspired")), (Some(0), 2));
    // The same Music in a warrior pays three.
    let mut warrior = one("warrior");
    train(&mut warrior, "music", 50);
    assert_eq!(cost(&warrior, "inspire"), three);
    // Virtuoso at 60, on top: every song free and a degree greater.
    reach(&mut w, 60);
    train(&mut w, "music", 50);
    assert_eq!(cost(&w, "inspire"), Some(None));
    assert_eq!(cost(&w, "lullaby"), Some(None));
    w.player_mut().mana = 0;
    run(&mut w, "sing:inspire");
    assert_eq!(
        degrees(&w, "inspired_greatly"),
        3,
        "one, Music's, Virtuoso's"
    );
}

#[test]
fn an_aristocrats_song_replays_and_restores() {
    // Seed 4's aristocrat starts with a little Music (an optional skill), spends a career's skill
    // rolls on it, and sings the Lullaby twice.
    let content = builtin();
    let spec: CharacterSpec = "human,female,aristocrat".parse().expect("a character");
    let mut w =
        World::start_run(content, "showcase", Some(4), Some(&spec), None, true).expect("world");
    let music = w.content().skill_id("music").expect("music");
    assert!(
        w.state.player().skills.value(music).is_some(),
        "trained at creation"
    );
    let mut replay = Replay::new(&w);
    let actions = "xp:3000000 advance:music*60 levelup:auto wait sing:lullaby wait sing:lullaby";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let value = w.state.player().skills.value(music);
    assert!(value.is_some_and(|v| v >= 50), "Music {value:?}");
    let log = w.messages();
    let sang = (log.iter()).find(|m| m.text == "You sing a lullaby.");
    assert_eq!(
        sang.map(|m| m.count),
        Some(2),
        "{:#?}",
        log.iter().rev().take(8).collect::<Vec<_>>()
    );
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    let restored = World::from_state(w.content().clone(), w.state().clone()).expect("restored");
    assert_eq!(restored.state_hash(), w.state_hash());
}
