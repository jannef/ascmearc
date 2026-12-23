//! Hagolscūr's Burst power (`hail.rs`): every shot, hit or miss, brings down hail on the
//! cell it stops at and the eight about it, everyone there struck in full and chilled, the
//! shooter spared; the cells iced for its turns, the ice chilling who starts a turn on it; none
//! for a throw or another sling; and the load's checks of the launcher powers.

use crate::action::{Action, AttackKind, Event};
use crate::content::{Power, ZoneKind};
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{CONTENT, Scene, actor_at, gives, outfit, said, scene};
use crate::time::Duration;
use crate::world::*;

// The player at (2, 2); kobolds about the cell (7, 2), and one far off at (9, 5). Lit.
fn downs() -> Scene {
    scene(
        "
###########
#......o..#
#.@.......#
#......oo.#
#.........#
#........o#
###########",
    )
    .level("ambient = [200, 200, 200, 0]")
    .legend('o', "creature = \"kobold\"")
    .start("vision = \"normal\"\nstats = { strength = 14, dexterity = 14, toughness = 12 }")
    .seed(1)
}

/// The player holding unique sling `sling` (or a plain one) with twenty stones ready; every
/// kobold with hit points to spare.
fn world(sling: Option<&str>) -> World {
    let mut w = downs().world();
    let content = w.content().clone();
    let launcher = match sling {
        Some(id) => content.unique(id).expect(id).stack.clone(),
        None => Stack::one(content.object_id("sling").expect("a sling")),
    };
    let stones = content.object_id("sling_stone").expect("stones");
    let me = w.state.player;
    outfit(&mut w, me, [launcher, Stack::new(stones, 20)]);
    let player = w.player_id();
    for a in w.state.actors.values_mut().filter(|a| a.id != player) {
        a.hp = 100_000;
    }
    w
}

fn kobold_at(w: &World, at: Pos) -> ActorId {
    actor_at(w, at.x, at.y)
}

/// The turns Hagolscūr's ice lasts, by its data.
fn ice() -> u64 {
    match &CONTENT.unique("hagolscur").expect("Hagolscūr").power {
        Some(Power::Burst(burst)) => burst.ice.into(),
        _ => panic!("Hagolscūr's power is a burst"),
    }
}

fn hp(w: &World, id: ActorId) -> i32 {
    w.state.actors[&id].hp
}

fn sluggish(w: &World, id: ActorId) -> bool {
    let status = w.content().status_id("sluggish").expect("sluggish");
    w.state.actors[&id].effects.has(status)
}

const ABOUT: [Pos; 3] = [Pos::new(7, 1), Pos::new(7, 3), Pos::new(8, 3)];
const FAR: Pos = Pos::new(9, 5);

/// A stone at an empty cell, a miss by any name: hail on it and the eight about it, everyone
/// there struck and chilled, the one far off untouched, the shooter spared; the cells iced.
#[test]
fn a_stone_brings_hail_down_where_it_stops() {
    let mut w = world(Some("hagolscur"));
    let about: Vec<ActorId> = ABOUT.iter().map(|&p| kobold_at(&w, p)).collect();
    let far = kobold_at(&w, FAR);
    let before: Vec<i32> = about.iter().map(|&k| hp(&w, k)).collect();
    let (far_hp, mine) = (hp(&w, far), w.state.player().hp);
    let out = w.apply(&Action::Fire(Pos::new(7, 2)));
    assert!(out.took_turn);
    for (k, was) in about.iter().zip(before) {
        assert!(hp(&w, *k) < was, "struck by the hail");
        assert!(sluggish(&w, *k), "chilled");
    }
    assert_eq!(hp(&w, far), far_hp, "out of it");
    assert_eq!(w.state.player().hp, mine);
    assert!(
        said(&w).iter().any(|l| l == "Hail hammers down!"),
        "{:?}",
        said(&w)
    );
    // The hail's blows are its own, not the stone's too, which struck nobody.
    let own = said(&w);
    assert!(
        own.contains(&"You shoot a sling stone.".to_string()),
        "{own:?}"
    );
    assert!(
        !own.iter()
            .any(|l| l.starts_with("You") && l.contains("kobold")),
        "{own:?}"
    );
    let rime: Vec<_> = (w.zones().iter())
        .filter(|z| z.kind() == ZoneKind::Rime)
        .collect();
    assert_eq!(rime.len(), 1);
    let cells: Vec<Pos> = rime[0].cells().collect();
    assert_eq!(cells.len(), 9, "{cells:?}");
    assert!(cells.contains(&Pos::new(7, 2)) && cells.contains(&Pos::new(8, 3)));
    assert_eq!(rime[0].by(), w.player_id());
}

/// The ice lasts its turns, and chills who starts a turn on it, as Rime's cold does.
#[test]
fn the_ice_chills_who_starts_a_turn_on_it_for_its_turns() {
    let mut w = world(Some("hagolscur"));
    let now = w.state.time;
    let player = w.player_id();
    let mut events = Vec::new();
    w.shot_hail(player, Pos::new(7, 2), &mut events);
    let zone = (w.zones().iter())
        .find(|z| z.kind() == ZoneKind::Rime)
        .expect("ice");
    let turns = Duration::seconds(6 * ice());
    assert_eq!(zone.until(), now + turns);
    let kobold = kobold_at(&w, Pos::new(7, 1));
    let status = w.content().status_id("sluggish").expect("sluggish");
    w.edit_actor(kobold).unwrap().effects.remove(status);
    w.zone_turn_start(kobold, &mut events);
    assert!(sluggish(&w, kobold), "chilled again on the ice");
    let far = kobold_at(&w, FAR);
    w.zone_turn_start(far, &mut events);
    assert!(!sluggish(&w, far), "no ice there");
}

/// The hail knows its own: a stone loosed at the cell beside the slinger spares them.
#[test]
fn the_hail_spares_its_slinger_and_no_one_else() {
    let mut w = world(Some("hagolscur"));
    let player = w.player_id();
    // Hit or miss, the stone stops at (3, 2), the slinger and a kobold beside it.
    let beside = kobold_at(&w, ABOUT[0]);
    w.state.actors.get_mut(&beside).expect("a kobold").pos = Pos::new(4, 2);
    let (mine, theirs) = (w.state.player().hp, hp(&w, beside));
    let mut events = Vec::new();
    w.shot_hail(player, Pos::new(3, 2), &mut events);
    assert_eq!(w.state.player().hp, mine);
    assert!(hp(&w, beside) < theirs, "struck by the hail");
    let struck: Vec<ActorId> = (events.iter())
        .filter_map(|e| match *e {
            Event::Attacked {
                target,
                kind: AttackKind::Spell,
                ..
            } => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(struck, [beside]);
}

#[test]
fn no_hail_from_a_plain_sling_or_a_throw() {
    let at = Pos::new(7, 2);
    for (sling, throws) in [(None, false), (Some("hagolscur"), true)] {
        let mut w = world(sling);
        let about: Vec<ActorId> = ABOUT.iter().map(|&p| kobold_at(&w, p)).collect();
        let before: Vec<i32> = about.iter().map(|&k| hp(&w, k)).collect();
        let action = match throws {
            true => Action::Throw {
                item: gives(&mut w, "dagger", 1),
                at,
            },
            false => Action::Fire(at),
        };
        let out = w.apply(&action);
        let flew = |e: &Event| matches!(e, Event::Missile { .. });
        assert!(out.events.iter().any(flew), "{action:?}");
        let after: Vec<i32> = about.iter().map(|&k| hp(&w, k)).collect();
        assert_eq!(before, after, "{action:?}");
        assert!(w.zones().is_empty(), "{action:?}");
    }
}

#[test]
fn the_launcher_powers_need_a_launcher_and_their_names() {
    let load = |object: &str, power: &str| {
        let mut files = downs().files();
        files.insert(
            "data/uniques/test_power.toml",
            &format!(
                "[[unique]]\nid = \"test_power\"\nname = \"Test\"\nobject = \"{object}\"\n\
                 affixes = [\"of_precision=1\"]\nlevel = 10\npower = {{ {power}, phrase = \"It does.\" }}\n"
            ),
        );
        Content::load(&files).map(|_| ()).map_err(|e| e.to_string())
    };
    let burst = "burst = { spell = \"rime\", radius = 1, damage = \"2d6\", ice = 5 }";
    let feller = "feller = { larger_than = \"small\", bonus = 6 }";
    for power in [burst, feller] {
        assert_eq!(load("sling", power), Ok(()), "{power}");
        let err = load("dagger", power).expect_err("not on a dagger");
        assert!(err.contains("needs a launcher"), "{err}");
    }
    let err = load(
        "sling",
        "burst = { spell = \"cure_wounds\", radius = 1, damage = \"2d6\" }",
    );
    let err = err.expect_err("heals");
    assert!(err.contains("`cure_wounds` is no damage spell"), "{err}");
    let err = load("sling", "feller = { larger_than = \"huge\", bonus = 6 }");
    assert!(err.expect_err("no such size").contains("unknown size"));
    let err = load("sling", &format!("{burst}, {feller}"));
    assert!(err.expect_err("two powers").contains("name one of"));
}
