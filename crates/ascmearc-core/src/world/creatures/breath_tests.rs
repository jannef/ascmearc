//! Dragons (`breath.rs`, `natural.rs`): a dragon
//! breathes its cone whenever its breath is ready and the hostile it sees stands in reach with a
//! clear line, and between breaths closes in and strikes with each of its natural attacks.

use crate::action::{AttackKind, Event, parse_actions};
use crate::test_support::{said, scene};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "breath_fire"
name = "fire things"
hostile = ["player"]

[[faction]]
id = "breath_wild"
name = "wildlife"
"##;

/// `{breath}` is the wyrm's `[creature.breath]` body, `{combat}` its combat.
const CREATURES: &str = r##"
[[creature]]
id = "breath_wyrm"
name = "wyrm"
glyph = "D"
fg = "#e0402a"
weight = 700000
faction = "breath_fire"
sight = 20
base_hp = 1000
level = 10
combat = "{combat}"
immune = ["fire"]
[creature.breath]
{breath}
[[creature.attack]]
damage = "2"
damage_type = "slashing"
name = "claw"
verb = "claws"
to_hit = 20
[[creature.attack]]
damage = "3"
damage_type = "slashing"
name = "claw"
verb = "claws"
to_hit = 20
[[creature.attack]]
damage = "5"
damage_type = "piercing"
name = "bite"
verb = "bites"
to_hit = 20

[[creature]]
id = "breath_salamander"
name = "salamander"
glyph = "s"
fg = "#e08020"
weight = 5000
faction = "breath_wild"
base_hp = 1000
immune = ["fire"]

[[creature]]
id = "breath_deer"
name = "deer"
glyph = "d"
fg = "#a08040"
weight = 50000
faction = "breath_wild"
base_hp = 1000
"##;

/// A long lit hall: the player at the west end, the wyrm six cells east.
const HALL: &str = "############\n#@.....D...#\n#..........#\n#..........#\n############\n";

const FIRE: &str = "damage = \"20\"\ndamage_type = \"fire\"\nlength = 7\ncooldown = 36\n\
effect = \"dragon_fire\"\nnoun = \"fire\"\nverb = \"breathes fire\"";

/// A lit hall of `map` (`D` the wyrm, `s` a salamander, `d` a deer), the wyrm's breath
/// `breath` and its combat `combat`.
fn lair(breath: &str, combat: &str, map: &str) -> crate::test_support::Scene {
    let creatures = CREATURES
        .replace("{breath}", breath)
        .replace("{combat}", combat);
    let mut lair = scene(map);
    for (glyph, kind) in [('D', "wyrm"), ('s', "salamander"), ('d', "deer")] {
        lair = lair.legend(glyph, &format!("creature = \"breath_{kind}\""));
    }
    (lair.file("data/factions/breath.toml", FACTIONS))
        .file("data/creatures/breath.toml", &creatures)
        .without_hunger()
}

fn world_with(map: &str) -> World {
    lair(FIRE, "dragon", map).world()
}

fn run(world: &mut World, actions: &str) -> Vec<Event> {
    let mut events = Vec::new();
    for action in parse_actions(actions).expect("actions") {
        events.extend(world.apply(&action).events);
    }
    events
}

/// The first actor of creature type `kind`.
fn first_of<'w>(w: &'w World, kind: &str) -> &'w Actor {
    let id = w
        .content()
        .creature_id(&format!("breath_{kind}"))
        .expect("a type");
    (w.state.actors.values())
        .find(|a| a.creature == id)
        .expect("the creature")
}

/// The player's hit points unhurt.
fn full(w: &World) -> i32 {
    w.state.player().max_hp()
}

fn spent(w: &World) -> u16 {
    let status = w.content().status_id("breath").expect("status");
    (first_of(w, "wyrm").effects.get(status)).map_or(0, |e| e.severity)
}

#[test]
fn a_dragon_breathes_at_a_hostile_in_reach_whenever_its_breath_is_ready() {
    let mut w = world_with(HALL);
    let events = run(&mut w, "wait");
    assert_eq!(w.state.player().hp, full(&w) - 20, "the fire struck");
    let said = said(&w);
    assert!(
        said.iter().any(|l| l == "The wyrm breathes fire!"),
        "{said:?}"
    );
    assert!(said.iter().any(|l| l == "The fire burns you."), "{said:?}");
    // 36 s of cooldown at 6 s a degree: six, a degree of which may have eased since.
    assert!((5..=6).contains(&spent(&w)), "{} degrees", spent(&w));
    // The cone's effect, drawn as a burst around the dragon over its cells; a breath is no
    // cast, so no mana gathers at the dragon.
    let wyrm = first_of(&w, "wyrm").pos;
    let cone = events.iter().find_map(|e| match e {
        Event::Spell {
            effect,
            origin,
            cells,
            cast: None,
            ..
        } if effect == "dragon_fire" => Some((*origin, cells.clone())),
        _ => None,
    });
    let (origin, cells) = cone.expect("the cone is seen");
    assert_eq!(origin, wyrm);
    assert!(cells.contains(&w.player_pos()));
}

#[test]
fn while_its_breath_cools_it_closes_in_and_never_stands_idle() {
    let mut w = world_with(HALL);
    run(&mut w, "wait");
    let far = first_of(&w, "wyrm").pos.chebyshev(w.player_pos());
    run(&mut w, "wait");
    let near = first_of(&w, "wyrm").pos.chebyshev(w.player_pos());
    assert_eq!(near, far - 1, "it steps toward the player");
    assert_eq!(w.state.player().hp, full(&w) - 20, "no second breath yet");
}

#[test]
fn out_of_the_cones_reach_it_comes_closer_before_it_breathes() {
    let far = "################\n#@...........D.#\n#..............#\n################\n";
    let mut w = world_with(far);
    run(&mut w, "wait");
    assert_eq!(w.state.player().hp, full(&w), "twelve cells off: no breath");
    assert_eq!(first_of(&w, "wyrm").pos.chebyshev(w.player_pos()), 11);
    assert_eq!(spent(&w), 0);
}

#[test]
fn beside_it_during_the_cooldown_it_strikes_with_every_claw_and_its_bite() {
    let mut w = world_with(HALL);
    run(&mut w, "wait");
    let mut blows = Vec::new();
    for _ in 0..10 {
        let events = run(&mut w, "wait");
        let wyrm = first_of(&w, "wyrm").id;
        let melee: Vec<Option<u8>> = (events.iter())
            .filter_map(|e| match e {
                Event::Attacked {
                    attacker,
                    kind: AttackKind::Melee,
                    natural,
                    ..
                } if *attacker == wyrm => Some(*natural),
                _ => None,
            })
            .collect();
        if !melee.is_empty() {
            blows = melee;
            break;
        }
    }
    assert_eq!(
        blows,
        vec![None, Some(1), Some(2)],
        "two claws and a bite, in turn"
    );
    let said = said(&w);
    // Both claws hit: one line, said twice.
    assert!(
        said.iter().any(|l| l == "The wyrm claws you. (×2)"),
        "{said:?}"
    );
    assert!(said.iter().any(|l| l == "The wyrm bites you."), "{said:?}");
}

#[test]
fn several_natural_attacks_are_each_rolled_on_their_own() {
    let w = world_with(HALL);
    let me = first_of(&w, "wyrm");
    let first = me.melee(w.content());
    let more = me.more_natural_blows(w.content());
    assert_eq!(more.len(), 2);
    assert_eq!(more[0].0, 1);
    assert_eq!(more[1].0, 2);
    // Each its own dice, and Strength's bonus on each.
    let bonus = first.bonus;
    let roll = |p: &crate::combat::Profile| p.damage.roll(&mut Rng::stream(1, "t"), 0);
    assert_eq!(roll(&first), 2 + bonus);
    assert_eq!(roll(&more[0].1), 3 + bonus);
    assert_eq!(roll(&more[1].1), 5 + bonus);
}

#[test]
fn the_cone_burns_everyone_in_it_but_what_its_element_cannot_hurt() {
    // The deer stands in the way: no clear line, no breath.
    let map = "############\n#@...d.D...#\n#....s.....#\n#..........#\n############\n";
    let mut w = world_with(map);
    run(&mut w, "wait");
    assert_eq!(w.state.player().hp, full(&w));
    assert_eq!(spent(&w), 0);
    // A deer and a salamander between the wyrm and the player, off the line between them: in
    // the cone, not in the way.
    let map = "############\n#@.....D...#\n#...d......#\n#...s......#\n############\n";
    let mut w = world_with(map);
    run(&mut w, "wait");
    assert_eq!(w.state.player().hp, full(&w) - 20);
    assert_eq!(first_of(&w, "deer").hp, first_of(&w, "deer").max_hp() - 20);
    let salamander = first_of(&w, "salamander");
    assert_eq!(salamander.hp, salamander.max_hp(), "immune to fire");
}

#[test]
fn walls_and_the_shared_cone_bound_the_breath() {
    // Behind a wall the wyrm sees no one: no breath through stone.
    let walled = "############\n#@...#.D...#\n#....#.....#\n############\n";
    let mut w = world_with(walled);
    run(&mut w, "wait*3");
    assert_eq!(w.state.player().hp, full(&w));
    assert_eq!(spent(&w), 0);
}

#[test]
fn only_a_dragon_has_a_breath() {
    let refused = |breath: &str, combat: &str| lair(breath, combat, HALL).refusal();
    let melee = refused(FIRE, "melee");
    assert!(
        melee.contains("only a `combat = \"dragon\"` creature has a breath"),
        "{melee}"
    );
    let element = FIRE.replace("damage_type = \"fire\"", "damage_type = \"frost\"");
    assert!(refused(&element, "dragon").contains("unknown damage type `frost`"));
    // A dragon without the table loads: it has no breath to use.
    let bare =
        (CREATURES.replace("[creature.breath]\n{breath}\n", "")).replace("{combat}", "dragon");
    lair(FIRE, "dragon", HALL)
        .file("data/creatures/breath.toml", &bare)
        .content();
}

#[test]
fn the_cooldown_is_saved_and_the_breath_is_deterministic() {
    let mut a = world_with(HALL);
    let mut b = world_with(HALL);
    run(&mut a, "wait*4");
    run(&mut b, "wait*4");
    assert_eq!(a.state_hash(), b.state_hash());
    let saved = serde_json::to_string(&a.state).expect("save");
    let back: WorldState = serde_json::from_str(&saved).expect("load");
    assert_eq!(back.actors, a.state.actors, "the cooldown status kept");
}
