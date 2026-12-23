//! Gems: the data is checked; a gem is worth its value × size × cut, and
//! an ornament adds its gem's worth to its item; names, descriptions, colours, and weights follow
//! the gems; identical gems stack; loot finds gems and sets items with them, larger and finer at
//! higher item levels; gems survive saves and replays; shops price them by their gem. How often
//! a purse holds a gem and loot sets an item with one: the balance probes `purse_drop_gem_*` and
//! `loot_set_*` (`cargo xtask balance`).

use crate::action::Positions;
use crate::content::{Cutting, ObjectId, dull};
use crate::item_parts::{GemCut, ItemPart};
use crate::magic::LootGrade;
use crate::magic::describe::lines;
use crate::object::Stack;
use crate::test_support::{
    Scene, act, affixed, builtin, gives_stack, last_text as last, refused, replays_and_saves,
    scene, world,
};
use crate::world::*;

/// A lit room: the player beside a pile with two rubies and a large fine emerald on top.
fn place() -> Scene {
    scene("#######\n#@g...#\n#######")
        .level(
            "[[item]]\nat = [2, 1]\nobject = \"gem\"\nparts = [{ of = \"emerald\", \
size = \"large\", cut = \"fine\" }]",
        )
        .legend('g', "objects = [\"gem:ruby*2\"]")
}

fn object(content: &Content, id: &str) -> ObjectId {
    content
        .object_id(id)
        .unwrap_or_else(|| panic!("object {id}"))
}

fn cutting(content: &Content, size: &str, cut: &str) -> Cutting {
    let gems = content.gems();
    Cutting {
        size: gems.size_id(size).expect(size),
        cut: gems.cut_id(cut).expect(cut),
    }
}

/// A loose gem.
fn gem(content: &Content, gem: &str, size: &str, cut: &str) -> Stack {
    let gems = content.gems();
    let material = content.material_id(gem).expect(gem);
    let part = ItemPart::gem(content, None, material, cutting(content, size, cut));
    Stack::one(gems.object).with_parts(vec![part])
}

/// `id` set with `gem` as its `part`.
fn set(content: &Content, id: &str, part: &str, gem: &str, size: &str, cut: &str) -> Stack {
    let material = content.material_id(gem).expect(gem);
    let part = Some(content.part_id(part).expect(part));
    let set = ItemPart::gem(content, part, material, cutting(content, size, cut));
    Stack::one(object(content, id)).with_parts(vec![set])
}

#[test]
fn bad_gem_data_is_reported() {
    let object = "object = \"gem\"";
    refused(&[
        (
            "gems",
            "plain = true\n\n[[size]]",
            "\n[[size]]",
            "exactly one size",
        ),
        ("gems", object, "object = \"opal\"", "unknown object `opal`"),
        ("gems", object, "object = \"long_sword\"", "no magic item"),
        (
            "gems",
            "part = \"studs\"",
            "part = \"facet\"",
            "unknown part `facet`",
        ),
        (
            "gems",
            "class = \"helmets\"",
            "class = \"hats\"",
            "unknown item class `hats`",
        ),
        (
            "gems",
            "class = \"helmets\"",
            "class = \"rings\"",
            "one ornament per class",
        ),
    ]);
}

/// Rounded to the nearest coin and never below 1, the plain size and cut times one.
#[test]
fn a_gem_is_worth_its_value_times_its_size_and_cut() {
    let gem_worth = |value: u32| {
        let material = format!(
            "[[material]]\nid = \"ruby\"\nname = \"ruby\"\nprecious = true\nvalue = 5000\n\
             gem = {{ color = \"#d3213b\", value = {value}, rarity = 5 }}\n"
        );
        let content = scene("")
            .edit("gems", "value = 30\n", "value = 10\n")
            .edit("gems", "value = 1500\n", "value = 1000\n")
            .edit("gems", "value = 25\n", "value = 50\n")
            .file("data/materials/ruby.toml", &material)
            .content();
        ["small fair", "large fair", "large uncut", "tiny uncut"].map(|cutting| {
            let (size, cut) = cutting.split_once(' ').expect("a size and a cut");
            gem(&content, "ruby", size, cut).value(&content)
        })
    };
    assert_eq!(gem_worth(90), [90, 900, 450, 5], "90 × 10 % × 50 % = 4.5");
    assert_eq!(gem_worth(2), [2, 20, 10, 1]);
}

#[test]
fn a_stack_of_gems_is_worth_each_of_them() {
    let content = builtin();
    let one = gem(&content, "ruby", "medium", "crude");
    let mut three = one.clone();
    three.count = 3;
    assert_eq!(three.value(&content), 3 * one.value(&content));
}

#[test]
fn each_size_and_cut_makes_a_gem_worth_more_than_the_one_before() {
    let content = builtin();
    let gems = content.gems();
    let sizes: Vec<_> = gems.sizes().iter().map(|s| s.value).collect();
    let cuts: Vec<_> = gems.cuts().iter().map(|c| c.value).collect();
    assert!(sizes.is_sorted_by(|a, b| a < b), "{sizes:?}");
    assert!(cuts.is_sorted_by(|a, b| a < b), "{cuts:?}");
}

#[test]
fn an_ornament_adds_its_gems_worth_and_no_weight_to_its_item() {
    let content = builtin();
    for (id, part) in [("long_sword", "pommel"), ("gold_ring", "setting")] {
        let plain = content.object(object(&content, id));
        let ruby = gem(&content, "ruby", "small", "fine").value(&content);
        let with = set(&content, id, part, "ruby", "small", "fine");
        assert_eq!(with.value(&content), u64::from(plain.value) + ruby, "{id}");
        assert_eq!(with.weight(&content), u64::from(plain.weight), "{id}");
    }
}

#[test]
fn a_set_gem_takes_the_place_of_the_items_own() {
    let content = builtin();
    let amulet = set(
        &content,
        "gold_amulet",
        "setting",
        "sapphire",
        "small",
        "fair",
    );
    assert_eq!(amulet.describe(&content), "a gold and sapphire amulet");
    let plain = content.object(amulet.object);
    let sapphire = gem(&content, "sapphire", "small", "fair").value(&content);
    let chain = amulet.value(&content) - sapphire;
    assert!((1..u64::from(plain.value)).contains(&chain), "{chain}");
}

#[test]
fn a_loose_gem_weighs_what_its_size_says() {
    let content = builtin();
    for size in content.gems().sizes() {
        let weight = gem(&content, "ruby", &size.id, "fair").weight(&content);
        assert_eq!(weight, u64::from(size.weight), "{}", size.id);
    }
}

/// The plain size and cut go unsaid.
#[test]
fn loose_gems_are_named_by_their_gem_size_and_cut() {
    let content = builtin();
    for (count, of, size, cut, name) in [
        (1, "ruby", "small", "fair", "a ruby"),
        (2, "ruby", "small", "fair", "2 rubies"),
        (1, "ruby", "small", "uncut", "an uncut ruby"),
        (1, "amethyst", "medium", "fair", "a medium amethyst"),
        (1, "emerald", "large", "fine", "a large fine emerald"),
        (1, "garnet", "tiny", "uncut", "an uncut tiny garnet"),
        (
            3,
            "topaz",
            "medium",
            "exquisite",
            "3 medium exquisite topazes",
        ),
    ] {
        let mut stack = gem(&content, of, size, cut);
        stack.count = count;
        assert_eq!(stack.describe(&content), name);
    }
}

/// The lines of `stack`'s description.
fn described(content: &Content, stack: &Stack) -> Vec<String> {
    let lines = lines(stack, content).into_iter();
    lines.map(|l| l.english(content)).collect()
}

#[test]
fn a_gems_description_always_says_its_size_and_cut() {
    let content = builtin();
    let of = |size: &str, cut: &str| described(&content, &gem(&content, "ruby", size, cut));
    let rough = ["Uncut tiny ruby · ruby · 1 g", "Gem: tiny ruby, uncut"];
    assert_eq!(of("tiny", "uncut"), rough);
    let plain = ["Ruby · ruby · 1 g", "Gem: small ruby, fair cut"];
    assert_eq!(of("small", "fair"), plain);
}

/// A setting joins the material, the other parts name the item.
#[test]
fn an_ornament_names_its_item_by_its_part() {
    let content = builtin();
    for (id, part, of, name) in [
        ("gold_ring", "setting", "ruby", "a gold and ruby ring"),
        (
            "long_sword",
            "pommel",
            "emerald",
            "an emerald-pommelled long sword",
        ),
        (
            "quarterstaff",
            "tip",
            "topaz",
            "a topaz-tipped quarterstaff",
        ),
        ("iron_helm", "studs", "garnet", "a garnet-studded iron helm"),
        (
            "small_shield",
            "inlay",
            "amethyst",
            "an amethyst-inlaid small shield",
        ),
    ] {
        let stack = set(&content, id, part, of, "small", "fine");
        assert_eq!(stack.describe(&content), name);
    }
    let dagger = set(&content, "dagger", "pommel", "ruby", "small", "fine");
    assert_eq!(dagger.names(&content).1, "ruby-pommelled daggers");
}

#[test]
fn an_ornament_is_described_with_its_items_parts() {
    let content = builtin();
    let sword = set(&content, "long_sword", "pommel", "emerald", "small", "fine");
    let lines = described(&content, &sword);
    assert!(
        lines[0].contains("leather grip, emerald pommel"),
        "{lines:?}"
    );
    assert_eq!(lines[1], "Pommel: small emerald, fine cut");
}

/// `[prefix] [ornament] base [suffix]`; a rare item keeps its own name, what it is made of after
/// it; unidentified, the gem shows and the magic does not.
#[test]
fn an_ornament_goes_between_the_prefix_and_the_base() {
    let content = builtin();
    let pommel = set(&content, "long_sword", "pommel", "emerald", "small", "fine");
    let pommel = pommel.own_parts().expect("its pommel").to_vec();
    let (sharp, bear) = (("sharp", 1), ("of_the_bear", 1));
    for (affixes, hidden, known) in [
        (
            &[sharp, bear][..],
            "an emerald-pommelled long sword (magic)",
            "a Sharp emerald-pommelled long sword of the Bear",
        ),
        (
            &[sharp, bear, ("of_quickness", 1)],
            "an emerald-pommelled long sword (rare)",
            "Grim Bite, an emerald-pommelled long sword",
        ),
    ] {
        let mut sword = affixed(&content, "long_sword", affixes).with_parts(pommel.clone());
        assert_eq!(sword.describe(&content), hidden);
        sword.identify();
        assert_eq!(sword.describe(&content), known);
    }
}

#[test]
fn gems_colour_their_glyph() {
    let content = builtin();
    let color = |g: &str| {
        content
            .material(content.material_id(g).unwrap())
            .gem
            .as_ref()
            .unwrap()
            .color
    };
    let emerald = gem(&content, "emerald", "large", "fine");
    assert_eq!(emerald.fg(&content), color("emerald"));
    // Uncut is drawn duller.
    let rough = gem(&content, "emerald", "large", "uncut");
    assert_eq!(rough.fg(&content), dull(color("emerald")));
    assert_ne!(rough.fg(&content), emerald.fg(&content));
    // A ring takes its gem's colour; a sword keeps its own.
    let ring = set(&content, "silver_ring", "setting", "ruby", "small", "fine");
    assert_eq!(ring.fg(&content), color("ruby"));
    let sword = set(&content, "long_sword", "pommel", "ruby", "small", "fine");
    assert_eq!(sword.fg(&content), content.object(sword.object).fg);
    let plain = Stack::one(object(&content, "silver_ring"));
    assert_eq!(plain.fg(&content), content.object(plain.object).fg);
}

#[test]
fn only_identical_gems_stack() {
    let content = builtin();
    let mut pile = Vec::new();
    let small = gem(&content, "ruby", "small", "fair");
    crate::object::add_to_pile(&mut pile, &[small.clone(), small.clone()], &content);
    assert_eq!(pile.len(), 1);
    assert_eq!(pile[0].count, 2);
    let others = [
        gem(&content, "ruby", "medium", "fair"),
        gem(&content, "ruby", "small", "fine"),
        gem(&content, "garnet", "small", "fair"),
    ];
    crate::object::add_to_pile(&mut pile, &others, &content);
    assert_eq!(pile.len(), 4, "another size, cut, or gem is another stack");
    // Swords set with the same gem still do not stack.
    let sword = set(&content, "long_sword", "pommel", "ruby", "small", "fine");
    let mut pack = Vec::new();
    crate::object::add_to_inventory(&mut pack, sword.clone(), &content);
    crate::object::add_to_inventory(&mut pack, sword, &content);
    assert_eq!(pack.len(), 2);
}

#[test]
fn placements_and_items_name_their_gems() {
    let content = place().content();
    let level = content.level("scene").expect("level");
    let pile = &level.objects[&Pos::new(2, 1)];
    let names: Vec<String> = pile.iter().map(|s| s.describe(&content)).collect();
    assert_eq!(names, ["a large fine emerald", "2 rubies"]);
    // A loose gem names its gem; nothing else does, and only gems are named.
    let cases = [
        (
            "objects = [\"gem:ruby*2\"]",
            "objects = [\"gem\"]",
            "name its gem",
        ),
        (
            "objects = [\"gem:ruby*2\"]",
            "objects = [\"dagger:ruby\"]",
            "only a loose gem",
        ),
        (
            "objects = [\"gem:ruby*2\"]",
            "objects = [\"gem:steel\"]",
            "is no gem",
        ),
        (
            "cut = \"fine\"",
            "cut = \"sparkly\"",
            "unknown cut `sparkly`",
        ),
        (
            "of = \"emerald\"",
            "of = \"steel\"",
            "only a gem has a `size`",
        ),
        (
            "of = \"emerald\"",
            "of = \"marble\"",
            "unknown material `marble`",
        ),
        (
            "of = \"emerald\"",
            "part = \"pommel\", of = \"emerald\"",
            "made of one gem, its main part",
        ),
        (
            "object = \"gem\"",
            "object = \"long_sword\"",
            "never its main part",
        ),
    ];
    for (from, to, expected) in cases {
        let err = place()
            .edit("levels/scene.toml", from, to)
            .load()
            .expect_err(expected);
        assert!(
            err.message.contains(expected),
            "{expected}: {}",
            err.message
        );
    }
}

/// A creature's drop purse at item level 1 on a stream rigged so it holds something.
fn a_full_purse() -> Vec<Stack> {
    use crate::wealth::{PurseSpec, Source, purse};
    let content = builtin();
    let spec = PurseSpec::of(&content, Source::Drop, 1, None);
    let none = &crate::magic::loot::Finder::NONE;
    let mut rng = crate::test_support::rigged_stream("test/gems/purse", |r| {
        !purse(&content, &spec, none, r.fork()).is_empty()
    });
    purse(&content, &spec, none, rng.fork())
}

#[test]
fn a_purse_that_holds_a_gem_holds_it_alone() {
    let content = builtin();
    let found = a_full_purse();
    assert!(
        found.len() == 1 && found[0].gem(&content).is_some(),
        "{found:?}"
    );
    assert!(found[0].is_valid_for(&content));
}

/// The weighted mean of the indices `weights` give their entries, in hundredths.
fn mean_index<T>(weights: &[(T, u32)]) -> u32 {
    let total: u32 = weights.iter().map(|(_, w)| w).sum();
    let sum: u32 = (weights.iter().enumerate())
        .map(|(i, (_, w))| i as u32 * w)
        .sum();
    sum * 100 / total.max(1)
}

#[test]
fn gems_found_deeper_run_larger() {
    let gems = builtin().gems().clone();
    assert!(mean_index(&gems.size_weights(8)) > mean_index(&gems.size_weights(1)));
}

#[test]
fn gems_found_deeper_run_finer() {
    let gems = builtin().gems().clone();
    assert!(mean_index(&gems.cut_weights(8, false)) > mean_index(&gems.cut_weights(1, false)));
}

/// A ring found at item level 5 on a stream rigged so it is set with a gem (its material may be
/// its own or another).
fn a_set_ring() -> Stack {
    let content = builtin();
    let ring = content.object(object(&content, "gold_ring")).class;
    let set = |s: &Stack| {
        content.object(s.object).class == ring
            && s.gem(&content).is_none()
            && s.parts(&content).iter().any(|p| p.gem.is_some())
    };
    let mut rng = crate::test_support::rigged_stream("test/ornaments", |r| {
        crate::test_support::found(&content, r, 5, LootGrade::Any).is_some_and(|s| set(&s))
    });
    crate::test_support::found(&content, &mut rng, 5, LootGrade::Any).expect("a ring")
}

#[test]
fn a_gem_loot_sets_is_never_uncut() {
    let content = builtin();
    let parts = a_set_ring().parts(&content);
    let set = parts.iter().find_map(|p| p.gem).expect("a gem");
    assert!(!content.gems().cut(set.cut).rough);
}

#[test]
fn a_set_items_main_part_is_no_gem() {
    let content = builtin();
    assert!(a_set_ring().parts(&content)[0].gem.is_none());
}

/// The arena with the run seed rigged so that its first creature that drops loot drops a gem
/// when it dies: the world, that creature, and what it drops.
fn gem_dropper() -> (World, Actor, Vec<Stack>) {
    let mut w = world("arena");
    let kobold = (w.state().actors.values())
        .find(|a| w.content().creature(a.creature).loot > 0)
        .cloned()
        .expect("a creature that drops loot");
    let gem = |w: &World, s: &Stack| s.gem(w.content()).is_some();
    crate::test_support::rig_trial(
        &mut w,
        |w| w.loot_of(&kobold),
        |w, dropped| dropped.iter().any(|s| gem(w, s)),
    );
    let dropped = w.loot_of(&kobold);
    (w, kobold, dropped)
}

#[test]
fn a_creatures_gem_comes_after_its_item_never_in_its_place() {
    let (w, _, dropped) = gem_dropper();
    let gem = |s: &Stack| s.gem(w.content()).is_some();
    assert!(dropped.iter().all(|s| s.is_valid_for(w.content())));
    let (last, items) = dropped.split_last().expect("a drop");
    assert!(
        gem(last) && !items.is_empty() && !items.iter().any(gem),
        "{dropped:?}"
    );
}

/// The gem room after picking up its pile.
fn picked_up() -> World {
    let mut w = place().world();
    act(&mut w, "move:E pickup");
    w
}

#[test]
fn gems_replay_and_save() {
    replays_and_saves(place().world(), "move:E pickup drop:a");
}

#[test]
fn picked_up_gems_are_named_in_the_pack_and_its_dump() {
    let w = picked_up();
    let names = crate::test_support::pack_names(&w);
    assert_eq!(names, ["a large fine emerald", "2 rubies"]);
    let dump = crate::dump::layer_rows(&w, crate::dump::Layer::Inventory).join("\n");
    assert!(dump.contains("a large fine emerald"), "{dump}");
}

#[test]
fn a_save_whose_gem_the_content_does_not_know_or_that_has_none_is_refused() {
    let opal = ItemPart {
        part: None,
        of: "opal".into(),
        gem: Some(GemCut {
            size: "small".into(),
            cut: "fair".into(),
        }),
    };
    let w = picked_up();
    let none = Stack::one(object(w.content(), "gem"));
    for bad in [none.clone().with_parts(vec![opal]), none] {
        let mut w = w.clone();
        gives_stack(&mut w, bad);
        let loaded = World::from_state(w.content().clone(), w.state().clone());
        assert!(matches!(loaded, Err(WorldError::InconsistentState(_))));
    }
}

/// A general store with the player in it, a gem of each of `cuttings` (its size and cut) last in
/// their pack; the player's favour with it and the gems.
fn store(cuttings: &[(&str, &str)]) -> (World, i32, Vec<Stack>) {
    let shop = "[[shop]]\nkind = \"general_store\"\nkeeper = \"Hilda\"\narea = [1, 1, 3, 1]\npost = [3, 1]";
    let mut w = scene("#####\n#@..#\n#####").level(shop).world();
    let content = w.content().clone();
    let gems = cuttings.iter();
    let gems: Vec<Stack> = gems
        .map(|(size, cut)| gem(&content, "garnet", size, cut))
        .collect();
    for gem in &gems {
        gives_stack(&mut w, gem.clone());
    }
    let favour = crate::world::people::shop::favour(&content, content.shops(), w.state.player());
    (w, favour, gems)
}

#[test]
fn a_store_pays_for_a_gem_by_its_size_and_cut() {
    let (w, favour, gems) = store(&[("medium", "fine"), ("tiny", "uncut")]);
    let (shops, kind) = (w.content().shops(), w.state.current().shops[0].kind);
    let offer = |gem| shops.offer(w.content(), kind, gem, favour);
    assert!(offer(&gems[0]) > offer(&gems[1]));
}

#[test]
fn a_gem_sold_and_taken_back_owes_its_own_price() {
    let (mut w, favour, gems) = store(&[("medium", "fine")]);
    let at = w.state.player().inventory.len() - 1;
    w.apply(&Action::Sell(Positions::of([at])));
    assert!(last(&w).contains("medium fine garnet"), "{}", last(&w));
    act(&mut w, "pickup");
    let content = w.content().clone();
    let (shops, shop) = (content.shops(), &w.state.current().shops[0]);
    let owed = shop.owed(shops, &content, favour);
    assert_eq!(owed, shops.price(&content, shop.kind, &gems[0], favour));
    assert!(owed > shops.offer(&content, shop.kind, &gems[0], favour));
}

#[test]
fn no_shop_stocks_gems() {
    let content = builtin();
    let (shops, gem) = (content.shops(), object(&content, "gem"));
    for def in shops.defs() {
        let kind = shops.id(&def.id).expect("a shop");
        assert!(!shops.stocks(&content, kind, gem), "{}", def.id);
    }
}
