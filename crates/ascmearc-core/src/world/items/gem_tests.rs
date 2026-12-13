//! Gems (#191): the data is checked; a gem is worth its value × size × cut, and
//! an ornament adds its gem's worth to its item; names, descriptions, colours, and weights follow
//! the gems; identical gems stack; loot finds gems and sets items with them, larger and finer at
//! higher item levels; gems survive saves and replays; shops price them by their gem. How often
//! a purse holds a gem and loot sets an item with one: the balance probes `purse_drop_gem_*` and
//! `loot_set_*` (`cargo xtask balance`).

use crate::action::{Positions, parse_actions};
use crate::color::Rgb;
use crate::content::{ContentFiles, Cutting, ObjectId, dull};
use crate::item_parts::{GemCut, ItemPart};
use crate::magic::describe::lines;
use crate::magic::{Affix, LootGrade, Magic, Rarity};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::builtin;
use crate::world::*;

// A lit room: the player beside a pile with two rubies and a large fine emerald on top.
const LEVEL: &str = r##"
name = "Gems"
ambient = [255, 255, 255, 0]
map = '''
#######
#@g...#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"g" = { terrain = "floor", objects = ["gem:ruby*2"] }

[[item]]
at = [2, 1]
object = "gem"
parts = [{ of = "emerald", size = "large", cut = "fine" }]
"##;

fn content() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert("levels/gems.toml", LEVEL);
    files.insert(
        "scenarios/gems.toml",
        "name = \"Gems\"\nstart_level = \"gems\"\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
}

fn object(content: &Content, id: &str) -> ObjectId {
    content
        .object_id(id)
        .unwrap_or_else(|| panic!("object {id}"))
}

fn cutting(content: &Content, size: &str, cut: &str) -> Cutting {
    let gems = content.gems().expect("gems");
    Cutting {
        size: gems.size_id(size).expect(size),
        cut: gems.cut_id(cut).expect(cut),
    }
}

/// A loose gem.
fn gem(content: &Content, gem: &str, size: &str, cut: &str) -> Stack {
    let gems = content.gems().expect("gems");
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
fn every_gem_is_precious_and_the_plain_one_a_small_fair_cut() {
    let content = builtin();
    let gems = content.gems().expect("gems");
    assert!(
        content
            .materials()
            .iter()
            .all(|m| m.gem.is_none() || m.precious)
    );
    assert_eq!(gems.plain(), cutting(&content, "small", "fair"));
}

#[test]
fn bad_gem_data_is_reported() {
    let gems = include_str!("../../../../../assets/data/gems.toml");
    let cases = [
        (
            "data/gems.toml",
            gems.replacen("plain = true", "", 1),
            "exactly one size",
        ),
        (
            "data/gems.toml",
            gems.replace("object = \"gem\"", "object = \"opal\""),
            "no such object",
        ),
        (
            "data/gems.toml",
            gems.replace("object = \"gem\"", "object = \"long_sword\""),
            "no magic item",
        ),
        (
            "data/gems.toml",
            gems.replace("part = \"studs\"", "part = \"facet\""),
            "no part `facet`",
        ),
        (
            "data/gems.toml",
            gems.replace("class = \"helmets\"", "class = \"hats\""),
            "no such item class",
        ),
        (
            "data/gems.toml",
            gems.replace("class = \"helmets\"", "class = \"rings\""),
            "one ornament per class",
        ),
    ];
    for (file, text, expected) in cases {
        let mut files = ContentFiles::builtin();
        files.insert(file, &text);
        let err = Content::load(&files).expect_err(expected);
        assert!(
            err.message.contains(expected),
            "{expected}: {}",
            err.message
        );
    }
}

#[test]
fn a_gem_is_worth_its_value_times_its_size_and_cut() {
    let content = builtin();
    let gems = content.gems().expect("gems");
    let worth = |g: &str, size: &str, cut: &str| gem(&content, g, size, cut).value(&content);
    // The plain size and cut are ×1 both: a gem's own value.
    assert_eq!(worth("ruby", "small", "fair"), 300);
    assert_eq!(worth("diamond", "small", "fair"), 400);
    // 300 × 15 × 1.6.
    assert_eq!(worth("emerald", "large", "fine"), 7200);
    // 60 × 0.3 × 0.25 = 4.5, rounded to the nearest coin; never below 1.
    assert_eq!(worth("garnet", "tiny", "uncut"), 5);
    assert_eq!(worth("smokestone", "tiny", "uncut"), 2);
    // The most precious: 400 × 50 × 4.
    assert_eq!(worth("diamond", "huge", "flawless"), 80_000);
    // A stack is worth each one times the count.
    let mut rubies = gem(&content, "ruby", "medium", "crude");
    rubies.count = 3;
    assert_eq!(rubies.value(&content), 3 * 720);
    // Every size and cut makes a gem worth more than the one before.
    let ruby = content
        .material(content.material_id("ruby").unwrap())
        .gem
        .clone()
        .unwrap();
    for (i, _) in gems.sizes().iter().enumerate().skip(1) {
        let at = |s: usize| Cutting {
            size: crate::content::GemSizeId(s as u8),
            cut: gems.plain().cut,
        };
        assert!(gems.value(&ruby, at(i)) > gems.value(&ruby, at(i - 1)));
    }
}

#[test]
fn an_ornament_adds_its_gems_worth_to_its_item() {
    let content = builtin();
    let sword = content.object(object(&content, "long_sword"));
    let pommelled = set(&content, "long_sword", "pommel", "emerald", "small", "fine");
    // The long sword's own parts are all still there, at their shares; the pommel weighs nothing.
    assert_eq!(pommelled.value(&content), u64::from(sword.value) + 480);
    // A ring's setting is a part it did not have.
    let ring = content.object(object(&content, "gold_ring"));
    let set_ring = set(&content, "gold_ring", "setting", "ruby", "small", "fair");
    assert_eq!(set_ring.value(&content), u64::from(ring.value) + 300);
    // The gold amulet's own ruby setting gives way to a sapphire: the plain parts left (the
    // gold chain, 90% of its weight but nearly all of its materials' worth, gold being worth
    // twenty times the ruby's material) are worth 200 × 90 × 2000 / (90 × 2000 + 10 × 100), and
    // the sapphire its own.
    let amulet = set(
        &content,
        "gold_amulet",
        "setting",
        "sapphire",
        "small",
        "fair",
    );
    assert_eq!(amulet.value(&content), 199 + 280);
    // Weight: an ornament weighs nothing beside its item; a loose gem what its size says.
    assert_eq!(pommelled.weight(&content), u64::from(sword.weight));
    assert_eq!(gem(&content, "ruby", "huge", "fair").weight(&content), 4);
    assert_eq!(gem(&content, "ruby", "tiny", "fair").weight(&content), 1);
}

#[test]
fn loose_gems_are_named_by_their_gem_size_and_cut() {
    let content = builtin();
    let name = |g: &str, size: &str, cut: &str| gem(&content, g, size, cut).describe(&content);
    assert_eq!(name("ruby", "small", "fair"), "a ruby");
    assert_eq!(name("emerald", "large", "fine"), "a large fine emerald");
    assert_eq!(name("garnet", "tiny", "uncut"), "an uncut tiny garnet");
    assert_eq!(name("ruby", "small", "uncut"), "an uncut ruby");
    assert_eq!(name("amethyst", "medium", "fair"), "a medium amethyst");
    assert_eq!(name("diamond", "small", "flawless"), "a flawless diamond");
    let mut topazes = gem(&content, "topaz", "medium", "exquisite");
    topazes.count = 3;
    assert_eq!(topazes.describe(&content), "3 medium exquisite topazes");
    let mut rubies = gem(&content, "ruby", "small", "fair");
    rubies.count = 2;
    assert_eq!(rubies.describe(&content), "2 rubies");
    // The description says the size and cut always, and what it weighs.
    let text = |s: &Stack| -> Vec<String> {
        lines(s, &content)
            .into_iter()
            .map(|l| l.english(&content))
            .collect()
    };
    assert_eq!(
        text(&gem(&content, "garnet", "tiny", "uncut")),
        [
            "Uncut tiny garnet · garnet · 1 g",
            "Gem: tiny garnet, uncut"
        ]
    );
    assert_eq!(
        text(&gem(&content, "ruby", "small", "fair")),
        ["Ruby · ruby · 1 g", "Gem: small ruby, fair cut"]
    );
}

#[test]
fn ornaments_go_in_the_naming_order_and_the_description() {
    let content = builtin();
    let sword = || set(&content, "long_sword", "pommel", "emerald", "small", "fine");
    assert_eq!(
        sword().describe(&content),
        "an emerald-pommelled long sword"
    );
    let lines_of = |s: &Stack| -> Vec<String> {
        lines(s, &content)
            .into_iter()
            .map(|l| l.english(&content))
            .collect()
    };
    let text = lines_of(&sword());
    assert_eq!(
        text[..2],
        [
            "Emerald-pommelled long sword · steel blade, leather grip, emerald pommel · 1.8 kg",
            "Pommel: small emerald, fine cut"
        ]
    );
    // Magic: [prefix] [ornament] base [suffix]; unidentified, its gem shows and its magic not.
    let affixes = vec![
        Affix {
            id: "sharp".into(),
            tier: 1,
            value: 1,
        },
        Affix {
            id: "of_the_bear".into(),
            tier: 1,
            value: 1,
        },
    ];
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: affixes.clone(),
        name: None,
        identified: true,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let own = sword().own_parts().expect("its pommel").to_vec();
    let sharp =
        Stack::with_magic(object(&content, "long_sword"), 1, magic.clone()).with_parts(own.clone());
    assert_eq!(
        sharp.describe(&content),
        "a Sharp emerald-pommelled long sword of the Bear"
    );
    assert_eq!(
        sharp.title(&content),
        "Sharp emerald-pommelled long sword of the Bear"
    );
    let unknown = Magic {
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
        ..magic.clone()
    };
    let hidden =
        Stack::with_magic(object(&content, "long_sword"), 1, unknown).with_parts(own.clone());
    assert_eq!(
        hidden.describe(&content),
        "an emerald-pommelled long sword (magic)"
    );
    // A rare item keeps its two-word name; what it is made of follows it, and its description.
    let rare = Magic {
        rarity: Rarity::Rare,
        name: Some("Grim Bite".into()),
        ..magic
    };
    let grim = Stack::with_magic(object(&content, "long_sword"), 1, rare).with_parts(own);
    assert_eq!(grim.title(&content), "Grim Bite");
    assert_eq!(
        grim.describe(&content),
        "Grim Bite, an emerald-pommelled long sword"
    );
    assert!(lines_of(&grim).contains(&"Pommel: small emerald, fine cut".to_string()));
    // Each class's part: a setting joins the material, the others name the item.
    let named = |id: &str, part: &str, g: &str| {
        set(&content, id, part, g, "small", "fine").describe(&content)
    };
    assert_eq!(
        named("gold_ring", "setting", "ruby"),
        "a gold and ruby ring"
    );
    assert_eq!(
        named("iron_ring", "setting", "zircon"),
        "an iron and zircon ring"
    );
    assert_eq!(
        named("gold_amulet", "setting", "sapphire"),
        "a gold and sapphire amulet"
    );
    assert_eq!(
        named("quarterstaff", "tip", "topaz"),
        "a topaz-tipped quarterstaff"
    );
    assert_eq!(
        named("iron_helm", "studs", "garnet"),
        "a garnet-studded iron helm"
    );
    assert_eq!(
        named("small_shield", "inlay", "amethyst"),
        "an amethyst-inlaid small shield"
    );
    let mut daggers = set(&content, "dagger", "pommel", "ruby", "small", "fine");
    daggers.count = 1;
    assert_eq!(daggers.names(&content).1, "ruby-pommelled daggers");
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
    assert_eq!(emerald.fg(&content), Rgb::new(0x2e, 0xa0, 0x5a));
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
    let content = content();
    let level = content.level("gems").expect("level");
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
        ("cut = \"fine\"", "cut = \"sparkly\"", "no cut `sparkly`"),
        (
            "of = \"emerald\"",
            "of = \"steel\"",
            "only a gem has a `size`",
        ),
        ("of = \"emerald\"", "of = \"marble\"", "no such material"),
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
        let mut files = ContentFiles::builtin();
        files.insert("levels/gems.toml", &LEVEL.replace(from, to));
        files.insert(
            "scenarios/gems.toml",
            "name = \"Gems\"\nstart_level = \"gems\"\n",
        );
        let err = Content::load(&files).expect_err(expected);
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
}

#[test]
fn a_purses_gem_is_valid() {
    let content = builtin();
    assert!(a_full_purse().iter().all(|s| s.is_valid_for(&content)));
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
    let gems = builtin().gems().expect("gems").clone();
    assert!(mean_index(&gems.size_weights(8)) > mean_index(&gems.size_weights(1)));
}

#[test]
fn gems_found_deeper_run_finer() {
    let gems = builtin().gems().expect("gems").clone();
    assert!(mean_index(&gems.cut_weights(8, false)) > mean_index(&gems.cut_weights(1, false)));
}

/// A ring found at item level 5 on a stream rigged so it is set with a gem (its material may be
/// its own or another, #193).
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
    assert!(!content.gems().expect("gems").cut(set.cut).rough);
}

#[test]
fn a_set_items_main_part_is_no_gem() {
    let content = builtin();
    assert!(a_set_ring().parts(&content)[0].gem.is_none());
}

/// The arena with the run seed rigged so that its first creature that drops loot drops a gem
/// when it dies: the world, that creature, and what it drops.
fn gem_dropper() -> (World, Actor, Vec<Stack>) {
    let mut w = World::new(content(), "arena", None).expect("world");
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
fn a_creatures_gem_comes_beside_its_item_never_in_its_place() {
    let (w, _, dropped) = gem_dropper();
    let (loose, items): (Vec<&Stack>, Vec<&Stack>) =
        dropped.iter().partition(|s| s.gem(w.content()).is_some());
    assert_eq!(loose.len(), 1, "{dropped:?}");
    assert!(!items.is_empty(), "{dropped:?}");
}

#[test]
fn a_creatures_gem_comes_after_its_item() {
    let (w, _, dropped) = gem_dropper();
    assert!(dropped.last().is_some_and(|s| s.gem(w.content()).is_some()));
}

#[test]
fn what_a_creature_drops_is_valid() {
    let (w, _, dropped) = gem_dropper();
    assert!(dropped.iter().all(|s| s.is_valid_for(w.content())));
}

#[test]
fn the_same_creature_drops_the_same() {
    let (w, kobold, dropped) = gem_dropper();
    assert_eq!(w.loot_of(&kobold), dropped);
}

/// The gem room after picking up its pile, with the replay of it.
fn picked_up() -> (World, Replay) {
    let content = content();
    let mut w = World::new(content, "gems", None).expect("world");
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:E pickup").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn picked_up_gems_are_named_by_their_gem_size_and_cut() {
    let (w, _) = picked_up();
    let names: Vec<String> = (w.perception().inventory().iter())
        .map(|s| s.describe(w.content()))
        .collect();
    assert_eq!(names, ["a large fine emerald", "2 rubies"]);
}

#[test]
fn the_inventory_dump_names_gems_as_the_player_knows_them() {
    let (w, _) = picked_up();
    let dump = crate::dump::layer_rows(&w, crate::dump::Layer::Inventory).join("\n");
    assert!(dump.contains("a large fine emerald"), "{dump}");
}

#[test]
fn gems_survive_a_save() {
    let (w, _) = picked_up();
    let bytes = crate::save::encode(&w);
    let back = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(back.state(), w.state());
    assert_eq!(back.state_hash(), w.state_hash());
}

#[test]
fn picking_up_gems_replays() {
    let (w, replay) = picked_up();
    let replayed = Replay::from_json(&replay.to_json()).expect("replay");
    let again = replayed.run(w.content().clone()).expect("no divergence");
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn a_save_with_a_gem_content_does_not_know_is_refused() {
    let (w, _) = picked_up();
    let content = w.content().clone();
    let mut bad = w.state().clone();
    let player = bad.player;
    let mut edit = bad.actors.get_mut(&player).expect("player").edit(&content);
    edit.inventory.push(
        Stack::one(object(&content, "gem")).with_parts(vec![ItemPart {
            part: None,
            of: "opal".into(),
            gem: Some(GemCut {
                size: "small".into(),
                cut: "fair".into(),
            }),
        }]),
        &content,
    );
    drop(edit);
    assert!(World::from_state(content, bad).is_err());
}

#[test]
fn a_save_with_a_loose_gem_without_its_gem_is_refused() {
    let (w, _) = picked_up();
    let content = w.content().clone();
    let mut bad = w.state().clone();
    let player = bad.player;
    let mut edit = bad.actors.get_mut(&player).expect("player").edit(&content);
    let pack = &mut edit.inventory;
    pack.push(Stack::one(object(&content, "gem")), &content);
    drop(edit);
    assert!(World::from_state(content, bad).is_err());
}

/// Grimbold's General Store, the player put inside by the door (shop_tests' `IN_SHOP`), carrying
/// a medium fine garnet (worth more than the keeper's purse) and a tiny uncut one besides what
/// they had: the world, the store's kind, the two gems, and the keeper's favour.
fn gems_in_the_store() -> (World, crate::content::ShopId, Stack, Stack, i32) {
    let content = builtin();
    let mut w = World::new(content.clone(), "courtyard", None).expect("courtyard");
    for action in parse_actions("goto:54,14 open:W").expect("actions") {
        w.apply(&action);
    }
    let shops = content.shops().expect("shops");
    let kind = w.state.current().shops[0].kind;
    let fine = gem(&content, "garnet", "medium", "fine");
    let rough = gem(&content, "garnet", "tiny", "uncut");
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let pack = &mut edit.inventory;
    pack.push(fine.clone(), &content);
    pack.push(rough.clone(), &content);
    drop(edit);
    let f = crate::world::people::shop::favour(&content, shops, w.state.player());
    (w, kind, fine, rough, f)
}

/// [`gems_in_the_store`] with the fine garnet sold.
fn fine_garnet_sold() -> (World, crate::content::ShopId, Stack, i32) {
    let (mut w, kind, fine, _, f) = gems_in_the_store();
    let len = w.perception().inventory().len();
    w.apply(&Action::Sell(Positions::of([len - 2])));
    (w, kind, fine, f)
}

#[test]
fn the_general_store_pays_for_a_gem_by_its_gem_size_and_cut() {
    let (w, kind, fine, rough, f) = gems_in_the_store();
    let shops = w.content().shops().expect("shops");
    assert!(shops.offer(w.content(), kind, &fine, f) > shops.offer(w.content(), kind, &rough, f));
}

#[test]
fn selling_a_gem_is_told_by_its_gem() {
    let (w, ..) = fine_garnet_sold();
    let last = w.messages().iter().last().expect("said").text.clone();
    assert!(last.contains("medium fine garnet"), "{last}");
}

#[test]
fn a_sold_gem_picked_back_up_owes_its_price_by_its_gem() {
    let (mut w, kind, fine, f) = fine_garnet_sold();
    let content = w.content().clone();
    let shops = content.shops().expect("shops");
    w.apply(&Action::PickUp(Positions::of([0])));
    let owed = w.state.current().shops[0].owed(shops, &content, f);
    assert_eq!(owed, shops.price(&content, kind, &fine, f));
}

#[test]
fn a_gem_bought_back_costs_more_than_it_sold_for() {
    let (mut w, kind, fine, f) = fine_garnet_sold();
    let content = w.content().clone();
    let shops = content.shops().expect("shops");
    let offer = shops.offer(&content, kind, &fine, f);
    w.apply(&Action::PickUp(Positions::of([0])));
    assert!(w.state.current().shops[0].owed(shops, &content, f) > offer);
}

#[test]
fn nobody_stocks_gems() {
    let (w, kind, fine, ..) = gems_in_the_store();
    let shops = w.content().shops().expect("shops");
    assert!(!shops.stocks(w.content(), kind, fine.object));
}
