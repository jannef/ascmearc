//! Long knockback and the slam (#3015; `docs/design/martial-arts.md` N6): a `knockback` of up
//! to 10 `cells` drives a foe it hits cell by cell until it is stopped; stopped by a wall or a
//! body, it takes the `slam` dice once for every cell it did not travel, doubled on a critical;
//! one standing fast (planted, here by its stance, N7) is not moved. Built on a fixture ability
//! and stance (no shipped content has them yet).

use crate::content::{CombatStance, ContentFiles, STAMINA};
use crate::dice::Dice;
use crate::geom::Dir;
use crate::test_support::{Rolled, peek, rig_blow};
use crate::world::combat::plant::Planted;
use crate::world::*;

/// A drive of three cells that slams, at bare hands' first value; a stance that plants.
const ABILITY: &str = "[[weapon_ability]]\nid = \"wt_drive\"\nname = \"Drive\"\n\
                       description = \"A blow that drives a foe back.\"\nskills = [\"unarmed\"]\n\
                       value = 1\nkind = \"active\"\naim = \"direction\"\nstamina = 2\n\
                       energy = { action = \"melee\", percent = 100 }\n\
                       systems = [\"weapon_abilities\", \"stamina\"]\n\
                       [weapon_ability.effect]\nkind = \"knockback\"\ncells = 3\nslam = \"1d6\"\n";
const STANCE: &str = "\n[[stance]]\nid = \"wt_rooted\"\nname = \"Rooted stance\"\nplant = 1\n";

/// A post in plate no bare-handed blow gets through (Protection soaks at least 20), so what it
/// loses is the slam's alone; its flying twin (a kite) and its incorporeal one; and a plain post, which a critical gets through (a soaked blow is
/// no critical).
const CREATURES: &str = r##"
[[creature]]
id = "wt_rock"
name = "rock post"
glyph = "r"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
natural = { defence = 0, protection = 40, name = "stone skin" }

[[creature]]
id = "wt_post"
name = "post"
glyph = "p"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000

[[creature]]
id = "wt_kite"
name = "kite"
glyph = "k"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
natural = { defence = 0, protection = 40, name = "stone skin" }
traits = ["airborne"]

[[creature]]
id = "wt_ghost"
name = "ghost post"
glyph = "o"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
natural = { defence = 0, protection = 40, name = "stone skin" }
traits = ["incorporeal"]
"##;

fn level(map: &str) -> String {
    format!(
        r##"name = "Yard"
ambient = [255, 255, 255, 0]
map = '''
{map}'''
[legend]
"@" = {{ terrain = "floor", spawn = "player" }}
"r" = {{ terrain = "floor", creature = "wt_rock" }}
"p" = {{ terrain = "floor", creature = "wt_post" }}
"k" = {{ terrain = "floor", creature = "wt_kite" }}
"o" = {{ terrain = "floor", creature = "wt_ghost" }}
"~" = {{ terrain = "deep_water" }}
"^" = {{ terrain = "floor", trap = "pit" }}
"t" = {{ terrain = "water", ice = 20 }}
"=" = {{ terrain = "lava" }}
"##
    )
}

/// A world on `map` where nobody but the player acts; the player, bare-handed at Unarmed 10,
/// holds a full pool of stamina.
fn world(map: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert("data/weapon_abilities/zz_wt_drive.toml", ABILITY);
    files.insert("data/creatures/zz_wt_rock.toml", CREATURES);
    files.edit_table("stances", |text| format!("{text}{STANCE}"));
    files.insert("levels/wt_yard.toml", &level(map));
    files.insert(
        "scenarios/wt_yard.toml",
        "name = \"Yard\"\nstart_level = \"wt_yard\"\nhp = 1000\nstats = { toughness = 14 }\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "wt_yard", None).expect("world");
    let player = w.player_id();
    for actor in w.state.actors.values_mut() {
        if actor.id != player {
            actor.energy = -1_000_000_000;
        }
    }
    let table = w.content().weapon_skills();
    let unarmed = table.id("unarmed").expect("unarmed");
    w.player_mut().weapon_skills = crate::weapon_skills::WeaponSkills::from_values([(unarmed, 10)]);
    let stamina = w.content().resource_id(STAMINA).expect("stamina");
    w.grant_resource(player, stamina);
    w.player_mut()
        .rare_mut()
        .resources
        .get_mut(stamina)
        .expect("the pool")
        .value = 12;
    w
}

/// The post east of the player.
fn rock(w: &World) -> ActorId {
    let level = &w.state.current().record.id;
    let at = w.state.player().pos.step(Dir::E);
    w.state.actor_at(level, at).expect("the post").id
}

/// The player's next blow at the post east of them is rigged to `rolled`: the post's id.
fn rigged(w: &mut World, rolled: Rolled) -> ActorId {
    let post = rock(w);
    let player = w.player_id();
    rig_blow(w, (player, post), rolled);
    post
}

/// The player drives east.
fn drive(w: &mut World) {
    let outcome = w.apply(&"use:wt_drive:E".parse::<Action>().expect("action text"));
    assert!(outcome.took_turn, "the drive was used");
}

/// The slam's dice rolled once for each of `cells` from the stream the next slam of the player
/// at `post` draws.
fn slam_of(w: &World, post: ActorId, cells: usize) -> i32 {
    let actors = &w.state.actors;
    let label = format!(
        "weapon_ability/slam/{}/{}",
        actors.key(w.player_id()),
        actors.key(post)
    );
    let mut rng = peek(w, &label);
    let dice = Dice::of(1, 6);
    (0..cells).map(|_| dice.roll(&mut rng)).sum()
}

fn lost_hp(w: &World, id: ActorId) -> i32 {
    let actor = &w.state.actors[&id];
    actor.max_hp() - actor.hp
}

#[test]
fn a_three_cell_knockback_moves_the_foe_three_cells() {
    let mut w = world("#########\n#@r.....#\n#########\n");
    let post = rigged(&mut w, Rolled::Hit);
    drive(&mut w);
    assert_eq!(w.state.actors[&post].pos.x, 5);
}

#[test]
fn a_knockback_stopped_by_a_wall_slams_for_the_cells_left() {
    // Driven a cell, the wall stops it with two cells left.
    let mut w = world("#####\n#@r.#\n#####\n");
    let post = rigged(&mut w, Rolled::Hit);
    let slam = slam_of(&w, post, 2);
    drive(&mut w);
    assert_eq!(w.state.actors[&post].pos.x, 3);
    assert_eq!(lost_hp(&w, post), slam);
}

/// What the plain post east of the player on `map` loses to a drive rigged to a critical, and
/// the slam's dice rolled once for each of `cells` from the stream its slam draws.
fn critical_drive(map: &str, cells: usize) -> (i32, i32) {
    let mut w = world(map);
    let post = rigged(&mut w, Rolled::Critical);
    let slam = slam_of(&w, post, cells);
    drive(&mut w);
    (lost_hp(&w, post), slam)
}

#[test]
fn a_knockback_toward_deep_water_stops_at_the_brink_with_no_slam() {
    // Driven a cell, the water stops it with two cells left: a soft stop, nothing to slam into.
    let mut w = world("######\n#@r.~#\n######\n");
    let post = rigged(&mut w, Rolled::Hit);
    drive(&mut w);
    assert_eq!(w.state.actors[&post].pos.x, 3);
    assert_eq!(lost_hp(&w, post), 0);
}

#[test]
fn a_knockback_toward_lava_stops_at_the_brink_with_no_slam() {
    let mut w = world("######\n#@r.=#\n######\n");
    let post = rigged(&mut w, Rolled::Hit);
    drive(&mut w);
    assert_eq!(w.state.actors[&post].pos.x, 3);
    assert_eq!(lost_hp(&w, post), 0);
}

/// Where the post (`r`) or its flying twin (`k`) on `map` ends, driven three cells east from x 2.
fn driven_to(map: &str, who: char) -> i32 {
    let mut w = world(&map.replace('r', &who.to_string()));
    let post = rigged(&mut w, Rolled::Hit);
    drive(&mut w);
    w.state.actors[&post].pos.x
}

#[test]
fn a_knockback_carries_a_flyer_over_deep_water() {
    let map = "########\n#@r.~..#\n########\n";
    assert_eq!(driven_to(map, 'r'), 3, "the walker stops at the brink");
    assert_eq!(
        driven_to(map, 'k'),
        5,
        "the flyer goes the full three cells"
    );
}

#[test]
fn a_knockback_carries_a_flyer_over_a_trap() {
    let map = "########\n#@r.^..#\n########\n";
    assert_eq!(driven_to(map, 'r'), 3, "the trap stops the walker");
    assert_eq!(
        driven_to(map, 'k'),
        5,
        "the flyer goes the full three cells"
    );
}

#[test]
fn a_knockback_carries_a_flyer_over_ice() {
    let map = "########\n#@r.t..#\n########\n";
    assert_eq!(driven_to(map, 'r'), 3, "the ice stops the walker");
    assert_eq!(
        driven_to(map, 'k'),
        5,
        "the flyer goes the full three cells"
    );
}

/// Nothing of a ghost presses down, but it is on foot: the water's brink stops it.
#[test]
fn a_knockback_carries_a_ghost_over_a_trap_and_ice_but_not_deep_water() {
    assert_eq!(
        driven_to("########\n#@r.^..#\n########\n", 'o'),
        5,
        "a trap"
    );
    assert_eq!(driven_to("########\n#@r.t..#\n########\n", 'o'), 5, "ice");
    assert_eq!(
        driven_to("########\n#@r.~..#\n########\n", 'o'),
        3,
        "the brink"
    );
}

#[test]
fn a_critical_doubles_the_slam() {
    // The same critical blow (the same draws) with room to go and against a wall two cells
    // short: the difference is the slam.
    let (open, _) = critical_drive("#########\n#@p.....#\n#########\n", 0);
    let (walled, slam) = critical_drive("#####\n#@p.#\n#####\n", 2);
    assert_eq!(walled - open, 2 * slam);
}

#[test]
fn a_foe_planted_by_its_stance_is_not_moved() {
    let mut w = world("#########\n#@r.....#\n#########\n");
    let post = rigged(&mut w, Rolled::Hit);
    let rooted = w.content().stances().find("wt_rooted").expect("the stance");
    assert!(matches!(rooted, CombatStance::Martial(_)));
    let actor = w.state.actors.get_mut(&post).expect("the post");
    actor.stance = rooted;
    actor.rare_mut().planted = Some(Planted {
        at: actor.pos,
        turns: 1,
    });
    drive(&mut w);
    assert_eq!(w.state.actors[&post].pos.x, 2);
}
