//! Recipes as data (`data/recipes/<skill>/<id>.toml`): one of every field loads, and every
//! check at load refuses.

use super::recipe::{RecipeDef, Recipes, SETTINGS, parse};
use super::table::tests::in_builtin;
use super::{
    ContentError, ContentFiles, InputKind, MaterialId, PartSource, RecipeCount, RecipeUse,
};
use crate::dice::Dice;
use crate::test_support::{builtin, refused};

/// The recipes with `files` put among the shipped ones, read by the built-in content.
fn read(files: &[(&str, &str)]) -> Result<Recipes, ContentError> {
    let mut all = ContentFiles::builtin();
    for (path, text) in files {
        all.insert(path, text);
    }
    let settings = (SETTINGS, all.get(SETTINGS)?);
    in_builtin(|| parse(settings, all.table("recipes"), &builtin()))
}

/// Each row `(path, text, message)`: the recipes with the file at `path` set to `text` are
/// refused, blaming that file, and the error says `message`.
fn refused_recipes(rows: &[(&str, String, &str)]) {
    for (path, text, message) in rows {
        let err = read(&[(path, text)]).expect_err(message);
        assert_eq!(err.file, *path, "{text}");
        assert!(err.message.contains(message), "{text}: {err}");
    }
}

/// The recipe `id` of `recipes`.
fn recipe<'a>(recipes: &'a Recipes, id: &str) -> &'a RecipeDef {
    let recipe = recipes.list.named(id);
    recipe.unwrap_or_else(|| panic!("no recipe `{id}`"))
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
fn a_generic_recipe_reads_with_its_parts_inputs_and_tools() {
    let tipped = "[[recipe]]\nid = \"tipped\"\nresult = { object = \"arrow\", count = \"2d6\" }\n\
                  difficulty = 12\nseconds = 600\nknife = true\nlauncher = true\nfrom = 25\n\
                  inputs = [{ object = \"arrow\", count = 2, per_made = true }]\n\
                  [recipe.parts]\nhead = { input = \"arrow\" }\n";
    let recipes = read(&[
        (SWORD, &sword("[recipe.parts]\nblade = \"stock\"\n")),
        ("data/recipes/woodcraft/tipped.toml", tipped),
    ])
    .expect("valid");
    let sword = recipe(&recipes, "long_sword");
    assert_eq!(sword.name, "Long sword");
    assert_eq!((sword.difficulty, sword.seconds), (13, 3600));
    let result = sword.result.expect("made");
    assert_eq!(result.count, RecipeCount::Dice(Dice::fixed(1)));
    assert!(sword.ornament && sword.uses.is_none());
    assert_eq!(
        (sword.failure, sword.fumble, sword.brittle),
        (None, None, None)
    );
    assert_eq!(sword.parts.len(), 1);
    assert_eq!(sword.parts[0].source, PartSource::Stock);
    let tipped = recipe(&recipes, "tipped");
    assert_eq!(tipped.from, 25);
    assert!(tipped.knife && tipped.launcher);
    let arrow = builtin().object_id("arrow");
    assert_eq!(tipped.inputs[0].object(), arrow);
    assert_eq!(tipped.inputs[0].count, 2);
    assert!(tipped.inputs[0].per_made);
    // `{ input = ... }` alone is a table of one source.
    assert_eq!(
        tipped.parts[0].source,
        PartSource::Sources {
            input: arrow,
            stock: Vec::new(),
            optional: false,
        }
    );
}

#[test]
fn a_recipes_place_result_and_parts_are_checked() {
    refused_recipes(&[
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
            "unknown object `moonblade`",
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
            "needs `seconds` of 1 or more",
        ),
        (
            SWORD,
            sword("").replace("difficulty = 13\n", ""),
            "needs a `difficulty`",
        ),
        (
            SWORD,
            sword("").replace("result = { object = \"long_sword\" }\n", ""),
            "needs a `result` or a `use`",
        ),
        (
            SWORD,
            sword("").replace("\"anvil\"", "\"forge_of_ages\""),
            "unknown terrain `forge_of_ages`",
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
            "unknown object `moonstone`",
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
    ]);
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
fn a_part_may_come_of_an_input_of_groups_and_materials_or_be_a_gem() {
    let spear = "[[recipe]]\nid = \"spear\"\nresult = { object = \"spear\" }\ndifficulty = 12\n\
                 seconds = 1800\nstation = \"anvil\"\n\
                 inputs = [{ material = \"sinew\", count = 1 }, { group = \"metal\", count = 2 }]\n\
                 [recipe.parts]\nhead = { stock = [\"iron\", \"bone\"] }\n\
                 haft = { stock = [\"wood\"] }\n";
    let amulet = "[[recipe]]\nid = \"gold_amulet\"\nresult = { object = \"gold_amulet\" }\n\
                  difficulty = 12\nseconds = 600\nfailure = { object = \"arrow\" }\n\
                  fumble = { object = \"brittle_arrow\" }\n\
                  [recipe.parts]\nsetting = { gem = true }\n";
    let recipes = read(&[
        (ARROWS, &arrows("")),
        ("data/recipes/metalcraft/spear.toml", spear),
        ("data/recipes/jewelcraft/gold_amulet.toml", amulet),
    ])
    .expect("valid");
    let content = builtin();
    let object = |id: &str| content.object_id(id).expect(id);
    let sources = |recipe: &RecipeDef, part: usize| match &recipe.parts[part].source {
        PartSource::Sources {
            input,
            stock,
            optional,
        } => {
            let names = stock.iter().map(|&m| content.material(m).id.clone());
            (*input, names.collect::<Vec<_>>(), *optional)
        }
        other => panic!("{other:?}"),
    };
    let holds = |stock: &[String], held: &[&str], not: &[&str]| {
        let has = |id: &&str| stock.iter().any(|m| m == id);
        assert!(held.iter().all(has), "{stock:?} lacks one of {held:?}");
        assert!(!not.iter().any(has), "{stock:?} has one of {not:?}");
    };

    let arrows = recipe(&recipes, "arrows");
    assert_eq!(arrows.result.expect("made").count, RecipeCount::Fletch);
    assert_eq!(arrows.brittle, Some(object("brittle_arrow")));
    let (input, stock, optional) = sources(arrows, 0);
    assert_eq!((input, optional), (Some(object("arrow")), true));
    // The groups bone and stone (a name both a group and a material is the group), as far as
    // the head's `made_of` holds them: flint, never plain stone or iron.
    holds(&stock, &["bone", "horn", "flint"], &["stone", "iron"]);

    // Another profession's stock (the haft's wood on a Metalcraft recipe); a list narrows the
    // part's `made_of` to what it names: iron alone of the metals.
    let spear = recipe(&recipes, "spear");
    let (input, stock, _) = sources(spear, 0);
    assert_eq!(input, None);
    holds(&stock, &["iron", "bone"], &["steel"]);
    assert_eq!(sources(spear, 1).1, ["wood"]);
    let sinew = content.material_id("sinew").expect("sinew");
    assert_eq!(spear.inputs[0].kind, InputKind::Material(sinew));
    assert_eq!(spear.inputs[1].kind, InputKind::Group("metal".into()));
    assert_eq!(spear.inputs[1].object(), None);

    let amulet = recipe(&recipes, "gold_amulet");
    assert_eq!(amulet.parts[0].source, PartSource::Gem);
    assert_eq!(amulet.failure, Some(object("arrow")));
    assert_eq!(amulet.fumble, Some(object("brittle_arrow")));
}

#[test]
fn a_built_in_recipe_with_a_check_gives_its_numbers() {
    let set =
        "[[recipe]]\nid = \"set\"\nuse = \"set\"\ndifficulty = 12\nseconds = 1200\nfrom = 10\n";
    let recipes = read(&[("data/recipes/jewelcraft/set.toml", set)]).expect("valid");
    let set = recipe(&recipes, "set");
    assert_eq!(set.uses, Some(RecipeUse::Set));
    assert_eq!((set.difficulty, set.seconds, set.from), (12, 1200, 10));
}

#[test]
fn part_sources_inputs_failures_and_built_ins_are_checked() {
    let amulet = |extra: &str| {
        format!(
            "[[recipe]]\nid = \"gold_amulet\"\nresult = {{ object = \"gold_amulet\" }}\n\
             difficulty = 12\nseconds = 600\n{extra}"
        )
    };
    const AMULET: &str = "data/recipes/jewelcraft/gold_amulet.toml";
    refused_recipes(&[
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
            "unknown object `splinter`",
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
            "unknown material `moonrock`",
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
            "unknown object `moonstone`",
        ),
        (
            AMULET,
            amulet("failure = { object = \"long_sword\" }\n"),
            "failure object `long_sword` does not stack",
        ),
        (
            AMULET,
            amulet("fumble = { object = \"moonstone\" }\n"),
            "unknown object `moonstone`",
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
        // Enchanting's: a kind, once, with the crystals it takes.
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
    ]);
}

#[test]
fn the_settings_are_checked() {
    let shipped = ContentFiles::builtin();
    let text = shipped.get(SETTINGS).expect("the settings");
    let metal = "skill = \"metalcraft\"";
    let twice = "[[profession]]\nskill = \"woodcraft\"";
    let row = |from: &str, to: &str, said| {
        assert!(text.contains(from), "{from}");
        (SETTINGS, text.replace(from, to), said)
    };
    refused_recipes(&[
        row(metal, "skill = \"flying\"", "unknown skill `flying`"),
        row(twice, &format!("[[profession]]\n{metal}"), "listed twice"),
        row("fine = 6", "fine = 0", "`fine` (0) must be above 0"),
        row("marvellous = 12", "marvellous = 6", "above `fine`"),
        row("masterwork = 20", "masterwork = 11", "above `marvellous`"),
        row("cut_step = 5", "cut_step = 0", "`cut_step` (0)"),
        row("half_within = 3", "half_within = -2", "`half_within` (-2)"),
        row("one_within = 6", "one_within = 3", "above `half_within`"),
        row("yield = 50", "yield = 101", "above 100"),
        row("\"swamp\"]", "\"swamp\", \"forest\"]", "twice"),
        row("\"swamp\"]", "\"bog\"]", "unknown variant"),
        row("verb = \"Brew\"", "verb = \"\"", "an empty line"),
    ]);
}

/// What the recipes read from other files is required where a recipe reads it, so no code
/// stands in for data: a profession's stat. Alchemy works no stock: its stat is its row's alone.
#[test]
fn the_load_refuses_a_recipe_without_the_data_it_reads() {
    let stat = "stat = \"intelligence\"\n";
    refused(&[(SETTINGS, stat, "", "no stat for `alchemy`")]);
}

#[test]
fn a_finer_part_adds_to_the_margin() {
    let finer = "[recipe.finer]\nmain = { mithril = 5 }\n";
    let recipes = read(&[(SWORD, &sword(finer))]).expect("valid");
    let sword_of = recipe(&recipes, "long_sword");
    let mithril = builtin().material_id("mithril").expect("mithril");
    assert_eq!(sword_of.finer, [(0, mithril, 5)]);
    let (plain, fine) = (MaterialId(1), MaterialId(2));
    let two = RecipeDef {
        finer: vec![(0, fine, 5), (1, fine, 3)],
        ..sword_of.clone()
    };
    for (parts, adds) in [([plain, plain], 0), ([fine, plain], 5), ([fine, fine], 8)] {
        assert_eq!(
            two.finer_by(parts.into_iter().enumerate()),
            adds,
            "{parts:?}"
        );
    }
    // The checks: a known race, a part of the result, a material it may be of, 1 to 20 points.
    let row = |extra: &str, said| (SWORD, sword(extra), said);
    refused_recipes(&[
        row("race = \"nobody\"\n", "unknown race `nobody`"),
        row(
            "[recipe.finer]\nhilt = { steel = 1 }\n",
            "has no part `hilt`",
        ),
        row(
            "[recipe.finer]\nmain = { mithrill = 1 }\n",
            "unknown material `mithrill`",
        ),
        row(
            "[recipe.finer]\nmain = { wood = 1 }\n",
            "`wood` is not what it may be made of",
        ),
        row(
            "[recipe.finer]\nmain = { mithril = 21 }\n",
            "adds 1 to 20 to the margin, not 21",
        ),
        (
            "data/recipes/metalcraft/temper.toml",
            "[[recipe]]\nid = \"temper\"\nuse = \"temper\"\nstation = \"anvil\"\nrace = \"halfling\"\n"
                .into(),
            "race, or finer",
        ),
    ]);
}
