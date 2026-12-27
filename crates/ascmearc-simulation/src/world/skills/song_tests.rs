//! Songs (Music's uses): Inspire paid in inspiration alone
//! and refused without it, its degrees by Music, the noise, the overworld and Silenced refused,
//! Virtuoso on every song, and Music's marks. `lullaby_tests.rs` holds a song's replay.

use super::music_tests::{degrees, inspiration, musician, set_inspiration};
use crate::ability::{Ability, Unavailable};
use crate::noise::{self, Act, SONG_NOISE, SoundKind};
use crate::test_support::{
    Noticed, builtin, held, refuses, run, scene, skill_marks, spawn_at, take, times_said, trained,
};
use crate::world::*;

/// Inspire, the song.
fn inspire(w: &World) -> Ability {
    Ability::Song(w.content().songs().id("inspire").expect("Inspire"))
}

/// Why the player cannot use Inspire now, as the abilities menu has it; `None` without it.
fn own(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == inspire(w))
        .map(|a| a.unavailable)
}

/// A bard of Music 10 holding three inspiration and some mana.
fn bard() -> World {
    let mut w = musician("bard", Some(10));
    set_inspiration(&mut w, 3);
    w
}

#[test]
fn inspire_is_paid_in_inspiration_alone() {
    let mut w = bard();
    set_inspiration(&mut w, 0);
    // Short of inspiration, plenty of mana: no song (no fallback on mana).
    assert_eq!(own(&w), Some(Some(Unavailable::Short(inspiration(&w)))));
    refuses(&mut w, "sing:inspire", "You have too little inspiration.");
    assert_eq!(degrees(&w, "inspired"), 0);
    // With three, those are spent and the mana is left alone.
    set_inspiration(&mut w, 3);
    assert_eq!(own(&w), Some(None));
    let mana = w.state.player().mana;
    assert!(run(&mut w, "sing:inspire")[0].took_turn, "a song's time");
    assert_eq!(held(&w, "inspiration"), Some(0));
    assert_eq!(w.state.player().mana, mana);
    assert!(degrees(&w, "inspired") >= 1);
}

#[test]
fn music_lengthens_the_song_up_to_the_status_max() {
    for (music, expected) in [(10, 1), (49, 1), (50, 2), (99, 2), (100, 3), (255, 3)] {
        let mut w = bard();
        trained(&mut w, "music", Some(music));
        run(&mut w, "sing:inspire");
        assert_eq!(degrees(&w, "inspired"), expected, "Music {music}");
    }
    // The bonus is the status's, whatever the degrees: degrees are time.
    let content = builtin();
    let inspired = content.status(content.status_id("inspired").expect("inspired"));
    assert_eq!((inspired.max, inspired.combat.to_hit), (3, 1));
}

#[test]
fn a_song_is_heard_as_a_voice() {
    let w = bard();
    let content = w.content().clone();
    let me = w.state.player();
    let burden = crate::burden::load(me, &content).penalty();
    let song = noise::noise(&content, w.state.current(), me, burden, Act::Sing).expect("heard");
    assert_eq!(
        (song.kind, song.at, song.loudness),
        (SoundKind::Voice, me.pos, SONG_NOISE)
    );
}

#[test]
fn a_song_carries_farther_than_a_word() {
    let mut w = bard();
    let me = w.player_pos();
    let kobolds: Vec<_> = (1..38)
        .map(|i| {
            spawn_at(
                &mut w,
                "kobold",
                Pos::new(me.x + 2 * i, me.y),
                10,
                Noticed::ByPlayer,
            )
        })
        .collect();
    let hear = |act| {
        kobolds
            .iter()
            .filter(|id| w.heard_by(w.state.player, act).contains(id))
            .count()
    };
    let (word, song) = (hear(Act::Mutter), hear(Act::Sing));
    assert!(0 < word && word < song, "{word} hear a word, {song} a song");
}

#[test]
fn silence_refuses_a_song() {
    let mut w = bard();
    run(&mut w, "afflict:silenced");
    let silenced = w.content().status_id("silenced").expect("silenced");
    assert_eq!(own(&w), Some(Some(Unavailable::While(silenced))));
    refuses(&mut w, "sing:inspire", "You cannot sing while silenced.");
}

#[test]
fn nobody_sings_on_the_overworld() {
    let mut w = scene("@")
        .level("kind = \"overworld\"")
        .legend('@', "terrain = \"plains\"")
        .character("human,bard")
        .world();
    run(&mut w, "wait");
    set_inspiration(&mut w, 3);
    refuses(
        &mut w,
        "sing:inspire",
        "You cannot do that on the overworld.",
    );
}

#[test]
fn a_virtuoso_sings_greater_for_nothing() {
    let mut w = bard();
    take(&mut w, "virtuoso");
    set_inspiration(&mut w, 0);
    w.player_mut().mana = 0;
    assert_eq!(own(&w), Some(None), "free");
    run(&mut w, "sing:inspire");
    assert_eq!(degrees(&w, "inspired"), 0);
    assert_eq!(degrees(&w, "inspired_greatly"), 2, "a degree more");
    assert_eq!(held(&w, "inspiration"), Some(0));
    // Every song, one paid in mana too.
    trained(&mut w, "music", Some(50));
    w.player_mut().mana = 0;
    run(&mut w, "sing:lullaby");
    assert_eq!(times_said(&w, "You sing a lullaby."), 1);
}

#[test]
fn a_song_marks_music() {
    let mut w = bard();
    trained(&mut w, "music", Some(20));
    run(&mut w, "sing:inspire");
    assert!(skill_marks(&w, "music") > Some(0), "every song");
}
