//! Magic crystals in play (`world/crafting/crystal.rs`): consuming one
//! through `eat` (the mana capped at the maximum, `[consume] marks` Willpower marks a crystal,
//! the step toward evil diminishing, from the floor too, the rare materials refused with no
//! time, a replay), and salvage's affix checks (a crystal of the affix's colour by the check,
//! unidentified magic's too, unnamed, Enchanting's mark, a rare material now and then from a
//! deep rare).

use crate::action::Meal;
use crate::alignment::Score;
use crate::content::Rarity;
use crate::object::Stack;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    CONTENT as FIXTURE, Scene, carried, gives, gives_stack, magic_item, object, pack_names,
    plain_marks, refuses, replays_and_saves, run, scene, skill_marks, texts, times_said, trained,
};
use crate::world::crafting::rigged::{bare, natural_for, rig_naturals};
use crate::world::*;

const ROOM: &str = "\
#######
#.....#
#.@c..#
#.....#
#######
";

fn place() -> Scene {
    scene(ROOM)
        .level("ambient = [120, 120, 120, 0]")
        .legend('c', "objects = [\"crystal_blue\", \"crystal_blue\"]")
        .start("character = { race = \"human\", class = \"commoner\" }")
}

/// A human commoner alone in a room, carrying nothing, every score 10, `seed` their fate.
fn world(seed: u64) -> World {
    let mut w = place().seed(seed).world();
    bare(&mut w);
    w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    w.player_mut().rare_mut().alignment = Some(Score::new(0));
    w
}

fn eat(w: &mut World, at: usize) {
    w.apply(&Action::Eat(Meal::Pack(at)));
}

#[test]
fn a_crystal_consumed_gives_mana_to_the_maximum_willpower_marks_and_a_step_toward_evil() {
    let mut w = world(1);
    plain_marks(&mut w);
    gives(&mut w, "crystal_red", 2);
    w.edit_player().mana_base = 10;
    let max = w.state.player().max_mana();
    assert!(max > 6, "room for the crystal's mana: {max}");
    w.player_mut().mana = 0;
    let marks = w.state.player().rare().stat_marks[Stat::Willpower];
    let per = (w.content.crystals()).consume_marks;
    assert!(per > 1, "more than one mark a crystal: {per}");
    let before = w.state.time;
    eat(&mut w, 0);
    assert!(
        times_said(
            &w,
            "You crush the red crystal and drink what is in it. Something of it stays."
        ) > 0,
        "{:?}",
        texts(&w)
    );
    assert!(w.state.time > before, "a turn");
    assert_eq!(w.state.player().mana, 6);
    assert_eq!(
        w.state.player().rare().stat_marks[Stat::Willpower],
        marks + i32::from(per)
    );
    assert_eq!(w.state.player().rare().alignment, Some(Score::new(-20)));
    assert_eq!(carried(&w, "crystal_red"), 1);
    // Never past the maximum, never refused for a full pool; the last one leaves the pack.
    w.player_mut().mana = max - 2;
    eat(&mut w, 0);
    assert_eq!(w.state.player().mana, max);
    assert_eq!(carried(&w, "crystal_red"), 0);
    assert!(w.state.player().inventory.is_empty());
}

#[test]
fn a_crystal_is_consumed_from_the_floor_too() {
    let mut w = world(6);
    w.apply(&Action::Move(Dir::E));
    let here = w.player_pos();
    let blue = object(&w, "crystal_blue");
    let on_floor = |w: &World| -> u32 {
        (w.state.current().objects_at(here).iter())
            .filter(|s| s.object == blue)
            .map(|s| s.count)
            .sum()
    };
    assert_eq!(on_floor(&w), 2);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(
        times_said(
            &w,
            "You crush the blue crystal and drink what is in it. Something of it stays."
        ) > 0,
        "{:?}",
        texts(&w)
    );
    assert_eq!(on_floor(&w), 1);
}

#[test]
fn the_step_toward_evil_diminishes_for_the_wicked() {
    let mut w = world(2);
    gives(&mut w, "crystal_black", 1);
    let wicked = Score::new(-900);
    w.player_mut().rare_mut().alignment = Some(wicked);
    eat(&mut w, 0);
    let step = w.content.alignment().shift.consume_crystal;
    let after = w.state.player().rare().alignment.expect("a score");
    // A tenth of the scale is left to go, so a tenth of the step.
    assert_eq!(after.value(), -900 + step / 10);
}

#[test]
fn the_rare_materials_are_no_crystals_and_are_not_consumed() {
    let mut w = world(3);
    gives(&mut w, "heart_crystal", 1);
    gives(&mut w, "soul_fetter", 1);
    gives(&mut w, "crystal_gold", 1);
    let crystal: Vec<bool> = {
        let view = w.perception();
        (view.inventory().iter())
            .map(|s| view.is_crystal(s))
            .collect()
    };
    assert_eq!(
        crystal,
        [false, false, true],
        "the Consume list offers the gold alone"
    );
    let named = pack_names(&w);
    for (at, name) in ["a", "b"].into_iter().zip(&named) {
        refuses(
            &mut w,
            format!("eat:{at}"),
            &format!("You cannot consume {name}."),
        );
    }
    refuses(&mut w, "eat:h", "You carry no such thing.");
    assert_eq!(w.state.player().rare().alignment, Some(Score::new(0)));
}

#[test]
fn eating_a_crystal_replays() {
    // As the scenario starts: two blue crystals lie east of the player.
    let w = place().seed(5).world();
    let mut picked = w.clone();
    run(&mut picked, "move:E pickup");
    assert_eq!(carried(&picked, "crystal_blue"), 2);
    let blue = object(&w, "crystal_blue");
    let at = (picked.state.player().inventory.iter())
        .position(|s| s.object == blue)
        .expect("picked up");
    let at = crate::action::position_text(at);
    let (w, _) = replays_and_saves(w, &format!("move:E pickup eat:{at} wait eat:{at}"));
    assert_eq!(carried(&w, "crystal_blue"), 0, "{:?}", texts(&w));
}

/// Salvages what `make` makes, untrained, `rig` rigging the draws it makes (handed the stack):
/// the world after, done.
fn salvage(make: impl Fn(&World) -> Stack, rig: impl FnOnce(&mut World, &Stack)) -> World {
    let mut w = world(0);
    let stack = make(&w);
    gives_stack(&mut w, stack.clone());
    rig(&mut w, &stack);
    w.apply(&Action::Salvage { item: 0 });
    w
}

/// The seconds a salvage takes: its draws are made as they are up.
fn salvage_seconds(w: &World) -> u64 {
    u64::from(w.craft_seconds(w.content.salvage().seconds))
}

/// Rigs salvage's affix checks on `stack`'s affixes to come to `margins`, in affix order.
fn rig_affixes<const N: usize>(w: &mut World, stack: &Stack, margins: [i32; N]) {
    let c = w.content.clone();
    let rules = c.enchanting();
    let modifier = w.craft_check(rules.stat, rules.skill.id());
    let affixes = &stack.magic().expect("magic").affixes;
    let naturals: [i32; N] = std::array::from_fn(|i| {
        natural_for(margins[i], modifier, rules.salvage_against(&affixes[i]))
    });
    let seconds = salvage_seconds(w);
    rig_naturals(w, seconds, "crystal/salvage/player", naturals);
}

/// A Flaming long sword of the Bear, of item level 5, `known` or not, salvaged untrained with its
/// two affix checks rigged to `margins`.
fn salvage_flaming_bear(known: bool, margins: [i32; 2]) -> World {
    let affixes = [("flaming", 2), ("of_the_bear", 1)];
    salvage(
        |w| magic_item(w, "long_sword", (Rarity::Magic, 5), &affixes, known),
        |w, s| rig_affixes(w, s, margins),
    )
}

#[test]
fn an_affix_whose_check_is_made_is_a_crystal_of_its_colour() {
    let w = salvage_flaming_bear(true, [0, -1]);
    let all = texts(&w);
    assert!(
        times_said(&w, "You take the Flaming long sword of the Bear apart.") > 0,
        "{all:?}"
    );
    assert!(
        times_said(&w, "You catch its Flaming magic in a red crystal.") > 0,
        "{all:?}"
    );
    assert!(
        times_said(&w, "Its magic of the Bear goes out unread.") > 0,
        "{all:?}"
    );
    assert_eq!(carried(&w, "crystal_red"), 1);
}

/// A stack holds one magic, enchanted whole for one crystal: it is salvaged whole for one check.
#[test]
fn a_magic_stack_is_salvaged_whole_for_one_crystal() {
    let arrows = |w: &World| {
        let mut arrows = magic_item(w, "arrow", (Rarity::Magic, 5), &[("flaming", 1)], true);
        arrows.count = 20;
        arrows
    };
    let w = salvage(arrows, |w, s| rig_affixes(w, s, [0]));
    assert_eq!(carried(&w, "arrow"), 0, "{:?}", texts(&w));
    assert_eq!(carried(&w, "crystal_red"), 1, "{:?}", texts(&w));
}

#[test]
fn an_affix_whose_check_fails_goes_out_unread() {
    let w = salvage_flaming_bear(true, [-1, 0]);
    let all = texts(&w);
    assert!(
        times_said(&w, "Its Flaming magic goes out unread.") > 0,
        "{all:?}"
    );
    assert!(
        times_said(&w, "You catch its magic of the Bear in a red crystal.") > 0,
        "{all:?}"
    );
    assert_eq!(carried(&w, "crystal_red"), 1);
}

/// Unidentified, the same checks catch the same crystals, and the lines name nothing.
#[test]
fn unidentified_magic_caught_gives_its_crystals_unnamed() {
    let w = salvage_flaming_bear(false, [0, 0]);
    let all = texts(&w);
    assert!(
        times_said(&w, "You catch some of its magic in a red crystal.") > 0,
        "{all:?}"
    );
    assert!(
        times_said(&w, "Some of its magic goes out unread.") == 0,
        "{all:?}"
    );
    assert!(
        !all.iter()
            .any(|t| t.contains("Flaming") || t.contains("Bear")),
        "nothing named: {all:?}"
    );
    assert_eq!(carried(&w, "crystal_red"), 2);
}

#[test]
fn unidentified_magic_lost_goes_out_unnamed() {
    let w = salvage_flaming_bear(false, [-1, -1]);
    let all = texts(&w);
    assert!(
        times_said(&w, "Some of its magic goes out unread.") > 0,
        "{all:?}"
    );
    assert!(
        times_said(&w, "You catch some of its magic in a red crystal.") == 0,
        "{all:?}"
    );
    assert!(
        !all.iter()
            .any(|t| t.contains("Flaming") || t.contains("Bear")),
        "nothing named: {all:?}"
    );
    assert_eq!(carried(&w, "crystal_red"), 0);
}

#[test]
fn a_salvage_with_affix_checks_marks_the_trained_enchanter() {
    let mut w = world(9);
    plain_marks(&mut w);
    trained(&mut w, "enchanting", Some(10));
    let sword = magic_item(
        &w,
        "long_sword",
        (Rarity::Magic, 5),
        &[("flaming", 2)],
        true,
    );
    gives_stack(&mut w, sword);
    w.apply(&Action::Salvage { item: 0 });
    assert!(skill_marks(&w, "enchanting") > Some(0));
}

/// A Rare long sword of item level `level`, salvaged untrained, its rare material's chance
/// draw rigged to come up (`comes`) or not, and its pick to name the first material.
fn salvage_rare(level: u8, comes: bool) -> World {
    let affixes = [("flaming", 2), ("of_the_bear", 1)];
    salvage(
        |w| magic_item(w, "long_sword", (Rarity::Rare, level), &affixes, true),
        |w, _| {
            let rare = w.content.crystals().rare.clone();
            let label = "crystal/rare_salvage/player";
            let at = w.state.time.seconds() + salvage_seconds(w);
            crate::test_support::rig_all_at(w, at, [label, label], |[mut c, mut pick]| {
                c.chance(u32::from(rare.salvage_chance)) == comes
                    && pick.index(rare.materials.len()) == 0
            });
        },
    )
}

/// The rare materials left, counted.
fn rare_left(w: &World) -> u32 {
    carried(w, "heart_crystal") + carried(w, "soul_fetter")
}

#[test]
fn a_rare_of_the_salvage_level_leaves_a_rare_material_when_its_chance_comes_up() {
    let w = salvage_rare(FIXTURE.crystals().rare.salvage_level, true);
    let first = FIXTURE.crystals().rare.materials[0];
    assert_eq!(carried(&w, &FIXTURE.object(first).id), 1);
    assert_eq!(rare_left(&w), 1);
}

#[test]
fn a_rare_whose_chance_fails_leaves_no_rare_material() {
    let w = salvage_rare(FIXTURE.crystals().rare.salvage_level, false);
    assert_eq!(rare_left(&w), 0);
}

#[test]
fn below_the_salvage_level_a_rare_never_leaves_a_rare_material() {
    let w = salvage_rare(FIXTURE.crystals().rare.salvage_level - 1, true);
    assert_eq!(rare_left(&w), 0);
}
