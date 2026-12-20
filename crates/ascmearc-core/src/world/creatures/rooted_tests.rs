//! Rooted creatures (#1294, `rooted.rs`): a rooted type never moves, by its own turn or anyone
//! else's doing, and still strikes and summons from where it stands.

use crate::geom::Dir;
use crate::test_support::{noticing, run, scene};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "rooted_wild"
name = "wild"
hostile = ["player"]

[[faction]]
id = "rooted_folk"
name = "folk"
"##;

/// A rooted thorn that claws, a rooted gate that calls imps, a rooted shrub of the peaceful
/// folk, and a wolf that walks as any creature does.
const CREATURES: &str = r##"
[[creature]]
id = "rooted_thorn"
name = "thorn"
glyph = "T"
fg = "#40a040"
weight = 70000
faction = "rooted_wild"
sight = 20
base_hp = 1000
rooted = true
[[creature.attack]]
damage = "3"
damage_type = "slashing"
name = "thorn"
verb = "pricks"
to_hit = 30

[[creature]]
id = "rooted_imp"
name = "imp"
glyph = "i"
fg = "#e04020"
weight = 5000
faction = "rooted_wild"
level = 1
speed = 100

[[creature]]
id = "rooted_gate"
name = "gate"
glyph = "G"
fg = "#c02020"
weight = 70000
faction = "rooted_wild"
tags = ["summoner"]
sight = 20
base_hp = 1000
rooted = true
[creature.summon]
creatures = ["rooted_imp"]
count = "1"
cooldown = 6
most = 2
verb = "lets through"

[[creature]]
id = "rooted_shrub"
name = "shrub"
glyph = "s"
fg = "#40a040"
weight = 70000
faction = "rooted_folk"
rooted = true

[[creature]]
id = "rooted_wolf"
name = "wolf"
glyph = "w"
fg = "#a0a0a0"
weight = 40000
faction = "rooted_wild"
sight = 20
base_hp = 1000
"##;

/// A lit hall of `map`: `T` a thorn, `G` a gate, `s` a shrub, `w` a wolf.
fn hall(map: &str) -> World {
    let mut hall = scene(map);
    for (glyph, kind) in [('T', "thorn"), ('G', "gate"), ('s', "shrub"), ('w', "wolf")] {
        hall = hall.legend(glyph, &format!("creature = \"rooted_{kind}\""));
    }
    (hall.file("data/factions/rooted.toml", FACTIONS))
        .file("data/creatures/rooted.toml", CREATURES)
        .without_hunger()
        .world()
}

/// The first actor of fixture creature type `kind`.
fn first_of(w: &World, kind: &str) -> ActorId {
    let id = w
        .content()
        .creature_id(&format!("rooted_{kind}"))
        .expect("a type");
    (w.state.actors.values())
        .find(|a| a.creature == id)
        .expect("one of the kind")
        .id
}

fn pos(w: &World, id: ActorId) -> Pos {
    w.state.actors[&id].pos
}

#[test]
fn a_rooted_hostile_never_steps_toward_the_player() {
    let mut w = hall("##########\n#@.....T.#\n#........#\n##########\n");
    let thorn = first_of(&w, "thorn");
    assert!(w.content().creature(w.state.actors[&thorn].creature).rooted);
    let at = pos(&w, thorn);
    run(&mut w, "wait*20");
    assert_eq!(pos(&w, thorn), at, "it stayed where it stands");
}

#[test]
fn the_actors_dump_marks_a_rooted_creature() {
    let w = hall("######\n#@Tw.#\n######\n");
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Actors);
    let line_of = |name: &str| rows.iter().find(|r| r.contains(name)).expect("a line");
    assert!(line_of("thorn").contains("; rooted"), "{rows:?}");
    assert!(!line_of("wolf").contains("; rooted"), "{rows:?}");
}

#[test]
fn a_rooted_hostile_strikes_whoever_comes_beside_it() {
    let mut w = hall("######\n#@T..#\n######\n");
    let hp = w.state.player().hp;
    run(&mut w, "wait*10");
    assert!(w.state.player().hp < hp, "it struck from where it stands");
}

#[test]
fn a_rooted_gate_summons_to_its_cap_and_stays() {
    let mut w = hall("############\n#@.......G.#\n#..........#\n#..........#\n############\n");
    let gate = first_of(&w, "gate");
    let at = pos(&w, gate);
    run(&mut w, "wait*30");
    let called = (w.state.actors.values())
        .filter(|a| a.rare().summoner == Some(gate))
        .count();
    assert_eq!(called, 2, "called to its `most`");
    assert_eq!(pos(&w, gate), at, "the gate never moved");
}

#[test]
fn a_rooted_gate_with_no_attack_strikes_no_blow() {
    // No free cell to call into: beside the player, it would strike with bare hands if it could.
    let mut w = hall("####\n#@G#\n####\n");
    let hp = w.state.player().hp;
    run(&mut w, "wait*20");
    assert_eq!(
        w.state.player().hp,
        hp,
        "a gate has no hands to strike with"
    );
}

#[test]
fn a_rooted_one_never_gives_way_to_the_player() {
    let mut w = hall("######\n#@s..#\n######\n");
    let shrub = first_of(&w, "shrub");
    assert!(w.refusal(shrub).is_some(), "it never budges");
    run(&mut w, "move:E");
    assert_eq!(pos(&w, shrub), Pos::new(2, 1), "no swap");
    assert_eq!(w.player_pos(), Pos::new(1, 1));
}

#[test]
fn a_rooted_one_is_never_driven_or_teleported() {
    let mut w = hall("#######\n#@.T..#\n#.....#\n#######\n");
    let thorn = first_of(&w, "thorn");
    let at = pos(&w, thorn);
    let mut events = Vec::new();
    assert_eq!(w.drive_back(thorn, Dir::E, &mut events), None);
    w.teleport_to(thorn, (at, Pos::new(5, 2)), &mut events);
    w.teleport(thorn, at, &mut events);
    assert_eq!(pos(&w, thorn), at);
    assert!(events.is_empty(), "nothing moved: {events:?}");
    assert!(w.rooted(thorn), "nothing drives it on");
}

#[test]
fn a_rooted_hostile_never_follows_on_stairs_but_a_wolf_does() {
    let mut w = noticing(hall("######\n#Tw..#\n#@...#\n######\n"));
    w.perceive(&mut Vec::new());
    let (thorn, wolf) = (first_of(&w, "thorn"), first_of(&w, "wolf"));
    let followers = w.stair_followers();
    assert!(followers.contains(&wolf), "{followers:?}");
    assert!(!followers.contains(&thorn), "{followers:?}");
}

#[test]
fn a_rooted_ally_stays_behind_when_the_player_leaves() {
    let mut w = hall("##########\n#@.......#\n#........#\n##########\n");
    run(&mut w, "ally:rooted_shrub ally:rooted_wolf");
    let player = w.state.player;
    let of = |w: &World, kind: &str| {
        let id = w
            .content()
            .creature_id(&format!("rooted_{kind}"))
            .expect("a type");
        (w.state.actors.values())
            .find(|a| a.creature == id && a.master() == Some(player))
            .expect("an ally")
            .id
    };
    let (shrub, wolf) = (of(&w, "shrub"), of(&w, "wolf"));
    let at = pos(&w, shrub);
    let (old, arrival) = (w.player_pos(), Pos::new(7, 2));
    w.follow_along("scene", "scene", old, arrival);
    assert_eq!(pos(&w, shrub), at, "the rooted ally stayed");
    assert!(pos(&w, wolf).chebyshev(arrival) <= 1, "the wolf came along");
}
