//! Gathering herbs from the glowing fungus (Herbalism,
//! `world/skills/gather.rs`): Gather is listed only beside fungus, refused untrained in
//! Herbalism, a gather takes its five minutes and finds herbs by the level's depth (`1d2` +
//! Herbalism ÷ 50), a broken one finds nothing and leaves the fungus be, a refusal takes no
//! time, a gather picks its fungus over for good (a level's fungus gives as many finds as it has
//! cells), Herbalism is marked, and replays verify.

use super::gather::herbs_found;
use crate::ability::{Ability, Source, Unavailable};
use crate::content::Herb;
use crate::dice::Dice;
use crate::object::Stack;
use crate::test_support::{
    builtin, last_text, refuses, replays_and_saves, rig_all_at, run, scene, skill_marks,
    times_said, times_said_part, trained,
};
use crate::world::*;

/// A cave with fungus at (5, 2), the player beside it at (4, 3), and at `k` a kobold (also
/// beside it), when asked for; `f` is a second fungus, there only with `two`.
const ROOM: &str = "\
###########
#.........#
#....F....#
#...@k....#
#...f.....#
#.........#
###########
";

/// The fungus.
const FUNGUS: Pos = Pos::new(5, 2);

/// The built-in content with [`ROOM`] at item level `depth`; the kobold only with `kobold`, the
/// second fungus only with `two`. The player is a witch, trained in Herbalism.
fn world(depth: u8, kobold: bool, two: bool) -> World {
    let k = if kobold {
        "creature = \"kobold\""
    } else {
        "terrain = \"floor\""
    };
    let f = if two {
        "terrain = \"fungus\""
    } else {
        "terrain = \"floor\""
    };
    scene(ROOM)
        .level(&format!(
            "ambient = [120, 120, 120, 0]\nitem_level = {depth}"
        ))
        .legend('F', "terrain = \"fungus\"")
        .legend('k', k)
        .legend('f', f)
        .start("character = { race = \"human\", class = \"witch\" }")
        .world()
}

fn here(w: &World) -> Vec<Ability> {
    (w.perception().abilities().into_iter())
        .map(|a| a.ability)
        .filter(|a| a.source() == Source::Place)
        .collect()
}

/// How many herbs the player carries (anything of the gather table).
fn herbs(w: &World) -> u32 {
    let rules = w.content().herbs();
    (w.state.player().inventory.iter())
        .filter(|s| rules.herbs.iter().any(|h| h.object == s.object))
        .map(|s| s.count)
        .sum()
}

fn seconds(w: &World) -> u64 {
    u64::from(w.content().herbs().seconds)
}

#[test]
fn gather_is_listed_only_beside_fungus_and_refused_elsewhere() {
    let mut w = world(1, false, false);
    assert_eq!(here(&w), vec![Ability::Gather]);
    assert!(Ability::every(&w.content).contains(&Ability::Gather));
    assert_eq!(w.perception().gather_ways(), vec![Dir::NE]);
    // Not the way to the fungus: refused, no time.
    refuses(&mut w, "gather:S", "There is nothing here to gather.");
    // Two cells away: not listed, refused.
    w.apply(&Action::Move(Dir::S));
    w.apply(&Action::Move(Dir::S));
    assert!(here(&w).is_empty());
    assert!(w.perception().gather_ways().is_empty());
    refuses(&mut w, "gather:N", "There is nothing here to gather.");
    // With fungus on two sides, the menu asks the way.
    let w = world(1, false, true);
    assert_eq!(w.perception().gather_ways(), vec![Dir::NE, Dir::S]);
    assert_eq!(
        Ability::Gather.aim(w.content()),
        crate::ability::Aim::Direction
    );
}

#[test]
fn the_untrained_are_refused_after_the_place_is_asked() {
    let mut w = world(1, false, false);
    trained(&mut w, "herbalism", None);
    // Listed beside the fungus all the same, greyed out with the reason.
    let gather = (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Gather)
        .expect("listed");
    let skill = w.content().herbs().skill;
    let untrained = Unavailable::Untrained(skill);
    assert_eq!(gather.unavailable, Some(untrained));
    let reason = untrained.reason(w.content());
    assert_eq!(
        crate::test_support::english_of(w.content(), &reason),
        "you are untrained in Herbalism"
    );
    let line = "You do not know what to do with these: gathering herbs takes the Herbalism skill.";
    refuses(&mut w, "gather:NE", line);
    refuses(&mut w, "gather:S", "There is nothing here to gather.");
}

#[test]
fn a_gather_takes_its_time_and_brings_the_herbs_found() {
    let mut w = world(1, false, false);
    trained(&mut w, "herbalism", Some(100));
    let mut rows = w.perception().abilities().into_iter();
    let gather = rows.find(|a| a.ability == Ability::Gather);
    assert_eq!(gather.expect("listed").unavailable, None);
    let start = w.state.time;
    run(&mut w, "gather:NE");
    assert_eq!(w.state.time.since(start).as_seconds(), seconds(&w));
    assert_eq!(
        times_said(&w, "You search the glowing fungus for herbs."),
        1
    );
    assert_eq!(times_said_part(&w, "You gather "), 1);
    let rules = w.content().herbs();
    assert!(
        herbs(&w) > rules.count.max().unsigned_abs(),
        "Herbalism's own"
    );
}

#[test]
fn a_gather_finds_the_dice_and_one_more_for_each_step_of_the_skill() {
    let mut rules = builtin().herbs().clone();
    (rules.count, rules.value_per_count) = (Dice::of(1, 4), 50);
    for (die, value, found) in [
        (0, 0, 1),
        (3, 0, 4),
        (0, 49, 1),
        (0, 50, 2),
        (3, 149, 6),
        (3, 150, 7),
    ] {
        let mut rng = crate::test_support::drawing("herbs", &[(4, die)]);
        let stacks = herbs_found(&rules, value, 1, &mut rng);
        let total: u32 = stacks.iter().map(|s| s.count).sum();
        assert_eq!(total, found, "{die}, Herbalism {value}");
        let kinds: std::collections::BTreeSet<_> = stacks.iter().map(|s| s.object).collect();
        assert_eq!(kinds.len(), stacks.len(), "a stack a kind");
    }
}

#[test]
fn a_herb_is_found_from_its_own_level_down() {
    let mut rules = builtin().herbs().clone();
    let [common, deep] = [rules.herbs[0].object, rules.herbs[1].object];
    let herb = |object, level| Herb {
        object,
        find: 1,
        deeper: 0,
        level,
    };
    rules.herbs = vec![herb(common, 1), herb(deep, 3)];
    rules.count = Dice::fixed(1);
    for (level, found) in [(2, common), (3, deep)] {
        // The last weight of the table: the deep herb's, where it is in it.
        let last = rules.at(level).len() as u32;
        let mut rng = crate::test_support::drawing("herbs", &[(last, last - 1)]);
        let stacks = herbs_found(&rules, 0, level, &mut rng);
        assert_eq!(stacks[0].object, found, "item level {level}");
    }
}

#[test]
fn a_gather_searches_at_the_item_level_of_its_place() {
    let mut w = world(6, false, false);
    trained(&mut w, "herbalism", Some(0));
    let rules = w.content().herbs().clone();
    let common = rules.at(1);
    let deep = |stacks: &[Stack]| -> Vec<_> {
        (stacks.iter().map(|s| s.object))
            .filter(|o| rules.herbs.iter().any(|h| h.object == *o))
            .filter(|o| !common.iter().any(|(c, _)| c == o))
            .collect()
    };
    let ends = w.state.time.seconds() + seconds(&w);
    rig_all_at(&mut w, ends, ["gather/player"], |[mut rng]| {
        !deep(&herbs_found(&rules, 0, 6, &mut rng)).is_empty()
    });
    run(&mut w, "gather:NE");
    assert!(!deep(w.state.player().inventory.stacks()).is_empty());
}

#[test]
fn a_broken_gather_finds_nothing_and_costs_the_time() {
    let mut w = world(1, true, false);
    let start = w.state.time;
    w.apply(&Action::Gather(Dir::NE));
    assert!(
        times_said(&w, "You stop gathering.") > 0,
        "{}",
        last_text(&w)
    );
    let spent = w.state.time.since(start).as_seconds();
    assert!(spent > 0 && spent < seconds(&w), "{spent}");
    assert_eq!(herbs(&w), 0);
    let fungus = w.content().terrain_id("fungus");
    assert_eq!(
        w.state.current().terrain_at(FUNGUS),
        fungus,
        "left as it was"
    );
}

#[test]
fn a_gather_picks_the_fungus_over_for_good() {
    let mut w = world(1, false, false);
    let picked = w.content().herbs().picked;
    run(&mut w, "gather:NE");
    let found = herbs(&w);
    assert!(found >= 1);
    assert_eq!(times_said(&w, "The fungus is picked bare."), 1);
    assert_eq!(w.state.current().terrain_at(FUNGUS), Some(picked));
    // Gather is gone from the menu, and a gather that way is refused.
    assert!(here(&w).is_empty());
    assert!(w.perception().gather_ways().is_empty());
    refuses(&mut w, "gather:NE", "This fungus has been picked over.");
}

#[test]
fn a_gather_marks_herbalism() {
    let mut w = world(1, false, false);
    trained(&mut w, "herbalism", Some(10));
    run(&mut w, "gather:NE");
    assert!(skill_marks(&w, "herbalism") > Some(0));
}

#[test]
fn a_picked_fungus_loses_its_glow_when_the_gather_ends() {
    let mut w = world(1, false, false);
    trained(&mut w, "herbalism", Some(10));
    let before = w.perception().light(FUNGUS).expect("seen").rgb;
    w.apply(&Action::Gather(Dir::NE));
    assert!(times_said(&w, "The fungus is picked bare.") > 0);
    let seen = w.perception().light(FUNGUS).expect("seen").rgb;
    assert_ne!(seen, before, "the glow is gone");
    w.apply(&Action::Wait);
    let settled = w.perception().light(FUNGUS).expect("seen").rgb;
    assert_eq!(seen, settled, "seen at once, not a turn later (#2213)");
}

#[test]
fn a_level_gives_at_most_a_find_a_cell_of_fungus() {
    // Two cells of fungus beside the player: two gathers, then nothing, however often asked.
    let mut w = world(1, false, true);
    let mut finds = 0;
    for _ in 0..6 {
        for dir in [Dir::NE, Dir::S] {
            let before = herbs(&w);
            w.apply(&Action::Gather(dir));
            finds += u32::from(herbs(&w) > before);
        }
    }
    assert_eq!(finds, 2);
    let rules = w.content().herbs();
    let fungus_left = (w.state.current().terrain.iter())
        .filter(|&(_, &t)| t == rules.terrain)
        .count();
    assert_eq!(fungus_left, 0);
}

#[test]
fn a_gather_replays_and_saves() {
    let (w, _) = replays_and_saves(world(6, false, false), "gather:NE wait gather:NE");
    assert_eq!(times_said(&w, "The fungus is picked bare."), 1);
}
