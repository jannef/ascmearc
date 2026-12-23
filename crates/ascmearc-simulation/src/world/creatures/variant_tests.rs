//! Items made of another material than their base item: the materials' properties and construction
//! lists are checked as content loads; a variant weighs, strikes, protects, and is worth what its
//! material makes it, is drawn in its colour, and is named "[ornament] [material] base"; it is
//! placed by level files, refused off its base item's list, and survives saves and replays. Loot
//! and creatures' gear draw variants by how often materials are found, and the built-in materials
//! and lists are data: every variant each list allows is valid and named, and only
//! what suits an item's role is ever drawn.

use crate::action::parse_actions;
use crate::color::Rgb;
use crate::content::{ContentFiles, ObjectId, PartRole};
use crate::item_parts::ItemPart;
use crate::magic::describe::lines;
use crate::magic::{Affix, Magic, Rarity};
use crate::object::Stack;
use crate::test_support::{Scene, builtin, refused_files, replays_and_saves, scene};
use crate::variant::Source;
use crate::world::*;

/// A lit room: the player beside a bronze long sword, and a pile of a tin chain mail shirt on a
/// steel dagger.
fn level() -> Scene {
    scene("########\n#@sm...#\n########")
        .legend('s', "objects = [\"long_sword:bronze\"]")
        .legend('m', "objects = [\"chain_mail:tin\", \"dagger\"]")
}

/// Materials on steel's scale, as the built-in lists give them.
const MATERIALS: &[(&str, &str)] = &[
    (
        "steel",
        "group = \"metal\"\ncolor = \"#a8b0b8\"\nto_hit = 0\ndamage = 0\nprotection = 100",
    ),
    (
        "iron",
        "group = \"metal\"\ncolor = \"#7a7d80\"\nto_hit = -1\ndamage = 0\nprotection = 90\n\
         value = 60",
    ),
    (
        "bronze",
        "group = \"metal\"\ncolor = \"#cd7f32\"\nweight = 112\ndamage = -1\nprotection = 80\n\
         value = 80",
    ),
    (
        "tin",
        "group = \"metal\"\ncolor = \"#c9ccce\"\nweight = 93\ndamage = -2\nprotection = 40\n\
         value = 40",
    ),
    (
        "gold",
        "precious = true\ngroup = \"metal\"\ncolor = \"#ffd24a\"\nweight = 246\nto_hit = -2\n\
         damage = 1\nprotection = 50\nvalue = 2000",
    ),
    (
        "silver",
        "precious = true\ngroup = \"metal\"\ncolor = \"#d9dee3\"\nweight = 134\nto_hit = -1\n\
         damage = -1\nprotection = 50\nvalue = 1500",
    ),
    (
        "leather",
        "group = \"hide\"\ncolor = \"#8b5a2b\"\nweight = 35\nprotection = 30\nvalue = 50",
    ),
    (
        "dragonscale",
        "group = \"hide\"\ncolor = \"#3fa36b\"\nweight = 40\nprotection = 130\nvalue = 3000",
    ),
    (
        "bone",
        "group = \"bone\"\ncolor = \"#e3dac9\"\nweight = 60\ndamage = -1\nprotection = 50\n\
         value = 30",
    ),
];

/// How often loot and creatures' gear are made of them.
const FOUND: &[(&str, &str)] = &[
    (
        "steel",
        "rarity = { weight = 300, per_level = 60 }\ngear = { weight = 20, per_level = 15 }",
    ),
    ("iron", "rarity = { weight = 300 }\ngear = { weight = 300 }"),
    (
        "bronze",
        "rarity = { weight = 800, per_level = -40 }\ngear = { weight = 600, per_level = -25 }",
    ),
    (
        "tin",
        "rarity = { weight = 300, per_level = -20 }\ngear = { weight = 200 }",
    ),
    ("gold", "rarity = { weight = 10 }\ngear = { weight = 5 }"),
    ("silver", "rarity = { weight = 10 }\ngear = { weight = 5 }"),
    (
        "leather",
        "rarity = { weight = 800 }\ngear = { weight = 800 }",
    ),
    ("dragonscale", "rarity = { weight = 10, level = 16 }"),
    ("bone", "rarity = { weight = 300 }\ngear = { weight = 600 }"),
];

/// Built-in content with [`MATERIALS`] as often found as [`FOUND`] says, these construction
/// lists, and the level.
fn variants() -> Scene {
    let mut place = level().file(
        // The hand-made dagger's stone is gone from this dagger's list: its bone alone.
        "data/recipes/woodcraft/dagger_by_hand.toml",
        "[[recipe]]\nid = \"dagger_by_hand\"\nresult = { object = \"dagger\" }\ndifficulty = 10\n\
         seconds = 1800\nknife = true\n[recipe.parts]\nmain = { stock = [\"bone\"] }\n",
    );
    for (id, fields) in MATERIALS {
        let found = (FOUND.iter()).find(|(m, _)| m == id).map_or("", |(_, f)| f);
        place = place.file(
            &format!("data/materials/{id}.toml"),
            &format!("[[material]]\nid = \"{id}\"\nname = \"{id}\"\n{fields}\n{found}\n"),
        );
    }
    for (id, list) in [
        ("long_sword", "[\"metal\"]"),
        ("dagger", "[\"metal\", \"bone\"]"),
        ("chain_mail", "[\"metal\"]"),
        ("leather_jerkin", "[\"hide\"]"),
        ("iron_shod_boots", "[\"metal\"]"),
        ("gold_ring", "[\"any\"]"),
        ("iron_helm", "[\"metal\", \"hide\", \"bone\"]"),
    ] {
        place = made_of(place, id, list);
    }
    place
}

/// `id`'s object file with its main part's construction list `list` (whatever it had).
fn made_of(place: Scene, id: &str, list: &str) -> Scene {
    let path = format!("data/objects/{id}.toml");
    let text = object_file(&path);
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with("made_of")).collect();
    place.file(&path, &format!("{}\nmade_of = {list}\n", kept.join("\n")))
}

fn object_file(path: &str) -> String {
    (ContentFiles::builtin().table("objects"))
        .find(|(p, _)| *p == path)
        .map(|(_, t)| t.to_string())
        .unwrap_or_else(|| panic!("{path}"))
}

fn object(content: &Content, id: &str) -> ObjectId {
    content
        .object_id(id)
        .unwrap_or_else(|| panic!("object {id}"))
}

/// `id` made of `material` (its main part).
fn variant(content: &Content, id: &str, material: &str) -> Stack {
    let m = content.material_id(material).expect(material);
    Stack::one(object(content, id)).with_parts(vec![ItemPart::material(content, None, m)])
}

#[test]
fn materials_check_their_properties() {
    let odd = "[[material]]\nid = \"odd\"\nname = \"odd\"\n";
    // A gem is set, never made into anything: it has no group; and names show it.
    let grouped = "precious = true\ngroup = \"stone\"\n\
                   gem = { color = \"#d3213b\", value = 300, rarity = 5 }";
    let hidden = "gem = { color = \"#d3213b\", value = 300, rarity = 5 }";
    let rows = [
        ("weight = 0", "`weight`"),
        ("rarity = { weight = 10 }", "only a material of a `group`"),
        ("color = \"red\"", "color"),
        (grouped, "never what one is made of"),
        (hidden, "a gem is `precious`"),
    ];
    let path = "data/materials/odd.toml";
    refused_files(&rows.map(|(fields, message)| (path, format!("{odd}{fields}\n"), message)));
}

/// A found weight: nothing below its own level, the weight there, and `per_level` for each
/// level past it, never below 0.
#[test]
fn a_found_weight_starts_at_its_level_and_changes_by_each_past_it() {
    let found = |weight, per_level, level| crate::content::Found {
        weight,
        per_level,
        level,
    };
    for (found, levels, weights) in [
        (found(80, -10, 3), [2, 3, 5, 11, 20], [0, 80, 60, 0, 0]),
        (found(10, 8, 20), [1, 19, 20, 21, 40], [0, 0, 10, 18, 170]),
        // With no own level (the default 1), as from level 1.
        (
            found(800, -40, 1),
            [0, 1, 11, 21, 30],
            [800, 800, 400, 0, 0],
        ),
    ] {
        assert_eq!(levels.map(|l| found.at(l)), weights);
    }
}

#[test]
fn construction_lists_name_groups_and_materials() {
    let content = variants().content();
    let id = |m: &str| content.material_id(m).expect(m);
    let sword = content.object(object(&content, "long_sword"));
    // Groups, sorted by id; the grip has no list: only its own leather.
    let mut metals: Vec<_> = (content.materials().iter().enumerate())
        .filter(|(_, m)| m.group.as_deref() == Some("metal"))
        .map(|(i, m)| (m.id.clone(), crate::content::MaterialId(i as u16)))
        .collect();
    metals.sort();
    let metals: Vec<_> = metals.into_iter().map(|(_, m)| m).collect();
    assert_eq!(sword.made_of(0), metals);

    assert_eq!(sword.made_of(1), [id("leather")]);
    assert_eq!(sword.role(), PartRole::Weapon);
    // Groups keep what the main part can be: no leather blade, no flint mail; any material of
    // a group for jewellery.
    let helm = content.object(object(&content, "iron_helm"));
    assert_eq!(helm.role(), PartRole::Armour);
    assert!(helm.made_of(0).contains(&id("leather")));
    let ring = content.object(object(&content, "gold_ring"));
    assert!(ring.made_of(0).contains(&id("leather")) && ring.made_of(0).contains(&id("bone")));
    assert!(
        !ring.made_of(0).contains(&id("paper")),
        "paper has no group"
    );
    // Objects without a list are made only of their own materials.
    let rock = content.object(object(&content, "rock"));
    assert_eq!(rock.made_of(0), [rock.material()]);
}

#[test]
fn a_construction_list_is_checked_as_it_loads() {
    let cases = [
        (
            "long_sword",
            "[\"bronze\"]",
            "must allow what the part is made of",
        ),
        (
            "long_sword",
            "[\"metal\", \"marble\"]",
            "neither a material's `group` nor",
        ),
        ("long_sword", "[\"metal\", \"ruby\"]", "is a gem"),
        ("long_sword", "[]", "one group or material at least"),
    ];
    for (object, list, expected) in cases {
        let err = made_of(variants(), object, list)
            .load()
            .expect_err(expected);
        assert!(
            err.message.contains(expected),
            "{expected}: {}",
            err.message
        );
    }
}

/// The main part's list is in its table or the object's own: not both, and the same either way.
#[test]
fn the_main_parts_list_is_given_once() {
    let path = "data/objects/long_sword.toml";
    let text = (variants().files().table("objects"))
        .find(|(p, _)| *p == path)
        .map(|(_, t)| {
            t.replace(
                "of = \"steel\" }",
                "of = \"steel\", made_of = [\"metal\"] }",
            )
        })
        .expect("long sword");
    let err = (variants().file(path, &text).load()).expect_err("twice");
    assert!(err.message.contains("given twice"), "{err}");
    // In its table alone it is the same list.
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with("made_of")).collect();
    let again = variants().file(path, &kept.join("\n")).content();
    let made_of = |content: &Content| {
        let sword = content.object(object(content, "long_sword"));
        sword.made_of(0).to_vec()
    };
    assert_eq!(made_of(&again), made_of(&variants().content()));
}

#[test]
fn a_variant_weighs_strikes_protects_and_costs_by_its_material() {
    let content = variants().content();
    // A bronze long sword: its blade (90%) 112% as heavy, 1800 g × (90 × 1.12 + 10) / 100.
    let sword = variant(&content, "long_sword", "bronze");
    assert_eq!(sword.weight(&content), 1994);
    // Worth 80 × (90 × 80 + 10 × 50) / (90 × 100 + 10 × 50) = 64.8.
    assert_eq!(sword.value(&content), 65);
    let def = content.object(sword.object);
    assert_eq!(
        crate::variant::weapon(def, &sword.parts(&content), &content),
        (0, -1)
    );
    // Gold: heavier, -2 to hit, +1 damage, worth twenty times steel.
    let gold = variant(&content, "long_sword", "gold");
    assert_eq!(
        crate::variant::weapon(def, &gold.parts(&content), &content),
        (-2, 1)
    );
    assert_eq!(gold.weight(&content), 4165);
    // Armour keeps its Protection by the materials' ratio, rounded: chain mail is iron (90%).
    let mail = |m: &str| variant(&content, "chain_mail", m).base_protection(&content);
    assert_eq!([mail("steel"), mail("tin"), mail("gold")], [3, 1, 2]);
    let jerkin = variant(&content, "leather_jerkin", "dragonscale");
    assert_eq!(jerkin.base_protection(&content), 4);
    // Jewellery: only its worth changes. A leather ring weighs what the gold one does.
    let ring = variant(&content, "gold_ring", "leather");
    assert_eq!(
        ring.weight(&content),
        u64::from(content.object(ring.object).weight)
    );
    assert_eq!(ring.value(&content), 4); // 150 × 50 / 2000 = 3.75
    // Made of its own materials, an item is its base item.
    let plain = Stack::one(object(&content, "long_sword"));
    assert_eq!(plain.weight(&content), 1800);
    assert_eq!(plain.value(&content), 80);
}

#[test]
fn a_variant_is_named_and_drawn_by_its_material() {
    let content = variants().content();
    let name = |s: &Stack| s.describe(&content);
    for (object, material, named) in [
        ("long_sword", "bronze", "a bronze long sword"),
        ("chain_mail", "tin", "a tin chain mail shirt"),
        // The material's word in the name gives way: "iron-shod", "gold ring", "leather jerkin".
        ("iron_shod_boots", "bronze", "a pair of bronze-shod boots"),
        ("gold_ring", "silver", "a silver ring"),
        ("leather_jerkin", "dragonscale", "a dragonscale jerkin"),
        ("iron_helm", "bone", "a bone helm"),
        // A precious material is named once.
        ("long_sword", "gold", "a gold long sword"),
    ] {
        assert_eq!(name(&variant(&content, object, material)), named);
    }
    // [affix prefix] [ornament] [material] base [affix suffix].
    let emerald = content.material_id("emerald").expect("emerald");
    let gems = content.gems();
    let pommel = ItemPart::gem(
        &content,
        Some(content.part_id("pommel").expect("pommel")),
        emerald,
        gems.plain(),
    );
    let bronze = ItemPart::material(
        &content,
        None,
        content.material_id("bronze").expect("bronze"),
    );
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 3,
        affixes: vec![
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
        ],
        name: None,
        identified: true,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let sword = Stack::with_magic(object(&content, "long_sword"), 1, magic)
        .with_parts(vec![bronze.clone(), pommel.clone()]);
    assert_eq!(
        name(&sword),
        "a Sharp emerald-pommelled bronze long sword of the Bear"
    );

    // Drawn in its material's colour; a ring set with a gem keeps its gem's.
    let bronze_color = Rgb::new(0xcd, 0x7f, 0x32);
    assert_eq!(
        variant(&content, "long_sword", "bronze").fg(&content),
        bronze_color
    );
    let plain = Stack::one(object(&content, "long_sword"));
    assert_eq!(plain.fg(&content), content.object(plain.object).fg);
    let setting = ItemPart::gem(
        &content,
        Some(content.part_id("setting").expect("setting")),
        emerald,
        gems.plain(),
    );
    let silver = content.material_id("silver").expect("silver");
    let ring = Stack::one(object(&content, "gold_ring"))
        .with_parts(vec![ItemPart::material(&content, None, silver), setting]);
    assert_eq!(ring.describe(&content), "a silver and emerald ring");
    assert_eq!(
        ring.fg(&content),
        content.material(emerald).gem.as_ref().expect("gem").color
    );
    // The description: what it is made of, its weight, and its damage with the material's.
    let text: Vec<String> = lines(&variant(&content, "long_sword", "bronze"), &content)
        .into_iter()
        .map(|l| l.english(&content))
        .collect();
    assert_eq!(
        text[0],
        "Bronze long sword · bronze blade, leather grip · 2 kg"
    );
    assert!(
        text.iter().any(|t| t.starts_with("Damage 1d9-1;")),
        "{text:#?}"
    );
    let text: Vec<String> = lines(&variant(&content, "chain_mail", "tin"), &content)
        .into_iter()
        .map(|l| l.english(&content))
        .collect();
    assert!(
        text.iter().any(|t| t.starts_with("Protection 1 (")),
        "{text:#?}"
    );
}

#[test]
fn only_a_base_items_list_makes_a_variant() {
    let content = variants().content();
    let check = |id: &str, part: ItemPart| {
        crate::item_parts::check(content.object(object(&content, id)), &[part], &content)
    };
    let material = |m: &str| content.material_id(m).expect(m);
    let main = |m: &str| ItemPart::material(&content, None, material(m));
    assert!(check("long_sword", main("bronze")).is_ok());
    let off_list = check("long_sword", main("bone")).expect_err("bone");
    assert!(
        off_list.contains("not what `long_sword` may be made of"),
        "{off_list}"
    );
    let odd = Stack::one(object(&content, "long_sword")).with_parts(vec![main("bone")]);
    assert!(!odd.is_valid_for(&content));
    let same = check("long_sword", main("steel")).expect_err("steel");
    assert!(same.contains("made of that anyway"), "{same}");
    let rock = check("rock", main("iron")).expect_err("no list");
    assert!(rock.contains("may be made of"), "{rock}");
    let added = ItemPart::material(
        &content,
        Some(content.part_id("pommel").expect("pommel")),
        material("bronze"),
    );
    let err = check("long_sword", added).expect_err("an added pommel of bronze");
    assert!(err.contains("only a gem is added"), "{err}");
    // A grip has only its own leather.
    let grip = ItemPart::material(
        &content,
        Some(content.part_id("grip").expect("grip")),
        material("dragonscale"),
    );
    assert!(check("long_sword", grip).is_err());
    // Placements name a material; one off the list is a content error.
    let bone = variants().edit("levels/scene.toml", "long_sword:bronze", "long_sword:bone");
    let err = bone.load().expect_err("a bone long sword");
    assert!(err.message.contains("long_sword:bone"), "{err}");
    let content = variants()
        .level("[[item]]\nat = [2, 1]\nobject = \"dagger\"\nparts = [{ of = \"bone\" }]")
        .content();
    let level = content.level("scene").expect("level");
    let pile = &level.objects[&Pos::new(2, 1)];
    let names: Vec<String> = pile.iter().map(|s| s.describe(&content)).collect();
    assert!(names.contains(&"a bone dagger".to_string()), "{names:?}");
}

#[test]
fn variants_fight_with_their_material() {
    let content = variants().content();
    let mut w = variants().world();
    let plain = w.state.player().melee(&content);
    for action in parse_actions("move:E pickup equip:main_hand:a").expect("actions") {
        w.apply(&action);
    }
    let player = w.state.player();
    assert_eq!(
        player.inventory[0].describe(&content),
        "a bronze long sword"
    );
    let bronze = player.melee(&content);
    // A steel long sword against a bronze one: -1 damage, the same to hit.
    let mut steel = w.clone();
    (steel.edit_player().inventory).change(0, &content, |s| {
        *s = Stack::one(object(&content, "long_sword"))
    });
    let steel = steel.state.player().melee(&content);
    assert_eq!(bronze.to_hit, steel.to_hit);
    assert_eq!(bronze.bonus, steel.bonus - 1);
    assert_ne!(bronze, plain);
}

/// The names of what the player carries, as they see them.
fn carried_names(w: &World) -> Vec<String> {
    (w.perception().inventory().iter())
        .map(|s| s.describe(w.content()))
        .collect()
}

#[test]
fn variants_picked_up_are_named_by_their_material_replay_and_survive_a_save() {
    let actions = "move:E pickup move:E pickup:a equip:body:b";
    let (w, loaded) = replays_and_saves(variants().world(), actions);
    assert_eq!(loaded.state(), w.state());
    for w in [&w, &loaded] {
        assert_eq!(
            carried_names(w),
            ["a bronze long sword", "a tin chain mail shirt"]
        );
    }
}

#[test]
fn loot_and_gear_draw_materials_by_how_often_they_are_found() {
    let content = variants().content();
    let id = |m: &str| content.material_id(m).expect(m);
    let sword = content.object(object(&content, "long_sword"));
    let weights = |source, level| crate::variant::weights(&content, sword, source, level);
    let found =
        |m: &str, source, level| crate::variant::found(&content, sword, id(m), source, level);
    // Each other material by its rarity at the item level.
    for (m, weight) in [
        ("bronze", 800),
        ("gold", 10),
        ("iron", 300),
        ("silver", 10),
        ("tin", 300),
    ] {
        assert_eq!(found(m, Source::Loot, 1), weight, "{m}");
    }
    // At a higher item level: fewer primitive metals, more steel.
    assert_eq!(found("bronze", Source::Loot, 11), 400);
    assert_eq!(found("tin", Source::Loot, 11), 100);
    // A creature's gear by its own level, whatever the item level.
    assert_eq!(found("bronze", Source::gear(1), 20), 600);
    // By the construction list's order (material ids), in parts per million: the own material
    // takes 90% at level 1, the others the rest by their weights.
    let shallow = weights(Source::Loot, 1);
    let list: Vec<_> = shallow.iter().map(|(m, _)| *m).collect();
    assert_eq!(list, sword.made_of(0));
    let ppm = |weights: &[(crate::content::MaterialId, u32)], m: &str| {
        weights.iter().find(|(w, _)| *w == id(m)).expect(m).1
    };
    assert_eq!(ppm(&shallow, "steel"), 900_000);
    let total: u32 = shallow.iter().map(|(_, w)| w).sum();
    assert!((1_000_000 - 50..1_000_000 + 50).contains(&total), "{total}");
    let (bronze, iron) = (ppm(&shallow, "bronze"), ppm(&shallow, "iron"));
    assert!(bronze.abs_diff(iron * 8 / 3) < 10, "{bronze} {iron}");
    // From level 21 the own material takes 80%.
    assert_eq!(ppm(&weights(Source::Loot, 21), "steel"), 800_000);
    assert_eq!(crate::variant::variant_percent(1), 10);
    assert_eq!(crate::variant::variant_percent(11), 15);
    assert_eq!(crate::variant::variant_percent(40), 20);
    // Below its level a material is not found: dragonscale from item level 16.
    let jerkin = content.object(object(&content, "leather_jerkin"));
    let hides = |level| crate::variant::weights(&content, jerkin, Source::Loot, level);
    assert!(hides(15).contains(&(id("dragonscale"), 0)));
    assert!(
        hides(16)
            .iter()
            .any(|&(m, w)| m == id("dragonscale") && w > 0)
    );
    // Nothing to draw for an object made only of its own material.
    let rock = content.object(object(&content, "rock"));
    assert!(crate::variant::weights(&content, rock, Source::Loot, 5).is_empty());
}

#[test]
fn worse_but_dearer_is_very_rare_except_in_jewellery() {
    // Gold as common as bronze: still very rare on a sword (worse to hit than steel, dearer)
    // and mail (thinner), but not on a ring (worth only) or a helm of iron for damage.
    let place = variants().file(
        "data/materials/gold.toml",
        "[[material]]\nid = \"gold\"\nname = \"gold\"\nprecious = true\ngroup = \"metal\"\n\
         to_hit = -2\ndamage = 1\nprotection = 50\nvalue = 2000\nrarity = { weight = 800 }\n",
    );
    let content = place.content();
    let gold = content.material_id("gold").expect("gold");
    let weight_of = |id: &str| {
        let def = content.object(content.object_id(id).expect(id));
        crate::variant::found(&content, def, gold, Source::Loot, 1)
    };
    assert_eq!(weight_of("long_sword"), crate::content::VERY_RARE);
    assert_eq!(weight_of("chain_mail"), crate::content::VERY_RARE);
    assert_eq!(weight_of("iron_ring"), 800, "a ring is worth only");
    // Better and dearer is not capped: steel on an iron chain mail shirt.
    let mail = content.object(content.object_id("chain_mail").expect("mail"));
    let (iron, steel) = (
        content.material(content.material_id("iron").expect("iron")),
        content.material(content.material_id("steel").expect("steel")),
    );
    assert!(!crate::variant::worse_but_dearer(mail, iron, steel));
    assert!(crate::variant::worse_but_dearer(
        mail,
        steel,
        content.material(gold)
    ));
}

/// One of `id` made of `material` (its own when that is its base item's), from the built-in
/// content.
fn made(content: &Content, id: &str, material: &str) -> Stack {
    let object = object(content, id);
    let m = content.material_id(material).expect(material);
    match m == content.object(object).material() {
        true => Stack::one(object),
        false => Stack::one(object).with_parts(vec![ItemPart::material(content, None, m)]),
    }
}

#[test]
fn a_material_adds_dice_and_multiplies_protection_and_defence() {
    // A metal that adds a die, and twice steel's Protection and Defence; bone does none of it.
    let star = "[[material]]\nid = \"star\"\nname = \"star\"\ngroup = \"metal\"\n\
                color = \"#ffffff\"\nto_hit = 0\ndamage = 1\ndice = 1\nprotection = 200\n\
                defence = 200\n";
    let place = made_of(
        variants(),
        "tower_shield",
        "[\"wood\", \"metal\", \"hide\", \"chitin\", \"dragonscale\", \"bone\"]",
    );
    let content = place.file("data/materials/star.toml", star).content();
    let dice = |id: &str, m: &str| {
        let attack = made(&content, id, m).attack(&content).expect("attacks");
        attack.damage.to_string()
    };
    for (id, m, rolls) in [
        ("long_sword", "steel", "1d9"),
        ("long_sword", "star", "2d9"),
        ("long_sword", "gold", "1d9"),
        ("dagger", "star", "2d4"),
    ] {
        assert_eq!(dice(id, m), rolls, "{id} of {m}");
    }
    let protection = |m: &str| made(&content, "chain_mail", m).base_protection(&content);
    // Of iron (90): 3 × 200 / 90, rounded.
    assert_eq!([protection("iron"), protection("star")], [3, 7]);
    let shield = content.object(object(&content, "tower_shield"));
    let adds = |m: &str| {
        let stack = made(&content, "tower_shield", m);
        crate::variant::shield(shield, &stack.parts(&content), &content)
    };
    assert_eq!([adds("star"), adds("bone")], [shield.shield, 0]);
    let said = |id: &str| {
        let lines = lines(&made(&content, id, "star"), &content);
        let lines: Vec<_> = lines.into_iter().map(|l| l.english(&content)).collect();
        lines.join("\n")
    };
    assert!(said("long_sword").contains("2d9"), "{}", said("long_sword"));
    let both = format!("Shield +{}", 2 * shield.shield);
    assert!(
        said("tower_shield").contains(&both),
        "{}",
        said("tower_shield")
    );
}

#[test]
fn a_wielded_variants_dice_show_in_the_pack_and_the_attacks() {
    let mut w = crate::world::classes::class_active_tests::world("warrior");
    let content = w.content().clone();
    let me = w.player_id();
    let sword = made(&content, "long_sword", "adamantium");
    let dice = sword.attack(&content).expect("attacks").damage.to_string();
    crate::test_support::outfit(&mut w, me, [sword]);
    for layer in [crate::dump::Layer::Inventory, crate::dump::Layer::Attacks] {
        let rows = crate::dump::layer_rows(&w, layer).join("\n");
        assert!(rows.contains(&format!("{dice}+")), "{dice}: {rows}");
    }
}

#[test]
fn every_metal_is_a_weapon_and_armour_and_is_found() {
    let content = builtin();
    let metals = (content.materials().iter()).filter(|d| d.group.as_deref() == Some("metal"));
    for def in metals {
        let made = def.weapon().is_some() && def.protection.is_some();
        assert!(made && def.color.is_some(), "{}", def.id);
        assert!(def.rarity.is_some() && def.gear.is_some(), "{}", def.id);
    }
}

/// Every built-in object of several materials, its definition and its id.
fn of_several_materials(content: &Content) -> Vec<(ObjectId, &crate::content::ObjectDef)> {
    (content.object_defs().iter())
        .filter(|def| def.made_of(0).len() > 1)
        .map(|def| (object(content, &def.id), def))
        .collect()
}

/// Every source a variant is drawn for: loot and a creature's gear, at every item level.
fn every_source() -> Vec<(Source, u8)> {
    (1..=40u8)
        .flat_map(|level| [(Source::Loot, level), (Source::gear(level), level)])
        .collect()
}

#[test]
fn every_material_a_variant_may_be_drawn_of_suits_its_items_role() {
    let content = builtin();
    for (_, def) in of_several_materials(&content) {
        for (source, level) in every_source() {
            for (m, weight) in crate::variant::weights(&content, def, source, level) {
                let made = content.material(m);
                assert!(
                    weight == 0 || def.role().allows(made),
                    "{} of {} at {level}",
                    def.id,
                    made.id
                );
            }
        }
    }
}

#[test]
fn every_variant_on_a_construction_list_is_valid_and_named_by_its_material() {
    let content = builtin();
    for (object, def) in of_several_materials(&content) {
        for &m in def.made_of(0).iter().filter(|&&m| m != def.material()) {
            let made = Stack::one(object).with_parts(vec![ItemPart::material(&content, None, m)]);
            assert!(made.is_valid_for(&content), "{} of {m:?}", def.id);
            if made.gem(&content).is_none() {
                let name = content.material(m).name.clone();
                assert!(made.describe(&content).contains(&name), "{made:?}");
            }
        }
    }
}
