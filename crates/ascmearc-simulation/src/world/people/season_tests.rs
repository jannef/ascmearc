//! Creatures of a season (`season.rs`): on which days they are there, that none comes or goes in
//! sight, who comes back, and that it replays and saves.

use crate::geom::Pos;
use crate::test_support::{all_of, replays_and_saves, run, scene, stand_and_look};
use crate::time::Duration;
use crate::world::*;

const FILE: &str = "data/creatures/mummer.toml";
const MUMMER: &str = "[[creature]]\nid = \"mummer\"\nname = \"mummer\"\nglyph = \"@\"\n\
     fg = \"#ffffff\"\nfaction = \"peaceful\"\nstats = { strength = 8 }\nbudge = \"off_post\"\nweight = 42000\n\
     light = \"candle\"\nperforms = { loudness = 150 }\n\
     season = { from = \"Darkening 10\", until = \"Deepwinter 25\" }\n";
/// The mummer's post, in sight of the player's start, and a cell it is not seen from.
const POST: Pos = Pos::new(7, 1);
const HIDDEN: Pos = Pos::new(1, 3);

/// A run begun on `date` (month, day) at `time`, the mummer's post in the player's sight.
fn begun((month, day): (u32, u32), time: &str) -> World {
    scene("#########\n#...@..m#\n#.#######\n#.......#\n#########")
        .file(FILE, MUMMER)
        .legend('m', "creature = \"mummer\"")
        .start(&format!("start_date = [1444, {month}, {day}]"))
        .start(&format!("start_time = \"{time}\""))
        .without_hunger()
        .without_weather()
        .world()
}

/// Where the mummer stands, if it is there.
fn mummer(w: &World) -> Option<Pos> {
    let mut there = (w.state.actors.values()).filter(|a| a.id != w.state.player);
    there.next().map(|a| a.pos)
}

fn id(w: &World) -> ActorId {
    w.state.actor_at("scene", POST).expect("the mummer").id
}

#[test]
fn one_is_there_on_its_dates_alone_and_else_neither_seen_nor_heard() {
    for (date, time, there) in [
        ((11, 9), "23:59", false),
        ((11, 10), "00:00", true),
        ((12, 24), "23:59", true),
        ((12, 25), "00:00", false),
        ((1, 1), "12:00", false),
    ] {
        let w = begun(date, time);
        assert_eq!(mummer(&w), there.then_some(POST), "{date:?} {time}");
        assert_eq!(w.perception().played().len(), usize::from(there));
        assert_eq!(w.perception().actors().len(), 1 + usize::from(there));
    }
}

#[test]
fn the_season_ends_and_begins_out_of_the_players_sight() {
    let start = Pos::new(4, 1);
    for (date, before, after) in [((12, 24), Some(POST), None), ((11, 9), None, Some(POST))] {
        let mut w = begun(date, "23:59");
        run(&mut w, "wait*20");
        assert_eq!(w.state.time.hour(), 0, "the day turned");
        assert_eq!(mummer(&w), before, "{date:?}: under their eyes");
        stand_and_look(&mut w, HIDDEN);
        run(&mut w, "wait");
        assert_eq!(mummer(&w), after, "{date:?}: they looked away");
        stand_and_look(&mut w, start);
        assert_eq!(mummer(&w), after, "{date:?}");
    }
}

#[test]
fn hours_passing_at_once_are_no_watch() {
    for (date, after) in [((12, 24), None), ((11, 9), Some(POST))] {
        let mut w = begun(date, "20:00");
        run(&mut w, "skip:5h");
        assert_eq!(mummer(&w), after, "{date:?}");
    }
}

/// One away from its post in a quarrel goes home in the middle of it, and next year stands at its
/// post, calm, and as hurt and as wronged as it was.
#[test]
fn next_year_it_is_back_at_its_post_as_it_was() {
    let mut w = begun((12, 24), "12:00");
    let mummer_id = id(&w);
    let left = Pos::new(6, 1);
    w.state.actors.set_pos(mummer_id, left);
    let hostile = w
        .content()
        .creature(w.content().creature_id("kobold").expect("one"))
        .faction;
    assert!(hostile.is_some(), "the premise");
    let actor = w.state.actors.get_mut(&mummer_id).expect("the mummer");
    actor.mind.post = Some(POST);
    actor.mind.last_seen = Some(HIDDEN);
    actor.rare_mut().faction_override = hostile;
    actor.hp -= 1;
    let hp = actor.hp;
    run(&mut w, "skip:24h");
    assert_eq!(mummer(&w), None);
    run(&mut w, "skip:7680h");
    let back = &w.state.actors[&mummer_id];
    assert_eq!((back.pos, back.hp), (POST, hp));
    assert_eq!(back.rare().faction_override, hostile);
    assert!(back.mind.is_calm());
}

#[test]
fn one_slain_is_not_back_next_year() {
    let mut w = begun((12, 24), "12:00");
    let mummer_id = id(&w);
    w.state.actors.remove(&mummer_id);
    run(&mut w, "skip:7704h");
    assert_eq!(mummer(&w), None);
}

#[test]
fn a_post_someone_stands_on_is_come_back_to_beside_them() {
    let mut w = begun((11, 9), "20:00");
    stand_and_look(&mut w, POST);
    run(&mut w, "skip:5h");
    assert_eq!(mummer(&w), Some(Pos::new(6, 1)));
}

#[test]
fn an_ally_stays_until_it_is_nobodys() {
    let mut w = begun((1, 1), "12:00");
    run(&mut w, "ally:mummer skip:5h");
    let ally = all_of(&w, "mummer")[0];
    let content = w.content().clone();
    w.state.actors.set_ally(&content, ally, None);
    run(&mut w, "skip:5h");
    assert!(all_of(&w, "mummer").is_empty());
}

#[test]
fn a_season_over_and_come_again_replays_and_saves() {
    let year = format!("skip:{}", Duration::hours(330 * 24));
    let (w, loaded) = replays_and_saves(
        begun((12, 24), "23:59"),
        &format!("wait*20 move:W*3 move:S*2 wait*3 {year} move:N*2 move:E*3"),
    );
    assert_eq!((mummer(&w), mummer(&loaded)), (Some(POST), Some(POST)));
}

#[test]
fn a_season_is_two_dates_of_one_year() {
    for (from, to, message) in [
        (
            "Darkening 10",
            "Darkening 31",
            "`Darkening 31` is not a date",
        ),
        (
            "Darkening 10",
            "Deepwinter 26",
            "`season`: `from` must come before",
        ),
    ] {
        let said = scene("").file(FILE, &MUMMER.replace(from, to)).refusal();
        assert!(said.contains(message), "{to}: {said}");
    }
}
