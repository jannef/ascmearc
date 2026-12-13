//! Target dummies (#1199; `dummy.rs`): the Gilde's yard in Cēaptūn. A dummy never acts or
//! dies and earns no experience; blows at it train weapon skills and styles slowly below value
//! 20, shots below 40, and nothing else, and a blow past that is told so; missiles at it drop
//! beside it or are destroyed.

use super::fight::Harm;
use crate::action::AttackKind;
use crate::content::WeaponSkillId;
use crate::object::Stack;
use crate::test_support::{CONTENT, Rolled, WHOLE_WORTH, rig, rig_blow, run as act};
use crate::world::*;

/// The dummy at the west end of the shooting lane, and one of the three below it.
const LANE: Pos = Pos::new(73, 17);
const POST: Pos = Pos::new(77, 19);

fn town() -> World {
    World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn")
}

/// [`town`] on [`WHOLE_WORTH`] (#3358): a test that counts the marks.
fn whole_town() -> World {
    World::new(WHOLE_WORTH.clone(), "ceaptun", None).expect("a run in Cēaptūn")
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn dummy_at(world: &World, at: Pos) -> ActorId {
    let id = (world.state.actor_at("ceaptun", at)).expect("a dummy").id;
    assert!(world.dummy(id).is_some(), "a training dummy at {at:?}");
    id
}

fn skill(world: &World, id: &str) -> WeaponSkillId {
    world.content().weapon_skills().id(id).expect(id)
}

fn value(world: &World, id: &str) -> u16 {
    world.state.player().weapon_skills.value(skill(world, id))
}

/// Gives the player skill `id` at `value`, no marks.
fn nearly(world: &mut World, id: &str, value: u8) {
    let s = skill(world, id);
    let me = world.player_mut();
    me.weapon_skills
        .set(s, crate::skills::Trained { value, marks: 0 });
}

/// The player's marks in skill `id`.
fn marks(world: &World, id: &str) -> u8 {
    world
        .state
        .player()
        .weapon_skills
        .get(skill(world, id))
        .marks
}

/// A short bow ready, with `arrows` arrows, and nothing else carried.
fn archer(world: &mut World, arrows: u32) {
    let content = world.content.clone();
    let bow = world.content().object_id("short_bow").expect("bow");
    let arrow = world.content().object_id("arrow").expect("arrow");
    let me = world.player_mut();
    me.edit(&content)
        .inventory
        .set_stacks(vec![Stack::one(bow), Stack::new(arrow, arrows)], &content);
    act(world, "equip:missile_weapon:a equip:missiles:b");
}

fn arrows_around(world: &World, at: Pos) -> (u32, u32) {
    let arrow = world.content().object_id("arrow").expect("arrow");
    let level = world.state.current();
    let mut on = 0;
    let mut beside = 0;
    for y in at.y - 2..=at.y + 2 {
        for x in at.x - 2..=at.x + 2 {
            let p = Pos::new(x, y);
            let n: u32 = (level.objects_at(p).iter())
                .filter(|s| s.object == arrow)
                .map(|s| s.count)
                .sum();
            match p.chebyshev(at) {
                0 => on += n,
                1 => beside += n,
                _ => assert_eq!(n, 0, "no arrow two cells away"),
            }
        }
    }
    (on, beside)
}

/// The player north of the post, their next blow at it rigged to `rolled`; the post.
fn at_the_post(w: &mut World, rolled: Rolled) -> ActorId {
    let post = dummy_at(w, POST);
    put_player(w, POST.step(Dir::N));
    let player = w.state.player;
    rig_blow(w, (player, post), rolled);
    post
}

#[test]
fn a_blow_that_hits_a_dummy_hurts_and_moves_nothing_and_is_told() {
    let mut w = town();
    let post = at_the_post(&mut w, Rolled::Hit);
    let hp = w.state.actors[&post].hp;
    act(&mut w, "move:S");
    let dummy = &w.state.actors[&post];
    assert_eq!((dummy.pos, dummy.hp), (POST, hp), "unmoved and unhurt");
    assert_eq!(w.player_pos(), POST.step(Dir::N), "it never makes way");
    let said: Vec<String> = w.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        said.iter().any(|m| m.contains("training dummy")),
        "{said:?}"
    );
}

#[test]
fn a_dummy_never_acts() {
    let mut w = town();
    let post = dummy_at(&w, POST);
    put_player(&mut w, POST.step(Dir::N));
    let hp = w.state.player().hp;
    act(&mut w, "wait*5");
    assert_eq!(w.state.actors[&post].pos, POST);
    assert_eq!(w.state.player().hp, hp, "no blow of its own");
}

#[test]
fn a_dummy_never_dies_and_pays_no_experience() {
    let mut w = town();
    let post = dummy_at(&w, POST);
    let before = w.player_xp();
    // Not even a deadly harm kills it.
    let player = w.state.player;
    assert!(!w.hurt(post, 10_000, Harm::Actor(player), &mut Vec::new()));
    w.dies(post, Some(player), None, w.state.time, &mut Vec::new());
    assert!(w.state.actors.contains_key(&post), "still there");
    assert_eq!(w.player_xp(), before);
}

#[test]
fn a_hit_at_a_dummy_pays_no_experience() {
    let mut w = town();
    at_the_post(&mut w, Rolled::Hit);
    let before = w.player_xp();
    act(&mut w, "move:S");
    assert_eq!(w.player_xp(), before);
}

#[test]
fn a_blow_at_a_dummy_below_value_20_teaches_skill_and_style() {
    let mut w = whole_town();
    at_the_post(&mut w, Rolled::Hit);
    // Bare-handed in the stone stance: unarmed fighting and the Stone style at 19.
    let stone = w
        .content()
        .stances()
        .find("stone")
        .expect("the stone stance");
    w.player_mut().stance = stone;
    nearly(&mut w, "unarmed", 19);
    nearly(&mut w, "stone_style", 19);
    act(&mut w, "move:S");
    assert!(marks(&w, "unarmed") > 0 && marks(&w, "stone_style") > 0);
    assert_eq!((value(&w, "unarmed"), value(&w, "stone_style")), (19, 19));
    let log = w.messages();
    assert!(!(log.iter()).any(|m| m.text.contains(super::dummy::LEARNED_ALL)));
}

#[test]
fn a_blow_at_a_dummy_from_value_20_says_it_teaches_nothing_more() {
    let mut w = town();
    at_the_post(&mut w, Rolled::Hit);
    nearly(&mut w, "unarmed", 20);
    act(&mut w, "move:S");
    let log = w.messages();
    let learned = (log.iter()).filter(|m| m.text.contains(super::dummy::LEARNED_ALL));
    assert_eq!(learned.count(), 1);
}

/// Said once, not on every blow, while the skill stays at the dummy's cap.
#[test]
fn a_dummy_says_it_teaches_nothing_more_once_per_skill() {
    let mut w = town();
    at_the_post(&mut w, Rolled::Hit);
    nearly(&mut w, "unarmed", 20);
    act(&mut w, "move:S move:S move:S");
    let log = w.messages();
    let learned = (log.iter()).filter(|m| m.text.contains(super::dummy::LEARNED_ALL));
    assert_eq!(learned.count(), 1);
}

#[test]
fn a_blow_at_a_dummy_from_value_20_teaches_nothing() {
    let mut w = town();
    at_the_post(&mut w, Rolled::Hit);
    nearly(&mut w, "unarmed", 20);
    let unarmed = skill(&w, "unarmed");
    let at_two = w.state.player().weapon_skills.get(unarmed);
    act(&mut w, "move:S");
    assert_eq!(w.state.player().weapon_skills.get(unarmed), at_two);
}

#[test]
fn a_blow_at_a_dummy_trains_no_stat() {
    let mut w = town();
    at_the_post(&mut w, Rolled::Hit);
    nearly(&mut w, "unarmed", 10);
    let marks = w.state.player().rare().stat_marks;
    act(&mut w, "move:S");
    assert_eq!(w.state.player().rare().stat_marks, marks, "no stat trains");
}

#[test]
fn a_dummy_teaches_fewer_marks_than_a_level_one_foe() {
    let mut w = whole_town();
    let post = dummy_at(&w, POST);
    let unarmed = skill(&w, "unarmed");
    let mut foe = whole_town();
    foe.practise(unarmed, true, 1);
    let full = foe.state.player().weapon_skills.get(unarmed).marks;
    w.practise_on(post, (AttackKind::Melee, unarmed), true, 1);
    let got = w.state.player().weapon_skills.get(unarmed).marks;
    assert!(0 < got && got < full, "{got} of {full}");
    // Without talents, its percent of the plain marks, rounded.
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let percent = w.dummy(post).expect("a dummy").percent;
    assert_eq!((rules.earned(true, 1, 0) * percent + 50) / 100, 2);
}

/// An archer with `arrows` arrows four cells east of the lane's dummy, bows at `bows`; the
/// dummy.
fn on_the_lane(w: &mut World, arrows: u32, bows: u8) -> ActorId {
    let dummy = dummy_at(w, LANE);
    archer(w, arrows);
    put_player(w, LANE.step(Dir::E).step(Dir::E).step(Dir::E).step(Dir::E));
    nearly(w, "bows", bows);
    dummy
}

fn shoot(w: &mut World) {
    act(w, &format!("fire:{},{}", LANE.x, LANE.y));
}

#[test]
fn a_shot_at_a_dummy_below_value_40_teaches_bows() {
    let mut w = whole_town();
    let dummy = on_the_lane(&mut w, 10, 39);
    let player = w.state.player;
    rig_blow(&mut w, (player, dummy), Rolled::Hit);
    shoot(&mut w);
    assert!(marks(&w, "bows") > 0);
}

#[test]
fn a_shot_at_a_dummy_from_value_40_teaches_nothing() {
    let mut w = town();
    let dummy = on_the_lane(&mut w, 10, 40);
    let player = w.state.player;
    rig_blow(&mut w, (player, dummy), Rolled::Hit);
    let bows = skill(&w, "bows");
    let at_four = w.state.player().weapon_skills.get(bows);
    shoot(&mut w);
    assert_eq!(w.state.player().weapon_skills.get(bows), at_four, "no more");
}

/// Rigs the dummy's catch of the next missile: broken by its chance, or not.
fn rig_catch(w: &mut World, dummy: ActorId, breaks: bool) {
    let chance = w.dummy(dummy).expect("a dummy").breaks;
    let label = format!("dummy/catch/{}", w.state.actors.key(dummy));
    rig(w, &label, |rng| rng.chance(chance) == breaks);
}

fn quiver(w: &World) -> u32 {
    let arrow = w.content().object_id("arrow").expect("arrow");
    (w.state.player().inventory.iter())
        .find(|s| s.object == arrow)
        .map_or(0, |s| s.count)
}

#[test]
fn an_arrow_a_dummy_does_not_break_drops_beside_it() {
    let mut w = town();
    let dummy = on_the_lane(&mut w, 10, 30);
    rig_catch(&mut w, dummy, false);
    shoot(&mut w);
    assert_eq!(quiver(&w), 9);
    assert_eq!(
        arrows_around(&w, LANE),
        (0, 1),
        "beside it, none on its cell"
    );
}

#[test]
fn an_arrow_a_dummy_breaks_is_gone() {
    let mut w = town();
    let dummy = on_the_lane(&mut w, 10, 30);
    rig_catch(&mut w, dummy, true);
    shoot(&mut w);
    assert_eq!(quiver(&w), 9);
    assert_eq!(arrows_around(&w, LANE), (0, 0));
}

#[test]
fn a_dummy_teaches_blows_nothing_past_value_20() {
    let mut w = whole_town();
    let post = dummy_at(&w, POST);
    put_player(&mut w, POST.step(Dir::N));
    nearly(&mut w, "unarmed", 20);
    let unarmed = skill(&w, "unarmed");
    let before = w.state.player().weapon_skills.get(unarmed);
    w.practise_on(post, (AttackKind::Melee, unarmed), true, 1);
    w.practise_on(post, (AttackKind::Thrown, unarmed), true, 1);
    assert_eq!(w.state.player().weapon_skills.get(unarmed), before);
    // Shots go on to 40.
    w.practise_on(post, (AttackKind::Ranged, unarmed), true, 1);
    assert!(w.state.player().weapon_skills.get(unarmed).marks > before.marks);
}
