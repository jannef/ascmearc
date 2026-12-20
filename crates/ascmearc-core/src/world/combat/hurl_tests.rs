//! Creatures' throws (`hurl.rs`): a giant hurls
//! boulders from afar, fights in melee up close, closes in when out of range or blocked, and
//! nothing it throws lands.

use crate::action::{AttackKind, parse_actions};
use crate::replay::Replay;
use crate::test_support::{Scene, run, said, scene};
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

#[test]
fn a_giant_hurls_boulders_from_afar_and_nothing_lands() {
    let mut w = range("##########\n#@.....H.#\n##########\n").world();
    let hp = w.state().player().hp;
    let outs = run(&mut w, "wait*6");
    let flown = flights(&outs);
    assert!(!flown.is_empty(), "the giant threw");
    // Along the row, from beside the giant to the player.
    assert_eq!(flown[0].first(), Some(&Pos::new(6, 1)));
    assert_eq!(flown[0].last(), Some(&Pos::new(1, 1)));
    assert!(attacks(&outs).iter().all(|k| *k == AttackKind::Thrown));
    // It stood its ground: never a step.
    let (_, mut actors) = w.ground_truth();
    assert!(actors.any(|a| a.pos == Pos::new(7, 1)));
    assert_eq!(objects_on_level(&w), 0, "nothing lands");
    let said = said(&w);
    assert!(said.iter().any(|m| m == "The hill giant hurls a boulder."));
    let blows = ["The boulder strikes you.", "The boulder strikes you hard!"];
    let hit = said.iter().any(|m| blows.contains(&m.as_str()));
    let missed = said.iter().any(|m| m == "You dodge the boulder.");
    assert!(hit || missed, "{said:?}");
    if hit {
        assert!(w.state().player().hp < hp);
    }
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
    // The kobold of 1 hit point; the giant's throw at it, in the turn a wait passes, a 24.
    let mut w = range("##########\n#@.k...D.#\n##########\n").world();
    let kobold = (w.state.actors.values())
        .find(|a| a.pos == Pos::new(3, 1))
        .map(|a| a.id)
        .expect("the kobold");
    let giant = (w.state.actors.values())
        .find(|a| a.pos == Pos::new(7, 1))
        .map(|a| a.id)
        .expect("the giant");
    w.state.actors.get_mut(&kobold).expect("the kobold").hp = 1;
    let label = format!(
        "fight/strike/{}/{}",
        w.state.actors.key(giant),
        w.state.actors.key(kobold)
    );
    let at = w.state.time.seconds() + 6;
    crate::test_support::rig_all_at(&mut w, at, [&label], |[mut r]| {
        crate::combat::roll_natural(&mut r) == 24
    });
    run(&mut w, "wait");
    assert!(
        !w.state.actors.contains_key(&kobold),
        "the kobold was crushed"
    );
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
    let mut w = range("##########\n#@.k...H.#\n##########\n").world();
    let content = w.content().clone();
    let mut replay = Replay::new(&w);
    for action in parse_actions("wait*8 move:E wait*4").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let (verified, divergence) = replay.play(content).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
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
    assert!(err.contains("throw: unknown object `pebble`"), "{err}");
}
