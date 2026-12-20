//! Doors: locks and keys, kicking doors in, kicking creatures, creatures and
//! locked doors, and locks in saves and replays.

use crate::action::{AttackKind, parse_actions};
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::test_support::{builtin, last_text as last_message, run};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "void"
form = "wall"
name = "rock"
glyph = " "
fg = "#000000"
walkable = false
transparent = false

[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
form = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false

[[terrain]]
id = "bars"
form = "wall"
name = "iron bars"
glyph = "="
fg = "#a0a0a0"
walkable = false

[[terrain]]
id = "door_closed"
form = "wall"
name = "closed door"
glyph = "+"
fg = "#a06030"
walkable = false
transparent = false
opens_to = "door_open"
toggle_noise = 60
muffle = 30
sturdiness = 30

[[terrain]]
id = "door_open"
name = "open door"
glyph = "'"
fg = "#a06030"
ground = "floor"
closes_to = "door_closed"
toggle_noise = 70

[[terrain]]
id = "iron_door"
form = "wall"
name = "iron door"
glyph = "+"
fg = "#a0a0a0"
walkable = false
transparent = false
opens_to = "door_open"
muffle = 30
"##;

const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "vermin"
name = "vermin"
hostile = ["player"]

[[faction]]
id = "kobolds"
name = "kobolds"
hostile = ["player"]
"##;

const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 1000

[[creature]]
id = "rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 1000
base_hp = 500
faction = "vermin"
ears = 3

[[creature]]
id = "kobold"
name = "kobold"
glyph = "k"
fg = "#60a040"
weight = 1000
base_hp = 500
faction = "kobolds"
traits = ["opens-doors"]
"##;

const OBJECTS: &str = r##"
[[object]]
id = "iron_key"
name = "iron key"
glyph = "("
fg = "#b4b8bc"
class = "tools"
materials = ["iron"]
weight = 40
value = 0
key = "pantry"

[[object]]
id = "brass_key"
name = "brass key"
glyph = "("
fg = "#d8b048"
class = "tools"
materials = ["iron"]
weight = 40
value = 0
key = "cellar"

[[object]]
id = "skeleton_key"
name = "skeleton key"
glyph = "("
fg = "#e0dccc"
class = "tools"
materials = ["iron"]
weight = 30
value = 0
key = "*"

[[object]]
id = "maul"
name = "maul"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["iron"]
weight = 5000
value = 0
slot = "main_hand"
damage = "40"
"##;

const SLOTS: &str = r##"
[[slot]]
id = "main_hand"
name = "Main hand"
action = "wield"
mark = "wielded"
hand = true
"##;

const LEGEND: &str = r##"
[legend]
" " = "void"
"." = "floor"
"#" = "wall"
"=" = "bars"
"+" = "door_closed"
"'" = "door_open"
"I" = "iron_door"
"@" = { terrain = "floor", spawn = "player" }
"P" = { terrain = "door_closed", lock = "pantry" }
"L" = { terrain = "door_closed", locked = true }
"r" = { terrain = "floor", creature = "rat" }
"k" = { terrain = "floor", creature = "kobold" }
"q" = { terrain = "floor", creature = "kobold", carry = ["iron_key"] }
"##;

/// Levels by name, each with its scenario (and the scenario's extra lines: the player's stats).
const LEVELS: &[(&str, &str, &str)] = &[
    // A door locked with the lock `pantry` east of the player, a plain locked door beyond.
    ("pantry", "#######\n#@P.L.#\n#######\n", ""),
    // A closed door east of a strong player, and of a weak one.
    (
        "strong",
        "#####\n#@+.#\n#####\n",
        "stats = { strength = 30 }\n",
    ),
    (
        "weak",
        "#####\n#@+.#\n#####\n",
        "stats = { strength = 1 }\n",
    ),
    (
        "average",
        "#####\n#@+.#\n#####\n",
        "stats = { strength = 10 }\n",
    ),
    // A locked door and a strong kicker.
    (
        "locked_strong",
        "#####\n#@P.#\n#####\n",
        "stats = { strength = 30 }\n",
    ),
    // An iron door no kick breaks, and a rat round the corner beyond it, out of sight.
    (
        "iron",
        "#######\n#@I...#\n#####.#\n#####.#\n#####r#\n#######\n",
        "stats = { strength = 30 }\n",
    ),
    // A rat next to the player.
    ("brawl", "######\n#@r..#\n######\n", ""),
    // A kobold sees the player through bars; the way round leads through a locked door. In
    // `bars_key` the kobold carries the key.
    (
        "bars",
        "#########\n#...#...#\n#k..=..@#\n#...#...#\n#...P...#\n#########\n",
        "",
    ),
    (
        "bars_key",
        "#########\n#...#...#\n#q..=..@#\n#...#...#\n#...P...#\n#########\n",
        "",
    ),
];

fn files() -> ContentFiles {
    let mut files = ContentFiles::default();
    files.insert_builtin_table("traits");
    files.insert(
        "data/item_classes.toml",
        crate::content::BUILTIN_ITEM_CLASSES,
    );
    files.replace_table("terrain", TERRAIN);
    files.replace_table("factions", FACTIONS);
    files.insert("data/creatures.toml", CREATURES);
    files.insert("data/objects.toml", OBJECTS);
    files.insert("data/slots.toml", SLOTS);
    files.insert("data/legend.toml", LEGEND);
    files.insert(
        "data/materials.toml",
        "[[material]]\nid = \"iron\"\nname = \"iron\"\n",
    );
    for (name, map, extra) in LEVELS {
        files.insert(
            &format!("levels/{name}.toml"),
            &format!("name = \"{name}\"\nmap = '''\n{map}'''\n"),
        );
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!("name = \"{name}\"\nstart_level = \"{name}\"\nhp = 500\n{extra}"),
        );
    }
    files
}

fn content() -> Arc<Content> {
    Arc::new(Content::load(&files()).expect("test content is valid"))
}

fn world(scenario: &str) -> World {
    World::new(content(), scenario, None).expect("world")
}

fn terrain(world: &World, p: Pos) -> String {
    let (level, _) = world.ground_truth();
    world.content().terrain(level.terrain[p]).id.clone()
}

fn lock(world: &World, p: Pos) -> Option<Option<String>> {
    let (level, _) = world.ground_truth();
    level.lock_at(p).map(|l| l.id.clone())
}

/// Puts one `object` in the player's pack.
fn give(world: &mut World, object: &str) {
    let content = world.content.clone();
    let object = world.content().object_id(object).expect(object);
    world
        .edit_player()
        .inventory
        .push(Stack::one(object), &content);
}

const EAST: Pos = Pos::new(2, 1);

#[test]
fn a_locked_door_opens_only_to_a_key_that_fits() {
    let mut w = world("pantry");
    assert_eq!(lock(&w, EAST), Some(Some("pantry".into())));
    // Without a key it is locked, whether opened or bumped; no time passes.
    for action in [Action::Open(Dir::E), Action::Move(Dir::E)] {
        let out = w.apply(&action);
        assert!(!out.took_turn && out.elapsed.is_zero());
        assert_eq!(last_message(&w), "The door is locked.");
    }
    // A key to another lock does not fit.
    give(&mut w, "brass_key");
    assert!(!w.apply(&Action::Open(Dir::E)).took_turn);
    assert_eq!(terrain(&w, EAST), "door_closed");
    // The right one unlocks and opens it in one action: `unlock` plus `open_door`.
    give(&mut w, "iron_key");
    let out = w.apply(&Action::Open(Dir::E));
    assert_eq!(out.elapsed, Duration::seconds(12));
    assert_eq!(
        last_message(&w),
        "You unlock the door with your iron key and open it."
    );
    assert!(out.events.contains(&Event::DoorOpened { pos: EAST }));
    assert_eq!(
        (terrain(&w, EAST), lock(&w, EAST)),
        ("door_open".into(), None)
    );
    // Closed again, it stays unlocked; the key is kept.
    run(&mut w, "close:E");
    let out = w.apply(&Action::Open(Dir::E));
    assert_eq!(out.elapsed, Duration::seconds(6));
    assert_eq!(last_message(&w), "You open the door.");
    assert_eq!(w.state().player().inventory.len(), 2);
}

#[test]
fn bumping_a_locked_door_with_its_key_unlocks_and_opens_it() {
    let mut w = world("pantry");
    give(&mut w, "iron_key");
    let out = w.apply(&Action::Move(Dir::E));
    assert_eq!(out.elapsed, Duration::seconds(12));
    assert_eq!(
        w.player_pos(),
        Pos::new(1, 1),
        "it opens; the next step goes through"
    );
    assert_eq!(terrain(&w, EAST), "door_open");
}

#[test]
fn skeleton_keys_open_every_lock_and_only_they_open_one_without_an_id() {
    let mut w = world("pantry");
    give(&mut w, "iron_key");
    run(&mut w, "open:E move:E move:E");
    // The plain lock (no id): the iron key does not fit it.
    let plain = Pos::new(4, 1);
    assert_eq!(lock(&w, plain), Some(None));
    w.apply(&Action::Open(Dir::E));
    assert_eq!(last_message(&w), "The door is locked.");
    give(&mut w, "skeleton_key");
    w.apply(&Action::Open(Dir::E));
    assert_eq!(
        last_message(&w),
        "You unlock the door with your skeleton key and open it."
    );
    // A skeleton key opens a lock with an id too, but the key made for it is used first.
    let mut w = world("pantry");
    give(&mut w, "skeleton_key");
    give(&mut w, "iron_key");
    w.apply(&Action::Open(Dir::E));
    assert_eq!(
        last_message(&w),
        "You unlock the door with your iron key and open it."
    );
    let mut w = world("pantry");
    give(&mut w, "skeleton_key");
    w.apply(&Action::Open(Dir::E));
    assert_eq!(terrain(&w, EAST), "door_open");
}

#[test]
fn a_strong_kick_breaks_a_door_for_good() {
    let mut w = world("strong");
    let out = w.apply(&Action::Kick(Dir::E));
    assert_eq!(out.elapsed, Duration::seconds(6), "a kick takes `kick`");
    assert_eq!(last_message(&w), "The door crashes open!");
    let door = w.content().terrain_id("door_closed").expect("door");
    assert!(out.events.contains(&Event::DoorBroken { pos: EAST, door }));
    // Gone: the doorway is the floor it stood on (this door leaves no pieces).
    assert_eq!(terrain(&w, EAST), "floor");
    assert!(!w.ground_truth().0.objects.contains_key(&EAST));
    // Open for good: it cannot be closed, kicking it kicks the air, and one walks through.
    w.apply(&Action::Close(Dir::E));
    assert_eq!(last_message(&w), "There is nothing to close there.");
    let out = w.apply(&Action::Kick(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "You kick at empty space.");
    // The player sees through it.
    assert!(w.perception().is_visible(Pos::new(3, 1)));
    run(&mut w, "move:E move:E");
    assert_eq!(w.player_pos(), Pos::new(3, 1));
}

#[test]
fn a_kicked_in_locked_door_loses_its_lock() {
    let mut w = world("locked_strong");
    w.apply(&Action::Kick(Dir::E));
    assert_eq!((terrain(&w, EAST), lock(&w, EAST)), ("floor".into(), None));
}

/// The closed door east of the player: its sturdiness, read from the content.
fn sturdiness(w: &World) -> u32 {
    let door = w.content().terrain_id("door_closed").expect("door");
    u32::from(
        w.content()
            .terrain(door)
            .kicked_in
            .expect("a door that breaks"),
    )
}

/// The next kick's draw at the door east (`door/kick/2,1`, its `below(sturdiness)`) rigged to
/// `drawn`.
fn rig_kick(w: &mut World, drawn: u32) {
    let sturdiness = sturdiness(w);
    crate::test_support::rig(w, "door/kick/2,1", |r| r.below(sturdiness) == drawn);
}

#[test]
fn a_kick_that_holds_says_whamm() {
    let mut w = world("weak");
    let force = u32::from(w.kick_force());
    rig_kick(&mut w, force);
    let out = w.apply(&Action::Kick(Dir::E));
    assert!(out.took_turn);
    assert_eq!(terrain(&w, EAST), "door_closed");
    assert_eq!(last_message(&w), "WHAMM!");
    assert!(out.events.contains(&Event::DoorKicked { pos: EAST }));
}

#[test]
fn an_iron_door_holds_every_kick() {
    // An iron door has no sturdiness: it never breaks.
    let mut w = world("iron");
    assert!(w.apply(&Action::Kick(Dir::E)).took_turn);
    assert_eq!(last_message(&w), "WHAMM!");
    assert_eq!(terrain(&w, EAST), "iron_door");
}

#[test]
fn kicking_an_iron_door_draws_nothing() {
    let mut w = world("iron");
    let rng = crate::test_support::draws(&w);
    w.apply(&Action::Kick(Dir::E));
    assert_eq!(crate::test_support::draws(&w), rng);
}

#[test]
fn a_kick_breaks_a_door_on_a_draw_under_the_kickers_strength() {
    // Strength in sturdiness: the draw below the sturdiness breaks it under the Strength.
    let mut w = world("average");
    let force = u32::from(w.kick_force());
    rig_kick(&mut w, force - 1);
    w.apply(&Action::Kick(Dir::E));
    assert_eq!(terrain(&w, EAST), "floor");
}

#[test]
fn a_kick_holds_on_a_draw_of_the_kickers_strength() {
    let mut w = world("average");
    let force = u32::from(w.kick_force());
    rig_kick(&mut w, force);
    w.apply(&Action::Kick(Dir::E));
    assert_eq!(terrain(&w, EAST), "door_closed");
}

/// The doors' content with the built-in skills, for athletics.
fn athletic_content() -> Arc<Content> {
    let mut files = files();
    files.insert_builtin_table("skills");
    Arc::new(Content::load(&files).expect("test content is valid"))
}

#[test]
fn athletics_adds_its_kick_effect_to_the_kickers_strength() {
    let content = athletic_content();
    let athletics = content.skill_id("athletics").expect("athletics");
    let mut w = World::new(content.clone(), "average", None).expect("world");
    let strength = w.kick_force();
    w.edit_player().skills.add(athletics, 100);
    let effect = (w.state.player()).skill_effect(&content, crate::skills::Effect::Kick);
    assert!(effect > 0, "athletics 100 helps a kick");
    assert_eq!(i32::from(w.kick_force()), i32::from(strength) + effect);
}

#[test]
fn athletics_breaks_a_door_on_a_draw_strength_alone_would_not() {
    let content = athletic_content();
    let athletics = content.skill_id("athletics").expect("athletics");
    let mut w = World::new(content, "average", None).expect("world");
    let strength = u32::from(w.kick_force());
    w.edit_player().skills.add(athletics, 100);
    rig_kick(&mut w, strength);
    w.apply(&Action::Kick(Dir::E));
    assert_eq!(terrain(&w, EAST), "floor");
}

/// Athletics' marks on the player of `scenario` (athletics trained, at 0) after one kick east,
/// every chance of the training stream rigged to come up.
fn athletics_marks_after_a_kick(scenario: &str) -> Option<u8> {
    let content = athletic_content();
    let athletics = content.skill_id("athletics").expect("athletics");
    let mut w = World::new(content, scenario, None).expect("world");
    w.edit_player().skills.add(athletics, 0);
    crate::test_support::rig_training(&mut w, |w| drop(w.apply(&Action::Kick(Dir::E))), |d| d == 0);
    w.apply(&Action::Kick(Dir::E));
    w.state.player().skills.get(athletics).map(|t| t.marks)
}

#[test]
fn kicking_a_door_marks_athletics() {
    assert_eq!(athletics_marks_after_a_kick("iron"), Some(1));
}

#[test]
fn kicking_a_creature_marks_no_athletics() {
    // It trains unarmed fighting instead.
    assert_eq!(athletics_marks_after_a_kick("brawl"), Some(0));
}

#[test]
fn kicks_are_loud() {
    // The rat round the corner hears the banging on the iron door and comes to look.
    let mut w = world("iron");
    let rat = ActorId(1);
    let start = w.state().actors[&rat].pos;
    w.apply(&Action::Kick(Dir::E));
    assert_eq!(w.state().actors[&rat].mind.noise, Some(EAST));
    assert_eq!(w.state().actors[&rat].pos, start.step(Dir::N), "it comes");
}

/// The brawl, the player wielding the maul (40 a blow in this content), their next blow at the
/// rat rigged to come to `rolled`: the world and the rat.
fn brawl(rolled: crate::test_support::Rolled) -> (World, ActorId) {
    let mut w = world("brawl");
    let rat = ActorId(1);
    give(&mut w, "maul");
    run(&mut w, "equip:main_hand:a");
    let player = w.state.player;
    crate::test_support::rig_blow(&mut w, (player, rat), rolled);
    (w, rat)
}

#[test]
fn a_kick_at_a_creature_is_one_melee_attack_on_it() {
    let (mut w, rat) = brawl(crate::test_support::Rolled::Hit);
    let out = w.apply(&Action::Kick(Dir::E));
    let kicks: Vec<_> = (out.events.iter())
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker: ActorId(0),
                target,
                kind,
                ..
            } => Some((target, kind)),
            _ => None,
        })
        .collect();
    assert_eq!(kicks, [(rat, AttackKind::Melee)]);
}

#[test]
fn a_kick_that_lands_is_bare_handed_whatever_is_wielded() {
    // Wielding a maul changes nothing: a kick is bare hands, 1d3.
    let (mut w, rat) = brawl(crate::test_support::Rolled::Hit);
    let before = w.state().actors[&rat].hp;
    w.apply(&Action::Kick(Dir::E));
    let lost = before - w.state().actors[&rat].hp;
    assert!((1..=3).contains(&lost), "a kick did {lost}");
}

#[test]
fn a_kick_that_lands_is_told_as_a_kick() {
    let (mut w, _) = brawl(crate::test_support::Rolled::Hit);
    w.apply(&Action::Kick(Dir::E));
    let said = crate::test_support::said(&w);
    assert!(
        said.iter().any(|t| t.starts_with("You kick the giant rat")),
        "{said:?}"
    );
}

#[test]
fn a_kick_that_misses_is_told_as_a_miss() {
    let (mut w, _) = brawl(crate::test_support::Rolled::Miss);
    w.apply(&Action::Kick(Dir::E));
    assert!(crate::test_support::said_text(
        &w,
        "You miss the giant rat."
    ));
}

#[test]
fn a_blow_that_lands_with_the_maul_does_its_damage() {
    let (mut w, rat) = brawl(crate::test_support::Rolled::Hit);
    let before = w.state().actors[&rat].hp;
    w.apply(&Action::Move(Dir::E));
    assert!(before - w.state().actors[&rat].hp >= 40, "the maul hits");
}

#[test]
fn kicking_at_nothing_takes_no_time() {
    let mut w = world("brawl");
    for (dir, said) in [
        (Dir::N, "Kicking the wall would only hurt your foot."),
        (Dir::SE, "Kicking the wall would only hurt your foot."),
    ] {
        let out = w.apply(&Action::Kick(dir));
        assert!(!out.took_turn && out.elapsed.is_zero());
        assert_eq!(last_message(&w), said);
    }
    let mut w = world("pantry");
    give(&mut w, "iron_key");
    run(&mut w, "open:E");
    let out = w.apply(&Action::Kick(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "You kick at empty space.");
}

#[test]
fn creatures_open_locked_doors_only_with_the_key() {
    let door = Pos::new(4, 4);
    // Without the key the kobold cannot get round: the locked door is a wall to it.
    let mut w = world("bars");
    let kobold = ActorId(1);
    let start = w.state().actors[&kobold].pos;
    run(&mut w, "wait*12");
    assert_eq!(terrain(&w, door), "door_closed");
    assert_eq!(lock(&w, door), Some(Some("pantry".into())));
    assert!(w.state().actors[&kobold].pos.chebyshev(start) <= 4);
    // With it, it unlocks the door, opens it, and comes round.
    let mut w = world("bars_key");
    let mut opened = false;
    for _ in 0..14 {
        let out = w.apply(&Action::Wait);
        opened |= out.events.contains(&Event::DoorOpened { pos: door });
    }
    assert!(opened, "the player saw the door open");
    assert_eq!(
        (terrain(&w, door), lock(&w, door)),
        ("door_open".into(), None)
    );
    assert_eq!(w.state().actors[&kobold].pos.chebyshev(w.player_pos()), 1);
}

#[test]
fn locks_survive_a_save_and_count_in_the_state_hash() {
    let w = world("pantry");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(lock(&loaded, EAST), Some(Some("pantry".into())));
    // Unlocking changes the hash even with the door shut again.
    let mut unlocked = world("pantry");
    give(&mut unlocked, "iron_key");
    let mut plain = world("pantry");
    give(&mut plain, "iron_key");
    run(&mut unlocked, "open:E close:E");
    run(&mut plain, "wait wait");
    assert_eq!(terrain(&unlocked, EAST), terrain(&plain, EAST));
    assert_ne!(
        unlocked.state().current().locks,
        plain.state().current().locks
    );
}

#[test]
fn kicks_and_keys_replay_exactly() {
    let content = content();
    for (scenario, actions) in [
        ("average", "kick:E kick:E kick:E kick:E move:E move:E"),
        ("brawl", "kick:E kick:E kick:E kick:N"),
        ("bars_key", "wait*8 kick:W"),
    ] {
        let mut w = World::new(content.clone(), scenario, None).expect("world");
        let mut replay = Replay::new(&w);
        for action in parse_actions(actions).expect("actions") {
            w.apply(&action);
            replay.push(&action, &w);
        }
        let (verified, divergence) = replay.play(content.clone()).expect("replays");
        assert_eq!(divergence, None, "{scenario}");
        assert_eq!(verified.state_hash(), w.state_hash());
    }
}

/// The showcase, the player put before the hub pantry's west door (the corridor at (23, 14)).
fn at_the_pantry() -> World {
    let mut w = World::new(builtin(), "showcase", None).expect("world");
    crate::test_support::stand_at(&mut w, Pos::new(23, 14));
    w
}

#[test]
fn the_hubs_pantry_is_locked() {
    let mut w = at_the_pantry();
    w.apply(&Action::Open(Dir::E));
    assert_eq!(last_message(&w), "The door is locked.");
}

#[test]
fn the_pantrys_key_lies_just_inside_the_storeroom() {
    // Across the corridor, on the pick-axe.
    let mut w = at_the_pantry();
    run(&mut w, "open:W move:W*2 pickup:a");
    assert_eq!(last_message(&w), "You pick up an iron key.");
}

#[test]
fn the_storerooms_key_unlocks_the_pantry() {
    let mut w = at_the_pantry();
    run(&mut w, "open:W move:W*2 pickup:a move:E*2 open:E");
    assert_eq!(
        last_message(&w),
        "You unlock the door with your iron key and open it."
    );
}

/// `files` with `path` replaced by `text`, loaded.
fn load_with(path: &str, text: &str) -> Result<Content, String> {
    let mut files = files();
    files.insert(path, text);
    Content::load(&files).map_err(|e| e.message)
}

#[test]
fn bad_locks_and_keys_are_reported() {
    let level = |legend: &str| {
        format!("name = \"x\"\nmap = '''\n#####\n#@X.#\n#####\n'''\n[legend]\n\"X\" = {legend}\n")
    };
    for (legend, expected) in [
        (
            "{ terrain = \"floor\", lock = \"pantry\" }",
            "which is no closed door",
        ),
        ("{ terrain = \"door_closed\", lock = \"*\" }", "no lock id"),
        ("{ terrain = \"door_closed\", lock = \"\" }", "no lock id"),
        (
            "{ terrain = \"door_closed\", lock = \"a\", locked = false }",
            "`locked = false`",
        ),
    ] {
        let err = load_with("levels/pantry.toml", &level(legend)).unwrap_err();
        assert!(err.contains(expected), "{legend}: {err}");
    }
    let key = OBJECTS.replace("key = \"cellar\"", "key = \" \"");
    let err = load_with("data/objects.toml", &key).unwrap_err();
    assert!(err.contains("`key`"), "{err}");
    let pieces = "sturdiness = 30\n";
    let err = load_with(
        "data/terrain.toml",
        &TERRAIN.replacen(pieces, "pieces = { material = \"steel\", count = 2 }\n", 1),
    )
    .unwrap_err();
    assert!(err.contains("only a door that breaks"), "{err}");
    let err = load_with(
        "data/terrain.toml",
        &TERRAIN.replacen("ground = \"floor\"\n", "", 1),
    )
    .unwrap_err();
    assert!(err.contains("needs a `ground`"), "{err}");
    let floor_breaks = TERRAIN.replace("fg = \"#808080\"\n", "fg = \"#808080\"\nsturdiness = 5\n");
    let err = load_with("data/terrain.toml", &floor_breaks).unwrap_err();
    assert!(err.contains("only closed doors"), "{err}");
}

#[test]
fn a_vaults_locks_load_whether_or_not_their_keys_are_within_reach() {
    // The entrance at the bottom opens west of the locked door (`P`, the default legend's).
    let vault = |inner: &str| {
        format!(
            "name = \"v\"\nmap = '''\n#######\n#{inner}#\n##+####\n'''\n[legend]\n\
             \"K\" = {{ terrain = \"floor\", objects = [\"iron_key\"] }}\n\
             \"B\" = {{ terrain = \"floor\", objects = [\"brass_key\"] }}\n\
             \"S\" = {{ terrain = \"floor\", objects = [\"skeleton_key\"] }}\n"
        )
    };
    // A key on this side of the lock, carried (`q`), none, another lock's, or one behind the
    // lock: the author places the keys; the loader does not judge it.
    for inner in ["K.P..", "q.P..", "S.P..", "..P..", "B.P..", "..P.K"] {
        load_with("vaults/v.toml", &vault(inner)).unwrap_or_else(|e| panic!("{inner}: {e}"));
    }
}
