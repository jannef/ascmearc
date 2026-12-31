//! Skill rolls at level-up: every level gives everyone's base, the race's, and
//! Intelligence's rolls, refused around until spent; each throws the die the skill's marks set
//! on the ladder, as they count at its value by the character's affinity,
//! spends half the marks, and draws from the levels stream only; replays and saves agree.

use crate::character::CharacterSpec;
use crate::dice::Dice;
use crate::skills::Trained;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::draws;
use crate::test_support::{CONTENT as BUILTIN, last, level_to as reach, run, scene, texts};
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
fn the_parts_of_the_screens_count_of_rolls_add_up_to_what_a_level_gives() {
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
            free: 0,
            passed: false,
        })
    );
    let turn = w.turn();
    for refused in ["move:E", "wait", "rest", "xp:10"] {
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
    reach(&mut w, 3);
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

/// What a level-up roll on stealth (at `value` with `marks`) of a human warrior adds, the levels
/// stream rigged so that the dice the screen shows roll their least, or their most.
fn gain_at(value: u8, marks: u8, most: bool) -> (Dice, u8) {
    let mut w = world("human,warrior");
    reach(&mut w, 2);
    set(&mut w, "stealth", value, marks);
    let shown = w.perception().skill_roll(skill(&w, "stealth"));
    let dice = shown.expect("trained").dice;
    let wanted = if most { dice.max() } else { dice.min() };
    let rolls = |r: &mut crate::rng::Rng| dice.roll(r) == wanted;
    w.state.levels_rng = Some(crate::test_support::rigged_stream("levels", rolls));
    run(&mut w, "advance:stealth");
    let gain = trained(&w, "stealth").expect("trained").value - value;
    (dice, gain)
}

#[test]
fn a_roll_adds_what_the_dice_shown_roll() {
    let (dice, most) = gain_at(0, 50, true);
    assert_eq!(i32::from(most), dice.max());
    let (_, least) = gain_at(0, 50, false);
    assert_eq!(i32::from(least), dice.min());
    assert!(least < most);
    // No marks: 1, no dice, however high the value.
    assert_eq!(gain_at(99, 0, true), (Dice::fixed(1), 1));
}

/// The cap (`[rolls] most`): a roll that would pass it stops there.
#[test]
fn a_roll_stops_at_the_cap() {
    let most = BUILTIN.skill_rolls().most;
    let (dice, gain) = gain_at(most - 2, 255, true);
    assert!(dice.max() > 2, "{dice}");
    assert_eq!(gain, 2);
}

/// What stands at the cap, a skill, a weapon skill, or a spell, is not offered at a level-up and
/// takes no roll; with nothing below it the level's rolls are passed over, and said to be.
#[test]
fn what_stands_at_the_cap_takes_no_roll() {
    let most = BUILTIN.skill_rolls().most;
    let mut w = world("human,wizard");
    let me = w.player_mut();
    let spells: Vec<_> = me.spells_known(&BUILTIN).collect();
    let weapons: Vec<_> = me.weapon_skills.trained().map(|(id, _)| id).collect();
    for &id in &spells {
        me.set_spell(id, Trained::at(most));
    }
    for &id in &weapons {
        me.weapon_skills.raise(id, most);
    }
    let mut edit = w.edit_player();
    edit.skills = (edit.skills.iter())
        .map(|(id, _)| (id, Trained::at(most)))
        .collect();
    drop(edit);
    set(&mut w, "spellcraft", most - 1, 0);
    let view = w.perception();
    assert_eq!(view.skill_roll(skill(&w, "concentration")), None);
    assert_eq!(view.weapon_skill_roll(weapons[0]), None);
    assert_eq!(view.spell_roll(spells[0]), None);
    assert!(view.skill_roll(skill(&w, "spellcraft")).is_some());

    reach(&mut w, 2);
    let due = w.due().expect("rolls");
    assert!(due.rolls > 1);
    let weapon = &BUILTIN.weapon_skills().skill(weapons[0]).id;
    for at_cap in ["concentration", weapon, &BUILTIN.spell(spells[0]).id] {
        run(&mut w, &format!("advance:{at_cap}"));
        assert_eq!(w.due(), Some(due));
    }
    // The last point there is to gain, and the rolls left with it.
    run(&mut w, "advance:spellcraft");
    assert_eq!(trained(&w, "spellcraft").map(|t| t.value), Some(most));
    assert!(
        last(&w).ends_with("the skill rolls pass unused."),
        "{}",
        last(&w)
    );
    assert_eq!(w.due(), None);
    // The next level's are passed over as it comes, said after the level, its talent still to
    // choose.
    reach(&mut w, 3);
    let due = w.due().expect("a talent");
    assert_eq!((due.rolls, due.talents, due.passed), (0, 1, true));
    let log = texts(&w);
    let said = |words: &str| log.iter().rposition(|m| m.contains(words)).expect(words);
    assert!(said("Welcome to level 3") < said("pass unused"), "{log:?}");
}

/// Rolls due wait while a weapon skill alone can take them.
#[test]
fn rolls_wait_for_a_weapon_skill_alone() {
    let mut w = world("human,warrior");
    reach(&mut w, 2);
    let due = w.due().expect("rolls");
    w.edit_player().skills = Default::default();
    run(&mut w, "advance:long_blades");
    let rolls = due.rolls - 1;
    assert!(rolls > 0);
    assert_eq!(w.due(), Some(Due { rolls, ..due }));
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
    // The meter shows the ladder step of what the marks count for: 12 is 1d5, a quarter; at 100
    // next to nothing.
    let meter = |w: &World| {
        let own = w.perception().own_skills();
        (own.iter().find(|s| s.skill == skill(w, "athletics"))).map(|s| s.progress)
    };
    set(&mut w, "athletics", 0, 12);
    assert_eq!(meter(&w), Some(1));
    set(&mut w, "athletics", 100, 12);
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
