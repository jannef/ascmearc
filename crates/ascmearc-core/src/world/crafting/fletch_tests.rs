//! Fletching on the recipes (docs/dev/crafting.md "Arrows and bolts"; #1021,
//! #1336): the arrows and bolts of Woodcraft (`count = "fletch"`), headed by a metal arrowhead, a
//! bone shard, a flint block, or nothing (brittle); the arrowheads of Metalcraft; the sling stones
//! and the flaming arrows; wood free in the woods; the knife and the launcher; the ranger's
//! Fletcher; the marks; and a replay.

use super::rigged::{recipe_seconds, rig_recipe};
use crate::ability::Ability;
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{ContentFiles, ObjectId};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::replay::Replay;
use crate::skills::{SkillId, Trained};
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last_text as last_message};
use crate::world::*;
use crate::world::{CraftStepKind, RecipeLack};
use std::sync::LazyLock;

/// A hall with an anvil at (5, 2), the player beside it at (4, 3), and at `k` a kobold, when
/// asked for.
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
#.......k.#
###########
";

/// The built-in content with [`ROOM`] twice: with no one in it, and with a kobold.
static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    for (name, k) in [
        ("test_alone", "\"floor\""),
        (
            "test_watched",
            "{ terrain = \"floor\", creature = \"kobold\" }",
        ),
    ] {
        files.insert(
            &format!("levels/{name}.toml"),
            &format!(
                "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
                 [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
                 \"A\" = \"anvil\"\n\"k\" = {k}\n"
            ),
        );
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!(
                "name = \"T\"\nstart_level = \"{name}\"\n\
                 character = {{ race = \"human\", gender = \"female\", class = \"commoner\" }}\n"
            ),
        );
    }
    Arc::new(Content::load(&files).expect("fixture content is valid"))
});

/// A hall with no one in it, or with a kobold in sight. The player is a human commoner carrying
/// nothing, every score 10 (a modifier of 0), trained in Woodcraft at 1 (the least, which adds
/// nothing to a batch's count; the untrained make none, #1387), `seed` their fate.
fn world(kobold: bool, seed: u64) -> World {
    let scenario = if kobold { "test_watched" } else { "test_alone" };
    let mut w = World::new(FIXTURE.clone(), scenario, Some(seed)).expect("world");
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    set_skill(&mut w, "woodcraft", Some(1));
    w
}

fn object(w: &World, id: &str) -> ObjectId {
    w.content.object_id(id).expect(id)
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content.skill_id(id).expect(id)
}

/// The player trained in skill `id` at `value` (`None`: untrained).
fn set_skill(w: &mut World, id: &str, value: Option<u16>) {
    let id = skill(w, id);
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
    if let Some(value) = value {
        all.push((
            id,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    *skills = all.into_iter().collect();
    drop(edit);
}

/// `stack` at the end of the pack; its position.
fn carry(w: &mut World, stack: Stack) -> usize {
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).inventory.push(stack, &content);
    me.inventory.len() - 1
}

/// One of object `id` into the pack, at its end.
fn give(w: &mut World, id: &str) -> usize {
    let stack = Stack::one(object(w, id));
    carry(w, stack)
}

/// `count` pieces of `material`: ingots, billets, shards, blocks.
fn pieces(w: &mut World, material: &str, count: u32) -> usize {
    let m = w.content.material_id(material).expect(material);
    let stack = crate::piece::make(&w.content, m, count).expect("pieces");
    carry(w, stack)
}

/// `count` arrowheads of `metal`.
fn arrowheads(w: &mut World, metal: &str, count: u32) -> usize {
    let content = w.content.clone();
    let m = content.material_id(metal).expect(metal);
    let mut stack = Stack::new(object(w, "arrowhead"), count);
    if metal != "iron" {
        stack = stack.with_parts(vec![ItemPart::material(&content, None, m)]);
    }
    carry(w, stack)
}

/// Object `id` ready in the missile weapon slot.
fn ready(w: &mut World, id: &str) {
    let content = w.content.clone();
    let item = give(w, id);
    let slot = w.content.slot_id("missile_weapon").expect("slot");
    w.edit_player().inventory.put_on(&[slot], item, &content);
}

/// A knife in the pack, and `launcher` ready.
fn equipped(kobold: bool, seed: u64, launcher: &str) -> World {
    let mut w = world(kobold, seed);
    give(&mut w, "knife");
    ready(&mut w, launcher);
    w
}

/// Every score `score`: a modifier far above (60) or below (1) any roll's reach.
fn scores(w: &mut World, score: u8) {
    w.edit_player().stats = Stats::new(PerStat::splat(score), PerStat::splat(score));
}

fn count_of(w: &World, id: &str) -> u32 {
    let id = object(w, id);
    (w.state.player().inventory.iter())
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

/// The pack as the inventory lists it.
fn pack(w: &World) -> Vec<String> {
    let lore = w.lore();
    (w.state.player().inventory.iter())
        .map(|s| lore.describe(s))
        .collect()
}

/// Recipe `id`'s row on its profession's screen: whether it is listed, and why it cannot be
/// made now.
fn row(w: &World, id: &str) -> Option<Option<RecipeLack>> {
    let recipe = w.content.recipes().id(id).expect(id);
    let def = w.content.recipe(recipe);
    (w.perception().recipes(def.skill).into_iter())
        .find(|r| r.id == recipe)
        .map(|r| r.unavailable)
}

fn takes(w: &World, id: &str) -> String {
    let recipe = w.content.recipes().id(id).expect(id);
    let def = w.content.recipe(recipe);
    (w.perception().recipes(def.skill).into_iter())
        .find(|r| r.id == recipe)
        .map(|r| crate::test_support::english_of(&w.content, &r.takes))
        .expect("listed")
}

/// Applies `craft:ID:PICKS` (action text); the seconds it took.
fn craft(w: &mut World, text: &str) -> u64 {
    let start = w.state.time;
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
    }
    w.state.time.since(start).as_seconds()
}

/// The arrows recipe's steps as the wizard lists them.
fn steps(w: &World, id: &str) -> Vec<crate::world::CraftStep> {
    let recipe = w.content.recipes().id(id).expect(id);
    w.perception().craft_steps(recipe)
}

#[test]
fn the_head_step_lists_arrowheads_then_shards_and_blocks_then_none() {
    let mut w = equipped(false, 1, "short_bow");
    // The bow and the knife come first: positions 0 and 1.
    pieces(&mut w, "flint", 1); // c
    arrowheads(&mut w, "steel", 20); // d
    pieces(&mut w, "bone", 2); // e
    pieces(&mut w, "hardwood", 1); // f
    pieces(&mut w, "steel", 1); // g: no head
    let steps = steps(&w, "arrows");
    assert_eq!(steps.len(), 2, "the head, then the shaft: {steps:?}");
    let head = &steps[0];
    assert_eq!(
        (head.kind, head.label_en()),
        (CraftStepKind::Sources, "head")
    );
    assert!(head.optional, "None may be chosen");
    let options: Vec<(usize, &str, u32, bool)> = (head.options.iter())
        .map(|o| (o.at, o.short.as_str(), o.takes, o.each))
        .collect();
    assert_eq!(
        options,
        [
            (3, "steel", 1, true),
            (2, "flint", 1, false),
            (4, "bone", 1, false)
        ],
        "arrowheads, then the shards and blocks as carried; never an ingot"
    );
    let shaft = &steps[1];
    assert_eq!(
        (shaft.kind, shaft.label_en()),
        (CraftStepKind::Stock, "shaft")
    );
    assert_eq!(shaft.options.len(), 1);
    assert_eq!(shaft.options[0].at, 5);
    // The arrowheads are the head's, never a step of their own.
    assert!(steps.iter().all(|s| s.kind != CraftStepKind::Input));
}

/// A batch of `recipe` with `picks` made by a check that cannot fail (every score 60).
fn sure_batch(w: &mut World, text: &str) {
    scores(w, 60);
    let seconds = craft(w, text);
    assert_eq!(seconds, 600, "{text}: {}", last_message(w));
}

#[test]
fn fletching_trains_dexterity() {
    let mut w = equipped(false, 2, "short_bow");
    let c = arrowheads(&mut w, "steel", 20);
    let d = pieces(&mut w, "hardwood", 1);
    let spent = w.start_craft("arrows", &[Some(c), Some(d)]);
    assert_eq!(
        super::work::stat_of(&w, spent),
        Some(crate::stats::Stat::Dexterity)
    );
}

#[test]
fn a_metal_arrowhead_heads_one_arrow_and_gives_it_its_metal() {
    let mut w = equipped(false, 2, "short_bow");
    arrowheads(&mut w, "steel", 20); // c
    pieces(&mut w, "hardwood", 1); // d
    sure_batch(&mut w, "craft:arrows:c,d");
    let made = count_of(&w, "arrow");
    assert!((1..=4).contains(&made), "1d4 at Woodcraft 1: {made}");
    assert_eq!(count_of(&w, "arrowhead"), 20 - made, "one an arrow");
    assert_eq!(count_of(&w, "piece"), 0, "the billet is spent");
    let arrows = (w.state.player().inventory.iter())
        .find(|s| s.object == object(&w, "arrow"))
        .expect("made");
    let parts: Vec<&str> = (arrows.parts(&w.content).iter())
        .map(|p| w.content.material(p.material).id.as_str())
        .collect();
    assert_eq!(
        parts,
        ["steel", "hardwood"],
        "the head's metal, the shaft's wood"
    );
    assert!(
        last_message(&w).starts_with("You make "),
        "{}",
        last_message(&w)
    );
}

#[test]
fn a_shard_or_a_block_heads_the_whole_batch_and_is_spent_once() {
    for (material, name) in [("bone", "bone"), ("flint", "flint")] {
        let mut w = equipped(false, 3, "short_bow");
        set_skill(&mut w, "woodcraft", Some(100)); // 5 to 8 a batch
        pieces(&mut w, material, 2); // c
        pieces(&mut w, "wood", 1); // d
        sure_batch(&mut w, "craft:arrows:c,d");
        let made = count_of(&w, "arrow");
        assert!((5..=8).contains(&made), "{made}");
        let left = pack(&w);
        assert!(
            left.iter().any(|s| s.contains(&format!("{name} "))),
            "{left:?}"
        );
        let shard = w.content.material_id(material).expect(material);
        let kept: u32 = (w.state.player().inventory.iter())
            .filter(|s| super::craft::stack_material(&w.content, s) == Some(shard))
            .map(|s| s.count)
            .sum();
        assert_eq!(kept, 1, "one of two spent: {left:?}");
    }
}

#[test]
fn flint_tipped_and_bone_tipped_arrows_are_their_own_goods_and_flint_strikes_as_flint() {
    let mut w = equipped(false, 4, "short_bow");
    pieces(&mut w, "flint", 1); // c
    pieces(&mut w, "bone", 1); // d
    pieces(&mut w, "wood", 2); // e
    sure_batch(&mut w, "craft:arrows:c,e");
    // The flint block is gone (c): the bone is c now, the wood d.
    sure_batch(&mut w, "craft:arrows:c,d");
    let arrow = object(&w, "arrow");
    let stacks: Vec<&Stack> = (w.state.player().inventory.iter())
        .filter(|s| s.object == arrow)
        .collect();
    assert_eq!(stacks.len(), 2, "they do not stack: {:?}", pack(&w));
    let content = &w.content;
    let def = content.object(arrow);
    let flint = (stacks.iter())
        .find(|s| s.parts(content)[0].material == content.material_id("flint").expect("flint"))
        .expect("flint-headed");
    let (hit, damage) = crate::variant::weapon(def, &flint.parts(content), content);
    let iron = content.material(content.material_id("iron").expect("iron"));
    let stone = content.material(content.material_id("flint").expect("flint"));
    let (iron_hit, iron_damage) = iron.weapon().expect("iron strikes");
    let (flint_hit, flint_damage) = stone.weapon().expect("flint strikes");
    assert_eq!(
        (hit, damage),
        (flint_hit - iron_hit, flint_damage - iron_damage)
    );
    assert_ne!((hit, damage), (0, 0), "flint is not iron");
}

#[test]
fn no_head_makes_brittle_arrows_of_the_shafts_wood() {
    let mut w = equipped(false, 5, "short_bow");
    pieces(&mut w, "hardwood", 1); // c
    sure_batch(&mut w, "craft:arrows:-,c");
    let made = count_of(&w, "brittle_arrow");
    assert!(made > 0 && count_of(&w, "arrow") == 0, "{:?}", pack(&w));
    let brittle = (w.state.player().inventory.iter())
        .find(|s| s.object == object(&w, "brittle_arrow"))
        .expect("made");
    let hardwood = w.content.material_id("hardwood").expect("hardwood");
    assert_eq!(brittle.parts(&w.content)[0].material, hardwood);
    // Even a master of Woodcraft, or a ranger: no heads, no plain arrows.
    let mut w = equipped(false, 5, "short_bow");
    set_skill(&mut w, "woodcraft", Some(200));
    w.player_takes("fletcher", None);
    pieces(&mut w, "wood", 1);
    scores(&mut w, 60);
    assert_eq!(craft(&mut w, "craft:arrows:-,c"), 300, "Fletcher's half");
    assert_eq!(
        last_message(&w),
        "You make 11 brittle arrows.",
        "what a billet covers"
    );
    assert_eq!(count_of(&w, "arrow"), 0);
    assert!(count_of(&w, "brittle_arrow") > 0);
}

#[test]
fn bolts_are_the_twin_for_a_crossbow() {
    let mut w = equipped(false, 6, "crossbow");
    // A crossbow ready: arrows greyed, bolts not.
    pieces(&mut w, "flint", 1); // c
    pieces(&mut w, "wood", 3); // d
    assert_eq!(
        row(&w, "arrows"),
        Some(Some(RecipeLack::Launcher(object(&w, "arrow"))))
    );
    assert_eq!(
        crate::test_support::english_of(
            &w.content,
            &RecipeLack::Launcher(object(&w, "arrow")).reason(&w.content)
        ),
        "no bow ready"
    );
    assert_eq!(row(&w, "bolts"), Some(None));
    assert!(
        takes(&w, "bolts").contains("a crossbow ready"),
        "{}",
        takes(&w, "bolts")
    );
    sure_batch(&mut w, "craft:bolts:c,d");
    assert!(count_of(&w, "bolt") > 0, "{:?}", pack(&w));
    assert_eq!(count_of(&w, "piece"), 2, "a billet for up to four bolts");
    sure_batch(&mut w, "craft:bolts:-,c");
    assert!(count_of(&w, "brittle_bolt") > 0);
    // Refused with no time with a bow ready.
    let mut w = equipped(false, 6, "short_bow");
    pieces(&mut w, "wood", 1);
    assert_eq!(craft(&mut w, "craft:bolts:-,c"), 0);
    assert_eq!(last_message(&w), "You have no crossbow ready.");
}

/// #1387: every recipe is its skill's. Untrained in Woodcraft, with all a batch takes, the
/// player has no Woodcraft row and makes no arrows, bolts, or sling stones, taking no time.
#[test]
fn the_untrained_make_no_arrows_bolts_or_sling_stones() {
    let mut w = equipped(false, 2, "short_bow");
    pieces(&mut w, "wood", 1); // c
    pieces(&mut w, "stone", 1); // d
    set_skill(&mut w, "woodcraft", None);
    let wood = skill(&w, "woodcraft");
    assert!(w.perception().recipes(wood).is_empty());
    let own = w.perception().abilities();
    assert!(!own.iter().any(|o| o.ability == Ability::Profession(wood)));
    for text in [
        "craft:arrows:-,c",
        "craft:bolts:-,c",
        "craft:sling_stones:d",
    ] {
        assert_eq!(craft(&mut w, text), 0, "{text}");
        assert_eq!(last_message(&w), "You are not trained in Woodcraft.");
    }
    assert_eq!(count_of(&w, "piece"), 2, "nothing spent");
    // Trained, the same pack makes a batch.
    set_skill(&mut w, "woodcraft", Some(1));
    sure_batch(&mut w, "craft:arrows:-,c");
    assert!(count_of(&w, "brittle_arrow") > 0, "{:?}", pack(&w));
}

#[test]
fn the_knife_and_the_launcher_are_asked_for_with_no_time() {
    let mut w = world(false, 7);
    pieces(&mut w, "wood", 1); // a
    assert_eq!(
        row(&w, "arrows"),
        Some(Some(RecipeLack::Knife)),
        "the trained have it"
    );
    assert_eq!(craft(&mut w, "craft:arrows:-,a"), 0);
    assert_eq!(last_message(&w), "You have no knife.");
    give(&mut w, "dagger"); // a dagger in the pack is a knife
    assert_eq!(
        row(&w, "arrows"),
        Some(Some(RecipeLack::Launcher(object(&w, "arrow"))))
    );
    assert_eq!(craft(&mut w, "craft:arrows:-,a"), 0);
    assert_eq!(last_message(&w), "You have no bow ready.");
    // A sling shoots stones, a bow in the pack is not ready.
    ready(&mut w, "sling");
    assert!(matches!(
        row(&w, "arrows"),
        Some(Some(RecipeLack::Launcher(_)))
    ));
    let mut w = world(false, 7);
    give(&mut w, "knife");
    give(&mut w, "short_bow");
    assert!(matches!(
        row(&w, "arrows"),
        Some(Some(RecipeLack::Launcher(_)))
    ));
    // Ready, with no wood: "no wood to hand".
    let mut w = equipped(false, 7, "short_bow");
    let lack = row(&w, "arrows").flatten().expect("no wood");
    assert_eq!(
        crate::test_support::english_of(&w.content, &lack.reason(&w.content)),
        "no wood to hand"
    );
    pieces(&mut w, "wood", 1);
    assert_eq!(row(&w, "arrows"), Some(None));
    let wood = skill(&w, "woodcraft");
    assert!(
        (w.perception().abilities().iter()).any(|a| a.ability == Ability::Profession(wood)),
        "Woodcraft is listed as its profession"
    );
    for knife in ["dagger", "stiletto", "knife"] {
        assert!(w.content.is_knife(object(&w, knife)), "{knife}");
    }
    assert!(!w.content.is_knife(object(&w, "short_sword")));
}

#[test]
fn the_row_says_what_a_batch_takes() {
    let w = equipped(false, 8, "short_bow");
    assert_eq!(
        takes(&w, "arrows"),
        "an arrowhead for each made or a shard or a block of flint or obsidian, a billet, a \
         knife, a bow ready, about 10 minutes"
    );
    assert_eq!(
        takes(&w, "sling_stones"),
        "a block of stone, about 10 minutes"
    );
    assert_eq!(
        takes(&w, "flaming_arrows"),
        "an arrow for each made, a flask of oil, about 10 minutes"
    );
}

#[test]
fn the_margin_scales_the_count_by_the_bands() {
    use super::craft_make::batch_made;
    let settings = BUILTIN.recipes().settings();
    for (margin, made) in [(5, 5), (0, 5), (-1, 3), (-3, 3), (-4, 1), (-6, 1), (-7, 0)] {
        assert_eq!(batch_made(settings, margin, 5), made, "margin {margin}");
    }
}

/// So low a margin no batch is made (failed by more than `one_within`): the spoiled batch says
/// so, and the billet is kept.
#[test]
fn a_spoiled_batch_says_so_and_a_single_billet_comes_back_whole() {
    let mut w = equipped(false, 0, "short_bow");
    pieces(&mut w, "wood", 1); // c
    let one_within = BUILTIN.recipes().settings().one_within;
    rig_recipe(&mut w, "arrows", &[None, Some(2)], -one_within - 1);
    craft(&mut w, "craft:arrows:-,c");
    assert_eq!(count_of(&w, "brittle_arrow"), 0);
    assert_eq!(last_message(&w), "You spoil the whole batch.");
    assert_eq!(count_of(&w, "piece"), 1, "a single billet comes back whole");
}

#[test]
fn arrowheads_are_forged_by_the_score_at_an_anvil() {
    let mut w = world(false, 9);
    set_skill(&mut w, "metalcraft", Some(10));
    pieces(&mut w, "steel", 2); // a
    assert_eq!(row(&w, "arrowheads"), Some(None), "beside the anvil");
    assert_eq!(
        takes(&w, "arrowheads"),
        "an ingot, an anvil, about 10 minutes"
    );
    sure_batch(&mut w, "craft:arrowheads:a");
    assert_eq!(count_of(&w, "arrowhead"), 20);
    assert_eq!(count_of(&w, "piece"), 1, "one ingot a batch");
    assert_eq!(last_message(&w), "You make 20 steel arrowheads.");
    let heads = (w.state.player().inventory.iter())
        .find(|s| s.object == object(&w, "arrowhead"))
        .expect("made");
    let steel = w.content.material_id("steel").expect("steel");
    assert_eq!(heads.parts(&w.content)[0].material, steel);
    // Metalcraft's alone: the untrained never see it.
    set_skill(&mut w, "metalcraft", None);
    assert_eq!(row(&w, "arrowheads"), None);
}

#[test]
fn sling_stones_need_no_knife() {
    let mut w = world(false, 10);
    pieces(&mut w, "stone", 1); // a
    assert_eq!(row(&w, "sling_stones"), Some(None), "no knife, no sling");
    sure_batch(&mut w, "craft:sling_stones:a");
    assert_eq!(count_of(&w, "sling_stone"), 10);
    assert_eq!(count_of(&w, "piece"), 0);
}

#[test]
fn flaming_arrows_take_an_arrow_each_and_a_flask_of_oil() {
    let mut w = world(false, 11);
    let arrows = Stack::new(object(&w, "arrow"), 12);
    carry(&mut w, arrows); // a
    give(&mut w, "flask_of_oil"); // b
    // Unknown, the oil is no input (#1383): refused, with no time.
    assert_eq!(craft(&mut w, "craft:flaming_arrows:a,b"), 0);
    assert_eq!(last_message(&w), "That will not do for the flasks of oil.");
    assert_eq!(count_of(&w, "flask_of_oil"), 1);
    let oil = object(&w, "flask_of_oil");
    w.learn_scroll(oil);
    sure_batch(&mut w, "craft:flaming_arrows:a,b");
    assert_eq!(count_of(&w, "flaming_arrow"), 10);
    assert_eq!(count_of(&w, "arrow"), 2, "one an arrow made");
    assert_eq!(count_of(&w, "flask_of_oil"), 0);
    // Fewer arrows, fewer made.
    let mut w = world(false, 11);
    let arrows = Stack::new(object(&w, "arrow"), 4);
    carry(&mut w, arrows);
    give(&mut w, "flask_of_oil");
    w.learn_scroll(oil);
    sure_batch(&mut w, "craft:flaming_arrows:a,b");
    assert_eq!(count_of(&w, "flaming_arrow"), 4);
    assert_eq!(count_of(&w, "arrow"), 0);
}

/// A level-one ranger with their kit, in `scenario`.
fn ranger(scenario: &str, seed: u64) -> World {
    let spec: CharacterSpec = "human,male,ranger".parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "healthy".into()]);
    World::start_run(
        BUILTIN.clone(),
        scenario,
        Some(seed),
        Some(&spec),
        None,
        true,
    )
    .expect("world")
}

#[test]
fn a_ranger_fletches_by_the_numbers_of_the_talent() {
    let r = ranger("showcase", 5);
    assert!(
        r.state.player().rare().talents.has("fletcher"),
        "a ranger's"
    );
    let numbers = (r.state.player().talent_mods(&r.content).craft.fletcher).expect("the effect");
    assert_eq!(
        (numbers.check, numbers.count_times, numbers.time_percent),
        (4, 2, 50)
    );
}

/// A bone-tipped batch of arrows (`craft:arrows:c,d`) made by a sure check (every score 60),
/// by a fletcher or not: the world ready to make it.
fn bone_batch(fletches: bool) -> World {
    let mut w = equipped(false, 0, "short_bow");
    if fletches {
        w.player_takes("fletcher", None);
    }
    pieces(&mut w, "bone", 1); // c
    pieces(&mut w, "wood", 2); // d
    scores(&mut w, 60);
    w
}

#[test]
fn a_fletcher_makes_arrows_in_half_the_time() {
    let mut plain = bone_batch(false);
    let mut fletcher = bone_batch(true);
    assert_eq!(craft(&mut plain, "craft:arrows:c,d"), 600);
    assert_eq!(craft(&mut fletcher, "craft:arrows:c,d"), 300);
}

/// The same count drawn, a fletcher makes twice as many.
#[test]
fn a_fletcher_makes_twice_the_count() {
    let made = |fletches: bool| {
        let mut w = bone_batch(fletches);
        let content = w.content.clone();
        let def = content.recipe(content.recipes().id("arrows").expect("arrows"));
        let share = super::fletch::share(&content, w.state.player(), def);
        let at = w.state.time.seconds() + recipe_seconds(&w, "arrows");
        crate::test_support::rig_all_at(&mut w, at, ["craft/count/player"], |[mut r]| {
            super::fletch::fletch_count(&mut r, &content, share) == 3
        });
        craft(&mut w, "craft:arrows:c,d");
        count_of(&w, "arrow")
    };
    assert_eq!((made(false), made(true)), (3, 6));
}

/// +4 on the check of a fletch.
#[test]
fn a_fletcher_adds_to_the_check() {
    let plain = bone_batch(false);
    let fletcher = bone_batch(true);
    let def = BUILTIN.recipe(BUILTIN.recipes().id("arrows").expect("arrows"));
    assert_eq!(fletcher.craft_modifier(def), plain.craft_modifier(def) + 4);
}

#[test]
fn wood_is_free_in_the_woods_and_a_billet_elsewhere() {
    // The generated forest area's glade: no shaft step, no billet, no "no wood to hand".
    let mut w = World::new(BUILTIN.clone(), "forest", Some(3)).expect("world");
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    give(&mut w, "knife");
    ready(&mut w, "short_bow");
    assert_eq!(row(&w, "arrows"), Some(None));
    let steps = steps(&w, "arrows");
    assert_eq!(steps.len(), 1, "the head alone: {steps:?}");
    assert!(
        !takes(&w, "arrows").contains("billet"),
        "{}",
        takes(&w, "arrows")
    );
    scores(&mut w, 60);
    craft(&mut w, "craft:arrows:-");
    let brittle = (w.state.player().inventory.iter())
        .find(|s| s.object == object(&w, "brittle_arrow"))
        .expect("made from what wood there is");
    let wood = w.content.material_id("wood").expect("wood");
    assert_eq!(brittle.parts(&w.content)[0].material, wood);
    // A sword's recipe is no arrow: wood is free only for those.
    let staff = (w.content.recipes().list.iter()).any(|r| {
        r.result.is_some()
            && !super::fletch::is_fletch(r)
            && r.parts.iter().any(|p| {
                super::fletch::part_free(
                    &w.content,
                    ((&w.state.campaign, w.state.seed), w.state.current()),
                    w.state.player(),
                    r,
                    p.part,
                )
            })
    });
    assert!(!staff);
}

#[test]
fn a_batch_trains_woodcraft_and_an_interruption_spends_nothing() {
    let mut w = equipped(false, 12, "short_bow");
    set_skill(&mut w, "woodcraft", Some(10));
    pieces(&mut w, "wood", 1);
    let marks = |w: &World| {
        w.state
            .player()
            .skills
            .get(skill(w, "woodcraft"))
            .map(|t| t.marks)
    };
    craft(&mut w, "craft:arrows:-,c");
    assert_eq!(marks(&w), Some(1), "every batch");
    // A kobold in sight stops the work: the billet is kept, nothing made.
    let mut w = equipped(true, 12, "short_bow");
    pieces(&mut w, "wood", 1);
    let spent = craft(&mut w, "craft:arrows:-,c");
    assert!(spent > 0 && spent < 600, "{spent}");
    assert_eq!(count_of(&w, "piece"), 1);
    assert_eq!(count_of(&w, "brittle_arrow"), 0);
    assert!(
        last_message(&w).contains("put down your work"),
        "{}",
        last_message(&w)
    );
}

#[test]
fn fletching_replays_verify() {
    // A ranger in the forest area's glade: wood is free, and no heads make brittle arrows.
    let mut w = ranger("forest", 9);
    let mut replay = Replay::new(&w);
    for action in parse_actions("craft:arrows:- wait craft:arrows:-").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let (verified, divergence) = replay.play(BUILTIN.clone()).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
    assert!(count_of(&w, "brittle_arrow") > 0, "{:?}", pack(&w));
}

/// The arrows carried, by their make's word: (count, word).
fn arrow_stacks(w: &World) -> Vec<(u32, Option<&'static str>)> {
    let arrow = object(w, "arrow");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == arrow)
        .map(|s| (s.count, s.worked().and_then(crate::magic::Worked::word)))
        .collect()
}

/// An iron-tipped batch of arrows made by a sure check (every score 60), far past the bands.
fn masterwork_batch() -> World {
    let mut w = equipped(false, 2, "short_bow");
    arrowheads(&mut w, "iron", 20); // c
    pieces(&mut w, "wood", 2); // d
    sure_batch(&mut w, "craft:arrows:c,d");
    w
}

/// Fletched ammunition takes the grade of the check, as a forged weapon does, the whole batch
/// alike and always the same make.
#[test]
fn a_batch_far_past_the_bands_is_masterwork_and_always_the_same_make() {
    let w = masterwork_batch();
    let first = arrow_stacks(&w);
    assert!(
        matches!(first.as_slice(), [(_, Some("Masterwork"))]),
        "far past the bands: {first:?}"
    );
    let made = (w.state.player().inventory.iter())
        .find(|s| s.object == object(&w, "arrow"))
        .expect("made");
    let def = w.content.object(made.object);
    let masterwork = crate::magic::worked::ammunition_make(def, 3, 3);
    assert_eq!(made.worked(), masterwork.as_ref(), "always the same make");
    let said = last_message(&w);
    assert!(said.contains("Masterwork arrows"), "{said}");
}

/// A batch of one grade joins its like, never another's.
#[test]
fn a_batch_joins_its_like_and_plain_arrows_stay_apart() {
    let mut w = masterwork_batch();
    let first = arrow_stacks(&w);
    sure_batch(&mut w, "craft:arrows:c,d");
    let second = arrow_stacks(&w);
    assert_eq!(second.len(), 1, "{second:?}");
    assert!(second[0].0 > first[0].0);
    let content = w.content.clone();
    let plain = Stack::new(object(&w, "arrow"), 5);
    w.edit_player().inventory.add(plain, &content);
    assert_eq!(arrow_stacks(&w).len(), 2, "{:?}", pack(&w));
}

/// Headless arrows have no kind: brittle, and never of a make, however well made.
#[test]
fn headless_arrows_are_never_of_a_make() {
    let mut w = equipped(false, 0, "short_bow");
    pieces(&mut w, "wood", 1); // c
    sure_batch(&mut w, "craft:arrows:-,c");
    assert!(count_of(&w, "brittle_arrow") > 0, "{:?}", pack(&w));
    assert!(
        (w.state.player().inventory.iter()).all(|s| s.worked().is_none()),
        "{:?}",
        pack(&w)
    );
}

/// The make of a batch of sling stones made with its check rigged to `margin`.
fn sling_stones_made_by(margin: i32) -> Vec<Option<&'static str>> {
    let mut w = world(false, 0);
    pieces(&mut w, "stone", 1); // a
    rig_recipe(&mut w, "sling_stones", &[Some(0)], margin);
    craft(&mut w, "craft:sling_stones:a");
    let stone = object(&w, "sling_stone");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == stone)
        .map(|s| s.worked().and_then(crate::magic::Worked::word))
        .collect()
}

/// At an even check the grade is the margin's: plain below `fine`, Fine from it.
#[test]
fn a_batch_takes_the_grade_of_its_margin() {
    let fine = BUILTIN.recipes().settings().fine;
    assert_eq!(sling_stones_made_by(fine - 1), [None]);
    assert_eq!(sling_stones_made_by(fine), [Some("Fine")]);
}

/// What the make of the arrows nocked adds to the shot: Fine +1 to hit, Marvellous +1 to hit and
/// +1 damage, Masterwork +2 to hit and +1 damage; on top of the bow's own make.
#[test]
fn a_fine_arrow_hits_better_than_a_plain_one() {
    use crate::magic::{Aspect, Quality, Worked};
    let shot = |bow: Option<Quality>, arrows: Option<Quality>| {
        let mut w = equipped(false, 1, "short_bow");
        let content = w.content.clone();
        if let Some(q) = bow {
            let at = (w.state.player().launcher_item(&content)).expect("bow");
            let def = content.object(w.state.player().inventory[at].object);
            let mut worked = Worked::default();
            for _ in 0..q.improvements() {
                worked.attempted();
                worked.improve(Aspect::ToHit);
            }
            assert!(worked.is_valid(def));
            w.edit_player()
                .inventory
                .change(at, &content, |s| s.set_worked(worked));
        }
        let mut stack = Stack::new(object(&w, "arrow"), 10);
        if let Some(q) = arrows {
            stack.set_worked(q.worked(content.object(stack.object)).expect("aspects"));
        }
        let item = carry(&mut w, stack);
        let slot = content.slot_id("missiles").expect("slot");
        w.edit_player().inventory.put_on(&[slot], item, &content);
        let p = w.state.player().ranged(&content).expect("a shot");
        (p.to_hit, p.bonus)
    };
    let (hit, bonus) = shot(None, None);
    let more = |q| {
        let (h, b) = shot(None, Some(q));
        (h - hit, b - bonus)
    };
    assert_eq!(
        [Quality::Fine, Quality::Marvellous, Quality::Masterwork].map(more),
        [(1, 0), (1, 1), (2, 1)]
    );
    // A Fine bow (+1 to hit) with Masterwork arrows: the two add up.
    let (h, b) = shot(Some(Quality::Fine), Some(Quality::Masterwork));
    assert_eq!((h - hit, b - bonus), (3, 1));
}

/// The count's share reads Woodcraft with what talents and affixes add to it (#2593), as every
/// other read of a skill does: Master of none's +5 lifts 20 to a share at 25.
#[test]
fn the_counts_share_reads_the_bonused_skill() {
    let mut w = equipped(false, 2, "short_bow");
    set_skill(&mut w, "woodcraft", Some(20));
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id("arrows").expect("arrows"));
    let per = i32::from(content.fletch().expect("fletch").value_per_count);
    assert_eq!(per, 25);
    assert_eq!(super::fletch::share(&content, w.state.player(), def), 0);
    w.player_takes("master_of_none", None);
    assert_eq!(
        w.state
            .player()
            .skill_value_of(&content, skill(&w, "woodcraft")),
        25
    );
    assert_eq!(super::fletch::share(&content, w.state.player(), def), 1);
}
