//! Freshness (#1031): Appraise and Survival, summed, let the player tell how
//! fresh a corpse or food is, in words, when a check passes; one who fails or is untrained is
//! told nothing; eating food told trains Appraise.

use crate::character::CharacterSpec;
use crate::content::ContentFiles;
use crate::rot;
use crate::time::GameTime;
use crate::world::*;

fn content(eager: bool) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    if eager {
        files.replace_in_table(
            "skills",
            "{ on = \"judged\", chance = 10 }",
            "{ on = \"judged\", chance = 100 }",
        );
    }
    Arc::new(Content::load(&files).expect("test content is valid"))
}

/// A warrior in the showcase, a year and more into the calendar so old food can be made.
fn world(eager: bool) -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(content(eager), "showcase", Some(7), Some(&spec)).expect("world");
    w.state.time = GameTime::from_seconds(400 * 24 * 3600);
    w
}

fn skill(w: &World, name: &str) -> crate::skills::SkillId {
    w.content().skill_id(name).expect("skill")
}

/// Bread made at many different moments before now, so each draws its own chance.
fn breads(w: &World, count: u64) -> Vec<Stack> {
    let bread = w.content().object_id("bread").expect("bread");
    (0..count)
        .map(|i| {
            let mut s = Stack::new(bread, 1);
            let ago = 3600 * (i + 1) + 17 * i;
            s.set_died(Some(GameTime::from_seconds(w.time().seconds() - ago)));
            s
        })
        .collect()
}

/// What the player is told about each of `stacks`.
fn told(w: &World, stacks: &[Stack]) -> Vec<Option<&'static str>> {
    let view = w.perception();
    (stacks.iter())
        .map(|s| view.judge(s).map(rot::Stage::id))
        .collect()
}

#[test]
fn the_untrained_are_told_nothing() {
    let w = world(false);
    assert!(told(&w, &breads(&w, 40)).iter().all(Option::is_none));
}

/// Bread made `ago` seconds before now.
fn bread_made(w: &World, ago: u64) -> Stack {
    let mut s = Stack::new(w.content().object_id("bread").expect("bread"), 1);
    s.set_died(Some(GameTime::from_seconds(w.time().seconds() - ago)));
    s
}

/// What the warrior trained in Appraise at 40 is told of bread made `ago` seconds back, its
/// freshness draw (the stream `freshness/<object id>/<made>/<hour>` of the run seed) rigged to fall
/// just under the chance (`under`) or on it.
fn judged_rigged(ago: u64, under: bool) -> Option<rot::Stage> {
    let mut w = world(false);
    let appraise = skill(&w, "appraise");
    w.edit_player().skills.add(appraise, 40);
    let food = bread_made(&w, ago);
    let content = w.content().clone();
    let now = w.time();
    let stage = rot::stage(&content, &food, now).expect("food");
    let rules = content.hunger().expect("hunger").freshness;
    let ease = if stage.is_rotten() {
        rules.rotten_ease
    } else {
        0
    };
    let me = w.state.player();
    let chance = (me.skill_effect(&content, crate::skills::Effect::Freshness) + ease)
        .clamp(0, rules.most) as u32;
    assert!(chance > 0, "the premise: a chance to tell");
    let label = format!(
        "freshness/{}/{}/{}",
        content.object(food.object).id,
        food.died().expect("made").seconds(),
        now.seconds() / crate::time::HOUR
    );
    let seed = crate::test_support::rig_seed(&label, |r| r.below(100) == chance - u32::from(under));
    super::freshness::judged(&content, me, seed, &food, now)
}

/// A day in seconds: bread keeps five and lasts ten.
const DAY: u64 = 24 * 3600;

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

/// The same hour, the same answer: the screens look again at every frame.
#[test]
fn food_looked_at_again_within_the_hour_is_told_the_same() {
    let mut w = world(false);
    let appraise = skill(&w, "appraise");
    w.edit_player().skills.add(appraise, 1);
    let food = breads(&w, 120);
    assert_eq!(told(&w, &food), told(&w, &food));
}

#[test]
fn survival_and_appraise_add_up() {
    let mut w = world(false);
    let (appraise, survival) = (skill(&w, "appraise"), skill(&w, "survival"));
    let food = breads(&w, 120);
    w.edit_player().skills.add(survival, 1);
    let one = told(&w, &food);
    w.edit_player().skills.add(appraise, 1);
    let both = told(&w, &food);
    for (a, b) in one.iter().zip(&both) {
        assert!(a.is_none() || a == b, "what one tells, both tell");
    }
    let count = |v: &[Option<&str>]| v.iter().flatten().count();
    assert!(
        count(&both) > count(&one),
        "{} vs {}",
        count(&both),
        count(&one)
    );
}

#[test]
fn no_food_no_word() {
    let mut w = world(false);
    let appraise = skill(&w, "appraise");
    w.edit_player().skills.add(appraise, 200);
    let dagger = Stack::new(w.content().object_id("dagger").expect("dagger"), 1);
    assert_eq!(w.perception().judge(&dagger), None);
}

#[test]
fn eating_food_whose_freshness_was_told_trains_appraise() {
    let mut w = world(true);
    let appraise = skill(&w, "appraise");
    w.edit_player().skills.add(appraise, 100);
    let marks = |w: &World| {
        let player = w.state.player();
        player.skills.get(appraise).expect("trained").marks
    };
    let food = breads(&w, 60);
    let words = told(&w, &food);
    let judged = food[words.iter().position(Option::is_some).expect("told")].clone();
    let missed = food[words.iter().position(Option::is_none).expect("missed")].clone();
    let before = marks(&w);
    let now = w.state.time;
    w.train_judged(&missed, now);
    assert_eq!(marks(&w), before, "nothing told, nothing learnt");
    w.train_judged(&judged, now);
    assert!(marks(&w) > before);
}

/// An object type that loads before bread shifts bread's load-order index, never what a trained
/// eye is told of it (#3185): the draw is named by the food's id.
#[test]
fn a_new_object_type_does_not_re_decide_what_is_told() {
    let mut w = world(false);
    let appraise = skill(&w, "appraise");
    w.edit_player().skills.add(appraise, 40);
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/objects/aaa_nail.toml",
        "[[object]]\nid = \"aaa_nail\"\nname = \"nail\"\nglyph = \"(\"\nfg = \"#ffffff\"\n\
         class = \"tools\"\nmaterials = [\"iron\"]\nweight = 5\nvalue = 1\n",
    );
    let more = Content::load(&files).expect("test content is valid");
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
