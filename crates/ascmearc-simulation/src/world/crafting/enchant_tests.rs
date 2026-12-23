//! Enchanting's recipes (`world/crafting/enchant.rs`): Kindle, Quicken,
//! Recast, Imbue, Ennoble, and Unbind made, failed, and warped; the colour rule and `Magic::check` on every result; the
//! reach and the item level; a whole stack of arrows at once; the wizard's steps, the plan, and
//! the rows' lacks; every refusal with no time; the hour and the mark; and a replay.

use super::*;
use crate::content::ObjectId;
use crate::magic::Quality;
use crate::skills::SkillId;
use crate::test_support::{
    Scene, gives, gives_stack, last_text as last, magic_item, pack_names, plain_marks, recipe,
    refuses, replays_and_saves, rig, rigged_stream, run as apply, scene, skill_marks, texts,
    times_said, trained,
};
use crate::world::crafting::rigged::{at_bench, natural_for, rig_naturals};
use crate::world::crafting::work_on::rotting_loaf;

/// A room, a long sword and a red crystal east of the player. A wizard is always trained in
/// Enchanting, for the replay (which starts as the scenario does).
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
    .level("[[item]]\nat = [3, 2]\nobject = \"crystal_red\"")
    .edit(
        "classes",
        "enchanting = { chance = 30,",
        "enchanting = { chance = 100,",
    )
}

/// The room. The player is a human commoner carrying nothing, Enchanting 100 with no marks,
/// every score 10 (a modifier of 0), `seed` their fate.
fn world(seed: u64) -> World {
    let mut w = at_bench(bench(), false, seed);
    trained(&mut w, "enchanting", Some(100));
    w
}

fn enchanting(w: &World) -> SkillId {
    w.content.skill_id("enchanting").expect("enchanting")
}

/// A crystal of `colour`, at the end of the pack.
fn crystal(w: &mut World, colour: &str) {
    let content = w.content.clone();
    let object = crystal_object(&w.content, colour);
    w.edit_player().inventory.push(Stack::one(object), &content);
}

/// A long sword with `affixes` (ids at tier 1, the least value), magic or `rare`, identified or
/// not, at the end of the pack.
fn magic_sword(w: &mut World, affixes: &[&str], rare: bool, identified: bool) {
    let affixes: Vec<_> = affixes.iter().map(|id| (*id, 1)).collect();
    let rarity = if rare { Rarity::Rare } else { Rarity::Magic };
    let sword = magic_item(w, "long_sword", (rarity, 1), &affixes, identified);
    gives_stack(w, sword);
}

/// The last stack of the pack made of `quality`.
fn worked_as(w: &mut World, quality: Quality) {
    let content = w.content.clone();
    let at = w.state.player().inventory.len() - 1;
    w.edit_player().inventory.change(at, &content, |stack| {
        let worked = quality.worked(content.object(stack.object)).expect("arms");
        stack.set_worked(worked);
    });
}

/// The kinds of `magic`'s affixes, in order.
fn kinds(w: &World, magic: &Magic) -> Vec<AffixKind> {
    (magic.affixes.iter())
        .map(|a| w.content.affixes().get(&a.id).expect("affix").kind)
        .collect()
}

/// The families of colour `colour`.
fn families(w: &World, colour: &str) -> Vec<String> {
    let crystals = w.content.crystals();
    crystals.colour(colour).expect(colour).families.clone()
}

/// The magic of pack stack `at`, checked as a save would be.
fn checked(w: &World, at: usize) -> Magic {
    let stack = &w.state.player().inventory[at];
    let magic = stack.magic().expect("magic").clone();
    let def = w.content.object(stack.object);
    magic.check(def, &w.content).expect("Magic::check holds");
    magic
}

fn category(w: &World, affix: &Affix) -> String {
    w.content
        .affixes()
        .get(&affix.id)
        .expect("affix")
        .category
        .clone()
}

/// The work of recipe `recipe` with `picks` of the player's pack: its kind, the picks checked,
/// and the item as it is.
fn work(w: &World, recipe: &str, picks: &[Option<usize>]) -> (EnchantKind, Resolved, Stack) {
    let content = &w.content;
    let def = content.recipe(content.recipes().id(recipe).expect("recipe"));
    let resolved = resolve(content, w.state.player(), def, picks).expect("the picks hold");
    let Some(RecipeUse::Enchant(kind)) = def.uses else {
        panic!("{recipe} is no enchanting");
    };
    let item = w.state.player().inventory[resolved.item].clone();
    (kind, resolved, item)
}

/// What band `band` makes of working recipe `recipe` with `picks` (the check skipped; the
/// work rolled as a made check rolls it).
pub(in crate::world) fn enchant_out(
    w: &mut World,
    recipe: &str,
    picks: &[Option<usize>],
    band: EnchantBand,
) {
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id(recipe).expect("recipe"));
    let (kind, resolved, item) = work(w, recipe, picks);
    let mut rng = draw!(w, "enchant/affixes/player");
    let made = worked(&mut rng, &content, kind, item, &resolved);
    w.enchant_out(def, &resolved, band, made);
}

/// The object a crystal of colour `id` is.
fn crystal_object(content: &Content, id: &str) -> ObjectId {
    content.crystals().colour(id).expect("colour").object
}

/// The affixes work of `recipe` with `picks` binds on draws that would stray without a bound of
/// its own: what the same draws bind with the bound `open`ed `strays`.
fn tempted(
    w: &World,
    recipe: &str,
    picks: &[Option<usize>],
    open: impl Fn(&mut Resolved),
    strays: impl Fn(&[Affix]) -> bool,
) -> Vec<Affix> {
    let (kind, resolved, item) = work(w, recipe, picks);
    let (_, mut opened, _) = work(w, recipe, picks);
    open(&mut opened);
    let kept: Vec<Affix> = match (kind, item.magic()) {
        (EnchantKind::Quicken | EnchantKind::Ennoble, Some(magic)) => magic.affixes.clone(),
        _ => Vec::new(),
    };
    let bound = |rng: &mut Rng, resolved: &Resolved| -> Vec<Affix> {
        let made = worked(rng, &w.content, kind, item.clone(), resolved);
        let affixes = made.magic().expect("magic").affixes.clone();
        affixes.into_iter().filter(|a| !kept.contains(a)).collect()
    };
    let mut rng = rigged_stream("enchant", |r| strays(&bound(r, &opened)));
    bound(&mut rng, &resolved)
}

/// Works on what one pack holds: plain and magic swords, then the crystals of [`COLOURS`].
fn stores() -> World {
    let mut w = world(1);
    gives(&mut w, "long_sword", 1); // 0
    magic_sword(&mut w, &["sharp"], false, true); // 1
    magic_sword(&mut w, &["sharp", "of_the_bear"], false, true); // 2
    gives(&mut w, "long_sword", 1); // 3
    worked_as(&mut w, Quality::Marvellous);
    magic_sword(&mut w, &["sharp"], false, true); // 4
    worked_as(&mut w, Quality::Marvellous);
    magic_sword(&mut w, &["of_the_bear"], false, true); // 5
    for colour in COLOURS {
        let object = crystal_object(&w.content, colour);
        gives_stack(&mut w, Stack::new(object, 4)); // 6..
    }
    w
}

const COLOURS: [&str; 6] = ["red", "blue", "white", "black", "green", "gold"];

/// The picks of `item` of [`stores`] with a crystal of each of `colours`, then the seals of
/// `shut`.
fn picks(w: &World, item: usize, colours: &[&str], shut: &[&str]) -> Vec<Option<usize>> {
    let crystal = |c: &&str| COLOURS.iter().position(|x| x == c).map(|n| 6 + n);
    let families = &w.content.crystals().families;
    let seal = |c: &&str| families.iter().position(|(f, _)| f == c);
    let picks = std::iter::once(Some(item)).chain(colours.iter().map(crystal));
    picks.chain(shut.iter().map(seal)).collect()
}

/// Every affix a work binds is of a family its crystals hold and no seal shuts.
#[test]
fn a_work_binds_only_what_its_crystals_hold_and_no_seal_shuts() {
    let w = stores();
    let every: Vec<String> = (w.content.affixes().all().iter())
        .map(|a| a.category.clone())
        .collect();
    let shut = ["physical_damage", "fire_damage", "critical_chance"];
    for (recipe, item, colours, shut, binds) in [
        ("kindle", 0, &["red"][..], &[][..], 1),
        ("kindle", 0, &["blue"], &[], 1),
        ("kindle", 0, &["white"], &[], 1),
        ("kindle", 0, &["black"], &[], 1),
        ("kindle", 0, &["green"], &[], 1),
        ("kindle", 0, &["gold"], &[], 1),
        ("kindle", 0, &["red"], &shut, 1),
        ("quicken", 1, &["red"], &[], 1),
        ("recast", 2, &["blue"], &[], 2),
        ("ennoble", 4, &["red"], &[], 1),
        ("imbue", 3, &["red", "blue", "white"], &[], 3),
        ("imbue", 3, &["red", "blue", "blue"], &["mana"], 3),
    ] {
        let allowed = |a: &Affix| {
            let category = category(&w, a);
            let held = colours.iter().any(|c| families(&w, c).contains(&category));
            held && !shut.contains(&category.as_str())
        };
        // Without the colours' bound every affix would stray; without the seals', one of a
        // family shut would be bound.
        let open = |r: &mut Resolved| {
            for (own, colour) in std::iter::zip(&mut r.families, colours) {
                *own = match shut {
                    [] => every.clone(),
                    _ => families(&w, colour),
                };
            }
        };
        let strays = |bound: &[Affix]| match shut {
            [] => bound.iter().all(|a| !allowed(a)),
            _ => bound.iter().any(|a| !allowed(a)),
        };
        let picks = picks(&w, item, colours, shut);
        let bound = tempted(&w, recipe, &picks, open, strays);
        assert_eq!(bound.len(), binds, "{recipe} {colours:?}");
        assert!(bound.iter().all(allowed), "{recipe} {colours:?}: {bound:?}");
    }
}

/// Each of Imbue's crystals gives an affix of its own: the green one's is among the black ones'.
#[test]
fn imbues_crystals_each_give_an_affix_of_their_colour() {
    let w = stores();
    let of = |colour: &str, a: &Affix| families(&w, colour).contains(&category(&w, a));
    let any_of_them = |r: &mut Resolved| {
        let all = r.families.concat();
        r.families.fill(all);
    };
    let picks = picks(&w, 3, &["green", "black", "black"], &[]);
    let bound = tempted(&w, "imbue", &picks, any_of_them, |bound| {
        !bound.iter().any(|a| of("green", a))
    });
    assert!(bound.iter().any(|a| of("green", a)), "{bound:?}");
    assert!(bound.iter().filter(|a| of("black", a)).count() >= 2);
}

/// No tier above the work's level is bound, on draws that at the highest level would bind one;
/// what the check is against is the tier's own level.
#[test]
fn a_work_rolls_tiers_within_its_level() {
    let mut w = stores();
    trained(&mut w, "enchanting", Some(10));
    let tier = |a: &Affix| {
        let def = w.content.affixes().get(&a.id).expect("affix");
        def.tier(a.tier).expect("tier").level
    };
    let picks = picks(&w, 0, &["red"], &[]);
    let (kind, resolved, item) = work(&w, "kindle", &picks);
    let reach = resolved.level;
    let highest = |r: &mut Resolved| r.level = 40;
    let bound = tempted(&w, "kindle", &picks, highest, |bound| {
        bound.iter().all(|a| tier(a) > reach)
    });
    assert!(tier(&bound[0]) <= reach, "{bound:?} at {reach}");
    let mut made = item.clone();
    made.set_magic(Some(Magic {
        affixes: bound.clone(),
        ..stores().state.player().inventory[1]
            .magic()
            .expect("magic")
            .clone()
    }));
    assert_eq!(
        rolled_level(&w.content, kind, &item, &made, None),
        tier(&bound[0])
    );
}

/// A plain item is worked at the enchanter's reach, a magic one at its own level when that is
/// higher, and Unbind at the item's own.
#[test]
fn the_reach_grows_with_enchanting_and_a_higher_item_keeps_its_level() {
    let mut w = stores();
    let content = w.content.clone();
    let mut magic = w.state.player().inventory[1].clone();
    magic.magic_mut().expect("magic").level = 9;
    let plain = w.state.player().inventory[0].clone();
    let mut levels = |value| {
        trained(&mut w, "enchanting", Some(value));
        let me = w.state.player();
        let at = |kind, stack| roll_level(&content, me, kind, stack);
        assert_eq!(
            at(EnchantKind::Imbue, &plain),
            at(EnchantKind::Kindle, &plain)
        );
        assert_eq!(at(EnchantKind::Unbind, &magic), 9);
        (
            at(EnchantKind::Kindle, &plain),
            at(EnchantKind::Quicken, &magic),
        )
    };
    let (low, kept) = levels(10);
    let (high, raised) = levels(110);
    assert!(low < 9 && 9 < high, "{low}, {high}");
    assert_eq!((kept, raised), (9, high));
    assert_eq!(levels(0).0, 1, "never below 1");
    // The reach is the skill's own benefit.
    let benefits = &content.skill(content.enchanting().skill.id()).benefits;
    let reach = (benefits.iter()).find(|b| b.effect == Effect::EnchantLevel);
    assert_eq!(i32::from(high), reach.expect("a reach").at(110));
}

/// A prefix goes after the last prefix, a suffix to the end.
#[test]
fn prefixes_are_placed_before_suffixes() {
    let w = stores();
    let both = &w.state.player().inventory[2]
        .magic()
        .expect("magic")
        .affixes;
    let [sharp, bear] = &both[..] else {
        panic!("two affixes: {both:?}");
    };
    for (had, added, kind, placed) in [
        (vec![bear], sharp, AffixKind::Prefix, vec![sharp, bear]),
        (vec![sharp], bear, AffixKind::Suffix, vec![sharp, bear]),
        (
            vec![sharp, bear],
            sharp,
            AffixKind::Prefix,
            vec![sharp, sharp, bear],
        ),
        (vec![], bear, AffixKind::Suffix, vec![bear]),
    ] {
        let mut affixes: Vec<Affix> = had.into_iter().cloned().collect();
        place(&w.content, &mut affixes, added.clone(), kind);
        assert_eq!(affixes.iter().collect::<Vec<_>>(), placed);
    }
}

#[test]
fn the_band_is_made_from_a_margin_of_0_and_a_bad_failure_warps() {
    assert_eq!(enchant_band(-1, 10), EnchantBand::Failed);
    assert_eq!(enchant_band(-9, 10), EnchantBand::Failed);
    assert_eq!(enchant_band(-10, 10), EnchantBand::Warped);
    assert_eq!(enchant_band(0, 10), EnchantBand::Made);
    assert_eq!(enchant_band(40, 10), EnchantBand::Made);
}

#[test]
fn kindle_makes_a_plain_item_magic_with_one_affix() {
    let mut w = world(3);
    gives(&mut w, "long_sword", 1);
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Made);
    let magic = checked(&w, 0);
    assert_eq!((magic.rarity, magic.affixes.len()), (Rarity::Magic, 1));
    assert!(magic.identified);
    assert_eq!(magic.level, reach(&w.content, w.state.player()));
    assert_eq!(w.state.player().inventory.len(), 1, "the crystal is spent");
    let name = pack_names(&w)[0].clone();
    let line = format!("The long sword takes the red crystal's glow. It is now {name}.");
    assert_eq!(times_said(&w, &line), 1, "{:?}", texts(&w));
}

#[test]
fn a_failed_kindle_spends_the_crystal_and_a_warp_harms_the_item() {
    let mut w = world(1);
    gives(&mut w, "long_sword", 1);
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Failed);
    assert_eq!(pack_names(&w), ["a long sword"]);
    assert!(times_said(&w, "The crystal goes dark in your hands.") > 0);

    let mut w = world(1);
    crystal(&mut w, "red");
    gives(&mut w, "long_sword", 1);
    enchant_out(&mut w, "kindle", &[Some(1), Some(0)], EnchantBand::Warped);
    assert_eq!(pack_names(&w), ["a warped long sword"], "{:?}", texts(&w));
    assert!(times_said(&w, "The long sword warps under your hands.") > 0);
    // Warped already, it falls apart, and the crystal ahead of it is spent all the same.
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Warped);
    assert!(pack_names(&w).is_empty(), "{:?}", pack_names(&w));
    assert!(
        times_said(&w, "The warped long sword warps and falls apart.") > 0,
        "{:?}",
        texts(&w)
    );
}

#[test]
fn quicken_adds_the_kind_a_magic_item_lacks() {
    for (has, prefixes_first) in [("sharp", 0), ("of_the_bear", 1)] {
        let mut w = world(1);
        magic_sword(&mut w, &[has], false, true);
        crystal(&mut w, "red");
        enchant_out(&mut w, "quicken", &[Some(0), Some(1)], EnchantBand::Made);
        let magic = checked(&w, 0);
        assert_eq!(magic.rarity, Rarity::Magic);
        assert_eq!(kinds(&w, &magic), [AffixKind::Prefix, AffixKind::Suffix]);
        assert_eq!(magic.affixes[prefixes_first].id, has);
        assert_eq!(magic.level, reach(&w.content, w.state.player()));
    }
}

#[test]
fn unbind_takes_every_affix_off_and_gives_nothing_back() {
    let mut w = world(1);
    magic_sword(&mut w, &["sharp", "of_the_bear"], true, true);
    enchant_out(&mut w, "unbind", &[Some(0)], EnchantBand::Made);
    assert_eq!(pack_names(&w), ["a long sword"]);
    assert!(w.state.player().inventory[0].magic().is_none());
    assert!(
        times_said(
            &w,
            "The magic goes out of the Grim Bite. It is now a long sword."
        ) > 0,
        "{:?}",
        texts(&w)
    );

    let mut w = world(1);
    magic_sword(&mut w, &["sharp"], false, true);
    enchant_out(&mut w, "unbind", &[Some(0)], EnchantBand::Failed);
    assert!(w.state.player().inventory[0].magic().is_some());
    assert!(
        times_said(&w, "The Sharp long sword clings to its magic.") > 0,
        "{:?}",
        texts(&w)
    );
}

#[test]
fn a_stack_of_arrows_is_kindled_whole() {
    let mut w = world(2);
    gives(&mut w, "arrow", 40);
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Made);
    let stack = &w.state.player().inventory[0];
    assert_eq!(stack.count, 40);
    checked(&w, 0);
    assert_eq!(w.state.player().inventory.len(), 1);
    let name = &pack_names(&w)[0];
    let line = format!("The arrows take the red crystal's glow. They are now {name}.");
    assert!(times_said(&w, &line) > 0, "{:?}", texts(&w));
}

/// Ammunition holds one affix less than other equipment: plain arrows take one and no more,
/// Masterwork arrows three.
#[test]
fn enchanted_arrows_hold_one_affix_less() {
    let mut w = world(1);
    gives(&mut w, "arrow", 20);
    crystal(&mut w, "red");
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Made);
    assert_eq!(checked(&w, 0).affixes.len(), 1);
    refuses(
        &mut w,
        "craft:kindle:a,b",
        "There is magic in them already.",
    );
    refuses(&mut w, "craft:quicken:a,b", "They hold all they can.");
    let mut w = world(1);
    gives(&mut w, "arrow", 20);
    worked_as(&mut w, Quality::Masterwork);
    crystal(&mut w, "red");
    crystal(&mut w, "red");
    crystal(&mut w, "red");
    let picks = [Some(0), Some(1), Some(2), Some(3)];
    enchant_out(&mut w, "imbue", &picks, EnchantBand::Made);
    assert_eq!(checked(&w, 0).affixes.len(), 3);
}

/// A plain long sword (a), a magic one (b), one whose magic is unknown (c), a red crystal (d),
/// and an iron ring worn (e).
fn laid_out() -> World {
    let mut w = world(1);
    gives(&mut w, "long_sword", 1);
    magic_sword(&mut w, &["sharp"], false, true);
    magic_sword(&mut w, &["sharp"], false, false);
    crystal(&mut w, "red");
    gives(&mut w, "iron_ring", 1);
    apply(&mut w, "equip:left_ring:e");
    w
}

/// The item step offers what the work takes: never the worn, the unknown, or another's kind.
/// Imbue's crystals are told apart: their order matters.
#[test]
fn the_steps_offer_the_items_and_crystals_a_work_takes() {
    let w = laid_out();
    let steps = |id| w.perception().craft_steps(recipe(&w, id));
    let at = |step: &CraftStep| step.options.iter().map(|o| o.at).collect::<Vec<_>>();
    let labels = |id| (steps(id).iter().map(|s| s.label_en())).collect::<Vec<_>>();
    assert_eq!(
        labels("kindle"),
        ["item", "crystal", "seal", "second seal", "third seal"]
    );
    assert_eq!(at(&steps("kindle")[0]), [0]);
    assert_eq!(at(&steps("kindle")[1]), [3]);
    assert_eq!(
        labels("imbue"),
        [
            "item",
            "first crystal",
            "second crystal",
            "third crystal",
            "seal",
            "second seal",
            "third seal"
        ]
    );
    assert_eq!(labels("unbind"), ["item"]);
    assert_eq!(at(&steps("unbind")[0]), [1]);
}

#[test]
fn the_plan_says_the_item_the_crystals_in_order_and_the_time() {
    let mut w = laid_out();
    let planned = |w: &World, id, picks: &[Option<usize>]| {
        let plan = (w.perception().craft_plan_en(recipe(w, id), picks)).expect("a plan");
        [plan.verb, plan.name, plan.uses, plan.time]
    };
    assert_eq!(
        planned(&w, "kindle", &[Some(0), Some(3)]),
        ["Kindle", "the long sword", "a red crystal", "about 1 hour"]
    );
    let unbind = planned(&w, "unbind", &[Some(1)]);
    assert_eq!(unbind[2..], ["", "about 30 minutes"]);
    let n = w.state.player().inventory.len();
    gives(&mut w, "long_sword", 1);
    worked_as(&mut w, Quality::Masterwork);
    crystal(&mut w, "red");
    crystal(&mut w, "blue");
    crystal(&mut w, "blue");
    let picks = [Some(n), Some(n + 2), Some(n + 1), Some(n + 3)];
    assert_eq!(
        planned(&w, "imbue", &picks),
        [
            "Imbue",
            "the Masterwork long sword",
            "a blue crystal, a red crystal, and a blue crystal",
            "about 2 hours"
        ]
    );
}

/// A row says what its work takes, whether or not it can be done.
#[test]
fn a_row_says_what_its_work_takes() {
    let w = laid_out();
    let view = w.perception();
    let rows = view.recipes(enchanting(&w));
    let takes = |name: &str| {
        let row = rows.iter().find(|r| r.name == name).expect(name);
        crate::test_support::english_of(&w.content, &row.takes)
    };
    assert_eq!(takes("Imbue"), "a plain item, 3 crystals, about 2 hours");
    assert_eq!(takes("Quicken"), "a magic item, a crystal, about 1 hour");
    assert_eq!(takes("Unbind"), "a magic item, about 30 minutes");
}

/// Why each recipe cannot be worked with what is carried: no room for the affixes, no item of
/// its kind, too few crystals, too little skill.
#[test]
fn a_row_says_what_its_work_lacks() {
    let lacks = |w: &World| -> Vec<(String, Option<String>)> {
        let rows = w.perception().recipes(enchanting(w));
        let id = |l: RecipeLack| l.id(&w.content);
        (rows.into_iter())
            .map(|r| (r.name, r.unavailable.map(id)))
            .collect()
    };
    let assert_lacks = |w: &World, wanted: [Option<&str>; 6]| {
        let names = ["Ennoble", "Imbue", "Kindle", "Quicken", "Recast", "Unbind"];
        let wanted = std::iter::zip(names, wanted);
        let wanted: Vec<_> = wanted
            .map(|(n, l)| (n.to_string(), l.map(String::from)))
            .collect();
        assert_eq!(lacks(w), wanted);
    };
    let (room, crystal_, nothing) = (Some("room"), Some("crystal"), Some("nothing"));
    // The steel sword holds two: no rare can be made of it.
    let mut w = laid_out();
    assert_lacks(&w, [room, room, None, None, None, None]);
    let content = w.content.clone();
    crate::world::fixtures::outcome::remove_stacks(w.player_mut(), &[3], &content);
    assert_lacks(&w, [room, room, crystal_, crystal_, crystal_, None]);
    // A Masterwork sword holds four, but two crystals are not Imbue's three.
    gives(&mut w, "long_sword", 1);
    worked_as(&mut w, Quality::Masterwork);
    crystal(&mut w, "red");
    crystal(&mut w, "blue");
    assert_eq!(lacks(&w)[1].1.as_deref(), crystal_);
    crystal(&mut w, "blue");
    assert_eq!(lacks(&w)[1].1, None);
    // A sword of two affixes has no room; nothing plain, nothing to kindle.
    let mut w = world(1);
    magic_sword(&mut w, &["sharp", "of_the_bear"], false, true);
    assert_lacks(&w, [room, nothing, nothing, room, crystal_, None]);
    trained(&mut w, "enchanting", Some(5));
    assert_eq!(lacks(&w)[3].1.as_deref(), Some("skill"));
}

#[test]
fn every_refusal_takes_no_time() {
    let mut w = world(1);
    let content = w.content.clone();
    gives(&mut w, "long_sword", 1); // a
    crystal(&mut w, "red"); // b
    magic_sword(&mut w, &["sharp"], false, false); // c: unknown
    magic_sword(&mut w, &["sharp", "of_the_bear"], false, true); // d: full
    magic_sword(&mut w, &["sharp"], true, true); // e: rare
    gives(&mut w, "iron_ring", 1); // f
    apply(&mut w, "equip:left_ring:f");
    let ruby = w.content.object_id("heart_crystal").expect("heart-crystal");
    w.edit_player().inventory.push(Stack::one(ruby), &content); // g
    gives(&mut w, "long_sword", 1); // h
    worked_as(&mut w, Quality::Masterwork);
    gives(&mut w, "lantern", 1); // i
    for (picks, line) in [
        ("craft:kindle", "You must choose the item."),
        ("craft:kindle:a", "You must choose the crystal."),
        (
            "craft:kindle:a,b,-,-,-,b",
            "That is more than the work takes.",
        ),
        ("craft:kindle:a,g", "That is no crystal."),
        ("craft:kindle:b,b", "No magic can be bound in that."),
        (
            "craft:kindle:c,b",
            "You must know what is bound in it first.",
        ),
        ("craft:kindle:f,b", "Take it off first."),
        ("craft:kindle:d,b", "There is magic in it already."),
        ("craft:kindle:z,b", "You carry no such thing."),
        ("craft:quicken:a,b", "There is no magic in it."),
        ("craft:quicken:d,b", "It holds all it can."),
        ("craft:unbind:a", "There is no magic in it."),
        ("craft:unbind:d,b", "That is more than the work takes."),
        ("craft:recast:a,b", "There is no magic in it."),
        (
            "craft:recast:e,b",
            "It is rare: unbind it, then imbue it anew.",
        ),
        ("craft:imbue:a,b", "You must choose the crystals."),
        ("craft:imbue:a,b,b,b", "It would not hold so much."),
        ("craft:imbue:d,b,b,b", "There is magic in it already."),
        ("craft:ennoble:a,b", "There is no magic in it."),
        ("craft:ennoble:d,b", "It would not hold so much."),
        (
            "craft:ennoble:e,b",
            "It is rare already: only a heart-crystal's Quicken adds to it.",
        ),
        // A Masterwork sword holds four; one red crystal is not three.
        ("craft:imbue:h,b,b,b", "You do not carry so many crystals."),
        ("craft:imbue:h,b,g,g", "That is no crystal."),
        // A lantern is no base item.
        ("craft:kindle:i,b", "No magic can be bound in that."),
    ] {
        refuses(&mut w, picks, line);
    }
    trained(&mut w, "enchanting", Some(5));
    refuses(&mut w, "craft:quicken:c,b", "That is beyond your skill.");
    w.edit_player().skills = Default::default();
    refuses(
        &mut w,
        "craft:kindle:a,b",
        "You are not trained in Enchanting.",
    );
}

/// Red holds physical damage alone here (white the rest of it), and the sword's Sharp is of it:
/// nothing red is left to bind in it, though it has room. A plain sword still takes the crystal.
#[test]
fn a_colour_with_nothing_left_to_bind_is_refused() {
    let physical_alone = |text: &str| {
        let list = |text: &str, id: &str| {
            let at = text.find(&format!("id = \"{id}\"")).expect(id);
            let start = at + text[at..].find("families = [").expect("families") + 12;
            start..start + text[start..].find(']').expect("the end of them")
        };
        let red = list(text, "red");
        let mut text_of_white = text[list(text, "white")].to_string();
        for family in text[red.clone()].split(',').map(str::trim) {
            if !family.is_empty() && !text_of_white.contains(family) {
                text_of_white += &format!(" {family},");
            }
        }
        let mut text = text.to_string();
        text.replace_range(red, "\"physical_damage\"");
        text.replace_range(list(&text.clone(), "white"), &text_of_white);
        text
    };
    let mut w = at_bench(bench().rewrite("crystals", physical_alone), false, 1);
    trained(&mut w, "enchanting", Some(100));
    magic_sword(&mut w, &["sharp"], false, true); // a
    gives(&mut w, "long_sword", 1); // b
    crystal(&mut w, "red"); // c
    let line = "No more of that nature will take.";
    refuses(&mut w, "craft:quicken:a,c", line);
    enchant_out(&mut w, "kindle", &[Some(1), Some(2)], EnchantBand::Made);
    assert_eq!(category(&w, &checked(&w, 1).affixes[0]), "physical_damage");
}

/// Untrained in Enchanting (a reach of item level 1: every tier rolled is of a level that adds
/// nothing to the difficulty), each mark counted once, a long sword (a) and a red crystal (b),
/// Kindle's check rigged to come to `margin`, then worked: the world after.
fn kindled(margin: i32) -> World {
    let mut w = world(1);
    plain_marks(&mut w);
    trained(&mut w, "enchanting", Some(0));
    gives(&mut w, "long_sword", 1);
    crystal(&mut w, "red");
    let content = w.content.clone();
    let kindle = content.recipe(recipe(&w, "kindle"));
    let against = enchant_difficulty(&content, kindle, 1);
    assert_eq!(against, kindle.difficulty);
    let rules = content.enchanting();
    let natural = natural_for(margin, w.craft_check(rules.stat, kindle.skill), against);
    let seconds = u64::from(w.craft_seconds(kindle.seconds));
    rig_naturals(&mut w, seconds, "enchant/check/player", [natural]);
    apply(&mut w, "craft:kindle:a,b");
    w
}

#[test]
fn the_work_takes_its_hour_and_spends_the_crystal() {
    let mut w = world(1);
    gives(&mut w, "long_sword", 1);
    crystal(&mut w, "red");
    let start = w.state.time;
    apply(&mut w, "craft:kindle:a,b");
    assert!(times_said(&w, "You take the long sword in your lap and begin.") > 0);
    assert_eq!(w.state.time.since(start).as_seconds(), 3600);
    assert_eq!(w.state.player().inventory.len(), 1, "{:?}", texts(&w));
}

/// Every work done to its end marks Enchanting, a failed one too.
#[test]
fn a_failed_work_marks_enchanting() {
    let w = kindled(-1);
    assert!(skill_marks(&w, "enchanting") > Some(0));
}

#[test]
fn a_kindle_made_at_its_edge_makes_the_item_magic() {
    let w = kindled(0);
    checked(&w, 0);
}

#[test]
fn a_kindle_failed_by_one_leaves_the_item_plain() {
    let w = kindled(-1);
    assert_eq!(w.state.player().inventory[0].magic(), None);
}

/// Quick hands halves an enchanting's hour, as the plan's time says.
#[test]
fn quick_hands_halves_the_hour() {
    let mut w = world(1);
    w.player_takes("quick_hands", None);
    gives(&mut w, "long_sword", 1);
    crystal(&mut w, "red");
    let id = recipe(&w, "kindle");
    let content = w.content.clone();
    let plan = plan(
        &content,
        w.lore(),
        w.state.player(),
        content.recipe(id),
        &[Some(0), Some(1)],
    )
    .expect("a plan")
    .en(&content);
    assert_eq!(plan.time, "about 30 minutes");
    let start = w.state.time;
    apply(&mut w, "craft:kindle:a,b");
    assert_eq!(w.state.time.since(start).as_seconds(), 1800);
}

#[test]
fn an_enchanting_replays() {
    // A wizard, trained in Enchanting from birth here: the untrained make nothing.
    let w = bench().character("human,wizard").seed(8).world();
    let mut picked = w.clone();
    apply(&mut picked, "move:E pickup");
    let at = |name| {
        let mut pack = picked.state.player().inventory.iter();
        pack.position(|s| picked.lore().title(s) == name)
            .expect(name)
    };
    let (sword, stone) = (at("long sword"), at("red crystal"));
    let actions = format!("move:E pickup craft:kindle:{sword},{stone} wait");
    let (w, _) = replays_and_saves(w, &actions);
    let begun = "You take the long sword in your lap and begin.";
    assert_eq!(times_said(&w, begun), 1, "{:?}", texts(&w));
}

#[test]
fn recast_rolls_as_many_affixes_of_the_same_kinds_anew() {
    use AffixKind::{Prefix, Suffix};
    for (had, rolled) in [
        (&["sharp", "of_the_bear"][..], &[Prefix, Suffix][..]),
        (&["of_the_bear"], &[Suffix]),
    ] {
        let mut w = world(1);
        magic_sword(&mut w, had, false, true);
        crystal(&mut w, "blue");
        enchant_out(&mut w, "recast", &[Some(0), Some(1)], EnchantBand::Made);
        let magic = checked(&w, 0);
        assert_eq!((magic.rarity, &magic.name), (Rarity::Magic, &None));
        assert_eq!(kinds(&w, &magic), rolled);
        assert_eq!(magic.level, reach(&w.content, w.state.player()));
        assert_eq!(w.state.player().inventory.len(), 1, "the crystal is spent");
    }
}

#[test]
fn a_failed_recast_leaves_the_affixes_and_spends_the_crystal() {
    let mut w = world(2);
    magic_sword(&mut w, &["sharp", "of_the_bear"], false, true);
    crystal(&mut w, "red");
    enchant_out(&mut w, "recast", &[Some(0), Some(1)], EnchantBand::Failed);
    let magic = checked(&w, 0);
    let ids: Vec<&str> = magic.affixes.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["sharp", "of_the_bear"]);
    assert_eq!(w.state.player().inventory.len(), 1);
}

/// A Marvellous long sword (a: it holds three) and a red, a blue, and a white crystal, imbued as
/// a made check: the world after.
fn imbued_marvellous() -> World {
    let mut w = world(1);
    gives(&mut w, "long_sword", 1);
    worked_as(&mut w, Quality::Marvellous);
    assert_eq!(capacity(&w.state.player().inventory[0], &w.content), 3);
    crystal(&mut w, "red");
    crystal(&mut w, "blue");
    crystal(&mut w, "white");
    let picks = [Some(0), Some(1), Some(2), Some(3)];
    enchant_out(&mut w, "imbue", &picks, EnchantBand::Made);
    w
}

/// A Marvellous steel sword holds three: always three affixes, a rare, identified, at the
/// reach's level, and the crystals spent.
#[test]
fn imbue_makes_a_plain_item_rare_within_its_capacity() {
    let w = imbued_marvellous();
    let magic = checked(&w, 0);
    assert_eq!(magic.rarity, Rarity::Rare);
    assert!(magic.identified);
    assert_eq!(magic.affixes.len(), 3, "{:?}", magic.affixes);
    assert_eq!(magic.level, reach(&w.content, w.state.player()));
    assert_eq!(
        w.state.player().inventory.len(),
        1,
        "the crystals are spent"
    );
}

#[test]
fn imbue_says_the_items_new_name() {
    let w = imbued_marvellous();
    let name = checked(&w, 0).name.expect("a name");
    let line =
        format!("The Marvellous long sword drinks the three crystals and wakes as the {name}.");
    assert!(times_said(&w, &line) > 0, "{:?}", texts(&w));
}

/// A Masterwork sword (a: it holds four) and four red crystals in one stack (b), imbued as a
/// made check with the three picked from it, the count of affixes drawn rigged to `count`.
fn imbued_from_one_stack(count: u8) -> World {
    let mut w = world(1);
    let content = w.content.clone();
    gives(&mut w, "long_sword", 1);
    worked_as(&mut w, Quality::Masterwork);
    crystal(&mut w, "red");
    w.edit_player()
        .inventory
        .change(1, &content, |s| s.count = 4);
    let counts = w.content.affixes().rare_counts.clone();
    rig(&mut w, "enchant/affixes/player", |r| {
        pick_weighted(r, &counts) == Some(&count)
    });
    let picks = [Some(0), Some(1), Some(1), Some(1)];
    enchant_out(&mut w, "imbue", &picks, EnchantBand::Made);
    w
}

/// Three red crystals from one stack: every affix red, three of the four spent.
#[test]
fn three_crystals_of_one_stack_give_affixes_of_its_colour_and_three_are_spent() {
    let w = imbued_from_one_stack(3);
    let magic = checked(&w, 0);
    let red = families(&w, "red");
    assert!(magic.affixes.iter().all(|a| red.contains(&category(&w, a))));
    assert_eq!(
        w.state.player().inventory[1].count,
        1,
        "three of four spent"
    );
}

/// The count of affixes is the one drawn, within the capacity: a Masterwork sword holds four.
#[test]
fn imbue_rolls_the_count_drawn_up_to_the_capacity() {
    assert_eq!(checked(&imbued_from_one_stack(3), 0).affixes.len(), 3);
    assert_eq!(checked(&imbued_from_one_stack(4), 0).affixes.len(), 4);
}

#[test]
fn a_failed_imbue_spends_all_three_crystals() {
    let mut w = world(1);
    let content = w.content.clone();
    crystal(&mut w, "red"); // a
    gives(&mut w, "long_sword", 1); // b
    worked_as(&mut w, Quality::Masterwork);
    crystal(&mut w, "blue"); // c
    w.edit_player()
        .inventory
        .change(2, &content, |s| s.count = 2);
    let picks = [Some(1), Some(0), Some(2), Some(2)];
    enchant_out(&mut w, "imbue", &picks, EnchantBand::Failed);
    assert!(times_said(&w, "The crystals go dark in your hands.") > 0);
    assert_eq!(pack_names(&w), ["a Masterwork long sword"]);
    // Failed by `warps_by`: it warps, and the crystals around it are spent all the same.
    let red = crystal_object(&w.content, "red");
    w.edit_player()
        .inventory
        .edit_stacks(&content, |v| v.insert(0, Stack::one(red)));
    w.edit_player().inventory.push(Stack::new(red, 2), &content);
    let picks = [Some(1), Some(0), Some(2), Some(2)];
    enchant_out(&mut w, "imbue", &picks, EnchantBand::Warped);
    assert_eq!(pack_names(&w), ["a warped long sword"], "{:?}", texts(&w));
}

/// A Marvellous magic long sword of Sharp (a) and a red crystal (b), ennobled as a made check,
/// its even draw of the kinds with room rigged to the `index`th.
fn ennobled(index: usize) -> (World, String) {
    let mut w = world(1);
    magic_sword(&mut w, &["sharp"], false, true);
    worked_as(&mut w, Quality::Marvellous);
    crystal(&mut w, "red");
    let thing = format!("The {}", w.lore().title(&w.state.player().inventory[0]));
    rig(&mut w, "enchant/affixes/player", |r| r.index(2) == index);
    enchant_out(&mut w, "ennoble", &[Some(0), Some(1)], EnchantBand::Made);
    (w, thing)
}

#[test]
fn ennoble_makes_a_magic_item_rare_with_one_affix_more_of_the_crystals_colour() {
    let (w, _) = ennobled(0);
    let magic = checked(&w, 0);
    assert_eq!(magic.rarity, Rarity::Rare);
    assert_eq!(magic.affixes.len(), 2);
    let k = kinds(&w, &magic);
    assert!(k.windows(2).all(|p| p[0] <= p[1]), "{k:?}");
    let added = (magic.affixes.iter())
        .find(|a| a.id != "sharp")
        .expect("added");
    assert!(families(&w, "red").contains(&category(&w, added)));
}

#[test]
fn ennoble_names_the_item_and_says_so() {
    let (w, thing) = ennobled(0);
    let name = checked(&w, 0).name.expect("a name");
    let line = format!("{thing} takes the red crystal's glow and wakes as the {name}.");
    assert!(times_said(&w, &line) > 0, "{:?}", texts(&w));
}

/// Both kinds have room on a magic item: the even draw names the kind added.
#[test]
fn ennoble_adds_the_kind_its_even_draw_names() {
    let added = |index| {
        let (w, _) = ennobled(index);
        let magic = checked(&w, 0);
        let a = (magic.affixes.iter())
            .find(|a| a.id != "sharp")
            .expect("added");
        w.content.affixes().get(&a.id).expect("an affix").kind
    };
    assert_eq!(added(0), AffixKind::Prefix);
    assert_eq!(added(1), AffixKind::Suffix);
}

/// A Fine sword holds two, too few for a rare; a Marvellous one of two affixes takes a third.
#[test]
fn ennoble_asks_room_for_one_affix_more() {
    let mut w = world(1);
    magic_sword(&mut w, &["sharp", "of_the_bear"], false, true);
    worked_as(&mut w, Quality::Fine);
    crystal(&mut w, "red");
    refuses(&mut w, "craft:ennoble:a,b", "It would not hold so much.");
    let content = w.content.clone();
    w.edit_player().inventory.change(0, &content, |stack| {
        let worked = Quality::Marvellous.worked(content.object(stack.object));
        stack.set_worked(worked.expect("arms"));
    });
    let before = w.state.time;
    apply(&mut w, "craft:ennoble:a,b");
    assert_eq!(w.state.time.since(before).as_seconds(), 5400);
}

/// A warp on a stack of arrows warps one of them, set apart, and the rest are as they
/// were; a proof item that withstands a warp says so.
#[test]
fn a_warp_on_a_stack_warps_one_and_a_proof_item_says_it_withstood() {
    let mut w = world(2);
    gives(&mut w, "arrow", 40);
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Warped);
    let damaged = |s: &Stack| s.worked().is_some_and(|w| w.damaged);
    let pack = &w.state.player().inventory;
    assert_eq!(pack.len(), 2, "{:?}", texts(&w));
    assert_eq!((pack[0].count, damaged(&pack[0])), (39, false));
    assert_eq!((pack[1].count, damaged(&pack[1])), (1, true));
    assert!(
        times_said(&w, "The arrow warps under your hands.") > 0,
        "{:?}",
        texts(&w)
    );

    let mut w = world(1);
    magic_sword(&mut w, &["sharp"], false, true);
    let content = w.content.clone();
    let adamantium = content.material_id("adamantium").expect("adamantium");
    let at = w.state.player().inventory.len() - 1;
    w.edit_player().inventory.change(at, &content, |sword| {
        *sword = sword
            .clone()
            .with_parts(vec![crate::item_parts::ItemPart::material(
                &content, None, adamantium,
            )]);
    });
    enchant_out(&mut w, "unbind", &[Some(0)], EnchantBand::Warped);
    assert!(!damaged(&w.state.player().inventory[0]));
    assert_eq!(last(&w), "The work goes wrong, but no harm is done.");
}

/// Bread ahead of the sword rots away during the hour: the work finds the sword and the
/// crystal where they went and kindles the sword, never the crystal or the dagger after them.
#[test]
fn a_stack_gone_ahead_of_the_work_never_turns_it_on_the_next() {
    let mut w = world(1);
    let loaf = rotting_loaf(&w);
    gives_stack(&mut w, loaf);
    gives(&mut w, "long_sword", 1);
    crystal(&mut w, "red");
    gives(&mut w, "dagger", 1);
    rig_naturals(&mut w, 3600, "enchant/check/player", [24]);
    apply(&mut w, "craft:kindle:b,c");
    assert_eq!(times_said(&w, "Your loaf of bread has rotted away."), 1);
    let pack = &w.state.player().inventory;
    let made = |s: &Stack| (w.content.object(s.object).name.clone(), s.magic().is_some());
    let made: Vec<_> = pack.iter().map(made).collect();
    assert_eq!(
        made,
        [("long sword".into(), true), ("dagger".into(), false)]
    );
}

/// A pipe takes magic as armour does; of the Bear raises Strength while the pipe is ready in the
/// Tool slot, not in the pack.
#[test]
fn a_pipe_is_enchanted_and_its_magic_works_in_the_tool_slot() {
    use crate::stats::Stat;
    let mut w = world(1);
    gives(&mut w, "pipe", 1);
    crystal(&mut w, "red");
    enchant_out(&mut w, "kindle", &[Some(0), Some(1)], EnchantBand::Made);
    checked(&w, 0);
    let mut w = world(1);
    let strength = |w: &World| (w.state.player().effective_stats()).score(Stat::Strength);
    let bare = strength(&w);
    let bear = [("of_the_bear", 1)];
    let pipe = magic_item(&w, "pipe", (Rarity::Magic, 1), &bear, true);
    gives_stack(&mut w, pipe);
    assert_eq!(strength(&w), bare);
    let content = w.content.clone();
    let tool = content.slot_id("tool").expect("tool");
    w.edit_player().inventory.put_on(&[tool], 0, &content);
    assert_eq!(strength(&w), bare + 1);
}

/// The check is against the strongest tier the work rolled, not the reach: a roll of
/// first tiers adds little, a stronger tier its item level ÷ `level_step`; Unbind reads the
/// tiers it takes off. So skill makes every tier below the reach easier.
#[test]
fn the_difficulty_adds_one_for_every_level_step_of_the_tier() {
    let content = bench().content();
    let rules = content.enchanting();
    let step = rules.level_step;
    let kindle = content.recipe(content.recipes().id("kindle").expect("kindle"));
    assert_eq!(enchant_difficulty(&content, kindle, 0), kindle.difficulty);
    assert_eq!(enchant_difficulty(&content, kindle, 1), kindle.difficulty);
    assert_eq!(
        enchant_difficulty(&content, kindle, 40),
        kindle.difficulty + i32::from(40 / step)
    );
}

/// Unbind rolls nothing: its check is against the strongest tier it takes off.
#[test]
fn unbind_is_against_the_strongest_tier_it_takes_off() {
    let content = bench().content();
    let mut w = world(1);
    magic_sword(&mut w, &["sharp"], false, true);
    let first = content.affixes().get("sharp").expect("sharp").tiers[0].level;
    let (kind, resolved, sword) = work(&w, "unbind", &[Some(0)]);
    let bare = Stack::one(sword.object);
    assert_eq!(
        rolled_level(&content, kind, &sword, &bare, resolved.kept),
        first
    );
}
