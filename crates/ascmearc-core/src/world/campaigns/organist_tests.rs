//! The Gæsthūs's organist plays the tavern's set (#2457; `perception/played.rs`): the player
//! hears it by the noise rules, from the organ, as perception says; never far off or through
//! the walls of another house; louder through an open door than a shut one; and not at all
//! once he is dead, off his post or his level, out of his routine, or unable to act.

use crate::world::*;

/// The organ in the inn's north-west corner, and the organist on the stool beside it.
const ORGAN: Pos = Pos::new(39, 23);
const ORGANIST: Pos = Pos::new(40, 23);
/// Inside the inn, across from the organ, in its light.
const INSIDE: Pos = Pos::new(48, 27);
/// Two steps out of the inn's door, on the lane.
const OUTSIDE: Pos = Pos::new(45, 20);
/// The inn's door.
const DOOR: Pos = Pos::new(45, 22);
/// The far side of the square.
const FAR: Pos = Pos::new(10, 5);

fn town() -> World {
    World::new(crate::test_support::builtin(), "ceaptun", None).expect("a run in Cēaptūn")
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn organist(world: &World) -> ActorId {
    (world.state.actor_at("ceaptun", ORGANIST))
        .expect("the organist at his stool")
        .id
}

fn played(world: &World) -> Vec<crate::perception::Played> {
    world.perception().played().to_vec()
}

fn tavern_set(world: &World) -> usize {
    (world.content().music().all().iter())
        .position(|p| p.id == "tavern_set")
        .expect("the set is a piece")
}

#[test]
fn the_town_is_laid_out_as_the_tests_say() {
    let world = town();
    let content = world.content();
    let level = world.state.current();
    let organ = content.terrain_id("portative_organ").expect("an organ");
    assert_eq!(level.terrain.get(ORGAN), Some(&organ));
    let organist = content.creature_id("organist").expect("an organist");
    assert_eq!(
        world.state.actors[&self::organist(&world)].creature,
        organist
    );
    let shut = content.terrain_id("door_closed").expect("a door");
    assert_eq!(level.terrain.get(DOOR), Some(&shut));
}

#[test]
fn the_player_hears_the_organ_from_the_organ_in_the_inn() {
    let mut world = town();
    put_player(&mut world, INSIDE);
    let played = played(&world);
    assert_eq!(played.len(), 1, "{played:?}");
    let heard = played[0];
    assert_eq!(heard.piece, tavern_set(&world));
    assert_eq!(heard.at, ORGAN);
    assert!(heard.seen);
}

#[test]
fn every_open_cell_of_the_inn_hears_it() {
    let mut world = town();
    for y in 23..=28 {
        for x in 39..=51 {
            let p = Pos::new(x, y);
            let open = (world.state.current().terrain.get(p))
                .is_some_and(|t| world.content().terrain(*t).walkable);
            if !open || world.state.actor_at("ceaptun", p).is_some() {
                continue;
            }
            put_player(&mut world, p);
            assert_eq!(played(&world).len(), 1, "{p}");
        }
    }
}

#[test]
fn far_off_nothing_is_heard() {
    let mut world = town();
    put_player(&mut world, FAR);
    assert_eq!(played(&world), []);
}

#[test]
fn outside_it_is_heard_unseen_as_the_noise_rules_carry_it() {
    let mut world = town();
    put_player(&mut world, OUTSIDE);
    let heard = played(&world);
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(!heard[0].seen);
    assert_eq!(heard[0].at, ORGAN);
    // The organ's loudness, carried to the player, at the stage a steady sound is heard.
    let content = world.content();
    let performer = &content.music().performers()[0];
    let field =
        crate::noise::propagate(world.state.current(), content, ORGAN, performer.loudness, 1);
    let volume = crate::noise::steady(
        content,
        world.state.player(),
        performer.loudness,
        field.at(OUTSIDE),
    );
    assert_eq!(Some(heard[0].volume), volume);
}

#[test]
fn a_shut_door_muffles_it() {
    // The wall torches set in the wall either side of the inn's door block sound as it does
    // (#2480, #2492): the door is the only way out of the inn.
    let mut world = town();
    put_player(&mut world, OUTSIDE);
    let shut = played(&world);
    let loudness = |world: &World| {
        let content = world.content();
        let performer = &content.music().performers()[0];
        crate::noise::propagate(world.state.current(), content, ORGAN, performer.loudness, 1)
            .at(OUTSIDE)
    };
    let muffled = loudness(&world);
    let open = world
        .content()
        .terrain_id("door_open")
        .expect("an open door");
    let content = world.content().clone();
    world.state.current_mut().put_terrain(&content, DOOR, open);
    world.perceive(&mut Vec::new());
    let opened = played(&world);
    assert_eq!((shut.len(), opened.len()), (1, 1), "{shut:?} {opened:?}");
    assert!(loudness(&world) > muffled, "the door muffles it");
    assert!(opened[0].volume >= shut[0].volume, "{opened:?} {shut:?}");
}

#[test]
fn the_torches_by_the_door_shine_both_ways_but_carry_no_sound() {
    let world = town();
    let content = world.content();
    let level = world.state.current();
    let sconce = content.terrain_id("wall_sconce").expect("a wall torch");
    let id = content.terrain(sconce).light.expect("a torch sheds light");
    let opaque = |p: Pos| (level.terrain.get(p)).is_none_or(|t| !content.terrain(*t).transparent);
    for x in [44, 46] {
        let torch = Pos::new(x, 22);
        assert_eq!(level.terrain.get(torch), Some(&sconce));
        // Light: its own light reaches the lane outside and the inn inside.
        let mask = crate::light::Mask::compute(torch, id, content.light(id), opaque);
        assert!(mask.at(Pos::new(x, 21)).is_some(), "the lane by {torch}");
        assert!(mask.at(Pos::new(x, 23)).is_some(), "the inn by {torch}");
        // Sound: a noise just inside, beside the torch, reaches the lane only round by the shut
        // door, not straight through the torch.
        let field = crate::noise::propagate(level, content, Pos::new(x, 23), 100, 1);
        let through = 100 - 2 * crate::noise::STEP_LOSS;
        assert!(field.at(Pos::new(x, 21)) < through, "{torch}");
    }
}

#[test]
fn the_organ_stops_when_the_organist_dies() {
    let mut world = town();
    put_player(&mut world, INSIDE);
    assert_eq!(played(&world).len(), 1);
    let id = organist(&world);
    world.state.actors.remove(&id);
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world), []);
}

#[test]
fn the_organ_stops_when_the_organist_leaves_his_post_or_his_routine() {
    let mut world = town();
    put_player(&mut world, INSIDE);
    let id = organist(&world);
    // Off his stool, away from the organ.
    world.state.actors.get_mut(&id).expect("organist").pos = Pos::new(44, 25);
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world), []);
    // Back on it, he plays again.
    world.state.actors.get_mut(&id).expect("organist").pos = ORGANIST;
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world).len(), 1);
    // Gone to look for a noise: out of his routine, he does not play.
    world
        .state
        .actors
        .get_mut(&id)
        .expect("organist")
        .mind
        .noise = Some(INSIDE);
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world), []);
}

#[test]
fn the_organ_stops_while_the_organist_cannot_act() {
    // Asleep, flat-footed (Stunned), or held where he stands (Held, Webbed,
    // Pinned): he cannot play (#2489). Free of it, he plays again.
    let mut world = town();
    put_player(&mut world, INSIDE);
    let id = organist(&world);
    let content = world.content().clone();
    for name in ["asleep", "stunned", "held", "webbed", "pinned"] {
        let status = content.status_id(name).expect("a status");
        let actor = world.state.actors.get_mut(&id).expect("organist");
        actor
            .edit(&content)
            .effects
            .add(status, content.status(status), 1, None);
        world.perceive(&mut Vec::new());
        assert_eq!(played(&world), [], "{name}");
        let actor = world.state.actors.get_mut(&id).expect("organist");
        assert!(actor.edit(&content).effects.remove(status), "{name}");
        world.perceive(&mut Vec::new());
        assert_eq!(played(&world).len(), 1, "free of {name}");
    }
    // A status that leaves him able to act (Frightened only shakes his hands) keeps him playing.
    let frightened = content.status_id("frightened").expect("a status");
    let actor = world.state.actors.get_mut(&id).expect("organist");
    actor
        .edit(&content)
        .effects
        .add(frightened, content.status(frightened), 1, None);
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world).len(), 1);
}

#[test]
fn an_organist_on_another_level_plays_nothing_here() {
    // Only the player's level's actors are walked: one moved off it (his cell and the organ
    // beside it unchanged) is not heard.
    let mut world = town();
    put_player(&mut world, INSIDE);
    let id = organist(&world);
    world.state.actors.set_level(id, "elsewhere");
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world), []);
    world.state.actors.set_level(id, "ceaptun");
    world.perceive(&mut Vec::new());
    assert_eq!(played(&world).len(), 1);
}

#[test]
fn the_organ_is_no_news_and_changes_nothing() {
    // A turn heard beside the organ says nothing of it, and the world plays out the same as
    // with no performer at all.
    let mut files = crate::content::ContentFiles::builtin();
    let cues = include_str!("../../../../../assets/music/cues.toml");
    // The places' cues: everything before the performer's (its comment lines are comments).
    let cut = cues
        .split("[[cue]]\nperformer")
        .next()
        .expect("the places' cues");
    files.insert("music/cues.toml", cut);
    let quiet = std::sync::Arc::new(crate::content::Content::load(&files).expect("loads"));
    assert!(quiet.music().performers().is_empty());
    let mut a = town();
    let mut b = World::new(quiet, "ceaptun", None).expect("a run in Cēaptūn");
    put_player(&mut a, INSIDE);
    put_player(&mut b, INSIDE);
    assert_eq!(played(&b), []);
    let actions = crate::action::parse_actions("wait*5 move:W wait").expect("actions parse");
    for action in &actions {
        assert_eq!(a.apply(action), b.apply(action), "{action}");
        assert_eq!(a.state_hash(), b.state_hash(), "{action}");
    }
    assert_eq!(played(&a).len(), 1);
}
