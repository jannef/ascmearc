//! The AI on the heard square (`world/creatures/swing.rs`; docs/design/stealth.md §6): the swing
//! at the guessed cell (empty air or someone unseen), the bump into one it does not see, paths
//! that ignore the unseen, and newest knowledge winning over where it last saw them.

use crate::action::{AttackKind, Event};
use crate::content::{ActionKind, Content, ContentFiles};
use crate::geom::{Dir, Pos};
use crate::noise::{Heard, SoundKind, Volume};
use crate::perception::Perception;
use crate::test_support::{known, noticed, run, said};
use crate::world::allies::ally::AllySource;
use crate::world::creatures::ai::Route;
use crate::world::*;
use std::sync::Arc;

/// A lit room, the player at its west end.
const ROOM: &str = "\
############
#@.........#
#..........#
#..........#
############
";

/// A lit corridor one cell wide, the player at its west end.
const CORRIDOR: &str = "\
############
#@.........#
############
";

/// The fixture: `map` lit to the full, built-in content otherwise (noticing and hearing on).
fn world_with(map: &str) -> World {
    let level = format!(
        "name = \"Swing\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n\
         [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
         \"k\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n"
    );
    let mut files = ContentFiles::builtin();
    files.insert("levels/swing_room.toml", &level);
    files.insert(
        "scenarios/swing_room.toml",
        "name = \"Swing\"\nstart_level = \"swing_room\"\nseed = 7\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("the fixture content loads"));
    let mut w = World::new(content, "swing_room", Some(7)).expect("world");
    crate::test_support::ungrade(&mut w);
    w
}

/// `map` with a kobold on `at`, the player on `player`; the player has noticed the kobold.
fn with_kobold(map: &str, at: Pos, player: Pos) -> (World, ActorId) {
    let mut lines: Vec<Vec<char>> = map.lines().map(|l| l.chars().collect()).collect();
    lines[usize::try_from(at.y).expect("y")][usize::try_from(at.x).expect("x")] = 'k';
    let map: String = lines
        .iter()
        .map(|l| l.iter().collect::<String>() + "\n")
        .collect();
    let mut w = world_with(&map);
    let kobold = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .map(|a| a.id)
        .expect("the kobold");
    let me = w.state.player;
    w.state.actors.get_mut(&me).expect("the player").pos = player;
    known(&mut w, kobold);
    look(&mut w);
    (w, kobold)
}

/// The player's perception, computed afresh.
fn look(w: &mut World) {
    *w.perception = Perception::compute(&w.state, &w.content, &mut w.lights);
}

/// Actor `actor` suffers status `id` (afresh, if it already does).
fn afflict(w: &mut World, actor: ActorId, id: &str) {
    let status = w.content().status_id(id).expect("the status");
    let mut events = Vec::new();
    w.afflict(actor, status, 1, None, &mut events);
}

fn mind(w: &World, id: ActorId) -> Mind {
    w.state.actors[&id].rare().mind
}

/// One action of creature `id`: its price and its events.
fn act(w: &mut World, id: ActorId) -> (i64, Vec<Event>) {
    let mut events = Vec::new();
    let price = w.creature_turn(id, &mut events);
    (price, events)
}

fn attacked(events: &[Event], by: ActorId, on: ActorId) -> bool {
    events.iter().any(|e| {
        matches!(e, Event::Attacked { attacker, target, .. } if *attacker == by && *target == on)
    })
}

/// What a blow of creature `id`'s costs it.
fn blow_price(w: &World, id: ActorId) -> i64 {
    let skills = w.skills_of(id, AttackKind::Melee, None);
    let with = w.state.actors[&id].blow_item(&w.content);
    w.attack_price(id, ActionKind::Melee, with, skills)
}

fn noticed_by(w: &World, watcher: ActorId, other: ActorId) -> bool {
    let key = &w.state.actors[&other].key;
    w.state.actors[&watcher].noticed.contains_key(key)
}

// ---- the swing --------------------------------------------------------------------------------

#[test]
fn beside_an_empty_guessed_square_it_swings_at_air_noisily_and_spends_the_square() {
    let (mut w, kobold) = with_kobold(ROOM, Pos::new(5, 2), Pos::new(1, 1));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    look(&mut w);
    let spot = Pos::new(6, 2);
    w.state
        .actors
        .get_mut(&kobold)
        .expect("it")
        .rare_mut()
        .mind
        .noise = Some(spot);
    w.state.actors.get_mut(&player).expect("me").heard.clear();
    let price = blow_price(&w, kobold);
    let (spent, events) = act(&mut w, kobold);
    assert_eq!(
        w.state.actors[&kobold].pos,
        Pos::new(5, 2),
        "it does not step"
    );
    assert_eq!(spent, price, "a blow's time");
    assert_eq!(mind(&w, kobold).noise, None, "the square is spent");
    assert!(!events.iter().any(|e| matches!(e, Event::Attacked { .. })));
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "The kobold swings at empty air."),
        "{:?}",
        said(&w)
    );
    // A blow's noise: the player, who sees it, hears the fighting where it stands.
    let heard = &w.state.actors[&player].heard;
    assert!(
        heard
            .iter()
            .any(|h| h.kind == SoundKind::Fighting && h.source == Pos::new(5, 2)),
        "{heard:?}"
    );
}

#[test]
fn a_swing_at_air_the_player_does_not_see_is_not_told() {
    let (mut w, kobold) = with_kobold(ROOM, Pos::new(5, 2), Pos::new(1, 1));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    afflict(&mut w, kobold, "invisible");
    look(&mut w);
    assert!(!w.perception.shows(kobold));
    w.state
        .actors
        .get_mut(&kobold)
        .expect("it")
        .rare_mut()
        .mind
        .noise = Some(Pos::new(6, 2));
    let before = said(&w).len();
    act(&mut w, kobold);
    assert_eq!(w.state.actors[&kobold].pos, Pos::new(5, 2), "it swung");
    assert_eq!(mind(&w, kobold).noise, None);
    assert!(
        !said(&w)[before..].iter().any(|m| m.contains("swings")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn the_invisible_player_on_the_guessed_square_is_struck_at() {
    let (mut w, kobold) = with_kobold(ROOM, Pos::new(5, 2), Pos::new(6, 2));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    look(&mut w);
    w.state
        .actors
        .get_mut(&kobold)
        .expect("it")
        .rare_mut()
        .mind
        .noise = Some(Pos::new(6, 2));
    let (_, events) = act(&mut w, kobold);
    assert!(attacked(&events, kobold, player), "{events:?}");
    assert_eq!(
        mind(&w, kobold).noise,
        Some(Pos::new(6, 2)),
        "a square someone was on is not spent"
    );
}

// ---- the bump ---------------------------------------------------------------------------------

/// The corridor: a kobold on (3, 1) going to look at (6, 1), the invisible player on (4, 1) in
/// its way.
fn bump_fixture() -> (World, ActorId) {
    let (mut w, kobold) = with_kobold(CORRIDOR, Pos::new(3, 1), Pos::new(4, 1));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    // Each has forgotten the other.
    w.state.actors.get_mut(&player).expect("me").noticed.clear();
    w.state.actors.get_mut(&kobold).expect("it").noticed.clear();
    w.state
        .actors
        .get_mut(&kobold)
        .expect("it")
        .rare_mut()
        .mind
        .noise = Some(Pos::new(6, 1));
    (w, kobold)
}

#[test]
fn a_creature_bumps_into_the_invisible_player_in_its_way_then_swings_at_them() {
    let (mut w, kobold) = bump_fixture();
    let player = w.state.player;
    afflict(&mut w, kobold, "invisible");
    look(&mut w);
    let (_, events) = act(&mut w, kobold);
    assert_eq!(
        w.state.actors[&kobold].pos,
        Pos::new(3, 1),
        "it does not move"
    );
    assert_eq!(w.state.actors[&player].pos, Pos::new(4, 1));
    assert!(!attacked(&events, kobold, player));
    assert!(noticed_by(&w, kobold, player), "it notices the player");
    assert!(noticed_by(&w, player, kobold), "the player notices it");
    assert_eq!(
        mind(&w, kobold).noise,
        Some(Pos::new(4, 1)),
        "it knows the cell"
    );
    assert!(
        said(&w).iter().any(|m| m == "Something bumps into you."),
        "{:?}",
        said(&w)
    );
    // Its next action, beside the cell, is a swing at it.
    let (_, events) = act(&mut w, kobold);
    assert!(attacked(&events, kobold, player), "{events:?}");
}

#[test]
fn the_player_who_sees_the_creature_is_told_which_bumps_into_them() {
    let (mut w, kobold) = bump_fixture();
    known(&mut w, kobold);
    look(&mut w);
    assert!(w.perception.shows(kobold));
    act(&mut w, kobold);
    assert_eq!(w.state.actors[&kobold].pos, Pos::new(3, 1));
    assert!(
        said(&w).iter().any(|m| m == "The kobold bumps into you."),
        "{:?}",
        said(&w)
    );
}

#[test]
fn the_player_sees_a_creature_bump_into_something() {
    let (mut w, kobold) = with_kobold(CORRIDOR, Pos::new(3, 1), Pos::new(1, 1));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    let kind = w.state.actors[&kobold].creature;
    let ally = w.make_ally(
        kind,
        Pos::new(4, 1),
        AllySource::Summoned { spell: None },
        None,
    );
    afflict(&mut w, ally, "invisible");
    w.state
        .actors
        .get_mut(&kobold)
        .expect("it")
        .rare_mut()
        .mind
        .noise = Some(Pos::new(6, 1));
    look(&mut w);
    act(&mut w, kobold);
    assert_eq!(w.state.actors[&kobold].pos, Pos::new(3, 1));
    assert!(noticed_by(&w, kobold, ally) && noticed_by(&w, ally, kobold));
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "The kobold bumps into something."),
        "{:?}",
        said(&w)
    );
}

// ---- paths ------------------------------------------------------------------------------------

#[test]
fn paths_ignore_an_actor_the_creature_does_not_see_and_avoid_one_it_sees() {
    let goal = |q: Pos| q.chebyshev(Pos::new(6, 1)) <= 1;
    // Seen and noticed, the player blocks the corridor: it waits behind them.
    let (mut w, kobold) = with_kobold(CORRIDOR, Pos::new(3, 1), Pos::new(4, 1));
    noticed(&mut w);
    assert_eq!(w.route(kobold, Pos::new(6, 1), 1, goal), Route::Wait);
    // Invisible, they are no one in its way.
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    assert_eq!(
        w.route(kobold, Pos::new(6, 1), 1, goal),
        Route::Step(Dir::E)
    );
    // Nor are they when it has not noticed them.
    let (mut w, kobold) = with_kobold(CORRIDOR, Pos::new(3, 1), Pos::new(4, 1));
    w.state.actors.get_mut(&kobold).expect("it").noticed.clear();
    assert_eq!(
        w.route(kobold, Pos::new(6, 1), 1, goal),
        Route::Step(Dir::E)
    );
}

// ---- newest knowledge wins ------------------------------------------------------------------

#[test]
fn hearing_them_after_losing_sight_replaces_where_it_last_saw_them() {
    let (mut w, kobold) = with_kobold(ROOM, Pos::new(5, 2), Pos::new(1, 1));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    look(&mut w);
    let heard_at = Pos::new(9, 3);
    let them = w.state.actors.get_mut(&kobold).expect("it");
    them.rare_mut().mind.last_seen = Some(Pos::new(2, 1));
    them.rare_mut().mind.post = Some(Pos::new(5, 2));
    them.heard.push(Heard {
        kind: SoundKind::Footsteps,
        at: heard_at,
        source: heard_at,
        loudness: 40,
        volume: Volume::Clear,
        seen: false,
    });
    act(&mut w, kobold);
    assert_eq!(mind(&w, kobold).last_seen, None, "the old sighting is gone");
    assert_eq!(mind(&w, kobold).noise, Some(heard_at));
    assert!(
        w.state.actors[&kobold].pos.chebyshev(heard_at) < Pos::new(5, 2).chebyshev(heard_at),
        "it heads for the noise"
    );
}

#[test]
fn standing_still_after_the_guess_it_gives_up_and_goes_back_to_its_post() {
    let (mut w, kobold) = with_kobold(ROOM, Pos::new(5, 2), Pos::new(1, 3));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    let them = w.state.actors.get_mut(&kobold).expect("it");
    them.rare_mut().mind.noise = Some(Pos::new(9, 1));
    them.rare_mut().mind.post = Some(Pos::new(5, 2));
    let mut swung = false;
    let mut home = false;
    for _ in 0..30 {
        // Invisible all along (the status lasts two minutes).
        afflict(&mut w, player, "invisible");
        run(&mut w, "wait");
        swung |= said(&w)
            .iter()
            .any(|m| m == "The kobold swings at empty air.");
        assert!(
            !said(&w)
                .iter()
                .any(|m| m.contains("kobold") && m.contains("you")),
            "never at the player: {:?}",
            said(&w)
        );
        if swung && w.state.actors[&kobold].pos == Pos::new(5, 2) {
            home = true;
            break;
        }
    }
    assert!(swung && home, "{:?}", said(&w));
    assert_eq!(mind(&w, kobold).noise, None);
}

#[test]
fn drinking_the_potion_beside_it_and_staying_it_swings_where_it_last_saw_you() {
    let (mut w, kobold) = with_kobold(ROOM, Pos::new(3, 1), Pos::new(2, 1));
    noticed(&mut w);
    let player = w.state.player;
    w.state
        .actors
        .get_mut(&kobold)
        .expect("it")
        .rare_mut()
        .mind
        .last_seen = Some(Pos::new(2, 1));
    afflict(&mut w, player, "invisible");
    look(&mut w);
    let (_, events) = act(&mut w, kobold);
    assert!(attacked(&events, kobold, player), "{events:?}");
}
