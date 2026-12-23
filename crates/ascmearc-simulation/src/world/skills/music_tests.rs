//! Songs as the Music skill's uses (`world/skills/song.rs`): anyone trained in Music
//! sings, whatever their class, every song whose `least` their Music has reached, and holds
//! Inspiration with Inspire; the untrained sing nothing; the bard only enhances the songs (Rousing
//! song makes Inspire cheaper, Virtuoso every song free), its enhancements stacking on the
//! skill's.

use crate::ability::{Ability, Unavailable};
use crate::content::{ResourceId, SongCost, SongId};
use crate::stats::{PerStat, Stats};
use crate::test_support::{held, last, refuses, run, scene, severity, skill_marks, take, trained};
use crate::world::*;

/// A human of `class` with Music `music`, alone in a long hall, born under no sign, every score
/// 14, full of mana.
pub(super) fn musician(class: &str, music: Option<u8>) -> World {
    let (wall, floor) = ("#".repeat(80), format!("#{}#\n", ".".repeat(78)));
    let side = floor.repeat(2);
    let middle = floor.replacen('.', "@", 1);
    let hall = format!("{wall}\n{side}{middle}{side}{wall}");
    let mut w = scene(&hall).character(&format!("human,{class}")).world();
    crate::test_support::born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    trained(&mut w, "music", music);
    run(&mut w, "wait");
    let most = w.state.player().max_mana();
    w.player_mut().mana = most;
    w
}

/// The player holds `value` points of inspiration.
pub(super) fn set_inspiration(w: &mut World, value: u16) {
    let pool = inspiration(w);
    w.player_mut().rare_mut().resources.set(pool, value);
}

/// The degrees of status `id` the player suffers (0: none).
pub(super) fn degrees(w: &World, id: &str) -> u16 {
    severity(w, w.state.player, id).unwrap_or(0)
}

fn song(w: &World, id: &str) -> SongId {
    w.content().songs().id(id).expect("a song")
}

pub(super) fn inspiration(w: &World) -> ResourceId {
    w.content().resource_id("inspiration").expect("inspiration")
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

/// What song `id` costs the player now; `None` when they may not sing it.
fn cost(w: &World, id: &str) -> Option<Option<SongCost>> {
    let me = w.state.player();
    me.song(w.content(), song(w, id)).map(|s| s.cost)
}

#[test]
fn a_warrior_untrained_in_music_sings_nothing_and_holds_no_inspiration() {
    let mut w = musician("warrior", None);
    assert_eq!(listed(&w), []);
    assert_eq!(held(&w, "inspiration"), None, "no song, no pool");
    for id in ["inspire", "lullaby"] {
        refuses(&mut w, format!("sing:{id}"), "You have no such ability.");
    }
}

#[test]
fn a_warrior_trained_in_music_sings_each_song() {
    let mut w = musician("warrior", Some(50));
    // Inspiration comes with Inspire, at its start.
    assert_eq!(held(&w, "inspiration"), Some(0));
    let pool = inspiration(&w);
    assert_eq!(
        listed(&w),
        [
            ("inspire".to_string(), Some(Unavailable::Short(pool))),
            ("lullaby".to_string(), None),
        ]
    );
    // Inspire, paid in three inspiration as anyone pays it.
    set_inspiration(&mut w, 3);
    let mana = w.state.player().mana;
    let turn = w.state.turn;
    run(&mut w, "sing:inspire");
    assert!(w.state.turn > turn, "a song's time");
    assert_eq!(
        (held(&w, "inspiration"), w.state.player().mana),
        (Some(0), mana)
    );
    assert_eq!(degrees(&w, "inspired"), 2, "one, and one for Music 50");
    // The Lullaby, for six mana.
    run(&mut w, "sing:lullaby");
    assert_eq!(last(&w), "You sing a lullaby.");
    assert_eq!(w.state.player().mana, mana - 6);
}

#[test]
fn the_lullaby_asks_for_music_50() {
    let mut w = musician("warrior", Some(49));
    let ids: Vec<String> = listed(&w).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["inspire"]);
    refuses(&mut w, "sing:lullaby", "You have no such ability.");
    trained(&mut w, "music", Some(50));
    let ids: Vec<String> = listed(&w).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["inspire", "lullaby"]);
}

#[test]
fn a_bard_is_trained_in_music_and_rousing_song_makes_inspire_a_point_cheaper() {
    let mut w = musician("bard", Some(50));
    let born = scene("@").character("human,bard").world();
    assert!(
        skill_marks(&born, "music").is_some(),
        "trained by the class"
    );
    let price = |w: &World| match cost(w, "inspire") {
        Some(Some(SongCost::Resource(c))) => (c.resource, c.amount),
        other => panic!("{other:?}"),
    };
    let (pool, full) = price(&w);
    assert_eq!(price(&musician("warrior", Some(50))), (pool, full));
    take(&mut w, "rousing_song");
    assert_eq!(price(&w), (pool, full - 1));
    set_inspiration(&mut w, full - 1);
    run(&mut w, "sing:inspire");
    assert_eq!(held(&w, "inspiration"), Some(0));
    assert_eq!(degrees(&w, "inspired"), 2, "no weaker");
}
