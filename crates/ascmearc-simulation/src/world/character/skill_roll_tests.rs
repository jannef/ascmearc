//! Skill rolls at level-up: every level gives everyone's base, the race's, and
//! Intelligence's rolls, refused around until spent; each throws the die the skill's marks set
//! on the ladder, less what the value takes by the character's affinity,
//! spends half the marks, and draws from the levels stream only; replays and saves agree.

use crate::character::CharacterSpec;
use crate::dice::Dice;
use crate::skills::Trained;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::draws;
use crate::test_support::{CONTENT as BUILTIN, last, run, scene};
use crate::world::*;

fn world(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

/// Every score of the player 10, but Intelligence `intelligence`.
fn set_intelligence(world: &mut World, intelligence: u8) {
    let mut scores = PerStat::splat(10);
    scores[Stat::Intelligence] = intelligence;
    world.edit_player().stats = Stats::new(scores, PerStat::splat(40));
}

/// Grants the XP that takes the player to `level`.
fn reach(world: &mut World, level: u8) {
    let factor = world.experience_factor();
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
fn set(world: &mut World, id: &str, value: u8, marks: u8) {
    let id = skill(world, id);
    let mut edit = world.edit_player();
    let skills = &mut edit.skills;
    let others: Vec<_> = skills.iter().filter(|&(s, _)| s != id).collect();
    *skills = (others.into_iter())
        .chain([(id, Trained { value, marks })])
        .collect();
    drop(edit);
}

/// What one roll on `id` (at `value` with `marks`) adds, over `tries` level-ups' first rolls,
/// as the lowest and highest seen.
fn gains(character: &str, id: &str, value: u8, marks: u8, tries: usize) -> (u8, u8) {
    let mut w = world(character);
    set_intelligence(&mut w, 10);
    let (mut low, mut high) = (u8::MAX, 0);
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
    // Everyone 2 (no class adds any), a human 1 more; Intelligence 14 one more, and one
    // more every 4 points.
    assert_eq!(rolls("human,warrior", 10), 3);
    assert_eq!(rolls("human,warrior", 13), 3);
    assert_eq!(rolls("human,warrior", 14), 4);
    assert_eq!(rolls("human,warrior", 18), 5);
    assert_eq!(rolls("elf,warrior", 10), 2);
    assert_eq!(rolls("halfling,thief", 10), 2);
    assert_eq!(rolls("dwarf,ranger", 10), 2);
    assert_eq!(rolls("human,bard", 10), 3, "no class's gift");
    // Trained in nothing, a level has nothing to roll on.
    let mut w = world("human,warrior");
    w.edit_player().skills = Default::default();
    assert_eq!(w.level_rolls(), 0);
    reach(&mut w, 2);
    assert_eq!(w.due(), None, "nothing due");
}

/// Every class gets the same base rolls a level: skills.toml's 2, before the race's
/// and Intelligence's.
#[test]
fn every_class_gets_two_base_rolls() {
    for class in BUILTIN.classes() {
        let mut w = world(&format!("human,{}", class.id));
        set_intelligence(&mut w, 10);
        let count = w.perception().roll_count();
        assert_eq!((count.base, count.race), (2, 1), "{}", class.id);
        assert_eq!(w.level_rolls(), 3, "{}", class.id);
    }
}

/// The roll the level-up screen shows for `id` at `value` with `marks`.
fn shown(character: &str, id: &str, value: u8, marks: u8) -> SkillRoll {
    let mut w = world(character);
    set(&mut w, id, value, marks);
    let skill = skill(&w, id);
    w.perception().skill_roll(skill).expect("trained")
}

/// The one rule of diminishing returns: two and a half marks for each point of value do not
/// count, here a quarter less for each point of affinity; what is left sets the die on the ladder, and
/// with nothing left a roll adds exactly 1.
#[test]
fn marks_less_what_the_value_takes_set_the_die() {
    let quarter = |text: &str| -> String {
        let line = |l: &str| match l.split_once(" = ") {
            Some(("drag", _)) => "drag = 250\n".into(),
            Some(("affinity", _)) => "affinity = 25\n".into(),
            _ => format!("{l}\n"),
        };
        text.lines().map(line).collect()
    };
    let content = &scene("").rewrite("skills", quarter).content();
    let ladder = content.ladder();
    for (affinity, marks, value, counted) in [
        (0, 100, 0, 100),
        (0, 100, 20, 50),
        (0, 100, 40, 0),
        (0, 255, 101, 3),
        (0, 255, 102, 0),
        (0, 0, 0, 0),
        // One value and one count of marks, by the affinity.
        (-4, 160, 40, 20),
        (0, 160, 40, 60),
        (4, 160, 40, 100),
        (6, 160, 40, 120),
        // Held there, whatever it adds up to.
        (-9, 160, 40, 20),
        (9, 160, 40, 120),
        (6, 255, 255, 0),
        (-4, 255, 255, 0),
    ] {
        let learns = Affinity {
            class: affinity,
            ..Affinity::default()
        };
        let roll = skill_roll(content, learns, Trained { value, marks });
        let die = match counted {
            0 => Dice::fixed(1),
            _ => ladder.die(ladder.step(counted)),
        };
        let why = format!("{marks} marks at {value}, affinity {affinity}");
        assert_eq!((roll.counted(), roll.dice), (counted, die), "{why}");
    }
}

/// The class's, the race's, and the sign's affinities add up, the animal's with the element's, and
/// the sum is held at both ends.
#[test]
fn a_characters_affinities_add_up() {
    let learns = |class: i32, race: i32, sign: i32| {
        let of = |n: i32| {
            move |text: &str| {
                let line = |l: &str| match l.starts_with("affinity = ") {
                    true => format!("affinity = {{ stealth = {n} }}\n"),
                    false => format!("{l}\n"),
                };
                text.lines().map(line).collect()
            }
        };
        let content = (scene("").rewrite("classes", of(class)))
            .rewrite("races", of(race))
            .rewrite("horoscope", of(sign))
            .content();
        let spec = "elf,thief".parse().expect("a character");
        let mut w =
            World::with_character(content, "showcase", Some(7), Some(&spec)).expect("world");
        w.state.character.as_mut().expect("a character").sign = Some(crate::content::Sign {
            animal: "wyvern".into(),
            element: "metal".into(),
        });
        set(&mut w, "stealth", 40, 160);
        let roll = w.perception().skill_roll(skill(&w, "stealth"));
        roll.expect("trained").affinity
    };
    let sum = learns(3, 1, -1);
    assert_eq!((sum.class, sum.race, sum.sign, sum.total()), (3, 1, -2, 2));
    assert_eq!(learns(4, 1, 2).total(), 6);
    assert_eq!(learns(-3, -1, -1).total(), -4);
}

#[test]
fn the_screen_shows_the_dice_the_rule_rolls_and_where_the_rolls_come_from() {
    let w = "human,warrior";
    let dice = |value, marks| shown(w, "stealth", value, marks).dice.to_string();
    assert_eq!(dice(0, 1), "1d2");
    assert_eq!(dice(0, 50), "3d3");
    assert_eq!(dice(200, 255), "+1");
    // What the rule rolls stays within the dice shown.
    for (id, value, marks) in [("athletics", 0, 50), ("stealth", 200, 255)] {
        let roll = shown(w, id, value, marks);
        let (low, high) = (roll.dice.min(), roll.dice.max());
        let (got_low, got_high) = gains(w, id, value, marks, 12);
        assert!(
            i32::from(got_low) >= low && i32::from(got_high) <= high,
            "{id}: {got_low}..{got_high} outside {low}..{high}"
        );
    }
    // The count's parts add up to what a level gives.
    let mut w = world("human,warrior");
    set_intelligence(&mut w, 18);
    let count = w.perception().roll_count();
    let parts = (count.base, count.race, count.intelligence, count.talents);
    assert_eq!(parts, (2, 1, 2, 0));
    assert_eq!(count.total(), w.level_rolls());
}

#[test]
fn rolls_are_due_until_spent_on_trained_skills() {
    let mut w = world("human,warrior");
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
fn gain_at(id: &str, value: u8, marks: u8, at: fn(&crate::dice::Dice) -> i32) -> u8 {
    let mut w = world("human,warrior");
    set_intelligence(&mut w, 10);
    reach(&mut w, 2);
    set(&mut w, id, value, marks);
    let dice = w
        .perception()
        .skill_roll(skill(&w, id))
        .expect("trained")
        .dice;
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
    assert_eq!(gain_at("stealth", 0, 50, most), 9);
    assert_eq!(gain_at("stealth", 0, 50, least), 3);
}

#[test]
fn a_roll_spends_half_the_marks_and_draws_from_the_levels_stream_only() {
    let mut w = world("human,warrior");
    reach(&mut w, 2);
    set(&mut w, "athletics", 0, 50);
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
    // The meter shows the ladder step of the marks that count: 12 is 1d5, a quarter; none at 20.
    let meter = |w: &World| {
        let own = w.perception().own_skills();
        (own.iter().find(|s| s.skill == skill(w, "athletics"))).map(|s| s.progress)
    };
    set(&mut w, "athletics", 0, 12);
    assert_eq!(meter(&w), Some(1));
    set(&mut w, "athletics", 20, 12);
    assert_eq!(meter(&w), Some(0));
}

#[test]
fn rolls_survive_saves_and_replays() {
    let spec: CharacterSpec = "halfling,thief".parse().expect("a character");
    let a =
        World::with_character(BUILTIN.clone(), "showcase", Some(3), Some(&spec)).expect("world");
    let (a, _) = crate::test_support::replays_and_saves(a, "move:E xp:2000 advance:stealth wait");
    assert!(
        a.due().is_some_and(|d| d.rolls > 0),
        "rolls left: wait refused"
    );
}

/// No skill rolls by itself: marks past what once rolled a skill at once (`auto_at` 100) only
/// gather, up to 255, and stay there until a spent roll drains them.
#[test]
fn marks_only_gather_and_stay_at_255() {
    let mut w = world("human,warrior");
    set(&mut w, "stealth", 20, 99);
    let id = skill(&w, "stealth");
    let levels = w.state.levels_rng.clone();
    assert!(w.mark_skill(id, 1));
    assert_eq!(
        trained(&w, "stealth"),
        Some(Trained {
            value: 20,
            marks: 100
        }),
        "no roll"
    );
    assert!(w.mark_skill(id, 300));
    assert_eq!(
        trained(&w, "stealth"),
        Some(Trained {
            value: 20,
            marks: 255
        }),
        "full at 255, and still no roll"
    );
    assert_eq!(w.state.levels_rng, levels, "nothing rolled");
    // An untrained skill earns nothing.
    let mut bare = world("human,warrior");
    bare.edit_player().skills = Default::default();
    assert!(!bare.mark_skill(id, 500));
    assert_eq!(trained(&bare, "stealth"), None);
}

#[test]
fn the_professions_skills_load_can_be_trained_and_rolled() {
    // Jewelcraft, Mining, Herbalism, Alchemy, and Enchanting: every one but Jewelcraft
    // has its first effect; Mining, Herbalism, Alchemy (brewing), and Enchanting (salvage) mark,
    // and Jewelcraft's craft and
    // salvage mark (`world/crafting/salvage_tests.rs`).
    let mut w = world("human,warrior");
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
