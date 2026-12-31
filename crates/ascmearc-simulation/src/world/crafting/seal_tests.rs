//! Seals and the rare materials (`world/crafting/seal.rs`): a seal shuts its
//! family out of the roll and costs a crystal of the colour and half an hour; its refusals; the
//! wizard's seal steps narrowed by the crystal and the item; the heart-crystal on a rare's
//! Quicken; the soul-fetter on Recast with the affix kept; the dialog's words; and a replay.

use super::super::enchant::EnchantBand;
use super::super::enchant::tests::enchant_out;
use crate::content::Rarity;
use crate::magic::{Magic, Quality};
use crate::object::Stack;
use crate::test_support::{
    Scene, gives, gives_stack, last_text as last, magic_item, object, recipe, refuses,
    replays_and_saves, run as apply, scene, times_said, trained,
};
use crate::world::crafting::rigged::at_bench;
use crate::world::*;

/// A room, a long sword and four red crystals east of the player. A wizard is always trained in
/// Enchanting, for the replay.
fn bench() -> Scene {
    scene(
        "
#########
#.......#
#.@.....#
#.......#
#########",
    )
    .level("ambient = [120, 120, 120, 0]")
    .level("[[item]]\nat = [3, 2]\nobject = \"long_sword\"")
    .level("[[item]]\nat = [3, 2]\nobject = \"crystal_red\"\ncount = 4")
    .edit(
        "classes",
        "enchanting = { chance = 30,",
        "enchanting = { chance = 100,",
    )
}

/// The room; the player carries nothing, Enchanting 100, every score 10, `seed` their fate.
fn world(seed: u64) -> World {
    let mut w = at_bench(bench(), false, seed);
    trained(&mut w, "enchanting", Some(100));
    w
}

/// `count` crystals of `colour`, at the end of the pack.
fn crystals(w: &mut World, colour: &str, count: u32) {
    gives(w, &format!("crystal_{colour}"), count);
}

/// A Masterwork long sword (it holds four) with `affixes`, magic or `rare`, identified, at the
/// end of the pack.
fn sword(w: &mut World, affixes: &[&str], rare: bool) {
    let affixes: Vec<_> = affixes.iter().map(|id| (*id, 1)).collect();
    let rarity = if rare { Rarity::Rare } else { Rarity::Magic };
    let sword = magic_item(w, "long_sword", (rarity, 1), &affixes, true);
    gives_masterwork(w, sword);
}

/// A plain Masterwork long sword at the end of the pack.
fn plain_sword(w: &mut World) {
    let sword = Stack::one(object(w, "long_sword"));
    gives_masterwork(w, sword);
}

fn gives_masterwork(w: &mut World, mut stack: Stack) {
    let worked = Quality::Masterwork.worked(w.content.object(stack.object));
    stack.set_worked(worked.expect("arms"));
    gives_stack(w, stack);
}

/// The index of family `category` in `[[family]]` (a seal's pick).
fn family(w: &World, category: &str) -> usize {
    let table = w.content.crystals();
    (table.families.iter())
        .position(|(c, _)| c == category)
        .expect(category)
}

/// The magic of pack stack `at`, checked as a save would be.
fn checked(w: &World, at: usize) -> Magic {
    let stack = &w.state.player().inventory[at];
    let magic = stack.magic().expect("magic").clone();
    let def = w.content.object(stack.object);
    magic.check(def, &w.content).expect("Magic::check holds");
    magic
}

#[test]
fn a_sealed_work_spends_a_crystal_for_each_seal() {
    let mut w = world(1);
    plain_sword(&mut w); // a
    crystals(&mut w, "red", 4); // b
    let seals = ["physical_damage", "fire_damage", "critical_chance"].map(|c| family(&w, c));
    let picks = [
        Some(0),
        Some(1),
        Some(seals[0]),
        Some(seals[1]),
        Some(seals[2]),
    ];
    enchant_out(&mut w, "kindle", &picks, EnchantBand::Made);
    assert_eq!(w.state.player().inventory.len(), 1, "all four spent");
}

#[test]
fn each_seal_costs_a_crystal_of_the_colour_and_half_an_hour() {
    let mut w = world(3);
    plain_sword(&mut w); // a
    crystals(&mut w, "red", 4); // b
    let (fire, crit) = (family(&w, "fire_damage"), family(&w, "critical_chance"));
    let plan = (w.perception())
        .craft_plan_en(
            recipe(&w, "kindle"),
            &[Some(0), Some(1), Some(fire), Some(crit)],
        )
        .expect("a plan");
    assert_eq!(
        plan.uses,
        "a red crystal and two more red crystals, sealing out fire and the critical"
    );
    assert_eq!(plan.time, "about 2 hours");
    let start = w.state.time;
    apply(&mut w, &format!("craft:kindle:a,b,{fire},{crit}"));
    assert_eq!(w.state.time.since(start).as_seconds(), 3600 + 2 * 1800);
    let left = &w.state.player().inventory;
    let red = left.iter().find(|s| s.object != left[0].object);
    assert_eq!(red.map(|s| s.count), Some(1), "three of the four spent");
}

#[test]
fn a_seal_is_refused_with_no_time_where_it_cannot_hold() {
    let mut w = world(1);
    plain_sword(&mut w); // a
    crystals(&mut w, "red", 2); // b
    sword(&mut w, &["sharp"], false); // c
    crystals(&mut w, "blue", 1); // d
    let fire = family(&w, "fire_damage");
    let mana = family(&w, "mana");
    let damage = family(&w, "physical_damage");
    let crit = family(&w, "critical_chance");
    for (picks, line) in [
        (
            format!("craft:kindle:a,b,{mana}"),
            "The red crystal holds nothing of mana.".to_string(),
        ),
        (
            format!("craft:kindle:a,b,{fire},{fire}"),
            "You have sealed that already.".into(),
        ),
        (
            format!("craft:quicken:c,b,{damage}"),
            "There is nothing to seal there.".into(),
        ),
        (
            format!("craft:kindle:a,b,{fire},{crit}"),
            "You carry too few crystals for the seals.".into(),
        ),
        (
            "craft:kindle:a,b,999".into(),
            "There is no such seal.".into(),
        ),
        (
            "craft:kindle:a,b,-,-,-,0".into(),
            "That is more than the work takes.".into(),
        ),
    ] {
        refuses(&mut w, &picks, &line);
    }
    // A blue crystal seals mana, but each seal takes one more from the stack picked.
    apply(&mut w, &format!("craft:kindle:a,d,{mana}"));
    assert_eq!(last(&w), "You carry too few crystals for the seals.");
    crystals(&mut w, "blue", 1); // e: two blue crystals, one stack each
    apply(&mut w, &format!("craft:kindle:a,d,{mana}"));
    assert_eq!(last(&w), "You carry too few crystals for the seals.");
}

#[test]
fn the_seal_steps_follow_the_crystal_and_the_item() {
    let mut w = world(1);
    sword(&mut w, &["sharp"], false); // a
    crystals(&mut w, "red", 2); // b
    crystals(&mut w, "blue", 1); // c
    let damage = word(&w.content, "physical_damage");
    let view = w.perception();
    let quicken = recipe(&w, "quicken");
    let words = |picks: &[Option<usize>], step: usize| -> Vec<String> {
        (view.craft_steps_given(quicken, picks)[step].options.iter())
            .map(|o| o.short.clone())
            .collect()
    };
    let steps = view.craft_steps_given(quicken, &[]);
    assert_eq!(
        (steps.iter().map(|s| s.label_en())).collect::<Vec<_>>(),
        ["item", "crystal", "seal", "second seal", "third seal"]
    );
    // Before a crystal is picked, every colour carried; then the red's alone.
    let all = words(&[], 2);
    assert!(all.iter().any(|w| w == "mana") && all.iter().any(|w| w == "fire"));
    let red = words(&[Some(0), Some(1)], 2);
    assert!(!red.iter().any(|w| w == "mana"), "{red:?}");
    assert!(red.iter().any(|w| w == "fire"), "{red:?}");
    // The sword has its physical damage: nothing to seal there.
    assert!(!red.contains(&damage), "{red:?}");
    // A family sealed already is not offered again.
    let fire = family(&w, "fire_damage");
    let second = words(&[Some(0), Some(1), Some(fire)], 3);
    assert!(!second.iter().any(|w| w == "fire"), "{second:?}");
    let mut sorted = red.clone();
    sorted.sort();
    assert_eq!(red, sorted, "in words, in order");
}

fn word(content: &Content, category: &str) -> String {
    let table = content.crystals();
    table.family_word(category).expect(category).to_string()
}

/// A rare of three affixes (a: room for one more) and a red crystal (b).
fn rare_and_red() -> World {
    let mut w = world(1);
    sword(&mut w, &["sharp", "flaming", "of_the_bear"], true);
    crystals(&mut w, "red", 1);
    w
}

#[test]
fn a_rares_quicken_without_a_heart_crystal_is_refused_with_no_time() {
    let mut w = rare_and_red();
    refuses(
        &mut w,
        "craft:quicken:a,b",
        "A rare takes a heart-crystal beside the crystal, and you have none.",
    );
}

#[test]
fn a_rares_quicken_says_it_takes_a_heart_crystal() {
    let mut w = rare_and_red();
    gives(&mut w, "heart_crystal", 1); // c
    let plan = (w.perception())
        .craft_plan_en(recipe(&w, "quicken"), &[Some(0), Some(1)])
        .expect("a plan");
    assert_eq!(plan.uses, "a red crystal and a heart-crystal");
}

#[test]
fn a_rares_quicken_made_holds_one_more_and_spends_both_crystals() {
    let mut w = rare_and_red();
    gives(&mut w, "heart_crystal", 1);
    enchant_out(&mut w, "quicken", &[Some(0), Some(1)], EnchantBand::Made);
    let magic = checked(&w, 0);
    assert_eq!(magic.affixes.len(), 4);
    assert_eq!(magic.rarity, Rarity::Rare);
    assert_eq!(magic.name.as_deref(), Some("Grim Bite"));
    assert_eq!(w.state.player().inventory.len(), 1, "both spent");
    assert!(
        times_said(
            &w,
            "The Grim Bite takes the red crystal's glow and the heart-crystal's, and holds more."
        ) > 0
    );
}

/// Failed, the heart-crystal goes too; the rare as it was.
#[test]
fn a_rares_quicken_failed_spends_the_heart_crystal_too() {
    let mut w = rare_and_red();
    gives(&mut w, "heart_crystal", 1);
    enchant_out(&mut w, "quicken", &[Some(0), Some(1)], EnchantBand::Failed);
    assert_eq!(checked(&w, 0).affixes.len(), 3);
    assert_eq!(w.state.player().inventory.len(), 1);
    assert!(times_said(&w, "The heart-crystal goes dark with it.") > 0);
}

/// A rare of two prefixes and two suffixes holds no more.
#[test]
fn a_full_rare_takes_no_quicken() {
    let mut w = world(1);
    sword(
        &mut w,
        &["sharp", "flaming", "of_the_bear", "of_precision"],
        true,
    );
    crystals(&mut w, "red", 1);
    gives(&mut w, "heart_crystal", 1);
    apply(&mut w, "craft:quicken:a,b");
    assert_eq!(last(&w), "It holds all it can.");
}

/// A sword of Sharp and the Bear (a), a red crystal (b), and, `fettered`, a soul-fetter (c).
fn recast(fettered: bool) -> World {
    let mut w = world(1);
    sword(&mut w, &["sharp", "of_the_bear"], false);
    crystals(&mut w, "red", 1);
    if fettered {
        gives(&mut w, "soul_fetter", 1);
    }
    w
}

/// Recast's picks: the item, the crystal, three seals, and the affix kept.
fn keeping(affix: usize) -> [Option<usize>; 6] {
    [Some(0), Some(1), None, None, None, Some(affix)]
}

#[test]
fn a_soul_fetter_keeps_one_affix_through_a_recast() {
    let mut w = recast(true);
    let kept = checked(&w, 0).affixes[1].clone();
    enchant_out(&mut w, "recast", &keeping(1), EnchantBand::Made);
    let magic = checked(&w, 0);
    assert_eq!(magic.affixes.len(), 2);
    assert_eq!(magic.affixes[1], kept, "the suffix kept exactly");
    assert_eq!(w.state.player().inventory.len(), 1, "both spent");
    let line = "The soul-fetter holds one enchantment fast: of the Bear.";
    assert_eq!(times_said(&w, line), 1);
}

#[test]
fn a_failed_recast_spends_the_fetter_too() {
    let mut w = recast(true);
    enchant_out(&mut w, "recast", &keeping(0), EnchantBand::Failed);
    assert_eq!(w.state.player().inventory.len(), 1);
    assert_eq!(times_said(&w, "The soul-fetter crumbles to nothing."), 1);
}

#[test]
fn a_recast_keeps_nothing_without_a_fetter_or_an_affix_to_spare() {
    let mut w = recast(false);
    let line = "You have no soul-fetter to keep it with.";
    refuses(&mut w, "craft:recast:a,b,-,-,-,a", line);
    let mut w = recast(true);
    sword(&mut w, &["sharp"], false); // d
    for (work, line) in [
        ("craft:recast:a,b,-,-,-,c", "There is no such magic in it."),
        (
            "craft:recast:d,b,-,-,-,a",
            "Nothing would be left to recast.",
        ),
    ] {
        refuses(&mut w, work, line);
    }
}

/// The wizard asks for the affix kept only while a fetter is carried, last.
#[test]
fn the_wizard_asks_for_the_affix_a_fetter_keeps() {
    let w = recast(true);
    let view = w.perception();
    let steps = view.craft_steps_given(recipe(&w, "recast"), &[Some(0)]);
    let affix = steps.last().expect("a step");
    assert_eq!(affix.label_en(), "affix kept");
    let names: Vec<&str> = affix.options.iter().map(|o| o.short.as_str()).collect();
    assert_eq!(names, ["Sharp", "of the Bear"]);
    let plan = view.craft_plan_en(recipe(&w, "recast"), &keeping(0));
    let uses = "a red crystal and a soul-fetter (keeping Sharp)";
    assert_eq!(plan.expect("a plan").uses, uses);
    let w = recast(false);
    let view = w.perception();
    let steps = view.craft_steps_given(recipe(&w, "recast"), &[Some(0)]);
    assert_ne!(steps.last().expect("a step").label_en(), "affix kept");
}

#[test]
fn imbues_seals_are_paid_by_the_first_crystal_of_their_colour() {
    let mut w = world(1);
    plain_sword(&mut w); // a: holds four
    crystals(&mut w, "red", 1); // b
    crystals(&mut w, "blue", 3); // c
    let mana = family(&w, "mana");
    let fire = family(&w, "fire_damage");
    let plan = (w.perception())
        .craft_plan_en(
            recipe(&w, "imbue"),
            &[Some(0), Some(1), Some(2), Some(2), Some(mana)],
        )
        .expect("a plan");
    assert_eq!(
        plan.uses,
        "a red crystal, a blue crystal, a blue crystal, and one more blue crystal, sealing out mana"
    );
    // Fire is the red's alone, and the red stack has nothing to spare.
    let refused = (w.perception()).craft_plan_en(
        recipe(&w, "imbue"),
        &[Some(0), Some(1), Some(2), Some(2), Some(fire)],
    );
    assert_eq!(
        refused,
        Err("You carry too few crystals for the seals.".to_string())
    );
    let picks = [Some(0), Some(1), Some(2), Some(2), Some(mana)];
    enchant_out(&mut w, "imbue", &picks, EnchantBand::Made);
    assert_eq!(w.state.player().inventory.len(), 1, "all four spent");
}

#[test]
fn a_sealed_kindle_replays() {
    let w = bench().character("human,wizard").seed(5).world();
    let mut picked = w.clone();
    apply(&mut picked, "move:E pickup");
    let find = |name: &str| {
        (picked.state.player().inventory.iter())
            .position(|s| picked.lore().title(s) == name)
            .expect(name)
    };
    let actions = format!(
        "move:E pickup craft:kindle:{},{},{},{} wait",
        find("long sword"),
        find("red crystal"),
        family(&w, "physical_damage"),
        family(&w, "strength")
    );
    let start = picked.state.time;
    let (w, _) = replays_and_saves(w, &actions);
    let took = w.state.time.since(start).as_seconds();
    assert!(took >= 3600 + 2 * 1800, "{}", last(&w));
}
