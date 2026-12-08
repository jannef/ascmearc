//! Tempting hoards (design §9.7; `world/fixtures/hoard.rs`, `mapgen/hoard.rs`):
//! the first stack lifted inside seals the room (its doors shut and lock, guardians come at its
//! edges, out of view where they can be), Old delver lets one go first, a room seals once, a cave
//! blob gets only guardians, the dumps, saving, and a generated hoard's items.

use crate::action::Positions;
use crate::content::{ContentFiles, SpecialRoom};
use crate::test_support::{builtin, said_text as said};
use crate::world::*;

/// What the player is told when a hoard's doors slam shut.
const SLAM: &str = "The doors slam shut!";

/// A lit hall, its east part (x 7 on, walls included) a tempting hoard with one door, closed
/// (`+`, at (7, 3)), and an open one (`'`, at (7, 1)). Daggers lie at `a` and `b` inside. A wall
/// at x 11, open only at its foot, hides the room's east end from the daggers.
const HALL: &str = "\
###############
#......'...#..#
#.........a#..#
#@.....+..b#..#
#......#...#..#
#......#......#
###############
";

/// The closed door.
const DOOR: Pos = Pos::new(7, 3);
/// The open door.
const OPEN: Pos = Pos::new(7, 1);
/// The daggers inside.
const A: Pos = Pos::new(10, 2);
const B: Pos = Pos::new(10, 3);

/// The built-in content with [`HALL`] (`header` its level header, `map` its map) and its treasure
/// room over `area`.
fn world_of(header: &str, map: &str, area: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_hoard.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\n{header}map = '''\n{map}'''\n\
             [[room]]\neffect = \"hoard\"\narea = {area}\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"+\" = \"door_closed\"\n\"'\" = \"door_open\"\n\
             \"a\" = {{ terrain = \"floor\", objects = [\"dagger\"] }}\n\
             \"b\" = {{ terrain = \"floor\", objects = [\"dagger\"] }}\n"
        ),
    );
    files.insert(
        "scenarios/test_hoard.toml",
        "name = \"T\"\nstart_level = \"test_hoard\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_hoard", None).expect("world")
}

/// [`HALL`] on a level of danger 3 where kobolds live.
fn world() -> World {
    world_of(
        "danger = 3\npopulation = [\"kobold\"]\n",
        HALL,
        "[7, 0, 14, 6]",
    )
}

/// The player stands at `at`, looks about, and picks up everything there.
fn lift(w: &mut World, at: Pos) -> Outcome {
    w.player_mut().pos = at;
    w.perceive(&mut Vec::new());
    w.apply(&Action::PickUp(Positions::default()))
}

fn room(w: &World) -> SpecialRoom {
    w.state.current().rooms[0].clone()
}

fn creatures(w: &World) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature)
        .collect()
}

#[test]
fn the_tempting_hoard_never_pervades_a_level() {
    let content = builtin();
    let effects = content.room_effects();
    let hoard = effects.get(effects.id("hoard").expect("hoard"));
    assert!(!hoard.can_pervade(), "never a whole level");
}

#[test]
fn a_hoard_needs_a_range_of_guardians() {
    let shipped = ContentFiles::builtin().table_text("room_effects");
    let line = "hoard = { items = 3, loot_level = 3, guardians = [2, 4], danger = 1, \
                purse = { gems = { chance = 15 } } }";
    assert!(shipped.contains(line));
    for (what, text) in [
        (
            "least above most",
            shipped.replace(line, &line.replace("[2, 4]", "[5, 4]")),
        ),
        (
            "over a whole level",
            shipped.replace(
                line,
                &format!("{line}\nlevel_chance = 5\npervade = \"Gold!\""),
            ),
        ),
    ] {
        let mut files = ContentFiles::builtin();
        files.replace_table("room_effects", &text);
        assert!(Content::load(&files).is_err(), "{what} is refused");
    }
}

#[test]
fn the_first_stack_lifted_seals_the_room() {
    let mut w = world();
    assert!(creatures(&w).is_empty());
    let out = lift(&mut w, A);
    assert!(out.took_turn);
    let room = room(&w);
    assert!(room.sealed && room.lifted == 1);
    assert!(said(&w, SLAM));
    // Both doors shut and locked, with a lock no key but a skeleton one opens.
    let level = w.state.current();
    for door in [DOOR, OPEN] {
        assert!(
            w.content.terrain(level.terrain[door]).is_closed_door(),
            "{door}"
        );
        assert_eq!(level.locks.get(&door), Some(&crate::door::Lock::new(None)));
    }
    // Guardians, hostile and awake, on the room's walkable cells.
    let guards = creatures(&w);
    assert!(
        (2..=4).contains(&guards.len()),
        "{} guardians",
        guards.len()
    );
    for g in guards {
        assert!(room.contains(g.pos), "{} inside", g.pos);
        assert!(level.is_walkable(&w.content, g.pos));
        assert!(!w.asleep(g.id));
        assert_eq!(w.stance(w.state.player, g.id), Stance::Hostile);
    }
}

#[test]
fn guardians_come_at_the_edges_out_of_view_where_they_can() {
    for seed in 0..8 {
        let mut w = world();
        w.state.seed = seed;
        w.player_mut().pos = A;
        w.perceive(&mut Vec::new());
        let seen: Vec<Pos> = (room(&w).cells().into_iter())
            .filter(|&p| w.perception.sees_actors_at(p))
            .collect();
        lift(&mut w, A);
        let room = room(&w);
        let guards = creatures(&w);
        assert!(guards.len() >= 2, "seed {seed}");
        for g in guards {
            let edge = Dir::ALL.iter().any(|d| {
                let q = g.pos.step(*d);
                !room.contains(q) || !w.state.current().is_walkable(&w.content, q)
            });
            assert!(edge, "seed {seed}: {} on the edge", g.pos);
            assert!(!seen.contains(&g.pos), "seed {seed}: {} out of view", g.pos);
        }
    }
}

#[test]
fn nothing_lifted_outside_counts() {
    let mut w = world();
    let daggers = w.state.current().objects_at(A).to_vec();
    w.state.current_mut().set_pile(A, Vec::new());
    w.state.current_mut().set_pile(Pos::new(5, 3), daggers);
    lift(&mut w, Pos::new(5, 3));
    assert!(!room(&w).sealed);
    assert_eq!(room(&w).lifted, 0);
    assert!(creatures(&w).is_empty());
}

#[test]
fn old_hand_lifts_one_stack_before_it_seals() {
    // With Old delver alone the first stack seals it, as for anyone.
    let mut w = world();
    w.player_mut().rare_mut().talents.take("old_delver", None);
    lift(&mut w, A);
    assert!(room(&w).sealed, "Old delver gives no grace");
    let mut w = world();
    w.player_mut().rare_mut().talents.take("old_delver", None);
    w.player_mut().rare_mut().talents.take("old_hand", None);
    lift(&mut w, A);
    let first = room(&w);
    assert!(!first.sealed && first.lifted == 1, "one is free");
    assert!(creatures(&w).is_empty());
    assert!(!said(&w, SLAM));
    lift(&mut w, B);
    assert!(room(&w).sealed, "the second seals it");
    assert!(!creatures(&w).is_empty());
}

#[test]
fn a_room_seals_once() {
    let mut w = world();
    lift(&mut w, A);
    let guards = creatures(&w).len();
    lift(&mut w, B);
    assert_eq!(creatures(&w).len(), guards, "no more come");
    assert_eq!(room(&w).lifted, 1, "the count stops once sealed");
}

#[test]
fn an_open_door_with_something_in_it_stays_open() {
    let mut w = world();
    let daggers = w.state.current().objects_at(B).to_vec();
    w.state.current_mut().set_pile(OPEN, daggers);
    lift(&mut w, A);
    let level = w.state.current();
    assert!(w.content.terrain(level.terrain[OPEN]).is_open_door());
    assert!(!level.locks.contains_key(&OPEN));
    assert!(level.locks.contains_key(&DOOR), "the other still locks");
}

#[test]
fn a_blob_without_doors_gets_only_guardians() {
    let map = HALL.replace(['+', '\''], ".");
    let mut w = world_of(
        "danger = 3\npopulation = [\"kobold\"]\n",
        &map,
        "[7, 0, 14, 6]",
    );
    lift(&mut w, A);
    assert!(room(&w).sealed);
    assert!(!said(&w, SLAM), "no doors to slam");
    assert!(w.state.current().locks.is_empty());
    assert!(creatures(&w).len() >= 2);
}

#[test]
fn without_a_danger_only_the_doors_lock() {
    let mut w = world_of("", HALL, "[7, 0, 14, 6]");
    lift(&mut w, A);
    assert!(said(&w, SLAM));
    assert!(creatures(&w).is_empty());
}

#[test]
fn the_rooms_dump_says_lifted_and_sealed() {
    let mut w = world();
    lift(&mut w, A);
    let text = crate::dump::ascii(&w, &[crate::dump::Layer::Rooms]);
    assert!(text.contains("tempting hoard at"), "{text}");
    assert!(text.contains(", lifted 1, sealed"), "{text}");
}

#[test]
fn a_sealed_hoard_is_the_same_game_after_a_save() {
    let mut w = world();
    lift(&mut w, A);
    let bytes = crate::save::encode(&w);
    let copy = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(copy.state_hash(), w.state_hash());
    assert!(copy.state.current().rooms[0].sealed);
    // A room never lifted from hashes as before: nothing about it is saved.
    let fresh = world();
    let json = serde_json::to_string(&fresh.state.current().rooms[0]).expect("json");
    assert!(
        !json.contains("lifted") && !json.contains("sealed"),
        "{json}"
    );
}

/// A rooms branch whose every special room is a tempting hoard.
const HOARDS: &str = r#"
[[dungeon]]
id = "hoards"
name = "Hoards"
depth = 1
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 3
population = ["kobold", "rat"]
room_effects = { chance = 100, per_level = 1, favoured = { hoard = 100 } }
"#;

/// The built-in content with [`HOARDS`].
fn hoard_content() -> Content {
    let mut files = ContentFiles::builtin();
    let dungeons = format!(
        "{}{HOARDS}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    Content::load(&files).expect("content")
}

/// The first floor (by seed) of the hoards' branch that holds a hoard: the content, its seed,
/// the level, and the hoard's room.
fn hoard_floor() -> (
    Content,
    u64,
    crate::content::LevelTemplate,
    crate::content::SpecialRoom,
) {
    let content = hoard_content();
    let hoard = content.room_effects().id("hoard").expect("hoard");
    let (seed, level) =
        crate::test_support::rig_level(&content, ("showcase", "hoards:1"), None, |_, l| {
            l.rooms.iter().any(|r| r.effect == hoard)
        });
    let room = (level.rooms.iter())
        .find(|r| r.effect == hoard)
        .expect("the hoard")
        .clone();
    (content, seed, level, room)
}

/// What lies in a generated hoard: its loose gems (its purse) and its items.
fn hoarded() -> (Content, Vec<Stack>, Vec<Stack>) {
    let (content, _, level, room) = hoard_floor();
    let gem = content.gems().expect("gems").object;
    let (gems, items): (Vec<Stack>, Vec<Stack>) = (level.objects.iter())
        .filter(|(p, _)| room.contains(**p))
        .flat_map(|(_, pile)| pile.iter().cloned())
        .partition(|s| s.object == gem);
    (content, gems, items)
}

#[test]
fn a_generated_hoard_holds_its_items() {
    let (content, _, items) = hoarded();
    let hoard = content.room_effects().id("hoard").expect("hoard");
    let most = content
        .room_effect(hoard)
        .hoard
        .as_ref()
        .expect("a hoard")
        .items;
    assert!(
        (1..=usize::from(most)).contains(&items.len()),
        "{items:?} items"
    );
}

#[test]
fn a_generated_hoard_holds_at_most_one_loose_gem() {
    let (_, gems, _) = hoarded();
    assert!(gems.len() <= 1, "{gems:?}");
}

#[test]
fn no_one_stands_in_a_generated_hoard() {
    let (_, _, level, room) = hoard_floor();
    assert!(!level.creatures.iter().any(|c| room.contains(c.pos)));
}

#[test]
fn a_floor_with_a_hoard_is_made_the_same_twice() {
    let (content, seed, level, _) = hoard_floor();
    let again = crate::mapgen::generate(&content, ("showcase", seed), "hoards:1", None);
    assert_eq!(again.expect("hoards:1"), level);
}
