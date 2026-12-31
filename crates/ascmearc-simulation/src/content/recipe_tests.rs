//! Recipes as data (`data/recipes/<skill>/<id>.toml`): one of every field loads, and every
//! check at load refuses.

use super::recipe::{RecipeDef, Recipes, SETTINGS, parse};
use super::table::tests::in_builtin;
use super::{ContentError, ContentFiles, RecipeCount, RecipeInput, RecipeUse};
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

const TIPPED: &str = "data/recipes/woodcraft/tipped.toml";

/// Two dice of arrows, each from two, with `extra` lines.
fn tipped(extra: &str) -> String {
    format!(
        "[[recipe]]\nid = \"tipped\"\nresult = {{ object = \"arrow\", count = \"2d6\" }}\n\
         difficulty = 12\nseconds = 600\n\
         inputs = [{{ object = \"arrow\", count = 2, per_made = true }}]\n{extra}"
    )
}

const DRAUGHT: &str = "data/recipes/alchemy/draught.toml";

/// A brew of one draught that spoils.
fn draught() -> String {
    "[[recipe]]\nid = \"draught\"\nresult = { object = \"potion_of_healing\" }\n\
     difficulty = 12\nseconds = 600\ninputs = [{ object = \"moonwort\", count = 1 }]\n\
     failure = { object = \"murky_draught\" }\nfumble = { object = \"brewers_blunder\" }\n"
        .into()
}

#[test]
fn a_recipe_reads_with_its_result_inputs_and_tools() {
    let recipes = read(&[
        (
            TIPPED,
            &tipped("knife = true\nlauncher = true\nfrom = 25\n"),
        ),
        (DRAUGHT, &draught()),
    ])
    .expect("valid");
    let content = builtin();
    let object = |id: &str| content.object_id(id).expect(id);
    let tipped = recipe(&recipes, "tipped");
    assert_eq!(tipped.name, "Arrow");
    assert_eq!(
        (tipped.difficulty, tipped.seconds, tipped.from),
        (12, 600, 25)
    );
    assert!(tipped.knife && tipped.launcher && tipped.is_counted());
    let arrows = RecipeInput {
        object: object("arrow"),
        count: 2,
        per_made: true,
    };
    assert_eq!(
        (&tipped.inputs[..], tipped.chosen()),
        (&[arrows][..], Some(&arrows))
    );
    assert_eq!((tipped.uses, tipped.spoils), (None, None));
    let draught = recipe(&recipes, "draught");
    let count = draught.result.expect("made").count;
    assert_eq!(count, RecipeCount::Dice(Dice::fixed(1)));
    let spoils = ["murky_draught", "brewers_blunder"].map(object);
    assert_eq!((draught.spoils, draught.chosen()), (Some(spoils), None));
    let arrows = recipe(&recipes, "arrows").result.expect("made");
    assert_eq!(arrows.count, RecipeCount::Fletch);
    let set = recipe(&recipes, "set");
    assert_eq!((set.uses, set.result), (Some(RecipeUse::Set), None));
}

#[test]
fn a_recipes_place_result_and_inputs_are_checked() {
    let with = |old: &str, new: &str| {
        let text = tipped("");
        assert!(text.contains(old), "{old}");
        (TIPPED, text.replace(old, new))
    };
    let brew = |old: &str, new: &str| {
        let text = draught();
        assert!(text.contains(old), "{old}");
        (DRAUGHT, text.replace(old, new))
    };
    let rows = [
        (("data/recipes/tipped.toml", tipped("")), "goes in its skill's directory"),
        (("data/recipes/flying/tipped.toml", tipped("")), "no skill `flying`"),
        (with("id = \"tipped\"", "id = \"tip\""), "its id is its file name"),
        ((TIPPED, tipped(&tipped(""))), "one `[[recipe]]` a file"),
        (with("{ object = \"arrow\", count = \"2d6\"", "{ object = \"moonblade\", count = \"2d6\""), "unknown object `moonblade`"),
        (with("{ object = \"arrow\", count = \"2d6\"", "{ object = \"long_sword\", count = \"2d6\""), "does not stack"),
        (with("\"2d6\"", "\"twenty\""), "neither dice nor"),
        (with("seconds = 600", "seconds = 0"), "needs `seconds` of 1 or more"),
        (with("count = 2,", "count = 0,"), "count 0"),
        (with("{ object = \"arrow\", count = 2", "{ object = \"moonstone\", count = 2"), "unknown object `moonstone`"),
        (brew("\"murky_draught\"", "\"long_sword\""), "does not stack"),
        (brew("\"brewers_blunder\"", "\"long_sword\""), "does not stack"),
        (("data/recipes/jewelcraft/polish.toml", "[[recipe]]\nid = \"polish\"\nuse = \"polish\"\ndifficulty = 1\nseconds = 1\n".into()), "polish"),
        (("data/recipes/woodcraft/cut.toml", "[[recipe]]\nid = \"cut\"\nuse = \"cut\"\ndifficulty = 1\nseconds = 1\n".into()), "duplicate recipe id `cut`"),
        (brew("failure = { object = \"murky_draught\" }\n", ""), "needs a `failure` and a `fumble`"),
        (brew("count = 1 }]", "count = 1, per_made = true }]"), "makes several"),
        ((TIPPED, tipped("failure = { object = \"murky_draught\" }\n")), "makes one"),
        (("data/recipes/jewelcraft/set.toml", "[[recipe]]\nid = \"set\"\nuse = \"set\"\ndifficulty = 1\nseconds = 1\nresult = { object = \"arrow\" }\n".into()), "a `use` recipe has no result"),
    ];
    refused_recipes(&rows.map(|((path, text), message)| (path, text, message)));
}

#[test]
fn the_settings_are_checked() {
    let shipped = ContentFiles::builtin();
    let text = shipped.get(SETTINGS).expect("the settings");
    let row = |from: &str, to: &str, said| {
        assert!(text.contains(from), "{from}");
        (SETTINGS, text.replace(from, to), said)
    };
    let jewel = "skill = \"jewelcraft\"";
    refused_recipes(&[
        row(jewel, "skill = \"flying\"", "unknown skill `flying`"),
        row(jewel, "skill = \"woodcraft\"", "listed twice"),
        row("fine = 6", "fine = 0", "`fine` (0) must be above 0"),
        row("marvellous = 12", "marvellous = 6", "above `fine`"),
        row("masterwork = 20", "masterwork = 11", "above `marvellous`"),
        row("cut_step = 5", "cut_step = 0", "`cut_step` (0)"),
        row("half_within = 3", "half_within = -2", "`half_within` (-2)"),
        row("one_within = 6", "one_within = 3", "above `half_within`"),
        row("\"swamp\"]", "\"swamp\", \"forest\"]", "twice"),
        row("\"swamp\"]", "\"bog\"]", "unknown variant"),
        row("verb = \"Brew\"", "verb = \"\"", "an empty line"),
        row("stat = \"intelligence\"\n", "", "missing field `stat`"),
    ]);
    let failed = text
        .lines()
        .find(|l| l.starts_with("failed"))
        .expect("Alchemy's");
    refused(&[(SETTINGS, failed, "", "needs `alchemy`'s `failed`")]);
}
