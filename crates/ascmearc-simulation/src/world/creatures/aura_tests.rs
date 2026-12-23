//! A creature's presence (`aura.rs`): its aura's reach by sight and by hearing, its check
//! and its `every`; innate statuses refreshed and kept out of the look line; a cry heard by the
//! hearing rules, through a door and at Listen's threshold, and drawn on the crier's turn only.

use crate::noise::SoundKind;
use crate::test_support::{first_of, rig, scene, severity, status, texts};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "aura_undead"
name = "undead"
hostile = ["player"]

[[faction]]
id = "aura_wild"
name = "wildlife"
"##;

const STATUS: &str = r##"
[[status]]
id = "chilled"
name = "Chilled"
seen = "chilled"
max = 10
stacking = "add"
eases = 600
start = "You feel the cold."

[[status]]
id = "cloaked"
name = "Cloaked"
seen = "cloaked in flame"
max = 1
stacking = "refresh"
eases = 60
"##;

/// `{aura}` is the haunt's `[creature.aura]` body, `{speed}` the crier's speed.
const CREATURES: &str = r##"
[[creature]]
id = "aura_haunt"
name = "wraith"
glyph = "W"
fg = "#6a7a90"
weight = 100
faction = "aura_undead"
traits = ["lurker"]
base_hp = 1000
[creature.aura]
{aura}

[[creature]]
id = "aura_salamander"
name = "salamander"
glyph = "S"
fg = "#e06020"
weight = 1000
faction = "aura_undead"
traits = ["lurker"]
innate = ["cloaked"]

[[creature]]
id = "aura_crier"
name = "snake"
glyph = "s"
fg = "#60a040"
weight = 1000
faction = "aura_wild"
traits = ["lurker"]
speed = {speed}
cry = { kind = "hiss", loudness = 75, every = 6 }
"##;

/// The wraith two cells east of the player, in plain sight.
const NEAR: &str = "########\n#@.W...#\n########\n";
/// The wraith three cells east of the player, past a closed door.
const DOOR: &str = "#######\n#@+.W.#\n#######\n";

const SIGHT: &str =
    "status = \"chilled\"\nradius = 2\nevery = 30\ntouch = \"A chill comes off {subject:the}.\"";
const HEARD: &str = "status = \"chilled\"\nradius = 3\nheard = true\nloudness = 100\n\
                     touch = \"{subject:The} wails.\"\nunseen = \"A wail rises through the walls.\"";

/// A lit hall of `map` (`+` a closed door, `W` the haunt, `S` the salamander, `s` the crier at
/// `speed`), the haunt's aura `aura`.
fn hall(aura: &str, speed: u32, map: &str) -> World {
    let creatures = CREATURES
        .replace("{aura}", aura)
        .replace("{speed}", &speed.to_string());
    let mut hall = scene(map).legend('+', "terrain = \"door_closed\"");
    for (glyph, kind) in [('W', "haunt"), ('S', "salamander"), ('s', "crier")] {
        hall = hall.legend(glyph, &format!("creature = \"aura_{kind}\""));
    }
    (hall.file("data/factions/aura.toml", FACTIONS))
        .file("data/status/zz-aura.toml", STATUS)
        .file("data/creatures/aura.toml", &creatures)
        .without_hunger()
        .world()
}

fn world_with(aura: &str, map: &str) -> World {
    hall(aura, 1000, map)
}

/// Degrees of `id` on the player.
fn on_player(w: &World, id: &str) -> u16 {
    severity(w, w.state.player, id).unwrap_or(0)
}

#[test]
fn a_sight_aura_touches_the_hostile_within_its_radius_and_names_its_bearer() {
    let mut w = world_with(SIGHT, NEAR);
    w.apply(&Action::Wait);
    assert_eq!(on_player(&w, "chilled"), 1);
    let said = texts(&w);
    let touch = said
        .iter()
        .position(|m| m == "A chill comes off the wraith.");
    let start = said.iter().position(|m| m == "You feel the cold.");
    assert!(touch.is_some() && touch < start, "{said:?}");
}

#[test]
fn an_aura_touches_once_every_every() {
    let mut w = world_with(SIGHT, NEAR);
    let haunt = first_of(&w, "aura_haunt");
    let cooldown = status(&w, "aura");
    w.aura_turn(haunt, &mut Vec::new());
    // 30 s at 6 s a degree.
    assert_eq!(severity(&w, haunt, "aura"), Some(5));
    w.aura_turn(haunt, &mut Vec::new());
    assert_eq!(on_player(&w, "chilled"), 1, "not while it cools");
    w.edit_actor(haunt).expect("it").effects.remove(cooldown);
    w.aura_turn(haunt, &mut Vec::new());
    assert_eq!(on_player(&w, "chilled"), 2);
}

#[test]
fn out_of_its_radius_or_its_sight_it_touches_no_one() {
    let mut w = world_with(SIGHT, "#########\n#@...W..#\n#########\n");
    w.apply(&Action::Wait);
    assert_eq!(on_player(&w, "chilled"), 0, "three cells off");
    let mut w = world_with(&SIGHT.replace("radius = 2", "radius = 3"), DOOR);
    w.apply(&Action::Wait);
    assert_eq!(
        on_player(&w, "chilled"),
        0,
        "a closed door blocks the sight"
    );
    assert!(
        w.state.actors[&first_of(&w, "aura_haunt")]
            .effects
            .is_empty(),
        "no one reached: no cooldown"
    );
}

#[test]
fn a_heard_aura_reaches_through_a_door_and_says_so_unseen() {
    let mut w = world_with(HEARD, DOOR);
    w.apply(&Action::Wait);
    assert_eq!(on_player(&w, "chilled"), 1);
    assert!(texts(&w).contains(&"A wail rises through the walls.".to_string()));
    // Too quiet to carry through the door, it does not.
    let mut w = world_with(&HEARD.replace("loudness = 100", "loudness = 60"), DOOR);
    w.apply(&Action::Wait);
    assert_eq!(on_player(&w, "chilled"), 0);
}

/// The wraith's aura, which asks a Willpower check, reaches the player once.
#[test]
fn a_check_made_keeps_it_off_and_one_failed_lets_it_on() {
    use crate::combat::{FUMBLE, HIGHEST, roll_natural};
    let aura = format!("{SIGHT}\ncheck = \"willpower\"\ndifficulty = 15");
    for (natural, chilled) in [(HIGHEST, 0), (FUMBLE, 1)] {
        let mut w = world_with(&aura, NEAR);
        let haunt = first_of(&w, "aura_haunt");
        let keys = [w.state.player, haunt].map(|id| w.state.actors.key(id).to_string());
        let label = format!("aura/resist/{}/{}", keys[0], keys[1]);
        rig(&mut w, &label, |rng| roll_natural(rng) == natural);
        w.aura_turn(haunt, &mut Vec::new());
        assert_eq!(on_player(&w, "chilled"), chilled, "a natural {natural}");
    }
}

#[test]
fn innate_statuses_come_back_each_turn_and_never_show() {
    let mut w = world_with(SIGHT, "########\n#@..S..#\n########\n");
    let cloaked = status(&w, "cloaked");
    let id = first_of(&w, "aura_salamander");
    assert_eq!(severity(&w, id, "cloaked"), Some(1), "made with it");
    w.edit_actor(id).expect("it").effects.remove(cloaked);
    w.apply(&Action::Wait);
    assert_eq!(severity(&w, id, "cloaked"), Some(1), "put back");
    let view = w.perception();
    assert!(
        view.effects_of(id).next().is_none(),
        "its kind always has it"
    );
}

/// A world with the snake (at `speed`) behind a closed door: its hiss 75 loud there comes to
/// the player at 5 (this content has no hearing check: whatever arrives is heard loud).
fn snake_behind_a_door(speed: u32) -> World {
    hall(SIGHT, speed, "#######\n#@+..s#\n#######\n")
}

fn hears_a_hiss(w: &World) -> bool {
    (w.perception().sounds().iter()).any(|s| s.kind == SoundKind::Hiss)
}

#[test]
fn a_cry_is_heard_by_the_hearing_rules_through_a_door() {
    let mut w = snake_behind_a_door(1000);
    w.apply(&Action::Wait);
    assert!(hears_a_hiss(&w), "5 is left of it through the door");
    assert!(
        texts(&w)
            .iter()
            .any(|m| m == "You hear a hiss to the east."),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn a_crier_that_takes_no_turn_does_not_cry() {
    // Its cry sure (6 in 6) on a turn of its own that is no fight.
    let mut w = snake_behind_a_door(1000);
    let snake = first_of(&w, "aura_crier");
    w.state.actors.get_mut(&snake).expect("the snake").energy = i64::MIN / 2;
    w.apply(&Action::Wait);
    assert!(!hears_a_hiss(&w));
}
