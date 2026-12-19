//! What stands on the ground (#3450, #3651; docs/dev/creatures.md "Traits"): a rule of weight
//! passes the `weightless` by, a rule of being in something the `airborne`. Each test sets a
//! fixture flyer (`kite`), a ghost (`wisp`: incorporeal, on foot), and their walking twin (`hob`)
//! to the one rule.

use crate::action::{AttackKind, Event};
use crate::burden::Burden;
use crate::content::{Content, ContentFiles, CreatureSpawn};
use crate::geom::{Dir, Pos};
use crate::ice::Shock;
use crate::noise::{Act, plain_noise};
use crate::test_support::{rig, run};
use crate::world::creatures::ai::Stepped;
use crate::world::{ActorId, World};
use std::sync::{Arc, LazyLock};

/// A heavy flyer and its walking twin: heavy, so thin ice gives way under the walker for
/// certain; peaceful, so nothing they do is a fight.
const FLYERS: &str = r##"
[[creature]]
id = "kite"
name = "kite"
glyph = "k"
fg = "#a08060"
weight = 400000
base_hp = 100
footsteps = 20
faction = "peaceful"
traits = ["airborne"]

[[creature]]
id = "wisp"
name = "wisp"
glyph = "w"
fg = "#a08060"
weight = 400000
base_hp = 100
footsteps = 20
faction = "peaceful"
traits = ["incorporeal"]

[[creature]]
id = "hob"
name = "hob"
glyph = "h"
fg = "#a08060"
weight = 400000
base_hp = 100
footsteps = 20
faction = "peaceful"
"##;

/// A cold, lit hall: thin ice (t), a pit (^), still water (~), deep water (D), a web (w),
/// grass (g), and floor between them; its last row's east end is an unstable room.
const HALL: &str = r#"
name = "Flight hall"
temperature = -5
ambient = [255, 255, 255, 0]
map = '''
###############
#@............#
#.............#
#.t.^.~.D.w.g.#
#.............#
###############
'''
[[room]]
effect = "unstable"
area = [10, 4, 13, 4]
[legend]
"@" = { terrain = "floor", spawn = "player" }
"t" = { terrain = "water", ice = 20 }
"^" = { terrain = "floor", trap = "pit" }
"~" = "water"
"D" = "deep_water"
"w" = "web"
"g" = "grass"
"#;

const THIN: Pos = Pos::new(2, 3);
const PIT: Pos = Pos::new(4, 3);
const WATER: Pos = Pos::new(6, 3);
const DEEP: Pos = Pos::new(8, 3);
const GRASS: Pos = Pos::new(12, 3);
const FLOOR: Pos = Pos::new(5, 1);

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/flyers.toml", FLYERS);
    files.insert("levels/flight.toml", HALL);
    files.insert(
        "scenarios/flight.toml",
        "name = \"flight\"\nstart_level = \"flight\"\nhp = 100\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn hall() -> World {
    World::new(CONTENT.clone(), "flight", None).expect("scenario starts")
}

/// A creature of type `kind` (`kite` or `hob`) at `p`.
fn at(w: &mut World, kind: &str, p: Pos) -> ActorId {
    let content = w.content.clone();
    let spawn = CreatureSpawn {
        creature: content.creature_id(kind).expect("a fixture creature"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let level = w.state.current_level.clone();
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn)
}

/// A creature of type `kind` steps east onto `to` in a fresh hall: the hall, it, what the step
/// came to, and its events.
fn step_onto(kind: &str, to: Pos) -> (World, ActorId, Stepped, Vec<Event>) {
    let mut w = hall();
    let id = at(&mut w, kind, Pos::new(to.x - 1, to.y));
    let mut events = Vec::new();
    let stepped = w.creature_steps(id, Dir::E, &mut events);
    (w, id, stepped, events)
}

fn fell_in(events: &[Event], who: ActorId) -> bool {
    (events.iter()).any(|e| matches!(e, Event::FellThroughIce { actor, .. } if *actor == who))
}

#[test]
fn thin_ice_never_gives_way_under_a_flyer() {
    let (_, hob, _, events) = step_onto("hob", THIN);
    assert!(fell_in(&events, hob), "the walker breaks through");
    let (w, kite, _, events) = step_onto("kite", THIN);
    assert_eq!(w.state.actors[&kite].pos, THIN);
    assert!(!fell_in(&events, kite));
    assert!(w.state.current().ice_at(THIN).is_some(), "the ice is whole");
}

#[test]
fn ice_a_burst_breaks_drops_no_flyer_in() {
    for (kind, falls) in [("hob", true), ("kite", false)] {
        let mut w = hall();
        let id = at(&mut w, kind, THIN);
        let mut events = Vec::new();
        assert_eq!(
            w.shock(THIN, 0, Shock::Heat, &mut events),
            1,
            "the ice broke"
        );
        assert_eq!(fell_in(&events, id), falls, "{kind}");
    }
}

#[test]
fn a_floor_trap_never_goes_off_under_a_flyer() {
    for (kind, springs) in [("hob", true), ("kite", false)] {
        let (w, id, _, _) = step_onto(kind, PIT);
        assert_eq!(w.state.actors[&id].pos, PIT);
        assert_eq!(w.sprung > 0, springs, "{kind}");
    }
}

#[test]
fn deep_water_is_open_to_a_flyers_steps() {
    let (_, _, stepped, _) = step_onto("hob", DEEP);
    assert!(matches!(stepped, Stepped::Blocked), "the walker keeps out");
    let (w, kite, stepped, _) = step_onto("kite", DEEP);
    assert!(matches!(stepped, Stepped::Moved(_)));
    assert_eq!(w.state.actors[&kite].pos, DEEP);
}

#[test]
fn a_flyers_step_costs_a_plain_steps_over_any_ground() {
    let mut w = hall();
    let hob = at(&mut w, "hob", Pos::new(1, 2));
    let kite = at(&mut w, "kite", Pos::new(1, 4));
    let price = |id, p| w.step_price_at(id, p, false);
    assert!(price(hob, WATER) > price(hob, FLOOR), "wading is dearer");
    for p in [WATER, DEEP, PIT] {
        assert_eq!(price(kite, p), price(kite, FLOOR), "at {p:?}");
    }
}

#[test]
fn the_water_never_quenches_a_flyer() {
    for (kind, quenched) in [("hob", true), ("kite", false)] {
        let mut w = hall();
        let id = at(&mut w, kind, Pos::new(WATER.x - 1, WATER.y));
        let burning = w.content.status_id("burning").expect("burning");
        w.afflict(id, burning, 1, None, &mut Vec::new());
        assert!(w.state.actors[&id].effects.has(burning));
        w.creature_steps(id, Dir::E, &mut Vec::new());
        assert_eq!(w.state.actors[&id].pos, WATER);
        assert_eq!(
            !w.state.actors[&id].effects.has(burning),
            quenched,
            "{kind}"
        );
    }
}

#[test]
fn the_weightless_sound_the_same_over_any_terrain() {
    let mut w = hall();
    let hob = at(&mut w, "hob", Pos::new(1, 2));
    let kite = at(&mut w, "kite", Pos::new(1, 4));
    let wisp = at(&mut w, "wisp", Pos::new(2, 4));
    let loudness = |id: ActorId, p| {
        let actor = &w.state.actors[&id];
        plain_noise(
            &w.content,
            w.state.current(),
            actor,
            Burden::Unburdened,
            Act::Step(p),
        )
        .map_or(0, |n| n.loudness)
    };
    assert_ne!(loudness(hob, WATER), loudness(hob, FLOOR), "water splashes");
    assert_eq!(loudness(kite, WATER), loudness(kite, FLOOR));
    assert_eq!(loudness(wisp, WATER), loudness(wisp, FLOOR));
}

/// A creature of type `kind` makes way for the player onto `to`, from the cell west of it.
fn swapped_onto(kind: &str, to: Pos) -> (World, ActorId, Vec<Event>) {
    let mut w = hall();
    let from = Pos::new(to.x - 1, to.y);
    let id = at(&mut w, kind, from);
    let mut events = Vec::new();
    w.swap_places(id, from, to, true, &mut events);
    (w, id, events)
}

#[test]
fn a_ghost_swapped_onto_a_floor_trap_springs_none() {
    assert!(
        swapped_onto("hob", PIT).0.sprung > 0,
        "the walker springs it"
    );
    assert_eq!(swapped_onto("wisp", PIT).0.sprung, 0);
}

#[test]
fn thin_ice_holds_under_a_ghost_swapped_onto_it() {
    let (_, hob, events) = swapped_onto("hob", THIN);
    assert!(fell_in(&events, hob), "the walker breaks through");
    let (w, wisp, events) = swapped_onto("wisp", THIN);
    assert!(!fell_in(&events, wisp));
    assert!(w.state.current().ice_at(THIN).is_some(), "the ice is whole");
}

#[test]
fn an_unstable_room_warps_a_ghost_as_it_does_a_walker() {
    for kind in ["hob", "wisp"] {
        let mut w = hall();
        let id = at(&mut w, kind, Pos::new(10, 4));
        let label = format!("warp/{}", w.state.actors.key(id));
        rig(&mut w, &label, |r| r.below(100) == 0);
        w.creature_steps(id, Dir::E, &mut Vec::new());
        assert_ne!(w.state.actors[&id].pos, Pos::new(11, 4), "{kind}");
    }
}

#[test]
fn a_web_never_catches_a_flyer() {
    let mut w = hall();
    let hob = at(&mut w, "hob", Pos::new(1, 2));
    let kite = at(&mut w, "kite", Pos::new(1, 4));
    assert!(w.catchable(hob));
    assert!(!w.catchable(kite));
}

/// Whether a creature of type `kind`, stepping onto slick ground with its check rigged to fail,
/// is Staggered.
fn slips(kind: &str) -> bool {
    let mut w = hall();
    let id = at(&mut w, kind, Pos::new(FLOOR.x - 1, FLOOR.y));
    run(&mut w, &format!("zone:slick@{},{},0", FLOOR.x, FLOOR.y));
    let key = w.state.actors.key(id);
    rig(&mut w, &format!("zone/trip/{key}"), |rng| {
        crate::combat::roll_natural(rng) == crate::combat::FUMBLE
    });
    w.creature_steps(id, Dir::E, &mut Vec::new());
    assert_eq!(w.state.actors[&id].pos, FLOOR);
    let staggered = w.content.ids().staggered.expect("staggered");
    w.state.actors[&id].effects.has(staggered)
}

#[test]
fn slick_ground_never_trips_a_flyer() {
    assert!(slips("hob"));
    assert!(!slips("kite"));
}

#[test]
fn rime_never_chills_a_flyer() {
    for (kind, chilled) in [("hob", true), ("kite", false)] {
        let mut w = hall();
        let id = at(&mut w, kind, FLOOR);
        run(&mut w, &format!("zone:rime@{},{},0", FLOOR.x, FLOOR.y));
        w.zone_turn_start(id, &mut Vec::new());
        let sluggish = w.content.status_id("sluggish").expect("sluggish");
        assert_eq!(w.state.actors[&id].effects.has(sluggish), chilled, "{kind}");
    }
}

#[test]
fn a_fire_zone_never_burns_a_flyer() {
    for (kind, burnt) in [("hob", true), ("kite", false)] {
        let mut w = hall();
        let id = at(&mut w, kind, FLOOR);
        run(&mut w, &format!("zone:fire@{},{},0", FLOOR.x, FLOOR.y));
        let mut events = Vec::new();
        w.zone_turn_start(id, &mut events);
        let attacked = (events.iter()).any(|e| {
            matches!(e, Event::Attacked { target, kind: AttackKind::Spell, .. } if *target == id)
        });
        assert_eq!(attacked, burnt, "{kind}");
    }
}

#[test]
fn burning_ground_never_burns_a_flyer() {
    for (kind, burnt) in [("hob", true), ("kite", false)] {
        let mut w = hall();
        let id = at(&mut w, kind, GRASS);
        w.catch_fire(&[GRASS]);
        assert!(w.state.current().is_burning(GRASS));
        let hp = w.state.actors[&id].hp;
        w.fire_turn_start(id, &mut Vec::new());
        let now = w.state.actors.get(&id).map_or(0, |a| a.hp);
        assert_eq!(now < hp, burnt, "{kind}");
    }
}

#[test]
fn a_flyer_neither_goes_round_fire_nor_steps_out_of_it() {
    let mut w = hall();
    let hob = at(&mut w, "hob", Pos::new(1, 2));
    let kite = at(&mut w, "kite", Pos::new(1, 4));
    assert!(!w.fireproof(hob));
    assert!(w.fireproof(kite));
}
