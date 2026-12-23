//! Freshness: Appraise and Survival, summed, let the player tell how
//! fresh a corpse or food is, in words, when a check passes; one who fails or is untrained is
//! told nothing; eating food told trains Appraise.

use crate::rot;
use crate::skills::Effect;
use crate::test_support::{object, rig_seed, scene, skill_marks, trained};
use crate::time::GameTime;
use crate::world::*;

/// A day in seconds: bread keeps five and lasts ten.
const DAY: u64 = 24 * 3600;

/// A warrior trained in `skills` alone, a year and more into the calendar so old food can be made,
/// and at the start of an hour; food judged is sure to train.
fn world(skills: &[(&str, u8)]) -> World {
    let room = scene("###\n#@#\n###").character("human,warrior").edit(
        "skills",
        "{ on = \"judged\", chance = 50 }",
        "{ on = \"judged\", chance = 100 }",
    );
    let mut w = room.world();
    w.state.time = GameTime::from_seconds(400 * DAY);
    w.edit_player().skills = Default::default();
    for &(skill, value) in skills {
        trained(&mut w, skill, Some(value));
    }
    w
}

/// Bread made `ago` seconds before now.
fn bread_made(w: &World, ago: u64) -> Stack {
    let mut s = Stack::new(w.content().object_id("bread").expect("bread"), 1);
    s.set_died(Some(GameTime::from_seconds(w.time().seconds() - ago)));
    s
}

/// The chance, in a hundred, that the player tells the freshness of `food` now.
fn chance(w: &World, food: &Stack) -> u32 {
    let content = w.content();
    let rules = content.hunger().freshness;
    let rotten = rot::stage(content, food, w.time())
        .expect("food")
        .is_rotten();
    let ease = if rotten { rules.rotten_ease } else { 0 };
    let skill = w.state.player().skill_effect(content, Effect::Freshness);
    (skill + ease).clamp(0, rules.most) as u32
}

/// What the player is told of `food` now, the hour's draw for it (the stream
/// `freshness/<object id>/<made>/<hour>` of the run seed) rigged to be `draw` of a hundred.
fn told_on(w: &mut World, food: &Stack, draw: u32) -> Option<rot::Stage> {
    let label = format!(
        "freshness/{}/{}/{}",
        w.content().object(food.object).id,
        food.died().expect("made").seconds(),
        w.time().seconds() / crate::time::HOUR
    );
    w.reseed(rig_seed(&label, |r| r.below(100) == draw));
    judged(w, food)
}

/// What the player is told of `food` now.
fn judged(w: &World, food: &Stack) -> Option<rot::Stage> {
    let me = w.state.player();
    super::freshness::judged(w.content(), me, w.state.seed, food, w.time())
}

#[test]
fn the_untrained_are_told_nothing() {
    let mut w = world(&[]);
    let food = bread_made(&w, 6 * DAY);
    assert_eq!(told_on(&mut w, &food, 0), None);
}

/// What the warrior trained in Appraise at 40 is told of bread made `ago` seconds back, their draw
/// just under the chance (`under`) or on it.
fn judged_rigged(ago: u64, under: bool) -> Option<rot::Stage> {
    let mut w = world(&[("appraise", 40)]);
    let food = bread_made(&w, ago);
    let chance = chance(&w, &food);
    assert!(chance > 0, "the premise: a chance to tell");
    told_on(&mut w, &food, chance - u32::from(under))
}

#[test]
fn a_trained_eye_is_told_fresh_food_is_fresh_when_its_draw_falls_under_the_chance() {
    assert_eq!(judged_rigged(3600, true), Some(rot::Stage::Fresh));
}

#[test]
fn a_trained_eye_is_told_old_food_is_old() {
    assert_eq!(judged_rigged(3 * DAY, true), Some(rot::Stage::Old));
}

#[test]
fn a_trained_eye_is_told_rotten_food_is_rotten() {
    assert_eq!(judged_rigged(6 * DAY, true), Some(rot::Stage::Rotten));
}

#[test]
fn food_rotted_away_is_told_as_rotten() {
    assert_eq!(judged_rigged(11 * DAY, true), Some(rot::Stage::Rotten));
}

#[test]
fn a_trained_eye_is_told_nothing_when_its_draw_falls_on_the_chance() {
    assert_eq!(judged_rigged(3600, false), None);
}

/// The same hour, the same answer: the screens look again at every frame. The next hour is a new
/// look, with a draw of its own.
#[test]
fn food_looked_at_again_within_the_hour_is_told_the_same() {
    let mut w = world(&[("appraise", 40)]);
    let food: Vec<Stack> = (1..=40).map(|i| bread_made(&w, 3600 * i)).collect();
    let told = |w: &World| -> Vec<bool> { food.iter().map(|f| judged(w, f).is_some()).collect() };
    let start = w.time();
    let first = told(&w);
    w.state.time = start + Duration::minutes(59);
    assert_eq!(told(&w), first);
    w.state.time = start + Duration::minutes(60);
    assert_ne!(told(&w), first);
}

/// The draw that tells one trained in either alone nothing tells one trained in both.
#[test]
fn survival_and_appraise_add_up() {
    let both = [("survival", 20), ("appraise", 20)];
    for alone in both {
        let mut w = world(&[alone]);
        let food = bread_made(&w, 3600);
        let draw = chance(&w, &food);
        assert_eq!(told_on(&mut w, &food, draw), None, "{alone:?}");
        let mut w = world(&both);
        let told = told_on(&mut w, &food, draw);
        assert_eq!(told, Some(rot::Stage::Fresh), "both, not {alone:?}");
    }
}

#[test]
fn no_food_no_word() {
    let w = world(&[("appraise", 200)]);
    let dagger = Stack::one(object(&w, "dagger"));
    assert_eq!(w.perception().judge(&dagger), None);
}

#[test]
fn eating_food_whose_freshness_was_told_trains_appraise() {
    let mut w = world(&[("appraise", 40)]);
    let food = bread_made(&w, 3600);
    let chance = chance(&w, &food);
    let now = w.time();
    for (draw, marked) in [(chance, false), (chance - 1, true)] {
        let told = told_on(&mut w, &food, draw).is_some();
        assert_eq!(told, marked, "the premise");
        let before = skill_marks(&w, "appraise");
        w.train_judged(&food, now);
        assert_eq!(skill_marks(&w, "appraise") > before, marked, "{draw}");
    }
}

/// An object type that loads before bread shifts bread's load-order index, never what a trained
/// eye is told of it: the draw is named by the food's id.
#[test]
fn a_new_object_type_does_not_re_decide_what_is_told() {
    let w = world(&[("appraise", 40)]);
    let more = scene("")
        .file(
            "data/objects/aaa_nail.toml",
            "[[object]]\nid = \"aaa_nail\"\nname = \"nail\"\nglyph = \"(\"\nfg = \"#ffffff\"\n\
         class = \"tools\"\nmaterials = [\"iron\"]\nweight = 5\nvalue = 1\n",
        )
        .load()
        .expect("test content is valid");
    let before = w.content().clone();
    assert_ne!(
        before.object_id("bread"),
        more.object_id("bread"),
        "the premise: bread loads at another index"
    );
    let now = w.time();
    let me = w.state.player();
    let tell = |content: &Content| -> Vec<Option<rot::Stage>> {
        let bread = content.object_id("bread").expect("bread");
        (0..40u64)
            .map(|i| {
                let mut food = Stack::new(bread, 1);
                food.set_died(Some(GameTime::from_seconds(now.seconds() - 3600 * (i + 1))));
                super::freshness::judged(content, me, w.state.seed, &food, now)
            })
            .collect()
    };
    assert_eq!(tell(&before), tell(&more));
}
