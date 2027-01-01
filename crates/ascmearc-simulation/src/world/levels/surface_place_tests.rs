//! Rules that go by the *place* ([`crate::world::LevelState::record_at`], a chunk's record), not
//! by the level, on the shipped campaign's own surface: `world:0` is one level, its towns and
//! squares stamped into its chunks, most of them stored while the player is elsewhere.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, SURFACE};
use crate::dump::{self, Layer};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::test_support::walk::hidden_at;
use crate::test_support::{
    chunked_world_of, placed_cell, run, scene, stand_and_look, stand_at, texts, times_said_part,
};
use crate::world::turn::record::Residency;
use crate::world::{Stage, World, WorldError};
use std::sync::{Arc, LazyLock};

/// The shipped content with nobody met on the way, and a stair hidden in Wulfeshol's square.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let scene = scene("").without_hunger().without_encounters();
    scene.with_a_hidden_stair().content()
});

const ESCORT: &str = "taken_under_the_hill";

/// The campaign's own run, on its map.
fn campaign() -> World {
    World::new(CONTENT.clone(), "ascmearc", None).expect("a run")
}

/// The square of the surface hand-made level `level` is stamped in.
fn square_of(level: &str) -> Chunk {
    (CONTENT.world_of("ascmearc"))
        .and_then(|w| w.chunk_of(level))
        .expect("placed on the surface")
}

/// Coming into a hidden tower's clearing, over the land or down from the map, marks the tower on the
/// map, once.
#[test]
fn a_hidden_place_come_to_is_marked() {
    let (_, _, hidden) = (CONTENT.hidden_locations("ascmearc"))
        .find(|(_, _, h)| {
            h.to.as_deref()
                .is_some_and(|to| CONTENT.level(to).is_some())
        })
        .expect("a hidden clearing");
    let place = hidden.to.as_deref().expect("a way in");
    let c = square_of(place);
    let marked = |w: &World| {
        let known = w.state.revealed.contains(&hidden.id);
        (known, times_said_part(w, "You mark"))
    };
    let mut w = campaign();
    come_down(&mut w, c);
    assert_eq!(w.state.here().id.as_str(), place);
    assert_eq!(marked(&w), (true, 1), "from the map");
    let mut w = campaign();
    come_down(&mut w, Chunk::new(c.x - 1, c.y));
    let line = Pos::new(c.origin().x, c.origin().y + CHUNK / 2);
    for p in [line, line.step(Dir::W)] {
        let ground = CONTENT.terrain_id("grass").expect("grass");
        w.set_terrain(p, ground);
    }
    stand_at(&mut w, line.step(Dir::W));
    assert_eq!(marked(&w), (false, 0));
    run(&mut w, "move:E");
    assert_eq!(w.state.here().id.as_str(), place);
    run(&mut w, "move:W move:E");
    assert_eq!(marked(&w), (true, 1), "over the land");
}

/// The player come down from the map onto its cell of chunk `c`.
fn come_down(w: &mut World, c: Chunk) {
    stand_at(w, Pos::new(c.x, c.y));
    run(w, "descend");
    assert_eq!(w.state.current_level, SURFACE);
}

/// A cell of a square beside `c` one can step from into `c`, off its corners, and the step.
fn way_into(w: &World, c: Chunk) -> (Pos, Dir) {
    let level = w.state.current();
    let o = c.origin();
    let open = |p: Pos| level.is_walkable(&w.content, p) && w.state.actor_at(SURFACE, p).is_none();
    (CHUNK / 4..CHUNK)
        .flat_map(|i| {
            [
                (Pos::new(o.x + i, o.y - 1), Dir::S),
                (Pos::new(o.x + i, o.y + CHUNK), Dir::N),
                (Pos::new(o.x - 1, o.y + i), Dir::E),
                (Pos::new(o.x + CHUNK, o.y + i), Dir::W),
            ]
        })
        .find(|&(p, d)| open(p) && open(p.step(d)))
        .expect("a way in")
}

/// The map again, the escort quest given and its escort following.
fn escorting() -> World {
    let mut w = campaign();
    let map = w.state.current_level.clone();
    run(&mut w, &format!("quest_given:{ESCORT}"));
    w.travel("aelfham:3", None).expect("down");
    let girl = (w.state.actors.named("aelfrun"))
        .expect("the escort waits")
        .pos;
    let to_her = (Dir::ALL.into_iter())
        .find(|&d| {
            let p = girl.step(d.opposite());
            w.state.current().is_walkable(&w.content, p)
                && w.state.actor_at("aelfham:3", p).is_none()
        })
        .expect("room beside her");
    stand_at(&mut w, girl.step(to_her.opposite()));
    w.perceive(&mut Vec::new());
    run(&mut w, &format!("chat:{to_her}"));
    let her = w.state.actors.named("aelfrun").expect("the escort");
    assert_eq!(her.escorting(), Some(ESCORT), "she follows");
    w.travel(&map, Some(Pos::new(0, 0))).expect("out");
    assert_eq!(stage(&w), Some(Stage::Active));
    w
}

fn stage(w: &World) -> Option<Stage> {
    w.state.quests.record(ESCORT).map(|r| r.stage)
}

#[test]
fn an_escort_brought_home_from_the_map_completes_its_quest() {
    let mut w = escorting();
    come_down(&mut w, square_of("holtwic"));
    assert_eq!(stage(&w), Some(Stage::Done));
}

#[test]
fn an_escort_walked_home_over_a_chunks_line_completes_its_quest() {
    let mut w = escorting();
    let home = square_of("holtwic");
    // Down in the square, only to find the way in; the walk starts outside it.
    let mut scout = campaign();
    come_down(&mut scout, home);
    let (from, step) = way_into(&scout, home);
    assert!(w.make_surface());
    w.travel(SURFACE, Some(from)).expect("beside the village");
    assert_eq!(stage(&w), Some(Stage::Active), "not home yet");
    run(&mut w, &format!("move:{step}*3 wait*3"));
    assert_eq!(w.place_at(w.player_pos()), "holtwic");
    assert_eq!(stage(&w), Some(Stage::Done));
    let girl = w.state.actors.named("aelfrun").expect("still about").pos;
    assert_eq!(w.place_at(girl), "holtwic", "she stays in the village");
}

/// The player put in the middle of chunk `c` of the surface they are on, its focus made or
/// loaded around it; no time passes.
fn go(w: &mut World, c: Chunk) {
    stand_at(w, middle(c));
    w.refocus();
}

fn middle(c: Chunk) -> Pos {
    let o = c.origin();
    Pos::new(o.x + CHUNK / 2, o.y + CHUNK / 2)
}

/// A chunk so far north of `c` that `c` is stored while the player is there.
fn beyond(c: Chunk) -> Chunk {
    Chunk::new(c.x, c.y - 2 * crate::light::RING)
}

/// Come down on open country beside the campaign's start, alone.
fn in_the_wild() -> (World, Chunk) {
    let mut w = campaign();
    let start = w.player_pos();
    let c = Chunk::new(start.x + 1, start.y + 3);
    come_down(&mut w, c);
    crate::test_support::alone(&mut w);
    (w, c)
}

#[test]
fn a_location_revealed_while_its_square_is_stored_is_there_on_coming_back() {
    let mut w = campaign();
    let content = w.content.clone();
    let (_, at, hidden) = (content.hidden_locations("ascmearc"))
        .find(|(_, _, h)| h.id == "wulfeshol")
        .expect("a hidden location of the map");
    let square = Chunk::new(at.x, at.y);
    come_down(&mut w, square);
    let way_in = hidden_at(&w, "wulfeshol");
    // Every square around it made, so that none is made as the player comes back.
    for _ in 0..25 {
        w.commit_queued(SURFACE);
    }
    go(&mut w, beyond(square));
    assert_eq!(w.state.current().residency(square), Residency::Stored);
    run(&mut w, "reveal:wulfeshol");
    go(&mut w, square);
    let link = w.state.current().stairs_at(way_in).expect("the way in");
    assert_eq!(link.to, hidden.to);
    assert_eq!(w.state.current().terrain.get(way_in), Some(&hidden.terrain));
}

/// The player come down beside Wulfeshol's way in, revealed, and the cell it is on.
fn at_wulfeshol() -> (World, Pos) {
    let mut w = campaign();
    let content = w.content.clone();
    let (_, at, _) = (content.hidden_locations("ascmearc"))
        .find(|(_, _, h)| h.id == "wulfeshol")
        .expect("a hidden location of the map");
    let square = Chunk::new(at.x, at.y);
    come_down(&mut w, square);
    let way_in = hidden_at(&w, "wulfeshol");
    run(&mut w, "reveal:wulfeshol");
    (w, way_in)
}

#[test]
fn the_ways_into_other_places_are_known_on_the_walk_as_on_the_map() {
    let (mut w, way_in) = at_wulfeshol();
    stand_and_look(&mut w, way_in);
    let known = w.perception().known_locations();
    assert!(known.iter().any(|(p, _)| *p == way_in), "{known:?}");
}

#[test]
fn a_travel_to_the_surface_with_nowhere_to_arrive_is_refused_whatever_stairs_are_made() {
    let (mut w, _) = at_wulfeshol();
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    w.travel(&map.id, Some(Pos::new(0, 0))).expect("up");
    assert!(w.state.levels[SURFACE].stairs().next().is_some());
    let refused = w.travel(SURFACE, None);
    assert!(
        matches!(refused, Err(WorldError::NoPlayerStart(_))),
        "{refused:?}"
    );
}

#[test]
fn the_dump_tells_the_ices_time_by_the_place() {
    let (mut w, _) = in_the_wild();
    run(&mut w, "skip:5h");
    let rows = dump::layer_rows(&w, Layer::Ice);
    let now = crate::ice::tick_floor(w.time());
    assert!(rows[0].ends_with(&format!("as of {now}")), "{}", rows[0]);
}

#[test]
fn quest_objects_lost_while_the_temple_is_stored_all_turn_up_there() {
    let mut w = campaign();
    let content = w.content.clone();
    let lost = (content.campaign("ascmearc"))
        .and_then(|c| c.lost_and_found.as_ref())
        .expect("a lost and found");
    let town = square_of(&lost.level);
    let step = (content.level(&lost.level).expect("the town").places.iter())
        .find(|(_, p)| p.name == lost.at)
        .map(|(&p, _)| p)
        .expect("the altar step");
    come_down(&mut w, town);
    let step = placed_cell(&w, &lost.level, step);
    let lose = |w: &mut World, id: &str| {
        let object = w.content.object_id(id).expect("an object");
        w.state.lost.push(Stack::one(object));
        super::forgotten::place_lost(&mut w.state, &content, &lost.level);
    };
    lose(&mut w, "sealed_letter");
    go(&mut w, beyond(town));
    assert_eq!(w.state.current().residency(town), Residency::Stored);
    lose(&mut w, "silver_chalice");
    go(&mut w, town);
    let there: Vec<&str> = (w.state.current().objects_at(step).iter())
        .map(|s| content.object(s.object).id.as_str())
        .collect();
    assert_eq!(there, ["silver_chalice", "sealed_letter"]);
    assert!(w.state.lost.is_empty());
}

#[test]
fn a_curse_on_the_whole_place_covers_its_square_alone() {
    let (mut w, here) = in_the_wild();
    let content = w.content.clone();
    let me = w.player_mut();
    me.take_talent(&content, "consecrate", None);
    me.take_talent(&content, "defile", None);
    me.edit(&content).mana_base = 500;
    me.mana = 500;
    let far = Chunk::new(here.x + 1, here.y);
    let cursed = |w: &World, c: Chunk| w.effects_at(SURFACE, middle(c)).level.is_some();
    // Each rite is held by the sign of the alignment.
    let lean = |w: &mut World, by| {
        w.player_mut().rare_mut().alignment = Some(crate::alignment::Score::new(by));
    };
    lean(&mut w, -1);
    run(&mut w, "use:defile use:defile");
    assert_eq!((cursed(&w, here), cursed(&w, far)), (true, false));
    // A consecration lifts it where it is: the room round the player, then the place.
    lean(&mut w, 1);
    run(&mut w, "use:consecrate use:consecrate");
    assert!(!cursed(&w, here));
}

#[test]
fn a_pit_opened_outdoors_is_entered_and_left_by_its_mouth_until_sealed() {
    let (mut w, here) = in_the_wild();
    let at = w.player_pos();
    let gate = w.content.creature_id("rift").expect("a gate");
    w.open_pit(w.state.player, at, gate);
    crate::test_support::alone(&mut w);
    let (&pit, _) = w.state.pits.first_key_value().expect("a Pit");
    let reach = w.content.tuning().pit.mouth_reach;
    let mouth = (at.y - reach..=at.y + reach)
        .flat_map(|y| (at.x - reach..=at.x + reach).map(move |x| Pos::new(x, y)))
        .find(|&p| w.state.current().stairs_at(p).is_some())
        .expect("the mouth leads on");
    stand_at(&mut w, mouth);
    run(&mut w, "descend");
    let floor = w.state.current_level.clone();
    assert_eq!(super::pit::pit_of(&w.content, &floor), Some((pit, 1)));
    crate::test_support::alone(&mut w);
    run(&mut w, "ascend");
    assert_eq!(
        (w.state.current_level.as_str(), w.player_pos()),
        (SURFACE, mouth)
    );
    assert!(w.state.pits.contains_key(&pit), "its mouth still stands");
    // Sealed while the mouth's square is stored, it closes once the player is back there.
    w.state.pits.get_mut(&pit).expect("the Pit").sealed = true;
    go(&mut w, beyond(here));
    let map = w
        .content
        .overworld_of("ascmearc")
        .expect("a map")
        .id
        .clone();
    w.travel(&map, Some(Pos::new(here.x, here.y))).expect("up");
    let arrived = [crate::action::Event::LevelChanged {
        from: SURFACE.into(),
        to: map,
    }];
    w.drop_orphan_pits(&arrived);
    assert!(
        w.state.pits.contains_key(&pit),
        "its mouth is not forgotten"
    );
    come_down(&mut w, here);
    assert!(w.state.current().stairs_at(mouth).is_none());
    assert_eq!(
        w.state.current().terrain.get(mouth),
        w.content.ids().rubble.as_ref()
    );
    assert!(w.state.pits.is_empty());
}

#[test]
fn a_death_in_a_town_is_put_down_to_the_town() {
    let mut w = campaign();
    come_down(&mut w, square_of("ceaptun"));
    w.die_of(crate::world::Cause::Starvation, w.state.time);
    let place = w.state.death.as_ref().expect("dead").place.clone();
    assert_eq!(crate::test_support::place_text(&w, &place), "Cēaptūn");
    assert_eq!(crate::test_support::level_name(&w), "Cēaptūn");
}

#[test]
fn a_place_where_teleports_fail_anchors_those_in_it_alone() {
    let (mut w, here) = in_the_wild();
    let me = w.state.player;
    let at = w.player_pos();
    w.state.current_mut().record_at_mut(at).no_teleport = true;
    assert!(w.anchored(me));
    let (mut w, _) = in_the_wild();
    let beside = middle(Chunk::new(here.x + 1, here.y));
    w.state.current_mut().record_at_mut(beside).no_teleport = true;
    w.level_anchor(me, &mut Vec::new());
    assert!(!w.anchored(me));
}

#[test]
fn a_feature_stands_on_the_floor_of_its_own_place() {
    let (mut w, _) = in_the_wild();
    let content = w.content.clone();
    let at = w.player_pos();
    let [stairs, floor] =
        ["stairs_down", "dirt_road"].map(|t| content.terrain_id(t).expect("terrain"));
    w.set_terrain(at, stairs);
    let level = w.state.current_mut();
    level.record_at_mut(at).floor = Some(floor);
    level.ground.remove(&at);
    assert_eq!(level.ground_at(&content, at), Some(floor));
}

#[test]
fn the_first_arrival_in_a_dangerous_place_pays_once_however_it_is_reached() {
    let mut w = campaign();
    let danger = |id: &str| CONTENT.floor_danger(id, 1);
    let world = CONTENT.world_of("ascmearc").expect("a surface");
    let (id, square) = (CONTENT.levels())
        .filter(|l| danger(&l.id) > 0)
        .find_map(|l| Some((l.id.clone(), world.chunk_of(&l.id)?)))
        .expect("a dangerous place");
    // Down in the square, only to find the way in; the walk starts outside it.
    let mut scout = campaign();
    come_down(&mut scout, square);
    let (from, step) = way_into(&scout, square);
    let map = w.state.current_level.clone();
    assert!(w.make_surface());
    w.travel(SURFACE, Some(from)).expect("beside the place");
    assert_eq!((w.player_xp(), w.state.progress.peak_danger), (0, 0));

    run(&mut w, &format!("move:{step}"));
    assert_eq!(w.place_at(w.player_pos()), id);
    let gain = CONTENT.experience().arrival_xp(danger(&id));
    let line = format!("You gain {gain} experience for finding your way here.");
    let paid = |w: &World| texts(w).iter().filter(|t| **t == line).count();
    assert_eq!(paid(&w), 1, "{:?}", texts(&w));
    assert_eq!(w.state.progress.peak_danger, danger(&id));

    // Over the line again, and by the map in a run saved and loaded.
    run(&mut w, &format!("move:{} move:{step}", step.opposite()));
    let mut w = crate::save::decode(&crate::save::encode(&w), CONTENT.clone()).expect("loads");
    w.travel(&map, Some(Pos::new(0, 0))).expect("up");
    come_down(&mut w, square);
    assert_eq!(w.place_at(w.player_pos()), id);
    assert_eq!(paid(&w), 1, "{:?}", texts(&w));
}

/// An escort waiting in a town, made while its square is out of focus: it is put on its place as
/// the square comes into focus, not at the focus's edge.
#[test]
fn an_escort_waiting_in_a_square_out_of_focus_stands_on_its_place_as_it_comes_near() {
    let place = "the altar step";
    let waits = format!("level = \"ceaptun\", at = \"{place}\"");
    let mut w = (scene("").without_hunger().without_encounters())
        .rewrite("quests", |t| {
            t.replace("level = \"aelfham:3\", at = \"the moss bed\"", &waits)
        })
        .world_of("ascmearc");
    run(&mut w, &format!("quest_given:{ESCORT}"));
    let town = square_of("ceaptun");
    come_down(&mut w, Chunk::new(town.x, town.y - 2));
    for _ in 0..25 {
        w.commit_queued(SURFACE);
    }
    assert_ne!(w.state.current().residency(town), Residency::Unmade);
    assert!(w.state.actors.named("aelfrun").is_none(), "not made yet");
    go(&mut w, town);
    let level = w.content.level("ceaptun").expect("the town");
    let (&at, _) = (level.places.iter().find(|(_, p)| p.name == place)).expect("the place");
    let her = w.state.actors.named("aelfrun").expect("she waits");
    assert_eq!(her.pos, placed_cell(&w, "ceaptun", at));
}

/// A floor stamped in its chunk of `world:4` is found there, and one not made yet is not.
#[test]
fn a_floor_stamped_under_the_map_is_found_at_its_depth() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let floor = *world.place("fyrdelf:2").expect("placed");
    let mut below = chunked_world_of(&[(floor.chunk(), "fyrdelf:2")]);
    below.record_at_mut(Pos::new(0, 0)).id = "world:4".into();
    let mut w = campaign();
    w.state.insert_level(below);
    let at = |id| super::surface::level_at(&w.state, &w.content, id);
    assert_eq!(at("fyrdelf:2"), Some(("world:4".to_owned(), floor)));
    assert_eq!(at("fyrdelf:3"), None);
}
