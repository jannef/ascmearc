//! Fizzles (the spell components design §6): the Spellcraft check is made as a cast is
//! paid, and a `fizzle` entry of the miscast table stops the spell there: it harms nothing, and
//! the mana and the time are spent. The loader keeps fizzles in the protected half.

use super::miscast_tests::{builtin_text, spark, wizard};
use crate::content::ContentFiles;
use crate::test_support::{builtin, every_spell_at, refused_files, said, scene};
use crate::world::*;

/// The built-in content where every cast misses its check by far (every spell at difficulty
/// 78) and the table is `fizz` as a fizzle over every total a miss reaches, then a harmless last
/// row; all of it protected.
pub(super) fn fizzle_content() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/miscast.toml",
        "stat = \"intelligence\"\narmour_percent = 10\nrank_ease = 1\ndie = \"2d12\"\n\
         per_margin = 5\nsafe_below = 200000\nnear = 6\nbackfire = { from = 8, every = 3 }\n\
         backfire_full = { from = 8, every = 2 }\n",
    );
    every_spell_at(&mut files, 78);
    for m in builtin().miscasts() {
        files.remove(&format!("data/miscasts/{}.toml", m.id));
    }
    files.insert(
        "data/miscasts/fizz.toml",
        "[[miscast]]\nid = \"fizz\"\nfrom = 1\nto = 100000\nmessage = \"The spell fizzes out.\"\n\
         seen = \"{who:Poss} spell fizzes out.\"\nfizzle = true\neffect = { kind = \"nothing\" }\n\
         [[miscast]]\nid = \"glimmer\"\nfrom = 100001\nmessage = \"x\"\nseen = \"{who:The}\"\n\
         effect = { kind = \"nothing\" }\n",
    );
    Arc::new(Content::load(&files).expect("the content loads"))
}

#[test]
fn a_fizzled_spark_harms_nothing_and_spends_its_mana() {
    let (mut w, k) = wizard(fizzle_content());
    let id = w.content.spell_id("spark").expect("spark");
    let cost = (w.state.player()).spell_cost(&w.content, w.content.spell(id));
    assert!(cost > 0);
    let time = w.state.time;
    let lines = spark(&mut w, k);
    assert_eq!(w.state.actors[&k].hp, 10_000, "the spark never struck");
    assert_eq!(w.state.player().mana, 40 - cost, "its mana is spent");
    assert!(w.state.time > time, "and its time");
    assert!(
        lines.iter().any(|l| l == "The spell fizzes out."),
        "{lines:?}"
    );
}

#[test]
fn a_creatures_fizzled_spark_harms_nothing_and_spends_its_mana() {
    let c = fizzle_content();
    // The wizard's kobold, two cells east with nobody between, casts.
    let (mut w, shaman) = wizard(c.clone());
    let spark = c.spell_id("spark").expect("spark");
    let cost = w.state.actors[&shaman].spell_cost(&c, c.spell(spark));
    *w.perception = w.computed_perception();
    let at = crate::action::ReadTarget::Cell(w.player_pos());
    let hp = w.state.player().hp;
    // One cast: Spark never misses (`resolution = "auto"`) and its 2d4 does 2 at the least, so a
    // spark that went off would strike.
    w.state.actors.get_mut(&shaman).expect("the kobold").mana = 40;
    w.cast_at(shaman, (spark, at), &mut Vec::new());
    assert_eq!(w.state.actors[&shaman].mana, 40 - cost, "its mana is spent");
    assert_eq!(w.state.player().hp, hp, "the spark never struck");
    assert!(
        said(&w).iter().any(|l| l.ends_with("spell fizzes out.")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_fizzle_that_reaches_past_the_protected_half_is_refused() {
    let c = builtin();
    let rules = c.miscast_rules();
    let file = |id: &str| {
        let path = format!("data/miscasts/{id}.toml");
        let text = format!("{}\nfizzle = true\n", builtin_text(&path).trim_end());
        (path, text)
    };
    let first = &c.miscasts()[0];
    assert!(rules.protects(first));
    let (path, text) = file(&first.id);
    assert!(scene("").file(&path, &text).load().is_ok());
    let past = c.miscasts().iter().find(|m| m.from >= rules.safe_below);
    for m in [past, c.miscasts().last()] {
        let (path, text) = file(&m.expect("an entry").id);
        refused_files(&[(&path, text, "fizzles are protected")]);
    }
}
