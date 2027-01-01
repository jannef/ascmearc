//! The endless branch (`endless.rs`): depth and danger, floors made
//! anew by every staircase, what crosses and what is gone, the save, and replays.

use crate::action::Action;
use crate::character::CharacterSpec;
use crate::dump::{self, Layer};
use crate::mapgen;
use crate::test_support::{CONTENT, Noticed, replays_and_saves, run, said, spawn_at};
use crate::world::*;

const BRANCH: &str = "deathwic";

fn floor(depth: u32) -> String {
    format!("{BRANCH}:{depth}")
}

fn start(seed: u64) -> World {
    crate::test_support::noticing(World::new(CONTENT.clone(), BRANCH, Some(seed)).expect("world"))
}

/// A ranger of `race`: they come with a companion.
fn ranger(seed: u64) -> World {
    let picks = vec!["keen_ears".into(), "lean".into(), "healthy".into()];
    let spec: CharacterSpec = "human,ranger".parse().expect("a character");
    let spec = spec.with_talents(picks);
    crate::test_support::noticing(
        World::start_run(CONTENT.clone(), BRANCH, Some(seed), Some(&spec), None, true)
            .expect("world"),
    )
}

/// The way `dir` off the current level.
fn stairs(world: &World, dir: StairsDir) -> crate::content::StairsLink {
    (world.state.current().stairs())
        .find(|s| s.dir == dir)
        .expect("stairs")
        .clone()
}

/// The player, set on the staircase `dir`, takes it. Whoever stands there is moved aside.
fn take(world: &mut World, dir: StairsDir) {
    take_with(world, dir, |_| {});
}

/// [`take`], with `before` run once the player stands on the stairs, ready to go.
fn take_with(world: &mut World, dir: StairsDir, before: impl FnOnce(&mut World)) {
    open_lair(world);
    let at = stairs(world, dir).pos;
    let player = world.state.player;
    let here = world.state.current_level.clone();
    (world.state.actors).retain(|id, a| *id == player || a.level != here || a.pos != at);
    // Deep floors kill a first-level character, and first arrivals bring levels with their
    // choices: these tests are about the stairs.
    world.state.death = None;
    run(world, "levelup:auto");
    let content = world.content.clone();
    let me = world.state.actors.get_mut(&player).expect("player");
    me.pos = at;
    me.energy = me.energy.max(0);
    me.hp = me.max_hp();
    me.edit(&content).effects = Default::default();
    before(world);
    let action = match dir {
        StairsDir::Down => Action::Descend,
        StairsDir::Up => Action::Ascend,
    };
    let changed = world.apply(&action).events;
    assert!(
        (changed.iter()).any(|e| matches!(e, Event::LevelChanged { .. })),
        "{:?}",
        said(world).last()
    );
}

/// On a layer boss's floor (`layer_boss.rs`), the boss dies, so the way down opens: these tests
/// are about the stairs.
fn open_lair(world: &mut World) {
    let hidden: Vec<String> = (world.state.current().hidden.values())
        .map(|h| h.id.clone())
        .collect();
    let here = world.state.current_level.clone();
    let bosses: Vec<ActorId> = (world.state.actors.values())
        .filter(|a| a.level == here && hidden.contains(&world.content.creature(a.creature).id))
        .map(|a| a.id)
        .collect();
    let (player, now) = (world.state.player, world.state.time);
    for boss in bosses {
        world.dies(boss, Some(player), None, now, &mut Vec::new());
    }
}

/// The floors of the branch that exist now.
fn floors(world: &World) -> Vec<&String> {
    (world.state.levels.keys())
        .filter(|id| world.content.is_endless_floor(id))
        .collect()
}

/// The player arrives on floor `depth` directly, as if by a staircase.
fn jump(world: &mut World, depth: u32) {
    world.travel(&floor(depth), None).expect("travel");
    let to = floor(depth);
    world.forget_floors(&[Event::LevelChanged {
        from: String::new(),
        to,
    }]);
}

#[test]
fn every_staircase_makes_a_new_floor_and_arrives_on_the_way_back() {
    let mut w = start(1);
    let first = w.state.current().terrain.clone();
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, floor(2));
    assert_eq!(
        w.player_pos(),
        stairs(&w, StairsDir::Up).pos,
        "down: on an up stair"
    );
    let second = w.state.current().terrain.clone();
    take(&mut w, StairsDir::Down);
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.current_level, floor(2));
    assert_eq!(
        w.player_pos(),
        stairs(&w, StairsDir::Down).pos,
        "up: on a down stair"
    );
    assert_ne!(
        w.state.current().terrain,
        second,
        "not the second floor again"
    );
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.current_level, floor(1));
    assert_eq!(w.player_pos(), stairs(&w, StairsDir::Down).pos);
    assert_ne!(
        w.state.current().terrain,
        first,
        "not the first floor again"
    );
}

#[test]
fn the_first_floor_reached_from_below_still_climbs_out() {
    let mut w = start(2);
    take(&mut w, StairsDir::Down);
    take(&mut w, StairsDir::Up);
    let up = stairs(&w, StairsDir::Up).to;
    assert_eq!(up.as_deref(), Some(floor(0).as_str()));
}

#[test]
fn the_crag_on_the_land_leads_down_to_a_new_first_floor_each_time() {
    let mut w = start(2);
    let left = w.state.current().terrain.clone();
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.here().id, floor(0));
    assert!(floors(&w).is_empty(), "no floor under it is left at all");
    let words = |m: &String| m.contains("no stair goes twice");
    assert_eq!(said(&w).iter().filter(|m| words(m)).count(), 1);
    run(&mut w, "levelup:auto descend");
    assert_eq!(w.state.current_level, floor(1));
    assert_ne!(w.state.current().terrain, left);
}

#[test]
fn a_floor_left_is_gone_from_the_state_and_the_light_cache() {
    let mut w = start(3);
    assert!(
        w.lights.cached_masks(&floor(1)) > 0,
        "its lights are cached"
    );
    take(&mut w, StairsDir::Down);
    let kept = |w: &World, on: &str| (w.state.actors.values()).any(|a| a.level == on);
    assert!(!kept(&w, &floor(1)), "nobody of it stays");
    assert_eq!(floors(&w), vec![&floor(2)]);
    // The next floor of that id lights itself.
    assert_eq!(w.lights.cached_masks(&floor(1)), 0);
    w.state.check().expect("consistent");
}

#[test]
fn a_saved_run_goes_on_to_the_floors_it_would_have_met() {
    let mut w = start(3);
    take(&mut w, StairsDir::Down);
    let mut loaded =
        crate::save::decode(&crate::save::encode(&w), CONTENT.clone()).expect("decodes");
    assert_eq!(loaded.state_hash(), w.state_hash());
    for w in [&mut w, &mut loaded] {
        take(w, StairsDir::Down);
    }
    assert_eq!(loaded.state.current().terrain, w.state.current().terrain);
}

#[test]
fn replays_make_the_same_floors() {
    // The first floor starts on its up stair, and every staircase arrives on the way back.
    let (w, _) = replays_and_saves(start(5), "ascend descend ascend descend");
    assert_eq!(w.state.current_level, floor(1));
}

#[test]
fn only_the_first_arrival_at_a_depth_pays() {
    let mut w = start(8);
    let xp = |w: &World| w.state.experience;
    take(&mut w, StairsDir::Down);
    let once = xp(&w);
    assert!(once > 0, "the second floor pays");
    take(&mut w, StairsDir::Up);
    take(&mut w, StairsDir::Down);
    take(&mut w, StairsDir::Up);
    assert_eq!(xp(&w), once, "up and down the same stairs pay nothing more");
    take(&mut w, StairsDir::Down);
    take(&mut w, StairsDir::Down);
    assert!(xp(&w) > once, "a new depth does");
}

#[test]
fn a_companion_left_far_behind_still_crosses_and_an_ally_left_is_gone_with_word() {
    let mut w = ranger(10);
    let pet = w.companion().expect("a ranger's companion");
    run(&mut w, "ally:wolf");
    let wolf = (w.state.actors.values())
        .find(|a| a.master() == Some(w.state.player) && a.kept().is_none())
        .expect("the wolf")
        .id;
    // Both far from the stairs the player takes; the companion is told to stay.
    run(&mut w, "order:stay");
    let far = (w.state.current().terrain.iter())
        .filter(|(p, t)| {
            CONTENT.terrain(**t).walkable && w.state.actor_at(&w.state.current_level, *p).is_none()
        })
        .map(|(p, _)| p)
        .max_by_key(|p| p.chebyshev(stairs(&w, StairsDir::Down).pos))
        .expect("a far cell");
    for id in [pet, wolf] {
        w.state.actors.get_mut(&id).expect("ally").pos = far;
    }
    take(&mut w, StairsDir::Down);
    assert_eq!(
        w.state.actors[&pet].level,
        floor(2),
        "the companion crossed"
    );
    assert!(w.state.actors[&pet].kept().is_some(), "and is kept still");
    assert_eq!(w.companion(), Some(pet));
    assert!(
        !w.state.actors.contains_key(&wolf),
        "the wolf is gone with the floor"
    );
    assert!(
        said(&w).iter().any(|m| m.contains("will not see")),
        "and the player is told"
    );
    w.state.check().expect("consistent");
}

#[test]
fn an_ally_beside_the_player_crosses_with_them() {
    let mut w = start(11);
    run(&mut w, "ally:wolf");
    let wolf = (w.state.actors.values())
        .find(|a| a.master() == Some(w.state.player))
        .expect("the wolf")
        .id;
    let down = stairs(&w, StairsDir::Down).pos;
    let beside = beside(&w, down);
    w.state.actors.get_mut(&wolf).expect("wolf").pos = beside;
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.actors[&wolf].level, floor(2));
    assert!(!said(&w).iter().any(|m| m.contains("will not see")));
}

#[test]
fn a_unique_on_a_floor_left_may_come_again() {
    let mut w = start(12);
    let unique = CONTENT.creature_id("gnaegan").expect("a unique type");
    assert!(CONTENT.creature(unique).unique);
    // No quest wants it: a wanted one counts as slain (`forgotten_tests.rs`).
    assert!(!super::forgotten::wanted(w.view(), unique));
    let at = w.player_pos();
    let id = spawn_at(&mut w, "gnaegan", at, 10, Noticed::ByPlayer);
    let name = CONTENT.creature(unique).id.clone();
    assert!(w.state.progress.uniques.contains(&name));
    // Whatever body it was left in.
    crate::test_support::sheep(&mut w, id);
    take(&mut w, StairsDir::Down);
    assert!(!w.state.actors.contains_key(&id));
    assert!(
        !w.state.progress.uniques.contains(&name),
        "it never met its end"
    );
}

/// A free walkable cell beside `at` on the current level.
fn beside(w: &World, at: Pos) -> Pos {
    (w.free_cell_within(&w.state.current_level, at, 1, |_| true)).expect("a free cell beside")
}

/// A kobold on a free cell beside the player.
fn kobold_beside(w: &mut World) -> ActorId {
    let at = beside(w, w.player_pos());
    spawn_at(w, "kobold", at, 10, Noticed::ByPlayer)
}

/// A kobold beside the player as they take the stairs `dir`; it is told of them.
fn follower_on(w: &mut World, dir: StairsDir) -> ActorId {
    let mut id = None;
    take_with(w, dir, |w| {
        let k = kobold_beside(w);
        let me = w.player_pos();
        w.state.actors.get_mut(&k).expect("kobold").mind.last_seen = Some(me);
        crate::test_support::noticed(w);
        id = Some(k);
    });
    id.expect("placed")
}

#[test]
fn a_hostile_beside_follows_down_and_up_and_the_floors_left_are_gone() {
    let mut w = start(20);
    let k = follower_on(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, floor(2));
    let me = w.player_pos();
    let kobold = &w.state.actors[&k];
    assert_eq!(kobold.level, floor(2), "it came down");
    assert_eq!(kobold.pos.chebyshev(me), 1, "and stands beside the player");
    assert_eq!(floors(&w), vec![&floor(2)], "floor 1 is forgotten");
    assert_eq!(kobold.rare().home.as_deref(), Some(floor(1).as_str()));
    w.state.check().expect("consistent");
    // The kobold is beside them still: it comes up too, and floor 2 goes.
    let me = w.player_pos();
    let up = stairs(&w, StairsDir::Up).pos;
    assert_eq!(me, up);
    run(&mut w, "ascend");
    assert_eq!(w.state.current_level, floor(1));
    assert_eq!(w.state.actors[&k].level, floor(1), "it came up");
    assert_eq!(floors(&w), vec![&floor(1)]);
    w.state.check().expect("consistent");
}

#[test]
fn a_kill_of_a_follower_from_a_forgotten_floor_is_tallied_soundly() {
    let mut w = start(21);
    let k = follower_on(&mut w, StairsDir::Down);
    assert!(!w.state.levels.contains_key(&floor(1)));
    // Kill it where it stands: its home is the floor that is gone.
    w.state.actors.get_mut(&k).expect("kobold").hp = 1;
    let player = w.state.player;
    let (now, mut events) = (w.state.time, Vec::new());
    w.dies(k, Some(player), None, now, &mut events);
    assert!(!w.state.actors.contains_key(&k));
    let tally: Vec<_> = w.state.quests.kills().collect();
    assert_eq!(
        tally,
        vec![(floor(1).as_str(), "kobold", 1)],
        "counted under the old id, harmlessly"
    );
    // No quest names the branch; the readers take the stale key without a panic.
    run(&mut w, "wait*3");
    take(&mut w, StairsDir::Down);
    w.state.check().expect("consistent");
    let _ = dump::layer_rows(&w, Layer::Progress);
}

#[test]
fn a_vault_monster_that_follows_leaves_nothing_behind() {
    let mut w = start(22);
    let mut k = None;
    take_with(&mut w, StairsDir::Down, |w| {
        let id = kobold_beside(w);
        let me = w.player_pos();
        w.state.actors.get_mut(&id).expect("kobold").mind.last_seen = Some(me);
        crate::test_support::noticed(w);
        let here = w.state.current_level.clone();
        let level = w.state.levels.get_mut(&here).expect("level");
        let spawner = level
            .record_at_mut(Pos::new(0, 0))
            .spawner
            .as_mut()
            .expect("a spawner on a danger floor");
        spawner.outside.insert(id);
        k = Some(id);
    });
    let k = k.expect("placed");
    assert_eq!(w.state.actors[&k].level, floor(2));
    assert_eq!(floors(&w), vec![&floor(2)]);
    let spawner = w.state.here().spawner.as_ref().expect("spawner");
    assert!(
        !spawner.outside.contains(&k),
        "the new floor's spawner counts it"
    );
    w.state.check().expect("consistent");
}

#[test]
fn many_stair_uses_with_a_follower_keep_the_state_small_and_consistent() {
    use StairsDir::{Down, Up};
    let mut w = start(23);
    let mut depth = 1;
    for dir in [Down, Down, Up, Down, Up, Up, Down, Down] {
        follower_on(&mut w, dir);
        depth = if dir == Down { depth + 1 } else { depth - 1 };
        let here = floor(depth);
        w.state.check().expect("consistent");
        assert_eq!(w.state.current_level, here);
        assert_eq!(w.state.levels.keys().collect::<Vec<_>>(), [&here]);
        assert!(w.state.actors.values().all(|a| a.level == here));
    }
}

#[test]
fn the_dump_of_a_floor_shows_its_danger() {
    let text = dump::layer_rows(&start(13), Layer::Truth).join("\n");
    assert!(text.contains("danger 1 "), "{text}");
}

#[test]
fn each_floor_down_is_two_dangers_more_past_anything_a_u8_holds() {
    for (depth, danger) in [(1, 1), (5, 9), (25, 49), (50, 99), (60, 119), (5000, 9999)] {
        assert_eq!(CONTENT.floor_danger(&floor(depth), 1), danger, "{depth}");
    }
}

#[test]
fn each_floor_is_named_by_its_depth() {
    let mut w = start(1);
    for depth in [1, 25] {
        jump(&mut w, depth);
        assert_eq!(
            crate::test_support::level_name(&w),
            format!("Dēaþwīc {depth}")
        );
    }
}

#[test]
fn the_spawner_reads_the_floors_danger_past_anything_a_u8_holds() {
    let mut w = start(1);
    jump(&mut w, 300);
    let danger = CONTENT.floor_danger(&floor(300), 1);
    assert!(danger > 300, "the premise");
    assert_eq!(w.spawn_status().map(|s| s.0), Some(danger));
}

/// How deep the branch's roster reaches (`load_world.rs::fill_rosters`).
fn roster_top() -> u32 {
    CONTENT
        .dungeon(BRANCH)
        .and_then(|d| d.endless)
        .expect("endless")
        .roster_depth
}

#[test]
fn every_depth_has_a_creature_of_its_danger_to_draw() {
    // No gap in the roster's levels, nor past its top: at every depth some type of the floor's
    // population or the generic list weighs something in a draw at its danger
    // (`danger::draw`, which then never comes back empty).
    let none = std::collections::BTreeSet::new();
    for depth in 1..=roster_top() + 12 {
        let (rule, at, spawning) = CONTENT.spawning(&floor(depth)).expect("spawning");
        let danger = rule.at(at, 1);
        let kinds = (spawning.population.iter())
            .chain(&spawning.generic)
            .copied();
        let kinds: Vec<_> = kinds.collect();
        let candidates = CONTENT.draw_candidates(&kinds, &none, &spawning.odds);
        assert!(
            (candidates.iter()).any(|&c| crate::content::danger::weighs(c, danger)),
            "depth {depth}, danger {danger}: nothing to draw"
        );
    }
}

#[test]
fn past_the_rosters_top_a_floor_draws_as_at_its_top() {
    let top = roster_top();
    for depth in [top, top + 1, 5000] {
        let (_, at, _) = CONTENT.spawning(&floor(depth)).expect("spawning");
        assert_eq!(at, top, "{depth}");
    }
}

#[test]
fn a_floor_five_thousand_deep_is_made_whole() {
    let mut w = start(6);
    jump(&mut w, 5000);
    w.state.check().expect("consistent");
    let here = w.state.current_level.clone();
    let creatures = (w.state.actors.values())
        .filter(|a| a.level == here && a.id != w.state.player)
        .count();
    assert!(creatures > 0, "nobody lives there");
    assert!(!w.state.current().objects.is_empty(), "nothing lies there");
}

#[test]
fn a_floor_five_thousand_deep_still_brings_creatures() {
    let mut w = start(6);
    jump(&mut w, 5000);
    assert!(w.attempt(true).is_some(), "nothing comes");
}

/// The second floor (no row pins it, no keeper has it), made from the first seed under which its
/// kind's draw (`floor_kind/<id>`, at the branch's chance of caves) comes out `caves`.
fn floor_of_kind(caves: bool) -> crate::content::LevelTemplate {
    let id = floor(2);
    let endless = CONTENT
        .dungeon(BRANCH)
        .and_then(|d| d.endless)
        .expect("endless");
    let chance = u32::from(endless.caves);
    let seed =
        crate::test_support::rig_seed(&format!("floor_kind/{id}"), |r| r.chance(chance) == caves);
    mapgen::generate(&CONTENT, ("ascmearc", seed), &id, None).expect("a floor")
}

#[test]
fn a_floor_whose_draw_comes_up_is_a_cave() {
    let t = floor_of_kind(true);
    assert_eq!((t.terrain.width(), t.terrain.height()), (100, 40));
}

#[test]
fn a_floor_whose_draw_fails_is_rooms() {
    let t = floor_of_kind(false);
    assert_eq!((t.terrain.width(), t.terrain.height()), (80, 21));
}

#[test]
fn a_floor_of_either_kind_has_a_way_up_and_a_way_down() {
    for caves in [true, false] {
        assert_eq!(floor_of_kind(caves).stairs.len(), 2, "caves {caves}");
    }
}

/// The entrance on the land is kept as any floor is, and the floor under it is new each time.
#[test]
fn the_crag_is_kept_and_the_floor_under_it_forgotten() {
    let mut w = start(1);
    let first = |w: &World| w.state.levels[&floor(1)].terrain.clone();
    let was = first(&w);
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.here().id, floor(0));
    assert!(!w.state.levels.contains_key(&floor(1)));
    let down = w.player_pos();
    let pick = crate::test_support::gives(&mut w, "pick_axe", 1);
    let letter = char::from(b'a' + u8::try_from(pick).expect("a letter"));
    run(&mut w, &format!("drop:{letter}"));
    let pick = w.content.object_id("pick_axe").expect("a pick-axe");
    let lies = |w: &World| {
        let pile = w.state.current().objects.get(&down);
        pile.is_some_and(|p| p.iter().any(|s| s.object == pick))
    };
    assert!(lies(&w));
    crate::test_support::stand_at(&mut w, down);
    run(&mut w, "levelup:auto descend");
    assert_eq!(w.state.current_level, floor(1));
    assert_ne!(first(&w), was);
    take(&mut w, StairsDir::Up);
    assert_eq!(w.player_pos(), down);
    assert!(lies(&w));
}
