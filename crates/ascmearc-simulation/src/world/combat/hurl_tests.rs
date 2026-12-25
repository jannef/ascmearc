//! Creatures' throws (`hurl.rs`): a giant hurls
//! boulders from afar, fights in melee up close, closes in when out of range or blocked, and
//! nothing it throws lands.

use crate::action::AttackKind;
use crate::test_support::{
    Rolled, Scene, actor_at, blow_label, outfit, replays_and_saves, rig_all_at, rig_blow,
    rig_trial, run, said, scene, severity,
};
use crate::world::turn::plan::{Plan, Throws};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "hurl_giants"
name = "giants"
hostile = ["player", "hurl_kobolds"]

[[faction]]
id = "hurl_kobolds"
name = "kobolds"
"##;

// The giant throws boulders up to 6 cells, a throw costing two actions; the deadeye never
// misses but on a fumble and kills what it hits. The kobold is frail and hardly moves.
const CREATURES: &str = r##"
[[creature]]
id = "hurl_post"
name = "training post"
glyph = "P"
fg = "#806040"
weight = 30000
faction = "wildlife"
base_hp = 1000

[[creature]]
id = "hurl_giant"
name = "hill giant"
glyph = "H"
fg = "#a8865a"
weight = 500000
faction = "hurl_giants"
sight = 20
base_hp = 1000
[creature.throw]
object = "hurl_boulder"
damage = "1d4"
damage_type = "bludgeoning"
range = 6
cost = 2000
verb = "hurls"

[[creature]]
id = "hurl_deadeye"
name = "stone giant"
glyph = "H"
fg = "#9a9a92"
weight = 500000
faction = "hurl_giants"
sight = 20
base_hp = 1000
[creature.throw]
object = "hurl_boulder"
name = "block of ice"
damage = "10d10"
damage_type = ["bludgeoning", "cold"]
to_hit = 20
range = 6
verb = "hurls"

[[creature]]
id = "hurl_kobold"
name = "kobold"
glyph = "k"
fg = "#60a040"
weight = 20000
speed = 100
faction = "hurl_kobolds"
stats = { toughness = 1 }
"##;

const OBJECTS: &str = r##"
[[object]]
id = "hurl_boulder"
name = "boulder"
glyph = "*"
fg = "#8e887c"
class = "miscellaneous"
materials = ["stone"]
weight = 40000
value = 0
"##;

/// The player stands on `@` of `map`, fully lit; they take a lot.
fn range(map: &str) -> Scene {
    (scene(map.trim_end()).without_hunger())
        .legend('P', "creature = \"hurl_post\"")
        .legend('H', "creature = \"hurl_giant\"")
        .legend('D', "creature = \"hurl_deadeye\"")
        .legend('k', "creature = \"hurl_kobold\"")
        .file("data/factions/zz_hurl.toml", FACTIONS)
        .file("data/creatures/zz_hurl.toml", CREATURES)
        .file("data/objects/zz_hurl.toml", OBJECTS)
}

/// The flights of the outcomes' missiles, as the player saw them: their paths.
fn flights(outs: &[Outcome]) -> Vec<Vec<Pos>> {
    (outs.iter().flat_map(|o| o.events.iter()))
        .filter_map(|e| match e {
            Event::Missile { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn attacks(outs: &[Outcome]) -> Vec<AttackKind> {
    (outs.iter().flat_map(|o| o.events.iter()))
        .filter_map(|e| match e {
            Event::Attacked { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect()
}

fn objects_on_level(world: &World) -> usize {
    let (level, _) = world.ground_truth();
    (0..12)
        .flat_map(|x| (0..5).map(move |y| Pos::new(x, y)))
        .map(|p| level.objects_at(p).len())
        .sum()
}

/// Rigs a creature's throw at its target, in the turn a `wait` passes, to hit.
fn rig_throw(w: &mut World, (thrower, target): (ActorId, ActorId)) {
    let label = blow_label(w, thrower, target);
    let at = w.state.time.seconds() + 6;
    rig_all_at(w, at, [&label], |[mut r]| Rolled::Hit.rolls(&mut r));
}

#[test]
fn a_giant_hurls_boulders_from_afar_and_nothing_lands() {
    let mut w = range("##########\n#@.....H.#\n##########\n").world();
    let (giant, player) = (actor_at(&w, 7, 1), w.state.player);
    let hp = w.state().player().hp;
    rig_throw(&mut w, (giant, player));
    let first = run(&mut w, "wait");
    // Along the row, from beside the giant to the player.
    let flown = flights(&first);
    assert_eq!(flown.len(), 1, "the giant threw");
    assert_eq!(flown[0].first(), Some(&Pos::new(6, 1)));
    assert_eq!(flown[0].last(), Some(&Pos::new(1, 1)));
    assert!(w.state().player().hp < hp);
    let said = said(&w);
    for line in [
        "The hill giant hurls a boulder.",
        "The boulder strikes you.",
    ] {
        assert!(said.iter().any(|m| m == line), "{line}: {said:?}");
    }
    // It stands its ground and throws on: never a step or a blow, and nothing lands.
    let outs = run(&mut w, "wait*5");
    assert!(!flights(&outs).is_empty());
    assert!(attacks(&outs).iter().all(|k| *k == AttackKind::Thrown));
    assert_eq!(w.state.actors[&giant].pos, Pos::new(7, 1));
    assert_eq!(objects_on_level(&w), 0, "nothing lands");
}

#[test]
fn a_throw_costs_its_own_and_half_as_many_fly() {
    let w = range("##########\n#@.....H.#\n##########\n").world();
    let content = w.content();
    let giant = content.creature_id("hurl_giant").expect("giant");
    let deadeye = content.creature_id("hurl_deadeye").expect("deadeye");
    assert_eq!(content.action_cost(giant, ActionKind::Throw), 2000);
    assert_eq!(content.action_cost(giant, ActionKind::Melee), 1000);
    assert_eq!(content.action_cost(deadeye, ActionKind::Throw), 1000);
    // Twelve player turns, six throws: one every two turns.
    let mut w = w;
    let outs = run(&mut w, "wait*12");
    assert_eq!(flights(&outs).len(), 6);
}

#[test]
fn up_close_it_fights_in_melee() {
    let mut w = range("##########\n#@H......#\n##########\n").world();
    let outs = run(&mut w, "wait*3");
    assert!(flights(&outs).is_empty());
    let kinds = attacks(&outs);
    assert!(!kinds.is_empty() && kinds.iter().all(|k| *k == AttackKind::Melee));
}

#[test]
fn out_of_range_or_with_someone_in_between_it_closes_in() {
    // Eight cells off, its throw reaches six: it steps in, then throws.
    let mut w = range("############\n#@.......H.#\n############\n").world();
    let outs = run(&mut w, "wait");
    assert!(flights(&outs).is_empty());
    let (_, mut actors) = w.ground_truth();
    assert!(actors.any(|a| a.pos == Pos::new(8, 1)));
    // A post in the way: no clear line, so it never throws (in a corridor it cannot go round).
    let mut w = range("##########\n#@P....H.#\n##########\n").world();
    let outs = run(&mut w, "wait*4");
    assert!(flights(&outs).is_empty());
}

#[test]
fn a_boulder_kills_and_the_player_who_sees_it_is_told() {
    // The kobold of 1 hit point; the giant's throw in the turn a wait passes kills it.
    let mut w = range("##########\n#@.k...D.#\n##########\n").world();
    let kobold = actor_at(&w, 3, 1);
    w.state.actors.get_mut(&kobold).expect("the kobold").hp = 1;
    let wait = |w: &mut World| {
        run(w, "wait");
    };
    rig_trial(&mut w, wait, |w, ()| !w.state.actors.contains_key(&kobold));
    wait(&mut w);
    let said = said(&w);
    let at = said
        .iter()
        .position(|m| m == "The stone giant hurls a block of ice.");
    let at = at.expect("the throw is said");
    // Crushing or freezing, whichever hurts it more.
    let blow = &said[at + 1];
    assert!(
        blow.starts_with("The block of ice ") && blow.contains(" the kobold"),
        "{said:?}"
    );
    assert_eq!(said[at + 2], "The kobold dies.");
}

#[test]
fn throwing_fights_replay_exactly() {
    let w = range("##########\n#@.k...H.#\n##########\n").world();
    let (w, _) = replays_and_saves(w, "wait*8 move:E wait*4");
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "The hill giant hurls a boulder.")
    );
}

#[test]
fn a_throw_needs_a_known_object() {
    let bad = |from: &str, to: &str| {
        let creatures = CREATURES.replacen(from, to, 1);
        range("#@#")
            .file("data/creatures/zz_hurl.toml", &creatures)
            .refusal()
    };
    let err = bad("object = \"hurl_boulder\"", "object = \"pebble\"");
    assert!(err.contains("unknown object `pebble`"), "{err}");
}

/// What a creature's own throw does besides its damage goes with that throw alone: a dagger of its
/// pack, thrown, does none of it.
#[test]
fn a_throws_riders_are_its_own() {
    for (what, webs) in [(Throws::Own, true), (Throws::Carried(0), false)] {
        let mut w = range("##########\n#@..H....#\n##########\n")
            .file(
                "data/creatures/zz_hurl.toml",
                &CREATURES.replacen(
                    "damage = \"1d4\"",
                    "damage = \"1d4\"\non_hit = [{ status = \"webbed\", severity = 3, chance = 100, \
                     check = \"dexterity\", difficulty = 40 }]",
                    1,
                ),
            )
            .world();
        let (giant, player) = (actor_at(&w, 4, 1), w.state.player);
        let dagger = w.content.object_id("dagger").expect("dagger");
        outfit(&mut w, giant, []);
        let content = w.content.clone();
        let mut edit = w.edit_actor(giant).expect("the giant");
        (edit.inventory).push(crate::object::Stack::one(dagger), &content);
        drop(edit);
        rig_blow(&mut w, (giant, player), Rolled::Hit);
        let at = w.player_pos();
        let mut events = Vec::new();
        w.carry_out(giant, Plan::Throw { what, at }, &mut events);
        let struck = |e: &Event| matches!(e, Event::Attacked { strike: Some(s), .. } if s.is_hit());
        assert!(events.iter().any(struck), "{what:?}: {events:?}");
        assert_eq!(severity(&w, player, "webbed").is_some(), webs, "{what:?}");
    }
}
