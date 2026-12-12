//! The collapsed floor (design §9.13; `world/fixtures/collapse.rs`): a step of the
//! player onto its cracked floor gives way with 15 % (doubled while Burdened), and they fall to
//! the level below, hurt (a fall can kill) and Staggered; Old delver never falls; creatures
//! never do; no draw anywhere else; Dodging softens the fall. A generated one keeps a sound rim
//! round its cracks.

use crate::burden::Burden;
use crate::content::ContentFiles;
use crate::object::Stack;
use crate::test_support::draws;
use crate::test_support::{builtin, said_text as said};
use crate::world::*;

/// A hall with a collapsed floor over x 10 to 19 (`:` its cracked floor, `.` one plain cell of
/// it) and a way down to the cellar.
const TOP: &str = "\
##############################
#@........::::::::::........>#
#.........::::.:::::.........#
#.........::::::::::.....r...#
##############################
";

/// The cellar: stairs up, open floor, and a vault behind a locked door.
const CELLAR: &str = "\
############
#<.....#VVV#
#......+VVV#
#......#VVV#
############
";

/// A cracked cell of the room.
const CRACKED: Pos = Pos::new(11, 2);
/// A cell of the room with no cracks.
const SOUND: Pos = Pos::new(14, 2);
/// A cell of the hall outside the room.
const OUTSIDE: Pos = Pos::new(5, 2);

fn world_with(down: &str, rat: bool) -> World {
    let top = if rat {
        TOP.to_string()
    } else {
        TOP.replace('r', ".")
    };
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_top.toml",
        &format!(
            "name = \"Top\"\nambient = [120, 120, 120, 0]\nmap = '''\n{top}'''\n\
             [[room]]\neffect = \"collapsed\"\narea = [10, 0, 19, 4]\n[legend]\n\
             \":\" = \"cracked_floor\"\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \">\" = {{ terrain = \"stairs_down\"{down} }}\n"
        ),
    );
    files.insert(
        "levels/test_cellar.toml",
        &format!(
            "name = \"Cellar\"\nambient = [120, 120, 120, 0]\nmap = '''\n{CELLAR}'''\n\
             [legend]\n\"V\" = \"floor\"\n\
             \"+\" = {{ terrain = \"door_closed\", lock = \"vault\" }}\n\
             \"<\" = {{ terrain = \"stairs_up\", to = \"test_top\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_collapse.toml",
        "name = \"T\"\nstart_level = \"test_top\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_collapse", None).expect("world")
}

fn world() -> World {
    world_with(", to = \"test_cellar\"", false)
}

/// Puts the player back on the top level at `at`, whole.
fn back(w: &mut World, at: Pos) {
    w.state.current_level = "test_top".into();
    let content = w.content.clone();
    let id = w.state.player;
    w.state.actors.set_level(id, "test_top");
    let player = w.player_mut();
    player.pos = at;
    player.hp = player.max_hp(&content);
}

/// The player steps onto `at` `times` times (put back after each fall); how many fell.
fn falls(w: &mut World, at: Pos, times: u32) -> u32 {
    let mut fell = 0;
    for _ in 0..times {
        back(w, at);
        if w.collapse_step(at, &mut Vec::new()) {
            fell += 1;
        }
    }
    fell
}

#[test]
fn the_collapsed_floor_needs_a_level_below_and_only_it_collapses() {
    let content = builtin();
    let effects = content.room_effects();
    let def = effects.get(effects.id("collapsed").expect("collapsed"));
    // Only on a level with another below it.
    assert!(def.eligible(40, true) && !def.eligible(40, false));
    for e in effects.defs().iter().filter(|e| e.id != "collapsed") {
        assert!(e.collapse.is_none(), "{}", e.id);
    }
}

/// The effect's chance a step on its cracks gives way, read from the content.
fn chance(w: &World) -> u32 {
    let effects = w.content.room_effects();
    let collapsed = effects.get(effects.id("collapsed").expect("collapsed"));
    u32::from(collapsed.collapse.expect("a collapse").chance)
}

/// The next step's draw (`collapse/player`, its first `below(100)`) rigged to `drawn`.
fn rig_draw(w: &mut World, drawn: u32) {
    crate::test_support::rig(w, "collapse/player", |r| r.below(100) == drawn);
}

/// The player is put on `at` and steps onto it under a draw of `drawn`: whether they fell.
fn step_drawing(w: &mut World, at: Pos, drawn: u32) -> bool {
    back(w, at);
    rig_draw(w, drawn);
    w.collapse_step(at, &mut Vec::new())
}

/// The player made Burdened by plate armour in the pack.
fn burden(w: &mut World) {
    let plate = w.content().object_id("plate_armour").expect("plate armour");
    while w.load_of(w.state.player).penalty() < Burden::Burdened {
        w.player_mut().inventory.push(Stack::one(plate));
    }
    assert_eq!(w.load_of(w.state.player).penalty(), Burden::Burdened);
}

#[test]
fn a_step_on_the_cracks_gives_way_on_a_draw_under_the_effects_chance() {
    let mut w = world();
    let c = chance(&w);
    assert!(step_drawing(&mut w, CRACKED, c - 1));
}

#[test]
fn a_step_on_the_cracks_holds_on_a_draw_of_the_effects_chance() {
    let mut w = world();
    let c = chance(&w);
    assert!(!step_drawing(&mut w, CRACKED, c));
}

#[test]
fn a_step_on_sound_floor_of_the_room_holds_whatever_the_draw() {
    let mut w = world();
    assert!(!step_drawing(&mut w, SOUND, 0));
}

#[test]
fn a_step_outside_the_room_holds_whatever_the_draw() {
    let mut w = world();
    assert!(!step_drawing(&mut w, OUTSIDE, 0));
}

#[test]
fn a_burdened_step_gives_way_on_a_draw_under_twice_the_chance() {
    let mut w = world();
    burden(&mut w);
    let c = chance(&w);
    assert!(step_drawing(&mut w, CRACKED, 2 * c - 1));
}

#[test]
fn a_burdened_step_holds_on_a_draw_of_twice_the_chance() {
    let mut w = world();
    burden(&mut w);
    let c = chance(&w);
    assert!(!step_drawing(&mut w, CRACKED, 2 * c));
}

#[test]
fn old_delver_never_falls_and_draws_nothing() {
    let mut w = world();
    w.player_mut().rare_mut().talents.take("old_delver", None);
    let rng = draws(&w);
    assert_eq!(falls(&mut w, CRACKED, 500), 0);
    assert_eq!(draws(&w), rng);
}

#[test]
fn steps_where_nothing_can_give_way_draw_nothing() {
    let mut w = world();
    let rng = draws(&w);
    falls(&mut w, SOUND, 50);
    falls(&mut w, OUTSIDE, 50);
    assert_eq!(draws(&w), rng);
    // A way down that leads nowhere yet: nothing to fall to.
    let mut w = world_with("", false);
    let rng = draws(&w);
    assert_eq!(falls(&mut w, CRACKED, 100), 0);
    assert_eq!(draws(&w), rng);
}

#[test]
fn a_creature_never_falls() {
    let mut w = world_with(", to = \"test_cellar\"", true);
    let player = w.state.player;
    let id = *(w.state.actors.keys())
        .find(|&&a| a != player)
        .expect("the rat");
    let rng = draws(&w);
    for _ in 0..200 {
        w.state.actors.get_mut(&id).expect("rat").pos = CRACKED;
        w.step_onto_trap(CRACKED, id, &mut Vec::new());
    }
    assert_eq!(w.state.actors[&id].level, "test_top");
    assert_eq!(draws(&w), rng);
}

/// The player, put on the cracks at `hp` hit points, steps onto them under a run seed rigged so
/// that the floor gives way and the fall takes `loss` hit points (any, at `None`): the events.
fn fall(w: &mut World, hp: i32, loss: Option<i32>) -> Vec<Event> {
    back(w, CRACKED);
    w.player_mut().hp = hp;
    crate::test_support::rig_trial(
        w,
        |w| w.collapse_step(CRACKED, &mut Vec::new()),
        |w, fell| fell && loss.is_none_or(|l| hp - w.state.player().hp == l),
    );
    let mut events = Vec::new();
    assert!(w.collapse_step(CRACKED, &mut events));
    events
}

#[test]
fn a_fall_takes_the_player_to_the_level_below() {
    let mut w = world();
    fall(&mut w, 100, None);
    assert_eq!(w.state.current_level, "test_cellar");
    assert_eq!(w.state.player().level, "test_cellar");
}

#[test]
fn a_fall_lands_on_open_floor_never_behind_the_locked_door_nor_on_the_stairs() {
    let mut w = world();
    fall(&mut w, 100, None);
    let player = w.state.player();
    // The open floor west of the vault's door, never the stairs.
    assert!(player.pos.x < 7, "{:?}", player.pos);
    assert_ne!(player.pos, Pos::new(1, 1));
}

#[test]
fn a_fall_hurts() {
    let mut w = world();
    fall(&mut w, 100, None);
    assert!(w.state.player().hp < 100);
}

#[test]
fn a_fall_that_spares_the_player_staggers_them() {
    let mut w = world();
    fall(&mut w, 100, None);
    let staggered = w.content().status_id("staggered").expect("staggered");
    assert!(w.state.player().effects.has(staggered));
}

#[test]
fn a_fall_is_a_change_of_level() {
    let mut w = world();
    let events = fall(&mut w, 100, None);
    assert!(events.contains(&Event::LevelChanged {
        from: "test_top".into(),
        to: "test_cellar".into()
    }));
}

#[test]
fn a_fall_is_told_as_the_floor_giving_way_and_where_to() {
    let mut w = world();
    fall(&mut w, 100, None);
    assert!(said(&w, "The floor gives way beneath you!"));
    assert!(said(&w, "You fall to Cellar."));
}

/// The hit points a fall rigged to roll `roll` takes off a player of Dodging `dodging`, and the
/// Dodging's fall effect (`Effect::Fall`) read from the content.
fn fall_with_dodging(roll: i32, dodging: i32) -> (i32, i32) {
    let mut w = world();
    fall(&mut w, 100, Some(roll));
    let seed = w.state.seed;
    let mut w = world();
    let skill = w.content().skill_id("dodging").expect("dodging");
    w.player_mut().skills.add(skill, dodging);
    let cut = (w.state.player()).skill_effect(&w.content, crate::skills::Effect::Fall);
    back(&mut w, CRACKED);
    w.player_mut().hp = 100;
    w.state.seed = seed;
    assert!(w.collapse_step(CRACKED, &mut Vec::new()), "the same draws");
    (100 - w.state.player().hp, cut)
}

#[test]
fn dodging_takes_its_fall_effect_off_a_fall() {
    // Dodging (#2829): its `fall` effect off the fall's roll; the roll is the fall's own.
    let (lost, cut) = fall_with_dodging(12, 65);
    assert!(
        cut > 0 && 12 - cut > 1,
        "a cut that leaves more than 1: {cut}"
    );
    assert_eq!(lost, 12 - cut);
}

#[test]
fn dodging_never_takes_a_fall_below_one() {
    let (lost, cut) = fall_with_dodging(2, 999);
    assert!(cut >= 2, "a cut past the roll: {cut}");
    assert_eq!(lost, 1);
}

#[test]
fn a_fall_can_kill() {
    let mut w = world();
    // The roll is at least 2: the last hit point is not spared.
    fall(&mut w, 1, None);
    let death = w.state.death.as_ref().expect("dead");
    assert_eq!(death.cause, Some(Cause::Fall));
    assert_eq!((death.by, death.of), (None, None));
}

#[test]
fn a_death_by_falling_is_told_where_it_landed() {
    let mut w = world();
    fall(&mut w, 1, None);
    let death = w.state.death.as_ref().expect("dead");
    assert_eq!(crate::test_support::place_text(&w, &death.place), "Cellar");
    assert_eq!(
        crate::test_support::epitaph(w.content(), Cause::Fall),
        "Fell through a collapsed floor"
    );
}

#[test]
fn a_fall_that_kills_does_not_stagger() {
    let mut w = world();
    fall(&mut w, 1, None);
    let staggered = w.content().status_id("staggered").expect("staggered");
    assert!(!w.state.player().effects.has(staggered));
}

/// A branch whose every special room is a collapsed floor where one fits: rooms on top, caves
/// below, and a last level under them both.
const CRUMBLING: &str = r#"
[[dungeon]]
id = "test_crumbling"
name = "Crumbling"
depth = 3
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 1
population = ["rat"]
population_count = 0
spawn = { chance = 0 }
room_effects = { chance = 100, per_level = 3, favoured = { collapsed = 100 } }
[[dungeon.levels]]
from = 2
generator = { kind = "caves" }
size = [100, 40]
"#;

/// Whether `p` is a door, open or closed.
fn door(content: &Content, level: &crate::content::LevelTemplate, p: Pos) -> bool {
    let def = content.terrain(level.terrain[p]);
    def.is_closed_door() || def.is_open_door()
}

/// The content with [`CRUMBLING`].
fn crumbling() -> Content {
    let mut files = ContentFiles::builtin();
    files.insert("data/dungeons/test_crumbling.toml", CRUMBLING);
    Content::load(&files).expect("content")
}

/// Floor `depth` of the crumbling branch, made under the first seed whose floor has a collapsed
/// floor with cracks: the content, the level, and that room.
fn cracked_floor(
    depth: u8,
) -> (
    Content,
    crate::content::LevelTemplate,
    crate::content::SpecialRoom,
) {
    let content = crumbling();
    let collapsed = content.room_effects().id("collapsed").expect("collapsed");
    let cracked = content.terrain_id("cracked_floor").expect("cracked floor");
    let id = format!("test_crumbling:{depth}");
    let cracks = |level: &crate::content::LevelTemplate| {
        (level.rooms.iter())
            .find(|r| {
                r.effect == collapsed && r.cells().iter().any(|&p| level.terrain[p] == cracked)
            })
            .cloned()
    };
    let (_, level) = crate::test_support::rig_level(&content, ("showcase", &id), None, |_, l| {
        cracks(l).is_some()
    });
    let room = cracks(&level).expect("a cracked room");
    (content, level, room)
}

/// No cell next to a crack is a wall, a door, or outside the room (a chest may stand there), and
/// no door cracks.
fn assert_sound_rim(depth: u8) {
    let (content, level, room) = cracked_floor(depth);
    let cracked = content.terrain_id("cracked_floor").expect("cracked floor");
    let walkable =
        |p: Pos| level.terrain.in_bounds(p) && content.terrain(level.terrain[p]).walkable;
    for p in room
        .cells()
        .into_iter()
        .filter(|&p| level.terrain[p] == cracked)
    {
        for q in Dir::ALL.map(|d| p.step(d)) {
            assert!(
                room.contains(q)
                    && (walkable(q) || level.chests.contains_key(&q))
                    && !door(&content, &level, q),
                "floor {depth}: {p:?} cracks beside {q:?}"
            );
        }
    }
}

/// The room's ways in (cells of it one can pass with a passable cell outside it) are joined to
/// each other across its sound floor.
fn assert_way_across(depth: u8) {
    let (content, level, room) = cracked_floor(depth);
    let cracked = content.terrain_id("cracked_floor").expect("cracked floor");
    let walkable =
        |p: Pos| level.terrain.in_bounds(p) && content.terrain(level.terrain[p]).walkable;
    let passable =
        |p: Pos| level.terrain.in_bounds(p) && (walkable(p) || door(&content, &level, p));
    let ways: Vec<Pos> = (room.cells().into_iter())
        .filter(|&p| passable(p))
        .filter(|&p| {
            (Dir::ALL.map(|d| p.step(d)).into_iter()).any(|q| !room.contains(q) && passable(q))
        })
        .collect();
    let first = *ways.first().expect("a way in");
    let sound = |p: Pos| room.contains(p) && passable(p) && level.terrain[p] != cracked;
    let mut seen = std::collections::BTreeSet::from([first]);
    let mut next = vec![first];
    while let Some(p) = next.pop() {
        for q in [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| p.step(d)) {
            if sound(q) && seen.insert(q) {
                next.push(q);
            }
        }
    }
    for way in &ways {
        assert!(
            seen.contains(way),
            "floor {depth}: no sound way from {first:?} to {way:?}"
        );
    }
}

#[test]
fn a_generated_collapsed_floor_in_rooms_keeps_a_sound_rim() {
    assert_sound_rim(1);
}

#[test]
fn a_generated_collapsed_floor_in_caves_keeps_a_sound_rim() {
    assert_sound_rim(2);
}

#[test]
fn a_generated_collapsed_floor_in_rooms_keeps_a_way_across() {
    assert_way_across(1);
}

#[test]
fn a_generated_collapsed_floor_in_caves_keeps_a_way_across() {
    assert_way_across(2);
}

/// The player, put on the cracks at (10, 1), steps east onto (11, 1) under a run seed rigged so
/// that the floor gives way.
fn walk_onto_the_cracks(w: &mut World) -> Outcome {
    back(w, Pos::new(10, 1));
    crate::test_support::rig_trial(
        w,
        |w| w.apply(&Action::Move(Dir::E)),
        |w, _| w.state.current_level == "test_cellar",
    );
    w.apply(&Action::Move(Dir::E))
}

#[test]
fn walking_onto_the_cracks_drops_the_player_through() {
    let mut w = world();
    let out = walk_onto_the_cracks(&mut w);
    assert!(out.took_turn);
    assert_eq!(w.state.current_level, "test_cellar");
}

#[test]
fn walking_into_a_collapsed_floor_says_it_creaks() {
    let mut w = world();
    back(&mut w, Pos::new(9, 1));
    // A step that holds: the floor still creaks as the room is entered.
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Move(Dir::E)),
        |w, _| w.state.current_level == "test_top",
    );
    w.apply(&Action::Move(Dir::E));
    assert!(said(&w, "The floor creaks under your weight."));
}

#[test]
fn landing_cells_leave_out_locked_vaults_stairs_and_actors() {
    let mut w = world();
    w.visit("test_cellar", Some("test_top")).expect("cellar");
    let cells = super::collapse::landing(&w.state.levels["test_cellar"], &w.state, &w.content);
    assert!(!cells.is_empty());
    assert!(
        cells.iter().all(|p| p.x < 7 && *p != Pos::new(1, 1)),
        "{cells:?}"
    );
}
