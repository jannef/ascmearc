//! Layer bosses (`layer_boss.rs`): the lair on its
//! floor, its hidden way down, the boss's death opening it, the boss made again until it is
//! slain, an ordinary floor after, and the content's checks.

use crate::action::{Action, parse_actions};
use crate::content::{CreatureSpawn, StairsDir};
use crate::mapgen;
use crate::test_support::{CONTENT, Noticed, refused, refused_files, scene, spawn_at, times_said};
use crate::world::*;

const BRANCH: &str = "deathwic";

fn floor(depth: u32) -> String {
    format!("{BRANCH}:{depth}")
}

fn start(seed: u64) -> World {
    World::new(CONTENT.clone(), BRANCH, Some(seed)).expect("world")
}

/// The player arrives on floor `depth` directly, as if by a staircase.
fn jump(w: &mut World, depth: u32) {
    w.travel(&floor(depth), None).expect("travel");
    let to = floor(depth);
    w.forget_floors(&[Event::LevelChanged {
        from: String::new(),
        to,
    }]);
}

/// The player, set on the staircase `dir` of the current floor, takes it.
fn take(w: &mut World, dir: StairsDir) {
    let at = (w.state.current().stairs())
        .find(|s| s.dir == dir)
        .expect("stairs")
        .pos;
    let player = w.state.player;
    let here = w.state.current_level.clone();
    (w.state.actors).retain(|id, a| *id == player || a.level != here || a.pos != at);
    for action in parse_actions("levelup:auto").expect("actions") {
        w.apply(&action);
    }
    w.state.death = None;
    let content = w.content.clone();
    let me = w.state.actors.get_mut(&player).expect("player");
    me.pos = at;
    me.energy = me.energy.max(0);
    me.hp = me.max_hp();
    me.edit(&content).effects = Default::default();
    let action = match dir {
        StairsDir::Down => Action::Descend,
        StairsDir::Up => Action::Ascend,
    };
    let events = w.apply(&action).events;
    assert!(
        (events.iter()).any(|e| matches!(e, Event::LevelChanged { .. })),
        "the stairs are taken"
    );
}

/// The boss of type `id` in the world, wherever it is.
fn bosses(w: &World, id: &str) -> Vec<ActorId> {
    (w.state.actors.values())
        .filter(|a| w.content.creature(a.creature).id == id)
        .map(|a| a.id)
        .collect()
}

/// The player kills actor `id`.
fn kill(w: &mut World, id: ActorId) {
    let (player, now) = (w.state.player, w.state.time);
    let mut events = Vec::new();
    w.dies(id, Some(player), None, now, &mut events);
}

fn has_way_down(w: &World) -> bool {
    (w.state.current().stairs()).any(|s| s.dir == StairsDir::Down)
}

#[test]
fn a_keepers_floor_holds_its_boss_in_its_lair_and_hides_the_way_down() {
    let mut w = start(1);
    jump(&mut w, 5);
    assert_eq!(bosses(&w, "fasolt").len(), 1, "Fasolt keeps the floor");
    assert!(!has_way_down(&w), "no stairs down to see");
    let level = w.state.current();
    let (at, hidden) = level
        .hidden
        .iter()
        .next()
        .expect("the lair's hidden way down");
    assert_eq!(hidden.id, "fasolt");
    assert_eq!(hidden.to.as_deref(), Some("deathwic:6"));
    assert_eq!(w.content.terrain(level.terrain[*at]).id, "floor");
    assert!(w.content.terrain(hidden.terrain).stairs == Some(StairsDir::Down));
    // The up staircase is as on any floor: the player can always leave.
    assert!((level.stairs()).any(|s| s.dir == StairsDir::Up));
}

#[test]
fn the_bosss_death_opens_the_stairs_where_the_lair_hides_them() {
    let mut w = start(1);
    jump(&mut w, 5);
    let at = *w.state.current().hidden.keys().next().expect("hidden");
    // The player stands beside the way down and sees it.
    // Only the boss is left on the floor: nothing else gets in the way of the stairs.
    let player = w.state.player;
    let keep = bosses(&w, "fasolt");
    let here = w.state.current_level.clone();
    w.state
        .actors
        .retain(|id, a| *id == player || keep.contains(id) || a.level != here);
    w.state.actors.get_mut(&player).expect("player").pos = at.step(Dir::W);
    // Her lantern lit, to see by.
    w.apply(&Action::UseTool);
    assert!(w.perception.is_visible(at), "the way down is in sight");
    let boss = bosses(&w, "fasolt")[0];
    kill(&mut w, boss);
    let level = w.state.current();
    assert!(level.hidden.is_empty());
    let down = (level.stairs()).find(|s| s.dir == StairsDir::Down);
    assert_eq!(down.map(|s| s.pos), Some(at));
    assert_eq!(down.and_then(|s| s.to.as_deref()), Some("deathwic:6"));
    assert_eq!(w.content.terrain(level.terrain[at]).id, "stairs_down");
    assert!(w.quests().slain().any(|s| s == "fasolt"));
    let line = "With Fasolt the Builder dead, stairs open in the floor.";
    assert_eq!(times_said(&w, line), 1);
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, floor(6));
}

#[test]
fn an_unseen_death_is_heard_and_the_stairs_open_all_the_same() {
    let mut w = start(1);
    jump(&mut w, 5);
    let at = *w.state.current().hidden.keys().next().expect("hidden");
    w.perceive(&mut Vec::new());
    assert!(!w.perception.is_visible(at), "far from the stairs up");
    let boss = bosses(&w, "fasolt")[0];
    kill(&mut w, boss);
    assert!(has_way_down(&w));
    assert_eq!(times_said(&w, "Somewhere stone grinds on stone."), 1);
}

#[test]
fn leaving_with_the_boss_alive_makes_it_again_and_never_twice() {
    let mut w = start(2);
    jump(&mut w, 5);
    let first = bosses(&w, "fasolt");
    assert_eq!(first.len(), 1);
    take(&mut w, StairsDir::Up);
    assert!(bosses(&w, "fasolt").is_empty(), "gone with the floor");
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.current_level, floor(3));
    take(&mut w, StairsDir::Down);
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, floor(5));
    let again = bosses(&w, "fasolt");
    assert_eq!(again.len(), 1, "the boss and its lair are made again");
    assert_ne!(again, first, "a new floor, a new boss");
    assert!(!has_way_down(&w));
    assert_eq!(w.state.current().hidden.len(), 1);
}

#[test]
fn with_the_boss_slain_its_depth_is_an_ordinary_floor() {
    let mut w = start(3);
    jump(&mut w, 5);
    let boss = bosses(&w, "fasolt")[0];
    kill(&mut w, boss);
    take(&mut w, StairsDir::Up);
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, floor(5));
    assert!(bosses(&w, "fasolt").is_empty(), "slain, never again");
    assert!(has_way_down(&w), "an ordinary way down");
    assert!(w.state.current().hidden.is_empty());
}

#[test]
fn a_boss_slain_away_from_its_lair_opens_nothing_and_stays_slain() {
    let mut w = start(4);
    jump(&mut w, 4);
    // However it came there: it dies on floor 4, which hides nothing.
    let player = w.state.player;
    let at = w.free_cell_near(&floor(4), w.player_pos());
    let boss = spawn_at(&mut w, "fasolt", at, 10, Noticed::ByPlayer);
    let stairs = w.state.here().stairs.len();
    kill(&mut w, boss);
    assert_eq!(w.state.here().stairs.len(), stairs);
    assert!(w.state.actors.contains_key(&player));
    take(&mut w, StairsDir::Down);
    assert!(bosses(&w, "fasolt").is_empty());
    assert!(has_way_down(&w));
}

#[test]
fn a_floor_that_is_no_lairs_hides_nothing_and_leads_down() {
    for depth in [4, 6, 55] {
        let level =
            mapgen::generate(&CONTENT, ("ascmearc", 7), &floor(depth), None).expect("floor");
        assert!(level.hidden.is_empty(), "{depth}");
        assert!(
            (level.stairs.iter()).any(|s| s.dir == StairsDir::Down),
            "{depth}"
        );
    }
}

/// The keepers stand five floors apart, the weakest first.
#[test]
fn a_keeper_stands_on_every_fifth_floor_in_order() {
    let (def, _) = CONTENT.branch_level(&floor(1)).expect("deathwic");
    let level = |b: &crate::content::LayerBoss| CONTENT.creature(b.creature).level;
    assert_eq!(def.bosses.len(), 10);
    for (n, boss) in (1..).zip(&def.bosses) {
        assert_eq!(boss.depth, 5 * n);
    }
    assert!(def.bosses.is_sorted_by_key(level));
}

/// A keeper without a depth stands on no floor, and is checked as the others are.
#[test]
fn a_keeper_without_a_depth_is_kept_and_checked() {
    let (def, _) = CONTENT.branch_level(&floor(1)).expect("deathwic");
    let kept = def.unplaced_bosses.first().expect("one kept");
    assert!((def.bosses.iter()).all(|b| b.creature != kept.creature));
    let lair = (CONTENT.vaults().iter()).find(|v| v.id() == kept.vault);
    assert!(lair.expect("its lair").pinned, "no floor draws it");
    let vault = format!("campaigns/ascmearc/vaults/{}.toml", kept.vault);
    refused(&[(&vault, ">", ".", "marks no stairs down")]);
}

#[test]
fn every_boss_depth_makes_its_lair() {
    let (def, _) = CONTENT.branch_level(&floor(1)).expect("deathwic");
    let chance = u32::from(def.endless.as_ref().expect("endless").caves);
    assert!(def.bosses.len() >= 2);
    // On rooms and on caves in turn, where the floor has no plan of its own.
    for (i, boss) in def.bosses.iter().enumerate() {
        let id = &CONTENT.creature(boss.creature).id;
        let caves = i % 2 == 1 && !def.pinned(boss.depth);
        let at = floor(boss.depth);
        let label = format!("floor_kind/{at}");
        let seed = crate::test_support::rig_seed(&label, |r| r.chance(chance) == caves);
        let level = mapgen::generate(&CONTENT, ("ascmearc", seed), &at, None)
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        let plan = if caves {
            def.caves_plan()
        } else {
            def.plan(boss.depth)
        };
        let size = plan.map(|p| (p.width, p.height)).expect("a plan");
        assert_eq!(
            (level.terrain.width(), level.terrain.height()),
            size,
            "{id}"
        );
        assert!(
            !(level.stairs.iter()).any(|s| s.dir == StairsDir::Down),
            "{id}"
        );
        assert_eq!(
            level.hidden.values().map(|h| &h.id).collect::<Vec<_>>(),
            [id]
        );
        let placed = (level.creatures.iter()).filter(|c| c.creature == boss.creature);
        assert_eq!(placed.count(), 1, "{id}");
        // Nobody of the floor's own stands in its lair: the room round its way down.
        let way = *level.hidden.keys().next().expect("its way down");
        let in_room = |p: Pos| {
            (level.terrain.get(p)).is_some_and(|t| {
                let def = CONTENT.terrain(*t);
                def.walkable && !def.is_door()
            })
        };
        let (w, h) = (level.terrain.width(), level.terrain.height());
        let room = ascmearc_floors::search::walks(w, h, [way], in_room);
        let mut near = (level.creatures.iter()).filter(|c| room[c.pos] != u32::MAX);
        let of_the_lair = |c: &CreatureSpawn| {
            let faction = |id| &CONTENT.creature(id).faction;
            faction(c.creature) == faction(boss.creature)
        };
        assert!(near.all(of_the_lair), "{id}: a stranger in its lair");
    }
}

/// Fasolt's vault and file, and its profane corpse (`docs/dev/character.md`), left out
/// where a row takes away what it needs (`everlasting`), with its signature gift.
const HALL: &str = "campaigns/ascmearc/vaults/fasolts_hall.toml";
const FASOLT: &str = "campaigns/ascmearc/data/creatures/fasolt.toml";
const PROFANE: &str =
    ", gives = \"giants_wage\", profane = { rolls = 1, tiers = { lesser = 100 } }";
const SIGNATURE: &str = "campaigns/ascmearc/data/profane/giants_wage.toml";

#[test]
fn a_vault_with_stairs_must_be_a_lair_and_a_lair_must_have_them() {
    let stray = "name = \"Stray stair\"\nmap = '''\n#####\n#.>.+\n#####\n'''\n";
    let path = "vaults/stray_stair.toml";
    refused_files(&[(path, stray, "a vault cannot have stairs")]);
    refused(&[(HALL, ">", ".", "marks no stairs down")]);
}

#[test]
fn a_lair_places_its_keeper_once() {
    let rat = "creature = \"rat\"";
    let fasolt = "creature = \"fasolt\"";
    refused(&[
        (HALL, fasolt, rat, "places it 0 times, not once"),
        (
            HALL,
            "...F...B.",
            "...F..FB.",
            "places it 2 times, not once",
        ),
    ]);
}

/// Each row: Fasolt's file edited, its corpse no longer profane, is refused.
#[test]
fn a_keeper_is_unique_and_leaves_an_everlasting_profane_corpse() {
    let unique = ("unique = true\n", "");
    let not_eaten = ("on_eat = {", "#on_eat = {");
    let everlasting = "`everlasting` is for a unique creature that leaves a corpse";
    let keeper = "layer boss `fasolt` must leave an everlasting corpse";
    for (edits, message) in [
        (vec![unique, (", \"everlasting\"", "")], "is not `unique`"),
        (vec![unique], everlasting),
        (
            vec![
                ("\"everlasting\"", "\"everlasting\", \"no-corpse\""),
                not_eaten,
            ],
            everlasting,
        ),
        (vec![(", \"everlasting\"", "")], keeper),
        (
            vec![("\"everlasting\"", "\"no-corpse\""), not_eaten],
            keeper,
        ),
        (vec![], "layer boss `fasolt` must leave a profane corpse"),
    ] {
        let mut keeper_file = scene("").edit(FASOLT, PROFANE, "").without(SIGNATURE);
        for (from, to) in &edits {
            keeper_file = keeper_file.edit(FASOLT, from, to);
        }
        let err = keeper_file.refusal();
        assert!(err.contains(message), "{edits:?}: {err}");
    }
}

/// A lair made again while its keeper lives is without the unique slain beside him.
#[test]
fn a_keepers_slain_sister_is_not_made_again_with_the_lair() {
    let mut w = start(5);
    jump(&mut w, 15);
    let sister = bosses(&w, "gutrune");
    assert_eq!(sister.len(), 1);
    kill(&mut w, sister[0]);
    assert!(!has_way_down(&w), "she keeps no stair");
    take(&mut w, StairsDir::Up);
    take(&mut w, StairsDir::Down);
    assert_eq!(bosses(&w, "gunther").len(), 1);
    assert!(bosses(&w, "gutrune").is_empty(), "slain, never again");
}
