//! Recipes as data (`data/recipes/<skill>/<id>.toml`, docs/design/professions.md §6; #1334): the
//! built-in ones load, a generic one of every field loads, and every check at load refuses.

use super::{Content, ContentFiles, InputKind, PartSource, RecipeCount, RecipeUse};
use crate::test_support::builtin;

fn load_with(files: &[(&str, &str)]) -> Result<Content, super::ContentError> {
    let mut all = ContentFiles::builtin();
    for (path, text) in files {
        all.insert(path, text);
    }
    Content::load(&all)
}

/// The refusal of a recipe file at `path` holding `text`.
fn refused(path: &str, text: &str) -> String {
    match load_with(&[(path, text)]) {
        Ok(_) => panic!("{path} loaded:\n{text}"),
        Err(e) => {
            assert_eq!(e.file, path);
            e.message
        }
    }
}

const SWORD: &str = "data/recipes/metalcraft/long_sword.toml";

/// A long sword at an anvil: the blade of stock, an ornament.
fn sword(extra: &str) -> String {
    format!(
        "[[recipe]]\nid = \"long_sword\"\nresult = {{ object = \"long_sword\" }}\n\
         difficulty = 13\nseconds = 3600\nstation = \"anvil\"\nornament = true\n{extra}"
    )
}

#[test]
fn the_built_in_recipes_are_the_forges_weapons_armour_tools_and_temper_and_woodcrafts_hand_made_ones_and_missiles()
 {
    let content = builtin();
    let recipes = content.recipes();
    let metal = content.skill_id("metalcraft").expect("metalcraft");
    let wood = content.skill_id("woodcraft").expect("woodcraft");
    let alchemy = content.skill_id("alchemy").expect("alchemy");
    let jewel = content.skill_id("jewelcraft").expect("jewelcraft");
    let enchanting = content.skill_id("enchanting").expect("enchanting");
    assert_eq!(
        recipes.professions(),
        [alchemy, enchanting, jewel, metal, wood]
    );
    let of = |skill| -> Vec<(&str, Option<RecipeUse>)> {
        (recipes.of(skill))
            .map(|(_, r)| (r.name.as_str(), r.uses))
            .collect()
    };
    assert_eq!(
        of(metal),
        [
            ("Arrowheads", None),
            ("Banded mail", None),
            ("Battle axe", None),
            ("Buckler", None),
            ("Chain mail", None),
            ("Dagger", None),
            ("Full plate", None),
            ("Gauntlets", None),
            ("Glaive", None),
            ("Great axe", None),
            ("Great helm", None),
            ("Great sword", None),
            ("Halberd", None),
            ("Hand axe", None),
            ("Iron helm", None),
            ("Iron-shod boots", None),
            ("Javelin", None),
            ("Knife", None),
            ("Lantern", None),
            ("Large shield", None),
            ("Long sword", None),
            ("Mace", None),
            ("Mattock", None),
            ("Maul", None),
            ("Morning star", None),
            ("Pick-axe", None),
            ("Plate armour", None),
            ("Rapier", None),
            ("Scale mail", None),
            ("Scimitar", None),
            ("Short sword", None),
            ("Small shield", None),
            ("Smelt", None),
            ("Spear", None),
            ("Stiletto", None),
            ("Temper", Some(RecipeUse::Temper)),
            ("Tower shield", None),
            ("Trident", None),
            ("War hammer", None)
        ]
    );
    // The forge's seven swords (docs/design/recipes.md §6): difficulty, seconds, from, and an
    // ornament on all but the knife, at the anvil, of metal stock.
    let anvil = content.terrain_id("anvil");
    for (id, difficulty, seconds, from, ornament) in [
        ("knife", 10, 1200, 0, false),
        ("dagger", 11, 1800, 0, true),
        ("short_sword", 12, 3600, 10, true),
        ("scimitar", 13, 3600, 20, true),
        ("long_sword", 13, 3600, 20, true),
        ("rapier", 14, 3600, 30, true),
        ("great_sword", 15, 5400, 40, true),
    ] {
        let r = content.recipe(recipes.id(id).expect(id));
        let got = (r.difficulty, r.seconds, r.from, r.ornament, r.station);
        assert_eq!(got, (difficulty, seconds, from, ornament, anvil), "{id}");
        assert_eq!(r.parts.len(), 1, "{id}");
    }
    // P5b's (#1351, the same table): the rest of the smith's at the anvil, and the hand-made
    // ones, Woodcraft's, with a knife and no station; the spears' two parts (head, haft).
    let wood_id = content.skill_id("woodcraft");
    for (id, difficulty, seconds, from, ornament, parts) in [
        ("stiletto", 11, 1800, 0, false, 1),
        ("hand_axe", 11, 1800, 0, false, 1),
        ("battle_axe", 13, 3600, 20, false, 1),
        ("great_axe", 14, 5400, 30, false, 1),
        ("mace", 11, 3600, 0, false, 1),
        ("morning_star", 12, 3600, 10, false, 1),
        ("war_hammer", 12, 3600, 10, false, 1),
        ("maul", 13, 5400, 20, false, 1),
        ("spear", 11, 1800, 0, true, 2),
        ("javelin", 10, 1200, 0, false, 2),
        ("trident", 13, 3600, 20, false, 1),
        ("glaive", 14, 5400, 30, true, 1),
        ("halberd", 15, 5400, 40, true, 1),
        // P9's (#1354, recipes.md §6): armour, shields, helmets, gauntlets, boots, and tools at
        // the anvil; the stone pick and mattock by hand.
        ("chain_mail", 14, 7200, 30, false, 1),
        ("scale_mail", 14, 7200, 30, false, 1),
        ("banded_mail", 15, 10800, 40, false, 1),
        ("plate_armour", 17, 14400, 60, false, 1),
        ("full_plate", 19, 18000, 75, false, 1),
        ("buckler", 11, 3600, 0, true, 1),
        ("small_shield", 12, 3600, 10, false, 1),
        ("large_shield", 13, 5400, 20, false, 1),
        ("tower_shield", 14, 7200, 30, true, 1),
        ("iron_helm", 12, 3600, 10, true, 1),
        ("great_helm", 14, 5400, 30, true, 1),
        ("gauntlets", 12, 3600, 10, false, 1),
        ("iron_shod_boots", 12, 3600, 10, false, 1),
        ("lantern", 10, 1800, 0, false, 1),
        ("pick_axe", 12, 3600, 10, false, 1),
        ("mattock", 13, 3600, 20, false, 1),
        ("pick_axe_by_hand", 11, 3600, 10, false, 1),
        ("mattock_by_hand", 12, 3600, 20, false, 1),
        ("knife_by_hand", 9, 1200, 0, false, 1),
        ("dagger_by_hand", 10, 1800, 0, false, 1),
        ("hand_axe_by_hand", 10, 1800, 0, false, 1),
        ("club", 8, 1200, 0, true, 1),
        ("quarterstaff", 9, 1800, 0, true, 1),
        ("ironwood_staff", 12, 2700, 30, true, 1),
        ("spear_by_hand", 10, 1800, 0, false, 2),
        ("javelin_by_hand", 9, 1200, 0, false, 2),
        // P7's (#1352): the bows, crossbows, sling, lute, and pipe, by hand.
        ("short_bow", 11, 3600, 0, false, 1),
        ("long_bow", 13, 3600, 20, false, 1),
        ("composite_bow", 15, 5400, 40, false, 1),
        ("crossbow", 14, 5400, 30, false, 1),
        ("heavy_crossbow", 16, 7200, 60, false, 1),
        ("sling", 8, 600, 0, false, 1),
        ("lute", 14, 7200, 40, false, 1),
        ("pipe", 7, 600, 0, false, 2),
    ] {
        let r = content.recipe(recipes.id(id).expect(id));
        let got = (r.difficulty, r.seconds, r.from, r.ornament, r.parts.len());
        assert_eq!(got, (difficulty, seconds, from, ornament, parts), "{id}");
        let hand = Some(r.skill) == wood_id;
        assert_eq!(r.knife, hand, "{id}");
        assert_eq!(r.station.is_none(), hand, "{id}");
    }
    assert_eq!(
        of(wood),
        [
            ("Arrows", None),
            ("Crossbow bolts", None),
            ("Bone amulet", None),
            ("Buckler", None),
            ("Clogs", None),
            ("Club", None),
            ("Composite bow", None),
            ("Crossbow", None),
            ("Dagger", None),
            ("Flaming arrows", None),
            ("Fur cloak", None),
            ("Great helm", None),
            ("Hand axe", None),
            ("Heavy crossbow", None),
            ("Hide tunic", None),
            ("Hobnailed boots", None),
            ("Iron helm", None),
            ("Ironwood staff", None),
            ("Javelin", None),
            ("Knife", None),
            ("Large shield", None),
            ("Leather apron", None),
            ("Leather boots", None),
            ("Leather cap", None),
            ("Leather gloves", None),
            ("Leather jerkin", None),
            ("Long war bow", None),
            ("Lute", None),
            ("Mattock", None),
            ("Pick-axe", None),
            ("Long-stemmed pipe", None),
            ("Quarterstaff", None),
            ("Sandals", None),
            ("Scale mail", None),
            ("Shoes", None),
            ("Short bow", None),
            ("Sling", None),
            ("Sling stones", None),
            ("Small shield", None),
            ("Soft boots", None),
            ("Spear", None),
            ("Studded leather jerkin", None),
            ("Tower shield", None),
            ("Travelling cloak", None),
            ("Turnshoes", None),
            ("Whittle", Some(RecipeUse::Whittle))
        ]
    );
    // Jewelcraft's Cut (P10) and Set and the jewellery (P11), for the trained alone.
    assert_eq!(
        of(jewel),
        [
            ("Amber amulet", None),
            ("Cut", Some(RecipeUse::Cut)),
            ("Gold amulet", None),
            ("Gold ring", None),
            ("Iron ring", None),
            ("Jade amulet", None),
            ("Set", Some(RecipeUse::Set)),
            ("Silver ring", None)
        ]
    );
    // The jewellery (docs/design/recipes.md §6 "Rings and amulets"): difficulty, seconds, from,
    // an ornament on the rings, and the dialog's verb; the bone amulet is Woodcraft's.
    for (id, difficulty, seconds, from, ornament, skill) in [
        ("iron_ring", 11, 3600, 0, true, "jewelcraft"),
        ("silver_ring", 13, 3600, 20, true, "jewelcraft"),
        ("gold_ring", 13, 3600, 20, true, "jewelcraft"),
        ("bone_amulet", 10, 1800, 0, false, "woodcraft"),
        ("jade_amulet", 12, 3600, 10, false, "jewelcraft"),
        ("amber_amulet", 12, 3600, 10, false, "jewelcraft"),
        ("gold_amulet", 14, 5400, 30, false, "jewelcraft"),
    ] {
        let r = content.recipe(recipes.id(id).expect(id));
        let got = (r.difficulty, r.seconds, r.from, r.ornament, r.skill);
        let skill = content.skill_id(skill).expect(skill);
        assert_eq!(got, (difficulty, seconds, from, ornament, skill), "{id}");
        assert!(r.station.is_none(), "{id}");
        let verb = (r.skill == jewel).then(|| "Make".to_string());
        assert_eq!(r.verb, verb, "{id}");
    }
    let set = content.recipe(recipes.id("set").expect("set"));
    assert_eq!((set.difficulty, set.seconds, set.from), (12, 1200, 10));
    assert_eq!(recipes.description(jewel), Some("Your work as a jeweller."));
    // The other built-ins run their own actions, their skill's like every recipe (#1387).
    let built_in = (recipes.list.iter()).filter(|r| r.uses.is_some_and(|u| !u.checked()));
    assert!(built_in.clone().all(|r| r.result.is_none()));
    assert_eq!(built_in.count(), 2);
    let cut = content.recipe(recipes.id("cut").expect("cut"));
    assert!(cut.result.is_none());
    let temper = content.recipe(recipes.id("temper").expect("temper"));
    assert_eq!(temper.station, content.terrain_id("anvil"));
    assert_eq!(recipes.description(metal), Some("Your recipes as a smith."));
}

#[test]
fn a_generic_recipe_loads_with_its_parts_in_the_results_order() {
    let arrows = "[[recipe]]\nid = \"tipped\"\nresult = { object = \"arrow\", count = \"2d6\" }\n\
                  difficulty = 12\nseconds = 600\nknife = true\nlauncher = true\nfrom = 25\n\
                  inputs = [{ object = \"arrow\", count = 2, per_made = true }]\n";
    let content = load_with(&[
        (SWORD, &sword("[recipe.parts]\nblade = \"stock\"\n")),
        ("data/recipes/woodcraft/tipped.toml", arrows),
    ])
    .expect("loads");
    let recipes = content.recipes();
    let sword = content.recipe(recipes.id("long_sword").expect("a recipe"));
    assert_eq!(sword.name, "Long sword");
    assert_eq!((sword.difficulty, sword.seconds), (13, 3600));
    assert!(sword.ornament && sword.uses.is_none());
    assert_eq!(sword.parts.len(), 1);
    assert_eq!(sword.parts[0].source, PartSource::Stock);
    let tipped = content.recipe(recipes.id("tipped").expect("a recipe"));
    assert_eq!(tipped.from, 25);
    assert!(tipped.knife && tipped.launcher);
    assert_eq!(tipped.inputs[0].count, 2);
    assert!(tipped.inputs[0].per_made);
}

#[test]
fn every_check_at_load_refuses() {
    let cases: &[(&str, String, &str)] = &[
        (
            "data/recipes/long_sword.toml",
            sword(""),
            "goes in its skill's directory",
        ),
        (
            "data/recipes/flying/long_sword.toml",
            sword(""),
            "no skill `flying`",
        ),
        (
            SWORD,
            sword("").replace("\"long_sword\"\nresult", "\"sword\"\nresult"),
            "its id is its file name",
        ),
        (
            SWORD,
            format!("{}{}", sword(""), sword("")),
            "one `[[recipe]]` a file",
        ),
        (
            SWORD,
            sword("").replace("object = \"long_sword\"", "object = \"moonblade\""),
            "unknown result object",
        ),
        (
            SWORD,
            sword("").replace(
                "object = \"long_sword\"",
                "object = \"long_sword\", count = 3",
            ),
            "does not stack",
        ),
        (
            SWORD,
            sword("").replace("seconds = 3600", "seconds = 0"),
            "seconds",
        ),
        (
            SWORD,
            sword("").replace("difficulty = 13\n", ""),
            "difficulty",
        ),
        (
            SWORD,
            sword("").replace("result = { object = \"long_sword\" }\n", ""),
            "needs a `result` or a `use`",
        ),
        (
            SWORD,
            sword("").replace("\"anvil\"", "\"forge_of_ages\""),
            "unknown station",
        ),
        (
            SWORD,
            sword("[recipe.parts]\nhilt = \"stock\"\n"),
            "no part `hilt`",
        ),
        (
            SWORD,
            sword("[recipe.parts]\ngrip = \"stock\"\n"),
            "profession's stock",
        ),
        (
            SWORD,
            sword("[recipe.parts]\nblade = \"ore\"\n"),
            "is no source",
        ),
        (
            SWORD,
            sword("[recipe.parts]\nblade = { input = \"arrow\" }\n"),
            "none of the inputs",
        ),
        (
            SWORD,
            sword("inputs = [{ object = \"moonstone\", count = 1 }]\n"),
            "unknown input object",
        ),
        (
            SWORD,
            sword("inputs = [{ object = \"arrow\", count = 0 }]\n"),
            "count 0",
        ),
        (
            "data/recipes/woodcraft/arrows.toml",
            "[[recipe]]\nid = \"arrows\"\nresult = { object = \"arrow\" }\ndifficulty = 1\n\
             seconds = 1\nornament = true\n"
                .into(),
            "no ornament part",
        ),
        (
            "data/recipes/metalcraft/hone.toml",
            "[[recipe]]\nid = \"hone\"\nuse = \"hone\"\n".into(),
            "unknown `use` `hone`",
        ),
        (
            "data/recipes/metalcraft/hone.toml",
            "[[recipe]]\nid = \"hone\"\nuse = \"temper\"\nseconds = 60\n".into(),
            "a `use` recipe runs its action",
        ),
        (
            "data/recipes/woodcraft/temper.toml",
            "[[recipe]]\nid = \"temper\"\nuse = \"temper\"\n".into(),
            "duplicate recipe id `temper`",
        ),
    ];
    for (path, text, expected) in cases {
        let message = refused(path, text);
        assert!(
            message.contains(expected),
            "{path}: `{message}` lacks `{expected}`"
        );
    }
}

const ARROWS: &str = "data/recipes/woodcraft/arrows.toml";

/// Arrows by Fletch's count from arrow "heads" (an iron object stands in for arrowheads), bone
/// or stone, or none (brittle), and `extra`.
fn arrows(extra: &str) -> String {
    format!(
        "[[recipe]]\nid = \"arrows\"\nresult = {{ object = \"arrow\", count = \"fletch\" }}\n\
         difficulty = 12\nseconds = 600\nbrittle = \"brittle_arrow\"\n\
         inputs = [{{ object = \"arrow\", count = 1, per_made = true }}]\n{extra}\
         [recipe.parts]\nhead = {{ input = \"arrow\", stock = [\"bone\", \"stone\"], \
         optional = true }}\n"
    )
}

#[test]
fn the_formats_second_half_loads_part_sources_gems_stock_inputs_and_failures() {
    let spear = "[[recipe]]\nid = \"spear\"\nresult = { object = \"spear\" }\ndifficulty = 12\n\
                 seconds = 1800\nstation = \"anvil\"\n\
                 inputs = [{ material = \"sinew\", count = 1 }, { group = \"metal\", count = 2 }]\n\
                 [recipe.parts]\nhead = { stock = [\"iron\", \"bone\"] }\n\
                 haft = { stock = [\"wood\"] }\n";
    let amulet = "[[recipe]]\nid = \"gold_amulet\"\nresult = { object = \"gold_amulet\" }\n\
                  difficulty = 12\nseconds = 600\nfailure = { object = \"arrow\" }\n\
                  fumble = { object = \"brittle_arrow\" }\n\
                  [recipe.parts]\nsetting = { gem = true }\n";
    let content = load_with(&[
        (ARROWS, &arrows("")),
        ("data/recipes/metalcraft/spear.toml", spear),
        ("data/recipes/jewelcraft/gold_amulet.toml", amulet),
        (
            "data/recipes/jewelcraft/set.toml",
            "[[recipe]]\nid = \"set\"\nuse = \"set\"\ndifficulty = 12\nseconds = 1200\n\
             from = 10\n",
        ),
    ])
    .expect("loads");
    let recipes = content.recipes();
    let recipe = |id: &str| content.recipe(recipes.id(id).expect("a recipe"));
    let object = |id: &str| content.object_id(id).expect("an object");
    let material = |id: &str| content.material_id(id).expect("a material");

    let arrows = recipe("arrows");
    assert_eq!(arrows.result.expect("made").count, RecipeCount::Fletch);
    assert_eq!(arrows.brittle, Some(object("brittle_arrow")));
    let PartSource::Sources {
        input,
        stock,
        optional,
    } = &arrows.parts[0].source
    else {
        panic!("sources")
    };
    assert_eq!((*input, *optional), (Some(object("arrow")), true));
    // The groups bone and stone (a name both a group and a material is the group), as far as
    // the head's `made_of` holds them: flint, never iron.
    let arrow = content.object(object("arrow"));
    let of_groups: Vec<_> = (arrow.made_of(0).iter().copied())
        .filter(|&m| matches!(content.material(m).group.as_deref(), Some("bone" | "stone")))
        .collect();
    assert_eq!(stock, &of_groups);
    assert!(stock.contains(&material("flint")) && !stock.contains(&material("iron")));

    // Another profession's stock (the haft's wood on a Metalcraft recipe); a list narrows the
    // part's `made_of` to what it names, in `made_of` order: iron alone of the metals.
    let spear = recipe("spear");
    let PartSource::Sources { input, stock, .. } = &spear.parts[0].source else {
        panic!("sources")
    };
    assert_eq!(*input, None);
    assert!(stock.contains(&material("iron")) && stock.contains(&material("bone")));
    assert!(!stock.contains(&material("steel")));
    let PartSource::Sources { stock, .. } = &spear.parts[1].source else {
        panic!("sources")
    };
    assert_eq!(stock, &[material("wood")]);
    assert_eq!(spear.inputs[0].kind, InputKind::Material(material("sinew")));
    assert_eq!(spear.inputs[1].kind, InputKind::Group("metal".into()));
    assert_eq!(spear.inputs[1].object(), None);

    let amulet = recipe("gold_amulet");
    assert_eq!(amulet.parts[0].source, PartSource::Gem);
    assert_eq!(amulet.failure, Some(object("arrow")));
    assert_eq!(amulet.fumble, Some(object("brittle_arrow")));

    // Jewelcraft is a profession with its directory; Cut and Set load as built-ins with their
    // checks' numbers (the fixture stands in for the shipped Set).
    let jewel = content.skill_id("jewelcraft").expect("jewelcraft");
    assert!(recipes.professions().contains(&jewel));
    let cut = recipe("cut");
    assert_eq!(cut.uses, Some(RecipeUse::Cut));
    assert_eq!((cut.difficulty, cut.seconds, cut.from), (12, 1800, 0));
    let set = recipe("set");
    assert_eq!(set.uses, Some(RecipeUse::Set));
    assert_eq!((set.difficulty, set.seconds, set.from), (12, 1200, 10));
}

#[test]
fn a_recipe_of_the_old_shape_loads_as_before() {
    let content =
        load_with(&[(SWORD, &sword("[recipe.parts]\nblade = \"stock\"\n"))]).expect("loads");
    let sword = content.recipe(content.recipes().id("long_sword").expect("a recipe"));
    let result = sword.result.expect("made");
    assert_eq!(result.count, RecipeCount::Dice(crate::dice::Dice::fixed(1)));
    assert_eq!(
        (sword.failure, sword.fumble, sword.brittle),
        (None, None, None)
    );
    // `{ input = ... }` alone is a table of one source.
    let tipped = "[[recipe]]\nid = \"tipped\"\nresult = { object = \"arrow\", count = 10 }\n\
                  difficulty = 12\nseconds = 600\n\
                  inputs = [{ object = \"arrow\", count = 1 }]\n\
                  [recipe.parts]\nhead = { input = \"arrow\" }\n";
    let content = load_with(&[("data/recipes/woodcraft/tipped.toml", tipped)]).expect("loads");
    let tipped = content.recipe(content.recipes().id("tipped").expect("a recipe"));
    assert_eq!(
        tipped.parts[0].source,
        PartSource::Sources {
            input: content.object_id("arrow"),
            stock: Vec::new(),
            optional: false,
        }
    );
    assert_eq!(tipped.inputs[0].object(), content.object_id("arrow"));
}

#[test]
fn every_check_of_the_formats_second_half_refuses() {
    let amulet = |extra: &str| {
        format!(
            "[[recipe]]\nid = \"gold_amulet\"\nresult = {{ object = \"gold_amulet\" }}\n\
             difficulty = 12\nseconds = 600\n{extra}"
        )
    };
    const AMULET: &str = "data/recipes/jewelcraft/gold_amulet.toml";
    let cases: &[(&str, String, &str)] = &[
        (
            ARROWS,
            arrows("").replace("\"bone\", \"stone\"", "\"bone\", \"moonrock\""),
            "unknown stock group or material `moonrock`",
        ),
        (
            ARROWS,
            arrows("").replace("\"bone\", \"stone\"", "\"bone\", \"leather\""),
            "stock `leather` is not what it may be made of",
        ),
        (
            ARROWS,
            arrows("").replace("\"bone\", \"stone\"", "\"wood\""),
            "none of the group is what it may be made of",
        ),
        (
            ARROWS,
            arrows("").replace("stock = [\"bone\", \"stone\"], ", "stock = [], "),
            "an empty `stock` list",
        ),
        (
            ARROWS,
            arrows("").replace("brittle = \"brittle_arrow\"\n", ""),
            "needs the recipe's `brittle`",
        ),
        (
            ARROWS,
            arrows("").replace("\"brittle_arrow\"", "\"splinter\""),
            "unknown brittle object `splinter`",
        ),
        (
            ARROWS,
            arrows("").replace(", optional = true", ""),
            "`brittle` is only for a recipe with an `optional` part",
        ),
        (
            ARROWS,
            arrows("")
                .replace("input = \"arrow\", ", "input = \"flaming_arrow\", ")
                .replace(
                    "object = \"arrow\", count = 1",
                    "object = \"flaming_arrow\", count = 1",
                ),
            "its material may not make the part",
        ),
        (
            ARROWS,
            arrows("").replace("input = \"arrow\", stock = [\"bone\", \"stone\"], ", ""),
            "names no source",
        ),
        (
            ARROWS,
            arrows("").replace("optional = true", "gem = true"),
            "a `gem` part has no other source",
        ),
        (
            ARROWS,
            arrows("").replace("count = \"fletch\"", "count = \"twenty\""),
            "neither dice nor",
        ),
        (
            SWORD,
            sword("").replace(
                "object = \"long_sword\"",
                "object = \"long_sword\", count = \"fletch\"",
            ),
            "does not stack",
        ),
        (
            SWORD,
            sword("[recipe.parts]\ngrip = { gem = true }\n"),
            "may be made of no gem",
        ),
        (
            AMULET,
            amulet("inputs = [{ material = \"moonrock\", count = 1 }]\n"),
            "unknown input material `moonrock`",
        ),
        (
            AMULET,
            amulet("inputs = [{ group = \"moonrock\", count = 1 }]\n"),
            "unknown input group `moonrock`",
        ),
        (
            AMULET,
            amulet("inputs = [{ group = \"ruby\", count = 1 }]\n"),
            "a gem is no group",
        ),
        (
            AMULET,
            amulet("inputs = [{ group = \"metal\", material = \"iron\", count = 1 }]\n"),
            "one of `object`, `material`, and `group`",
        ),
        (
            AMULET,
            amulet("inputs = [{ material = \"sinew\", count = 0 }]\n"),
            "input `sinew`: count 0",
        ),
        (
            AMULET,
            amulet("failure = { object = \"moonstone\" }\n"),
            "unknown failure object `moonstone`",
        ),
        (
            AMULET,
            amulet("failure = { object = \"long_sword\" }\n"),
            "failure object `long_sword` does not stack",
        ),
        (
            AMULET,
            amulet("fumble = { object = \"moonstone\" }\n"),
            "unknown fumble object `moonstone`",
        ),
        (
            AMULET,
            amulet("fumble = { object = \"long_sword\" }\n"),
            "fumble object `long_sword` does not stack",
        ),
        (
            "data/recipes/jewelcraft/polish.toml",
            "[[recipe]]\nid = \"polish\"\nuse = \"polish\"\n".into(),
            "(temper, whittle, cut, set, enchant)",
        ),
        // Enchanting's (#1430): a kind, once, with the crystals it takes.
        (
            "data/recipes/enchanting/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"enchant\"\ndifficulty = 9\nseconds = 60\n".into(),
            "needs an `enchant` kind",
        ),
        (
            "data/recipes/enchanting/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"enchant\"\nenchant = \"glow\"\ndifficulty = 9\nseconds = 60\n".into(),
            "unknown `enchant` `glow`",
        ),
        (
            "data/recipes/enchanting/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"set\"\nenchant = \"kindle\"\ndifficulty = 9\nseconds = 60\n".into(),
            "`enchant` is only for",
        ),
        (
            "data/recipes/enchanting/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"enchant\"\nenchant = \"kindle\"\ncrystals = 4\ndifficulty = 9\nseconds = 60\n".into(),
            "`crystals` 4 is above 3",
        ),
        (
            "data/recipes/enchanting/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"enchant\"\nenchant = \"quicken\"\ndifficulty = 9\nseconds = 60\n".into(),
            "`quicken` takes a crystal at least",
        ),
        (
            "data/recipes/enchanting/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"enchant\"\nenchant = \"unbind\"\ncrystals = 1\ndifficulty = 9\nseconds = 60\n".into(),
            "`unbind` takes no crystal",
        ),
        (
            "data/recipes/enchanting/zap.toml",
            "[[recipe]]\nid = \"zap\"\nuse = \"enchant\"\nenchant = \"unbind\"\ndifficulty = 9\nseconds = 60\n".into(),
            "a second `unbind`",
        ),
        (
            "data/recipes/jewelcraft/glow.toml",
            "[[recipe]]\nid = \"glow\"\nuse = \"set\"\ncrystals = 1\ndifficulty = 9\nseconds = 60\n".into(),
            "`crystals` is only for",
        ),
        (
            "data/recipes/jewelcraft/facet.toml",
            "[[recipe]]\nid = \"facet\"\nuse = \"cut\"\ndifficulty = 12\nseconds = 60\n\
             failure = { object = \"arrow\" }\n"
                .into(),
            "a `use` recipe runs its action",
        ),
        // Cut and Set give their check's numbers; the other built-ins never do.
        (
            "data/recipes/jewelcraft/set.toml",
            "[[recipe]]\nid = \"set\"\nuse = \"set\"\nseconds = 60\n".into(),
            "needs a `difficulty`",
        ),
        (
            "data/recipes/jewelcraft/set.toml",
            "[[recipe]]\nid = \"set\"\nuse = \"set\"\ndifficulty = 12\nseconds = 0\n".into(),
            "needs `seconds` of 1 or more",
        ),
        (
            "data/recipes/woodcraft/carve.toml",
            "[[recipe]]\nid = \"carve\"\nuse = \"whittle\"\ndifficulty = 12\n".into(),
            "a `use` recipe runs its action",
        ),
    ];
    for (path, text, expected) in cases {
        let message = refused(path, text);
        assert!(
            message.contains(expected),
            "{path}: `{message}` lacks `{expected}`"
        );
    }
}

/// The settings file as shipped, with `from` replaced by `to`.
fn settings(from: &str, to: &str) -> String {
    let text = include_str!("../../../../assets/data/recipes.toml");
    assert!(text.contains(from), "{from}");
    text.replace(from, to)
}

#[test]
fn the_settings_file_holds_the_bands() {
    let content = builtin();
    let bands = content.recipes().settings();
    assert_eq!(
        (
            bands.fine,
            bands.marvellous,
            bands.masterwork,
            bands.cut_step
        ),
        (6, 12, 20, 5)
    );
    assert_eq!(
        (bands.half_within, bands.one_within, bands.yield_percent),
        (3, 6, 50)
    );
    assert_eq!(
        bands.free_wood,
        [
            super::Landscape::Forest,
            super::Landscape::DenseForest,
            super::Landscape::Swamp
        ]
    );
}

#[test]
fn the_settings_file_refuses_an_unknown_skill_a_profession_twice_or_bands_out_of_order() {
    let message = |text: &str| match load_with(&[("data/recipes.toml", text)]) {
        Ok(_) => panic!("loaded:\n{text}"),
        Err(e) => e.message,
    };
    let metal = "skill = \"metalcraft\"";
    assert!(message(&settings(metal, "skill = \"flying\"")).contains("unknown skill `flying`"));
    let twice = "[[profession]]\nskill = \"woodcraft\"";
    assert!(
        message(&settings(twice, &format!("[[profession]]\n{metal}"))).contains("listed twice")
    );
    assert!(message(&settings("fine = 6", "fine = 6\nbands = 3")).contains("unknown field"));
    let cases = [
        ("fine = 6", "fine = 0", "`fine` (0) must be above 0"),
        ("marvellous = 12", "marvellous = 6", "above `fine`"),
        ("masterwork = 20", "masterwork = 11", "above `marvellous`"),
        ("cut_step = 5", "cut_step = 0", "`cut_step` (0)"),
        ("half_within = 3", "half_within = -2", "`half_within` (-2)"),
        ("one_within = 6", "one_within = 3", "above `half_within`"),
        ("yield = 50", "yield = 101", "above 100"),
        ("\"swamp\"]", "\"swamp\", \"forest\"]", "twice"),
        ("\"swamp\"]", "\"bog\"]", "unknown variant"),
        ("cut_step = 5\n", "", "missing field `cut_step`"),
    ];
    for (from, to, expected) in cases {
        let got = message(&settings(from, to));
        assert!(got.contains(expected), "{to}: `{got}` lacks `{expected}`");
    }
}

/// What the recipes read from other files is required where a recipe reads it, so no code
/// stands in for data (#2593): the settings file, a profession's stat, the gems' profession for
/// Cut and Set, and Enchanting's rules.
#[test]
fn the_recipes_require_the_data_they_read() {
    let refused = |files: &mut ContentFiles| match Content::load(files) {
        Ok(_) => panic!("loaded"),
        Err(e) => format!("{}: {}", e.file, e.message),
    };
    let mut files = ContentFiles::builtin();
    files.remove("data/recipes.toml");
    let got = refused(&mut files);
    assert!(
        got.contains("data/recipes.toml: the recipes need this file"),
        "{got}"
    );
    // Alchemy works no stock: its stat is its row's alone.
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/recipes.toml",
        &settings("stat = \"intelligence\"\n", ""),
    );
    let got = refused(&mut files);
    assert!(got.contains("no stat for `alchemy`"), "{got}");
    let mut files = ContentFiles::builtin();
    files.remove("data/rules/enchanting.toml");
    let got = refused(&mut files);
    assert!(
        got.contains("the enchanting recipes need this file"),
        "{got}"
    );
}

/// The shipped missiles (docs/design/recipes.md §6 "Missiles"; #1336): the arrows' head from
/// arrowheads, then bone and stone, or none (the brittle arrow); counted; and the head's sources
/// checked against the arrow's `made_of`.
#[test]
fn the_shipped_arrows_take_a_head_of_three_sources_and_the_loader_checks_them() {
    let content = builtin();
    let recipe = |id: &str| content.recipe(content.recipes().id(id).expect(id));
    let arrows = recipe("arrows");
    assert_eq!(arrows.result.expect("made").count, RecipeCount::Fletch);
    assert_eq!(arrows.brittle, content.object_id("brittle_arrow"));
    assert!(arrows.knife && arrows.launcher);
    let PartSource::Sources {
        input,
        stock,
        optional,
    } = &arrows.parts[0].source
    else {
        panic!("the head's sources");
    };
    assert_eq!(*input, content.object_id("arrowhead"));
    assert!(optional);
    let names: Vec<&str> = (stock.iter())
        .map(|&m| content.material(m).id.as_str())
        .collect();
    // Plain stone strikes as nothing: ammunition's head keeps only what can be a weapon's.
    for m in [
        "bone",
        "horn",
        "chitin",
        "ivory",
        "dragonbone",
        "flint",
        "obsidian",
    ] {
        assert!(names.contains(&m), "{m}: {names:?}");
    }
    assert!(!names.contains(&"iron"), "metal only as arrowheads");
    assert_eq!(arrows.parts[1].source, PartSource::Stock);
    assert_eq!(recipe("bolts").brittle, content.object_id("brittle_bolt"));
    let heads = recipe("arrowheads").result.expect("made");
    assert_eq!(heads.count, RecipeCount::Dice(crate::dice::Dice::fixed(20)));
    let flaming = recipe("flaming_arrows");
    assert!(flaming.inputs[0].per_made && !flaming.inputs[1].per_made);
    // A head of a group or a material the arrow may not be made of is refused.
    let text = include_str!("../../../../assets/data/recipes/woodcraft/arrows.toml");
    let head = "stock = [\"bone\", \"stone\"]";
    for (to, says) in [
        ("stock = [\"bone\", \"cloth\"]", "none of the group"),
        (
            "stock = [\"bone\", \"silk\"]",
            "is not what it may be made of",
        ),
    ] {
        let bad = text.replace(head, to);
        assert_ne!(bad, text, "{to}");
        let mut files = ContentFiles::builtin();
        files.insert("data/recipes/woodcraft/arrows.toml", &bad);
        let error = Content::load(&files).expect_err(to).to_string();
        assert!(error.contains(says), "{to}: {error}");
    }
    let bad = text.replace("brittle = \"brittle_arrow\"\n", "");
    let mut files = ContentFiles::builtin();
    files.insert("data/recipes/woodcraft/arrows.toml", &bad);
    let error = Content::load(&files).expect_err("no brittle").to_string();
    assert!(error.contains("`brittle`"), "{error}");
}

#[test]
fn alchemys_row_and_its_brews_load_and_a_missing_herb_or_an_empty_line_is_refused() {
    let content = builtin();
    let alchemy = content.skill_id("alchemy").expect("alchemy");
    let row = content
        .recipes()
        .profession(alchemy)
        .expect("Alchemy's row");
    assert_eq!(row.stat, Some(crate::stats::Stat::Intelligence));
    assert_eq!(row.verb.as_deref(), Some("Brew"));
    assert!(row.failed.is_some() && row.fumbled.is_some());
    let path = "data/recipes/alchemy/potion_of_healing.toml";
    let text = include_str!("../../../../assets/data/recipes/alchemy/potion_of_healing.toml");
    let got = refused(path, &text.replace("\"moonwort\"", "\"dragonwort\""));
    assert!(got.contains("dragonwort"), "{got}");
    let empty = settings("verb = \"Brew\"", "verb = \"\"");
    let message = match load_with(&[("data/recipes.toml", &empty)]) {
        Ok(_) => panic!("loaded"),
        Err(e) => e.message,
    };
    assert!(message.contains("an empty line"), "{message}");
}

#[test]
fn the_pipe_is_a_halflings_and_its_wood_and_trim_make_it_finer() {
    let content = builtin();
    let pipe = content.recipe(content.recipes().id("pipe").expect("pipe"));
    assert_eq!(pipe.race.as_deref(), Some("halfling"));
    let m = |id: &str| content.material_id(id).expect(id);
    assert_eq!(pipe.finer_by([(0, m("wood")), (1, m("wood"))]), 0);
    assert_eq!(pipe.finer_by([(0, m("hardwood")), (1, m("hardwood"))]), 3);
    assert_eq!(
        pipe.finer_by([(0, m("ironwood")), (1, m("dragonbone"))]),
        12
    );
    assert_eq!(pipe.finer_by([(0, m("wood")), (1, m("horn"))]), 3);
    // The checks: a known race, a part of the result, a material it may be of, 1 to 20 points.
    for (extra, says) in [
        ("race = \"nobody\"\n", "unknown race `nobody`"),
        (
            "[recipe.finer]\nhilt = { steel = 1 }\n",
            "has no part `hilt`",
        ),
        (
            "[recipe.finer]\nmain = { wood = 1 }\n",
            "`wood` is not what it may be made of",
        ),
        (
            "[recipe.finer]\nmain = { mithril = 21 }\n",
            "adds 1 to 20 to the margin, not 21",
        ),
    ] {
        let message = refused(SWORD, &sword(extra));
        assert!(message.contains(says), "{extra}: {message}");
    }
    let message = refused(
        "data/recipes/metalcraft/temper.toml",
        "[[recipe]]\nid = \"temper\"\nuse = \"temper\"\nstation = \"anvil\"\nrace = \"halfling\"\n",
    );
    assert!(message.contains("race, or finer"), "{message}");
}
