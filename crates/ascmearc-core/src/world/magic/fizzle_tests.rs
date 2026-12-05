//! Fizzles (#2819, the spell components design §6): the Spellcraft check is made as a cast is
//! paid, and a `fizzle` entry of the miscast table stops the spell there: it harms nothing, and
//! the mana and the time are spent. The loader keeps fizzles in the protected half.

use super::caster_tests::every_spell_at;
use super::miscast_tests::{spark, wizard};
use crate::content::ContentFiles;
use crate::test_support::{builtin, said};
use crate::world::*;

/// The built-in content where every cast misses its check by far (every spell at difficulty
/// 78) and the table is `fizz` as a fizzle over every total a miss reaches, then a harmless last
/// row; all of it protected.
fn fizzle_content() -> Arc<Content> {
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
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let player = w.state.player;
    let hp = w.state.player().hp;
    // One cast: Spark never misses (`resolution = "auto"`) and its 2d4 does 2 at the least, so a
    // spark that went off would strike.
    w.state.actors.get_mut(&shaman).expect("the kobold").mana = 40;
    w.creature_casts(shaman, (spark, player), &mut Vec::new());
    assert_eq!(w.state.actors[&shaman].mana, 40 - cost, "its mana is spent");
    assert_eq!(w.state.player().hp, hp, "the spark never struck");
    assert!(
        said(&w).iter().any(|l| l.ends_with("spell fizzes out.")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_miscast_row_above_safe_below_with_fizzle_is_refused() {
    let with_fizzle = |id: &str| {
        let path = format!("data/miscasts/{id}.toml");
        let text = std::fs::read_to_string(format!(
            "{}/../../assets/{path}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("its file");
        let mut files = ContentFiles::builtin();
        files.insert(&path, &format!("{}\nfizzle = true\n", text.trim_end()));
        Content::load(&files)
    };
    let c = builtin();
    let rules = c.miscast_rules().expect("rules");
    let (first, last) = (&c.miscasts()[0], c.miscasts().last().expect("a last row"));
    assert!(rules.protects(first) && !rules.protects(last));
    assert!(with_fizzle(&first.id).is_ok(), "a protected row may fizzle");
    assert!(with_fizzle(&last.id).is_err(), "the open last row may not");
    let reaching = (c.miscasts().iter())
        .find(|m| m.from >= rules.safe_below)
        .expect("a row past the protected half");
    assert!(
        with_fizzle(&reaching.id).is_err(),
        "{} may not",
        reaching.id
    );
}

#[test]
fn the_built_in_fizzles_sit_just_above_the_boons() {
    let c = builtin();
    let rules = c.miscast_rules().expect("rules");
    let fizzles: Vec<(&str, i32, Option<i32>)> = (c.miscasts().iter())
        .filter(|m| m.fizzle)
        .map(|m| (m.id.as_str(), m.from, m.to))
        .collect();
    assert_eq!(
        fizzles,
        [
            ("fizz", 17, Some(18)),
            ("sputter", 19, Some(20)),
            ("gutter", 21, Some(22)),
        ]
    );
    assert!((c.miscasts().iter()).all(|m| !m.fizzle || rules.protects(m)));
    assert_eq!(rules.safe_below, 75);
}
