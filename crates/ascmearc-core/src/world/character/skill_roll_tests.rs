//! Skill rolls at level-up: every level gives everyone's base, the race's, and
//! Intelligence's rolls, refused around until spent; each throws the die the skill's marks set
//! on the ladder (one step up for a known-for skill, +1 for a class's or race's other skill),
//! spends half the marks, and draws from the levels stream only; replays and saves agree.

use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::Factor;
use crate::replay::Replay;
use crate::skills::Trained;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::draws;
use crate::test_support::plain_marks;
use crate::test_support::{CONTENT as BUILTIN, last, run};
use crate::world::*;

fn world(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

/// Every score of the player 10, but Intelligence `intelligence`.
fn set_intelligence(world: &mut World, intelligence: u8) {
    let mut scores = PerStat::splat(10);
    scores[Stat::Intelligence] = intelligence;
    world.player_mut().stats = Stats::new(scores, PerStat::splat(40));
}

/// Grants the XP that takes the player to `level`.
fn reach(world: &mut World, level: u8) {
    let spec = world.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(world.content(), spec);
    let need = world.content().experience().threshold_for(level, factor);
    let more = need - world.player_xp();
    run(world, &format!("xp:{more}"));
    assert_eq!(world.player_level(), level, "reached level {level}");
}

fn skill(world: &World, id: &str) -> crate::skills::SkillId {
    world.content().skill_id(id).expect("a skill")
}

fn trained(world: &World, id: &str) -> Option<Trained> {
    world.state.player().skills.get(skill(world, id))
}

/// Sets the player's skill `id` to `value` with `marks`, training it.
fn set(world: &mut World, id: &str, value: u16, marks: u32) {
    let id = skill(world, id);
    let skills = &mut world.player_mut().skills;
    let others: Vec<_> = skills.iter().filter(|&(s, _)| s != id).collect();
    *skills = (others.into_iter())
        .chain([(id, Trained { value, marks })])
        .collect();
}

/// What one roll on `id` (at `value` with `marks`) adds, over `tries` level-ups' first rolls,
/// as the lowest and highest seen.
fn gains(character: &str, id: &str, value: u16, marks: u32, tries: usize) -> (u16, u16) {
    let mut w = world(character);
    set_intelligence(&mut w, 10);
    let (mut low, mut high) = (u16::MAX, 0);
    for _ in 0..tries {
        let next = w.player_level() + 1;
        reach(&mut w, next);
        let mut probe = w.clone();
        set(&mut probe, id, value, marks);
        let before = trained(&probe, id).expect("trained").value;
        run(&mut probe, &format!("advance:{id}"));
        let gain = trained(&probe, id).expect("trained").value - before;
        (low, high) = (low.min(gain), high.max(gain));
        run(&mut w, "levelup:auto");
    }
    (low, high)
}

#[test]
fn a_level_gives_the_base_the_races_and_intelligences_rolls() {
    let rolls = |character: &str, intelligence: u8| {
        let mut w = world(character);
        set_intelligence(&mut w, intelligence);
        w.level_rolls()
    };
    // Everyone 2 (#2807: no class adds any), a human 1 more; Intelligence 14 one more, and one
    // more every 4 points.
    assert_eq!(rolls("human,male,warrior", 10), 3);
    assert_eq!(rolls("human,male,warrior", 13), 3);
    assert_eq!(rolls("human,male,warrior", 14), 4);
    assert_eq!(rolls("human,male,warrior", 18), 5);
    assert_eq!(rolls("elf,female,warrior", 10), 2);
    assert_eq!(rolls("halfling,female,thief", 10), 2);
    assert_eq!(rolls("dwarf,male,ranger", 10), 2);
    assert_eq!(rolls("human,other,bard", 10), 3, "no class's gift");
    // Trained in nothing, a level has nothing to roll on.
    let mut w = world("human,male,warrior");
    w.player_mut().skills = Default::default();
    assert_eq!(w.level_rolls(), 0);
    reach(&mut w, 2);
    assert_eq!(w.due(), None, "nothing due");
}

/// Every class gets the same base rolls a level (#2807): skills.toml's 2, before the race's
/// and Intelligence's.
#[test]
fn every_class_gets_two_base_rolls() {
    for class in BUILTIN.classes() {
        let mut w = world(&format!("human,male,{}", class.id));
        set_intelligence(&mut w, 10);
        let count = w.perception().roll_count();
        assert_eq!((count.base, count.race), (2, 1), "{}", class.id);
        assert_eq!(w.level_rolls(), 3, "{}", class.id);
    }
}

/// The roll the level-up screen shows for `id` at `value` with `marks` (#543).
fn shown(character: &str, id: &str, value: u16, marks: u32) -> SkillRoll {
    let mut w = world(character);
    set(&mut w, id, value, marks);
    let skill = skill(&w, id);
    w.perception().skill_roll(skill).expect("trained")
}

#[test]
fn the_screen_shows_the_dice_the_rule_rolls_and_where_the_rolls_come_from() {
    let dice = |c: &str, id: &str, value: u16, marks: u32| {
        let roll = shown(c, id, value, marks);
        (roll.dice().to_string(), roll.bonus, roll.divisor == 2)
    };
    let w = "human,male,warrior";
    assert_eq!(dice(w, "stealth", 10, 0), ("1d2".into(), None, false));
    assert_eq!(dice(w, "athletics", 10, 0), ("1d3".into(), None, false));
    let balance = dice(w, "balance", 10, 0);
    assert_eq!(balance, ("1d2+1".into(), Some(RollBonus::Class), false));
    let search = dice("dwarf,male,warrior", "search", 10, 0);
    assert_eq!(search, ("1d2+1".into(), Some(RollBonus::Race), false));
    let stealth = dice("halfling,female,thief", "stealth", 10, 0);
    assert_eq!(stealth, ("1d3+1".into(), Some(RollBonus::Race), false));
    assert_eq!(dice(w, "stealth", 10, 50), ("3d3".into(), None, false));
    let athletics = shown(w, "athletics", 10, 50);
    assert_eq!(
        (athletics.practice, athletics.known),
        ("3d3".parse().unwrap(), true)
    );
    assert_eq!(athletics.die.to_string(), "3d4");
    assert_eq!(dice(w, "stealth", 100, 800), ("4d5".into(), None, true));
    // What the rule rolls stays within the dice shown (halved past the soft cap).
    for (id, value, marks) in [("athletics", 10, 50), ("stealth", 100, 800)] {
        let roll = shown(w, id, value, marks);
        let (mut low, mut high) = (roll.dice().min(), roll.dice().max());
        if roll.divisor == 2 {
            (low, high) = ((low + 1) / 2, (high + 1) / 2);
        }
        let (got_low, got_high) = gains(w, id, value, marks, 12);
        assert!(
            i32::from(got_low) >= low && i32::from(got_high) <= high,
            "{id}: {got_low}..{got_high} outside {low}..{high}"
        );
    }
    // The count's parts add up to what a level gives.
    let mut w = world("human,male,warrior");
    set_intelligence(&mut w, 18);
    let count = w.perception().roll_count();
    let parts = (count.base, count.race, count.intelligence, count.talents);
    assert_eq!(parts, (2, 1, 2, 0));
    assert_eq!(count.total(), w.level_rolls());
}

#[test]
fn rolls_are_due_until_spent_on_trained_skills() {
    let mut w = world("human,male,warrior");
    set_intelligence(&mut w, 10);
    reach(&mut w, 2);
    assert_eq!(
        w.due(),
        Some(Due {
            level: 2,
            talents: 0,
            rolls: 3,
            bonus: 0,
            free: 0,
        })
    );
    let turn = w.turn();
    for refused in ["move:E", "wait", "rest:1h", "xp:10"] {
        run(&mut w, refused);
        assert!(
            last(&w).starts_with("You have skill rolls to spend."),
            "{refused}: {}",
            last(&w)
        );
        assert_eq!(w.turn(), turn, "{refused} took no turn");
    }
    run(&mut w, "advance:nope");
    assert_eq!(last(&w), "There is no skill `nope`.");
    run(&mut w, "advance:stealth");
    assert_eq!(last(&w), "You are not trained in stealth.");
    let before = trained(&w, "athletics").expect("a warrior's").value;
    run(&mut w, "advance:athletics");
    assert_eq!(last(&w), "Your athletics improves.");
    assert!(trained(&w, "athletics").expect("trained").value > before);
    assert_eq!(w.due().map(|d| d.rolls), Some(2));
    // Every roll may go into one skill.
    run(&mut w, "advance:athletics advance:athletics");
    assert_eq!(w.due(), None);
    run(&mut w, "advance:athletics");
    assert_eq!(last(&w), "You have no skill rolls to spend.");
    run(&mut w, "wait");
    assert_eq!(w.turn(), turn + 1, "free to act again");
    // A third level asks for rolls and a talent: the rolls are said first.
    reach_after_rolls(&mut w, 3);
    assert_eq!(w.due().map(|d| (d.rolls, d.talents)), Some((3, 1)));
    run(&mut w, "talent:healthy");
    assert_eq!(
        last(&w),
        "You learn Healthy.",
        "a talent may come before the rolls"
    );
    run(&mut w, "wait");
    assert!(last(&w).starts_with("You have skill rolls to spend."));
    run(&mut w, "levelup:auto");
    assert_eq!(w.due(), None, "auto spends the rolls");
}

/// `reach`, from a world with no choice due.
fn reach_after_rolls(world: &mut World, level: u8) {
    assert_eq!(world.due(), None);
    reach(world, level);
}

/// What a level-up roll on `id` (at `value` with `marks`) of a human warrior adds, the levels
/// stream rigged so its dice roll `at` (their least or most): the dice each skill rolls are
/// `the_screen_shows_the_dice_the_rule_rolls_and_where_the_rolls_come_from`'s.
fn gain_at(id: &str, value: u16, marks: u32, at: fn(&crate::dice::Dice) -> i32) -> u16 {
    let mut w = world("human,male,warrior");
    set_intelligence(&mut w, 10);
    reach(&mut w, 2);
    set(&mut w, id, value, marks);
    let dice = w
        .perception()
        .skill_roll(skill(&w, id))
        .expect("trained")
        .dice();
    let wanted = at(&dice);
    w.state.levels_rng = Some(crate::test_support::rigged_stream("levels", |r| {
        dice.roll(r) == wanted
    }));
    run(&mut w, &format!("advance:{id}"));
    trained(&w, id).expect("trained").value - value
}

fn most(dice: &crate::dice::Dice) -> i32 {
    dice.max()
}

fn least(dice: &crate::dice::Dice) -> i32 {
    dice.min()
}

#[test]
fn a_roll_adds_what_its_dice_roll() {
    // 50 marks on stealth: 3d3.
    assert_eq!(gain_at("stealth", 10, 50, most), 9);
    assert_eq!(gain_at("stealth", 10, 50, least), 3);
}

#[test]
fn past_the_soft_cap_a_roll_adds_half_rounded_up() {
    // 4d5 (4 to 20) is 2 to 10.
    assert_eq!(gain_at("stealth", 100, 800, most), 10);
    assert_eq!(gain_at("stealth", 100, 800, least), 2);
}

#[test]
fn far_past_the_soft_cap_a_roll_adds_one() {
    assert_eq!(gain_at("stealth", 150, 0, most), 1);
    assert_eq!(gain_at("stealth", 150, 0, least), 1);
}

#[test]
fn a_roll_spends_half_the_marks_and_draws_from_the_levels_stream_only() {
    let mut w = world("human,male,warrior");
    reach(&mut w, 2);
    set(&mut w, "athletics", 20, 50);
    let gameplay = draws(&w);
    let training = w.state.training.clone();
    let levels = w.state.levels_rng.clone();
    run(&mut w, "advance:athletics");
    assert_eq!(trained(&w, "athletics").map(|t| t.marks), Some(25));
    run(&mut w, "advance:athletics");
    assert_eq!(trained(&w, "athletics").map(|t| t.marks), Some(12));
    assert_eq!(draws(&w), gameplay, "the gameplay stream is untouched");
    assert_eq!(w.state.training, training, "and the training stream");
    assert_ne!(
        w.state.levels_rng, levels,
        "the rolls drew from the levels stream"
    );
    // The meter shows the ladder step: 12 marks is 1d5, a quarter.
    let view = w.perception();
    let own = view.own_skills();
    let athletics = own.iter().find(|s| s.skill == skill(&w, "athletics"));
    assert_eq!(athletics.map(|s| s.progress), Some(1));
}

#[test]
fn rolls_survive_saves_and_replays() {
    let content = BUILTIN.clone();
    let spec: CharacterSpec = "halfling,female,thief".parse().expect("a character");
    let mut a =
        World::with_character(content.clone(), "showcase", Some(3), Some(&spec)).expect("world");
    let mut replay = Replay::new(&a);
    let actions = "move:E xp:2000 advance:stealth wait";
    for action in parse_actions(actions).expect("actions") {
        a.apply(&action);
        replay.push(&action, &a);
    }
    assert!(
        a.due().is_some_and(|d| d.rolls > 0),
        "rolls left: wait refused"
    );
    let bytes = crate::save::encode(&a);
    let b = crate::save::decode(&bytes, content.clone()).expect("loads");
    assert_eq!(b.state(), a.state());
    assert_eq!(b.state_hash(), a.state_hash());
    let played = replay.run(content).expect("the replay verifies");
    assert_eq!(played.state(), a.state());
}

/// The automatic roll (#1328): marks reaching `[rolls] auto_at` roll once, at once.
#[test]
fn marks_reaching_the_threshold_roll_once_and_spend_half() {
    let mut w = world("human,male,warrior");
    plain_marks(&mut w);
    let auto_at = w.content().skill_rolls().auto_at;
    assert_eq!(auto_at, 100, "the data's threshold");
    set(&mut w, "stealth", 20, auto_at - 2);
    let id = skill(&w, "stealth");
    let gameplay = draws(&w);
    assert!(w.mark_skill(id, 1));
    assert_eq!(
        trained(&w, "stealth"),
        Some(Trained {
            value: 20,
            marks: auto_at - 1
        }),
        "below the threshold, nothing"
    );
    assert!(w.mark_skill(id, 1));
    let after = trained(&w, "stealth").expect("trained");
    assert_eq!(after.marks, auto_at / 2, "the roll spent half");
    assert!(after.value > 20, "and raised the value");
    assert_eq!(last(&w), "Your stealth improves.");
    assert_eq!(draws(&w), gameplay, "the gameplay stream is untouched");
    // One more mark does not fire it again.
    let value = after.value;
    assert!(w.mark_skill(id, 1));
    assert_eq!(trained(&w, "stealth").map(|t| t.value), Some(value));
    // A big gift rolls until the marks are under the threshold: 300 → 150 → 75.
    set(&mut w, "stealth", 20, 0);
    assert!(w.mark_skill(id, 300));
    assert_eq!(trained(&w, "stealth").map(|t| t.marks), Some(75));
    // An untrained skill earns nothing and rolls nothing.
    let mut bare = world("human,male,warrior");
    bare.player_mut().skills = Default::default();
    assert!(!bare.mark_skill(id, 500));
    assert_eq!(trained(&bare, "stealth"), None);
}

#[test]
fn the_automatic_roll_is_a_level_up_rolls_dice_and_leaves_the_due_alone() {
    for character in ["human,male,warrior", "halfling,female,thief"] {
        for seed in 0..6 {
            let mut w = world(character);
            reach(&mut w, 2);
            let due = w.due();
            assert!(due.is_some(), "rolls due");
            // Both worlds draw the same levels stream from here.
            w.state.levels_rng = Some(crate::rng::Rng::levels(seed));
            let mut chosen = w.clone();
            let mut auto = w;
            set(&mut chosen, "stealth", 20, 100);
            run(&mut chosen, "advance:stealth");
            set(&mut auto, "stealth", 20, 99);
            let id = skill(&auto, "stealth");
            auto.mark_skill(id, 1);
            assert_eq!(
                trained(&auto, "stealth"),
                trained(&chosen, "stealth"),
                "{character} {seed}: the same roll"
            );
            assert_eq!(auto.state.levels_rng, chosen.state.levels_rng);
            assert_eq!(auto.due(), due, "the level's rolls untouched");
        }
    }
}

/// The built-in content with every skill mark's chance at 100.
static EAGER: std::sync::LazyLock<std::sync::Arc<Content>> = std::sync::LazyLock::new(|| {
    let mut files = crate::content::ContentFiles::builtin();
    files.flatten_table("skills");
    files.edit_table("skills", |text| {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("chance = ") {
            let (before, after) = rest.split_at(at + "chance = ".len());
            out.push_str(before);
            out.push_str("100");
            rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        }
        out.push_str(rest);
        out
    });
    std::sync::Arc::new(Content::load(&files).expect("content"))
});

/// A dwarf warrior whose Search marks stand one short of the automatic roll, every mark certain.
fn one_search_short() -> World {
    let spec: CharacterSpec = "dwarf,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(EAGER.clone(), "showcase", Some(3), Some(&spec)).expect("world");
    let auto_at = w.content().skill_rolls().auto_at;
    let value = trained(&w, "search").expect("a dwarf's").value;
    set(&mut w, "search", value, auto_at - 1);
    w
}

#[test]
fn a_search_that_brings_the_marks_to_the_threshold_rolls_by_itself() {
    let mut w = one_search_short();
    let start = trained(&w, "search").expect("trained").value;
    run(&mut w, "search:1");
    assert!((w.messages().iter()).any(|m| m.display() == "Your search improves."));
    assert!(trained(&w, "search").expect("trained").value > start);
    assert_eq!(w.due(), None, "no level-up was needed");
}

#[test]
fn a_roll_by_itself_is_the_same_from_the_same_state() {
    let mut a = one_search_short();
    let mut b = World::from_state(EAGER.clone(), a.state().clone()).expect("restores");
    run(&mut a, "search:1");
    run(&mut b, "search:1");
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn the_professions_skills_load_can_be_trained_and_rolled() {
    // Jewelcraft, Mining, Herbalism, Alchemy, and Enchanting (#1331): every one but Jewelcraft
    // has its first effect (#1343); Mining, Herbalism, Alchemy (brewing, #1357), and Enchanting (salvage, #1428) mark, and Jewelcraft's craft and
    // salvage mark (#1333, `world/crafting/salvage_tests.rs`).
    let mut w = world("human,male,warrior");
    for id in ["alchemy", "enchanting", "herbalism", "mining"] {
        let def = w.content().skill(skill(&w, id));
        assert_eq!(def.benefits.is_empty(), id == "jewelcraft", "{id}");
        assert_eq!(
            def.marks.is_empty(),
            !["alchemy", "enchanting", "herbalism", "mining"].contains(&id),
            "{id}"
        );
        assert_eq!(
            trained(&w, id),
            None,
            "{id}: a human warrior starts untrained"
        );
    }
    reach(&mut w, 2);
    for id in ["alchemy", "enchanting", "herbalism", "jewelcraft", "mining"] {
        let mut probe = w.clone();
        set(&mut probe, id, 10, 0);
        run(&mut probe, &format!("advance:{id}"));
        assert!(
            trained(&probe, id).expect("trained").value > 10,
            "{id} rolled"
        );
    }
}

/// The marks skill `id` holds after one mark given to an elf wizard (a plain race), trained in
/// it from none, every chance of the training stream's first draw won; `talented`: holding
/// Arcane training, else without it (#3114).
fn wizard_one_mark(id: &str, talented: bool) -> u32 {
    let mut w = world("elf,male,wizard");
    if !talented {
        w.player_mut().rare_mut().talents.forget("arcane_training");
    }
    set(&mut w, id, 20, 0);
    w.state.training = crate::test_support::rigged_stream("training", |r| r.chance(1));
    assert!(w.mark_skill(skill(&w, id), 1));
    trained(&w, id).expect("trained").marks
}

#[test]
fn school_marks_add_marks_to_a_school_skill() {
    assert!(wizard_one_mark("evocation", true) > wizard_one_mark("evocation", false));
}

#[test]
fn school_marks_leave_other_skills_alone() {
    assert_eq!(
        wizard_one_mark("stealth", true),
        wizard_one_mark("stealth", false)
    );
}

/// The Appraise marks four marks give an elf (a plain race) of `class`, trained in it from
/// none, the training stream's first chance of a quarter won and its next three lost.
fn four_appraise_marks(class: &str) -> u32 {
    let mut w = world(&format!("elf,male,{class}"));
    set(&mut w, "appraise", 20, 0);
    w.state.training = crate::test_support::rigged_stream("training", |r| {
        r.chance(25) && !r.chance(25) && !r.chance(25) && !r.chance(25)
    });
    assert!(w.mark_skill(skill(&w, "appraise"), 4));
    trained(&w, "appraise").expect("trained").marks
}

/// A merchant counts a quarter more Appraise marks than anyone else, from level 1 (#2806):
/// Haggler's `school_marks` named for Appraise.
#[test]
fn a_merchants_appraise_marks_are_a_quarter_more() {
    let (merchant, warrior) = (
        four_appraise_marks("merchant"),
        four_appraise_marks("warrior"),
    );
    assert_eq!(merchant * 4, warrior * 5, "{merchant} against {warrior}");
}
