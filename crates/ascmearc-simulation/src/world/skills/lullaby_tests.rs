//! The Lullaby (Music's songs; `world/skills/song.rs`): a
//! song for whoever holds Music 50, for 6 mana and a song's time; every hostile that hears it, seen or not, checks
//! Willpower against 13 plus Music's craft, and the failed are Drowsy; friends and the peaceful
//! draw nothing; sung to an empty room all the same.

use super::music_tests::{musician, set_inspiration};
use crate::ability::{Ability, Unavailable};
use crate::noise::Act;
use crate::skills::Effect;
use crate::stats::Stat;
use crate::test_support::{
    draws, last, replays_and_saves, rig_check, run, scene, severity, times_said, trained,
};
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::*;

/// The Lullaby, the song.
fn lullaby(w: &World) -> Ability {
    Ability::Song(w.content().songs().id("lullaby").expect("the Lullaby"))
}

/// A bard with Music 50 (the Lullaby's), alone.
fn singer() -> World {
    musician("bard", Some(50))
}

fn own(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == lullaby(w))
        .map(|a| a.unavailable)
}

/// Two cells east of the player.
fn near(w: &World) -> Pos {
    let me = w.player_pos();
    Pos::new(me.x + 2, me.y)
}

fn sing(w: &mut World) -> Outcome {
    w.apply(&Action::Sing("lullaby".into()))
}

#[test]
fn the_lullaby_wants_mana() {
    let mut w = singer();
    w.player_mut().mana = 5;
    assert_eq!(own(&w), Some(Some(Unavailable::NoMana)));
    let time = w.state.time;
    assert!(!sing(&mut w).took_turn);
    assert_eq!((w.state.time, w.state.player().mana), (time, 5));
    w.player_mut().mana = 6;
    assert_eq!(own(&w), Some(None));
}

#[test]
fn sung_to_an_empty_room_it_spends_its_mana_and_its_time() {
    let mut w = singer();
    let mut chatted = w.clone();
    let mana = w.state.player().mana;
    let rng = draws(&w);
    let out = sing(&mut w);
    assert!(out.took_turn);
    assert_eq!(w.state.player().mana, mana - 6, "six mana");
    assert_eq!(last(&w), "You sing a lullaby.");
    assert_eq!(draws(&w), rng, "nobody to check: no draw");
    // The time of a song (Inspire's).
    set_inspiration(&mut chatted, 3);
    run(&mut chatted, "sing:inspire");
    assert_eq!(w.state.time, chatted.state.time, "a song's time");
}

/// A singer of Music 100 before a kobold of Willpower 14, its check against the Lullaby and the
/// craft of the singer's Music rigged to be `made` at its edge or failed by one, and sung to.
fn sung_to(made: bool) -> (World, ActorId) {
    let mut w = musician("bard", Some(100));
    let at = near(&w);
    let kobold = foe_at(&mut w, "kobold", at, 14);
    let content = w.content().clone();
    let songs = content.songs();
    let lullaby = songs.get(songs.id("lullaby").expect("the Lullaby"));
    let (_, difficulty) = lullaby.check.expect("a check");
    let craft = (w.state.player()).skill_effect(&content, Effect::SongCraft);
    assert!(craft > 0, "Music's craft counts");
    let will = w.state.actors[&kobold].check_modifier(&content, Stat::Willpower);
    let label = format!("song/lull/{}", w.state.actors.key(kobold));
    rig_check(&mut w, &label, will, difficulty + craft, made);
    let before = draws(&w);
    let _ = w.sing("lullaby", &mut Vec::new());
    assert_eq!(draws(&w), before + 1, "one check for the one hearer");
    (w, kobold)
}

#[test]
fn a_hearer_who_fails_the_check_grows_drowsy_and_one_who_makes_it_shakes_it_off() {
    let (w, kobold) = sung_to(false);
    let drowsy = w.content().status_id("drowsy").expect("drowsy");
    let effect = w.state.actors[&kobold].effects.get(drowsy).copied();
    let effect = effect.expect("drowsy");
    assert_eq!(effect.by, Some(w.state.player), "the bard's doing");
    assert_eq!(effect.severity, 3, "a degree, and Music 100's two");
    assert_eq!(times_said(&w, "The kobold's eyes grow heavy."), 1);
    let (w, kobold) = sung_to(true);
    assert_eq!(severity(&w, kobold, "drowsy"), None);
    assert_eq!(times_said(&w, "The kobold shakes off the song."), 1);
}

#[test]
fn an_unseen_hearer_is_checked_like_any_other() {
    // Out of the bard's sight, a kobold that hears the song is lulled all the same: who hears is
    // the world's, not the player's to know.
    let mut w = singer();
    trained(&mut w, "music", Some(200));
    // A screen of wall two cells east, the kobold behind it: the song goes round.
    let me = w.player_pos();
    let wall = w.content().terrain_id("wall").expect("wall");
    for y in -1..=1 {
        w.set_terrain(Pos::new(me.x + 2, me.y + y), wall);
    }
    let behind = Pos::new(me.x + 3, me.y);
    let kobold = foe_at(&mut w, "kobold", behind, 1);
    w.perceive(&mut Vec::new());
    assert!(!w.perception.sees_actors_at(behind), "out of sight");
    assert!(
        w.heard_by(w.state.player, Act::Sing).contains(&kobold),
        "in earshot"
    );
    sing(&mut w);
    assert!(severity(&w, kobold, "drowsy").is_some());
    assert_eq!(times_said(&w, "You sing a lullaby."), 1);
    let heavy = times_said(&w, "The kobold's eyes grow heavy.");
    assert_eq!(heavy, 0, "nothing said of the unseen");
}

#[test]
fn the_peaceful_hear_it_and_draw_nothing() {
    let mut w = singer();
    trained(&mut w, "music", Some(200));
    let at = near(&w);
    let friend = foe_at(&mut w, "kobold", at, 1);
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    w.state
        .actors
        .get_mut(&friend)
        .expect("there")
        .rare_mut()
        .faction_override = Some(peaceful);
    assert_ne!(w.stance(w.state.player, friend), Stance::Hostile);
    w.perceive(&mut Vec::new());
    let rng = draws(&w);
    sing(&mut w);
    assert_eq!(draws(&w), rng, "no draw");
    assert!(severity(&w, friend, "drowsy").is_none());
}

#[test]
fn a_song_replays_and_saves() {
    let w = scene("######\n#@.k.#\n######")
        .character("human,bard")
        .legend('k', "creature = \"kobold\"")
        .edit("rules/songs", "least = 50", "least = 1")
        .edit("rules/songs", "mana = 6", "mana = 1")
        .world();
    let (w, _) = replays_and_saves(w, "sing:lullaby wait sing:lullaby");
    assert_eq!(times_said(&w, "You sing a lullaby."), 2);
}
