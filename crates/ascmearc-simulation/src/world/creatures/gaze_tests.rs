//! Gazes (`gaze.rs`) and averted eyes (`avert.rs`): a gaze takes only where the eyes meet, both
//! ways round, never through a wall or from the dark, on its cooldown, at its chance; a gaze
//! marked `averted` makes the player avert their eyes while they see its gazer, derived from the
//! snapshot and out of the hash: −4 to hit, Dodge halved, no free blows, and a glance's chance.

use crate::combat::{Category, Defence};
use crate::stats::Stat;
use crate::test_support::{Scene, first_of, rig, run, said, scene};
use crate::world::*;

/// Said when a gazer the player does not see looks at them (`creatures.cold_stare`).
const COLD_STARE: &str = "You feel a cold stare on you.";

const FACTIONS: &str = r##"
[[faction]]
id = "gaze_dead"
name = "the dead"
hostile = ["player", "gaze_wild"]

[[faction]]
id = "gaze_wild"
name = "wildlife"
"##;

const STATUS: &str = r##"
[[status]]
id = "gaze_transfixed"
name = "Transfixed"
seen = "transfixed"
max = 4
stacking = "refresh"
eases = 12
start = "You are transfixed."
end = "You shake off the stare."
"##;

/// `{gaze}` is the starer's `[creature.gaze]` body, `{eyes}` the basilisk's.
const CREATURES: &str = r##"
[[creature]]
id = "gaze_starer"
name = "vampire"
glyph = "V"
fg = "#a01060"
weight = 70000
faction = "gaze_dead"
vision = "darkvision"
base_hp = 1000
level = 10
[creature.gaze]
{gaze}
[creature.attack]
damage = "1"
name = "bite"
verb = "bites"

[[creature]]
id = "gaze_basilisk"
name = "basilisk"
glyph = "B"
fg = "#40a040"
weight = 70000
faction = "gaze_dead"
base_hp = 1000
level = 10
[creature.gaze]
{eyes}
[creature.attack]
damage = "1"
name = "bite"
verb = "bites"

[[creature]]
id = "gaze_deer"
name = "deer"
glyph = "d"
fg = "#a08040"
weight = 50000
faction = "gaze_wild"
base_hp = 1000

[[creature]]
id = "gaze_golem"
name = "golem"
glyph = "g"
fg = "#a08040"
weight = 50000
faction = "gaze_wild"
base_hp = 1000
traits = ["eyeless"]
"##;

/// The starer's gaze: sure, a degree of Transfixed, within 4.
const STARE: &str =
    "range = 4\nriders = [{ status = \"gaze_transfixed\", chance = 100, severity = 2 }]";
/// The basilisk's: sure but averted, a glance its whole chance.
const AVERTED: &str = "range = 4\naverted = true\nglance = 100\n\
riders = [{ status = \"gaze_transfixed\", chance = 100, severity = 1 }]";

/// A lit hall: the player at the west end, the vampire three cells east.
const HALL: &str = "#########\n#@..V...#\n#.......#\n#########\n";

/// A hall of `map` lit at `ambient` (`+` a closed door, `V` the vampire of gaze `gaze`, `B` the
/// basilisk of gaze `eyes`, `d` a deer, `g` a golem).
fn hall(gaze: &str, eyes: &str, map: &str, ambient: u8) -> Scene {
    let creatures = CREATURES.replace("{gaze}", gaze).replace("{eyes}", eyes);
    let mut hall = (scene(map).legend('+', "terrain = \"door_closed\""))
        .level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]"));
    for (glyph, kind) in [
        ('V', "starer"),
        ('B', "basilisk"),
        ('d', "deer"),
        ('g', "golem"),
    ] {
        hall = hall.legend(glyph, &format!("creature = \"gaze_{kind}\""));
    }
    (hall.file("data/factions/gaze.toml", FACTIONS))
        .file("data/status/zz-gaze.toml", STATUS)
        .file("data/creatures/gaze.toml", &creatures)
        .without_hunger()
        .without_noticing()
}

fn world_with(gaze: &str, map: &str) -> World {
    hall(gaze, AVERTED, map, 255).world()
}

fn starer(w: &World) -> &Actor {
    &w.state.actors[&first_of(w, "gaze_starer")]
}

/// Whether `gazer`'s next gaze at the player catches their eye: its one draw, rigged.
fn rig_catch(w: &mut World, gazer: ActorId, caught: bool) {
    let gaze = w
        .content()
        .creature(w.state.actors[&gazer].creature)
        .gaze
        .clone();
    let chance = gaze
        .expect("a gaze")
        .chance_against(w.averted(w.state.player));
    let label = format!("gaze/{}", w.state.actors.key(gazer));
    rig(w, &label, |rng| rng.chance(chance.into()) == caught);
}

fn degrees(w: &World, id: ActorId, status: &str) -> u16 {
    let status = w.content().status_id(status).expect("status");
    (w.state.actors[&id].effects.get(status)).map_or(0, |e| e.severity)
}

#[test]
fn a_gaze_takes_at_sight_both_ways_and_then_cools() {
    let mut w = world_with(STARE, HALL);
    let me = w.state.player;
    run(&mut w, "wait");
    let said = said(&w);
    assert!(
        said.iter().any(|l| l == "The vampire's eyes find yours."),
        "{said:?}"
    );
    assert!(said.iter().any(|l| l == "You are transfixed."), "{said:?}");
    assert!(degrees(&w, me, "gaze_transfixed") > 0);
    // 12 s of cooldown at 6 s a degree: two, a degree of which may have eased since.
    let vampire = starer(&w).id;
    assert!((1..=2).contains(&degrees(&w, vampire, "gaze")));
    // While it cools it closes in: no second gaze before the cooldown is off.
    let far = starer(&w).pos.chebyshev(w.player_pos());
    let before = w.messages().len();
    run(&mut w, "wait");
    assert!(starer(&w).pos.chebyshev(w.player_pos()) < far);
    let log = w.messages();
    let again = log.iter().skip(before);
    assert!(
        !again
            .map(|m| m.display())
            .any(|l| l.contains("eyes find yours")),
        "the gaze is spent"
    );
}

#[test]
fn out_of_its_range_it_comes_closer_before_it_gazes() {
    let far = "###########\n#@......V.#\n###########\n";
    let mut w = world_with(STARE, far);
    let me = w.state.player;
    run(&mut w, "wait");
    assert_eq!(degrees(&w, me, "gaze_transfixed"), 0, "seven cells off");
    run(&mut w, "wait*3");
    assert!(degrees(&w, me, "gaze_transfixed") > 0, "within four");
}

#[test]
fn never_through_a_wall_or_a_door() {
    for between in ['+', '#'] {
        let map = format!("###########\n#@.{between}..V...#\n###########\n");
        let mut w = world_with(STARE, &map);
        let me = w.state.player;
        run(&mut w, "wait*6");
        assert_eq!(degrees(&w, me, "gaze_transfixed"), 0, "{between}");
        let vampire = starer(&w).id;
        assert_eq!(degrees(&w, vampire, "gaze"), 0, "it never gazed");
        assert!(!said(&w).iter().any(|l| l == COLD_STARE));
    }
}

#[test]
fn a_gazer_in_the_dark_is_felt_and_cannot_catch_the_eye() {
    // An unlit hall: the vampire's darkvision finds the player; the player does not see it.
    let mut w = hall(STARE, AVERTED, HALL, 0).world();
    let me = w.state.player;
    run(&mut w, "wait");
    assert!(said(&w).iter().any(|l| l == COLD_STARE), "{:?}", said(&w));
    assert_eq!(degrees(&w, me, "gaze_transfixed"), 0, "the eyes never met");
    let vampire = starer(&w).id;
    assert!(degrees(&w, vampire, "gaze") > 0, "the stare was spent");
}

#[test]
fn a_gaze_at_a_creature_needs_its_eyes_too() {
    // The deer (wildlife, hostile to the dead) is beside the vampire; the player is far off,
    // out of its range.
    let map = "##############\n#@.......Vd..#\n##############\n";
    let mut w = world_with(STARE, map);
    run(&mut w, "wait");
    let deer = first_of(&w, "gaze_deer");
    assert!(degrees(&w, deer, "gaze_transfixed") > 0);
    assert!(
        said(&w)
            .iter()
            .any(|l| l == "The vampire stares at the deer."),
        "{:?}",
        said(&w)
    );
    // No eyes to meet: a golem (`eyeless`) is never gazed at.
    let map = "##############\n#@.......Vg..#\n##############\n";
    let mut w = world_with(STARE, map);
    run(&mut w, "wait");
    let golem = first_of(&w, "gaze_golem");
    assert_eq!(degrees(&w, golem, "gaze_transfixed"), 0);
    let vampire = starer(&w).id;
    assert_eq!(degrees(&w, vampire, "gaze"), 0);
}

#[test]
fn a_gaze_at_a_creature_that_cannot_see_the_gazer_is_wasted() {
    let map = "##############\n#@.......Vd..#\n##############\n";
    // In the dark: the vampire sees the deer, the deer not the vampire.
    let mut w = hall(STARE, AVERTED, map, 0).world();
    run(&mut w, "wait");
    let (deer, vampire) = (first_of(&w, "gaze_deer"), starer(&w).id);
    assert!(degrees(&w, vampire, "gaze") > 0, "the stare was spent");
    assert_eq!(degrees(&w, deer, "gaze_transfixed"), 0);
}

#[test]
fn a_drain_rider_meets_its_check() {
    // A will drain no one can resist (difficulty 40).
    let drain = "range = 4\nriders = [{ drain = \"willpower\", points = 2, chance = 100, \
                 difficulty = 40 }]";
    let mut w = world_with(drain, HALL);
    run(&mut w, "wait");
    assert_eq!(w.state.player().rare().drained[Stat::Willpower], 2);
    // A gaze that does not catch the eye: its riders fall only when it does.
    let half = "range = 4\nchance = 50\nriders = [{ status = \"gaze_transfixed\", chance = 100, \
                severity = 1 }]";
    let mut w = world_with(half, HALL);
    let vampire = starer(&w).id;
    rig_catch(&mut w, vampire, false);
    run(&mut w, "wait");
    let said = said(&w);
    assert!(
        said.iter()
            .any(|l| l == "You tear your eyes from the vampire's."),
        "{said:?}"
    );
    assert_eq!(degrees(&w, w.state.player, "gaze_transfixed"), 0);
}

#[test]
fn an_averted_gaze_makes_the_player_avert_their_eyes_while_they_see_it() {
    let map = "#########\n#@..B...#\n#.......#\n#########\n";
    let mut w = world_with(STARE, map);
    let me = w.state.player;
    assert!(w.perception().averted(), "seen from the start");
    // The fight half-blind: −4 to hit, Dodge halved, no free blows.
    let profile = w.state.player().melee(w.content());
    assert_eq!(
        w.averted_blow(me, profile.clone()).to_hit,
        profile.to_hit + w.content().tuning().averted.to_hit
    );
    let basilisk = first_of(&w, "gaze_basilisk");
    assert_eq!(
        w.averted_blow(basilisk, profile.clone()).to_hit,
        profile.to_hit,
        "only the player averts"
    );
    let defence = Defence::from_bonuses([(Category::Dodge, 5)]);
    assert_eq!(w.averted_defence(me, defence).bonus(Category::Dodge), 2);
    let mut blows = w.state.player().clone();
    blows.rare_mut().free_blows.riposte = true;
    blows.rare_mut().free_blows.opportunist = true;
    assert!(w.free_blows_of(&blows).is_none());
    // Its glance (here its whole chance) still finds the eyes.
    run(&mut w, "wait");
    assert!(
        said(&w)
            .iter()
            .any(|l| l == "The basilisk's eyes find yours.")
    );
    assert!(w.perception().averted());
    // Derived from what the player sees, never saved: a world rebuilt from the state is
    // averted as well, with the same hash.
    let rebuilt = World::from_state(w.content.clone(), (*w.state).clone()).expect("rebuilt");
    assert!(rebuilt.perception().averted());
    assert_eq!(rebuilt.state_hash(), w.state_hash());
}

#[test]
fn averted_eyes_may_escape_and_the_dark_ends_the_averting() {
    let eyes = "range = 4\nchance = 50\naverted = true\n\
                riders = [{ status = \"gaze_transfixed\", chance = 100, severity = 1 }]";
    let map = "#########\n#@..B...#\n#.......#\n#########\n";
    let mut w = hall(STARE, eyes, map, 255).world();
    let basilisk = first_of(&w, "gaze_basilisk");
    rig_catch(&mut w, basilisk, false);
    run(&mut w, "wait");
    let said = said(&w);
    assert!(
        said.iter()
            .any(|l| l == "You keep your eyes from the basilisk's."),
        "{said:?}"
    );
    assert_eq!(degrees(&w, w.state.player, "gaze_transfixed"), 0);
    // In the dark the player does not see it: not averted, and its stare is only felt.
    let mut w = hall(STARE, eyes, map, 0).world();
    assert!(!w.perception().averted());
    run(&mut w, "wait");
    assert!(!w.perception().averted());
}

#[test]
fn a_gaze_is_checked_as_it_loads() {
    let refused = |gaze: &str, says: &str| {
        let e = hall(gaze, AVERTED, HALL, 255).refusal();
        assert!(e.contains(says), "{e}");
    };
    let rider = "riders = [{ status = \"gaze_transfixed\", chance = 100, severity = 1 }]";
    refused(
        &format!("range = 3\nglance = 25\n{rider}"),
        "`glance` goes with",
    );
    refused(
        "range = 3\nriders = [{ status = \"gaze_transfixed\", chance = 100 }]",
        "needs a `severity`",
    );
}
