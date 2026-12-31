//! How well a spell is known (`spell_value.rs`): a value and marks, as a skill's. A known spell's
//! grimoire read again, an own cast that marks it, a level's roll spent on it, and what the value
//! gives a cast. What a table gives at a value is `content/spell_rank.rs`'.

use super::learn_tests::{HALL, crumbling, identified, kitted, set_decipher};
use crate::character::CharacterSpec;
use crate::rng::Rng;
use crate::skills::Trained;
use crate::test_support::{
    act, bolt_of, builtin, carried, english_of, gives, kobold_at, last, level_to, run,
    showcase_caster, showcase_caster_of, spell_id,
};
use crate::time::Duration;
use crate::world::*;

/// A hall with the learning pack, Decipher script at `decipher`, Frost known at `value`; every
/// spell takes ten minutes to learn, and a failed read keeps its grimoire.
fn knowing_frost(decipher: u8, value: u8) -> World {
    let mut w = identified(crumbling(HALL, 10, Some(1), Some(0)));
    set_decipher(&mut w, decipher);
    knows(&mut w, "frost", Trained::at(value));
    w
}

/// The player knows `spell` as `trained` says.
fn knows(w: &mut World, spell: &str, trained: Trained) {
    w.player_mut().spells.insert(spell_id(spell), trained);
}

fn known(w: &World, spell: &str) -> Option<Trained> {
    w.state.player().spell_value(&w.content, spell_id(spell))
}

#[test]
fn a_deepening_is_the_learning_check_harder_by_the_value_held() {
    let w = knowing_frost(40, 10);
    let odds = |value: Option<u8>| {
        let mut w = w.clone();
        match value {
            Some(value) => w
                .player_mut()
                .spells
                .insert(spell_id("frost"), Trained::at(value)),
            None => w.player_mut().spells.remove(&spell_id("frost")),
        };
        let me = w.state.player();
        study_odds(me, &w.content, spell_id("frost")).expect("odds")
    };
    let rules = w.content.study_rules();
    let (bonus, difficulty) = odds(None).check;
    assert!(!odds(None).deepens);
    let frost = w.content.spell(spell_id("frost"));
    assert_eq!(difficulty, i32::from(frost.difficulty), "the spell's own");
    for held in [10, 45, 90, 99] {
        let deeper = odds(Some(held));
        assert!(deeper.deepens);
        let harder = difficulty + rules.deepening(held).1;
        assert_eq!(deeper.check, (bonus, harder), "value {held} held");
    }
}

/// A reader at Decipher script 200 (`study` +22: the check at value 10 cannot fail) who knows
/// Frost at value 10, with two grimoires of it; no race, so marks count whole.
fn deepening_frost() -> World {
    knowing_frost(200, 10)
}

#[test]
fn a_known_spells_grimoire_reads_longer_by_the_value_held() {
    let readings = |value| {
        knowing_frost(200, value)
            .content
            .study_rules()
            .deepening(value)
            .0
    };
    assert!(readings(10) > 1 && readings(90) > readings(10));
    for value in [10, 90] {
        let out = act(&mut knowing_frost(200, value), "read:c");
        let minutes = 10 * u64::from(readings(value));
        assert_eq!(out.elapsed, Duration::minutes(minutes), "value {value}");
    }
}

#[test]
fn a_deepening_pays_no_experience() {
    let mut w = deepening_frost();
    let xp = w.state.experience;
    run(&mut w, "read:c");
    assert_eq!(w.state.experience, xp);
}

/// [`deepening_frost`] before and after its reading.
fn deepened_frost() -> (World, World) {
    let before = deepening_frost();
    let mut w = before.clone();
    run(&mut w, "read:c");
    (before, w)
}

#[test]
fn a_deepening_made_gives_marks_then_one_free_roll() {
    let (before, w) = deepened_frost();
    let content = w.content.clone();
    let frost = spell_id("frost");
    let learns = (w.perception().spell_roll(frost))
        .expect("known")
        .affinity
        .total();
    let rules = content.study_rules();
    // The roll the level-up rolls make, on the levels stream, at the marks the read gave.
    let seed = before.state.seed;
    let mut levels = (before.state.levels_rng.clone()).unwrap_or_else(|| Rng::levels(seed));
    let ladder = content.ladder();
    let mut expected = Trained {
        value: 10,
        marks: rules.marks,
    };
    let rolls = content.skill_rolls();
    let rolled =
        (ladder.die(ladder.step(rolls.counted(rules.marks, 10, learns)))).roll(&mut levels);
    expected.grow(rolled, rolls);
    let frost = w.state.player().spell_value(&content, frost);
    assert_eq!(frost, Some(expected));
    assert_eq!(
        w.state.levels_rng,
        Some(levels),
        "drawn from the levels stream"
    );
    assert_eq!(w.due(), before.due(), "no level's roll touched");
}

#[test]
fn a_deepening_made_is_said() {
    let (_, w) = deepened_frost();
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        said.ends_with(&[
            "The words settle deeper.".to_string(),
            "Your Frost improves.".to_string(),
            "The grimoire crumbles to dust.".to_string(),
        ]),
        "{said:?}"
    );
}

#[test]
fn a_deepening_made_uses_the_grimoire_up() {
    // One of the stack of two.
    let (_, w) = deepened_frost();
    assert_eq!(carried(&w, "grimoire_of_frost"), 1, "one crumbled");
}

/// No points on the check against Frost at value 90: its difficulty and 18 more, past the dice.
const FAILS: Trained = Trained {
    value: 90,
    marks: 33,
};

#[test]
fn a_failed_deepening_costs_the_time_alone() {
    let mut w = knowing_frost(0, 90);
    knows(&mut w, "frost", FAILS);
    let before = w.state.player().clone();
    // It may be read again at once: no limit but the time.
    for _ in 0..2 {
        assert!(act(&mut w, "read:c").took_turn);
        assert_eq!(last(&w), "The words add nothing new.");
        assert_eq!(known(&w, "frost"), Some(FAILS), "no marks, no roll");
    }
    let me = w.state.player();
    let stands = |a: &Actor| (a.hp, a.mana, a.pos);
    assert_eq!(stands(me), stands(&before), "no mishap");
    assert_eq!(carried(&w, "grimoire_of_frost"), 2, "kept");
}

#[test]
fn a_failed_deepening_may_crumble_its_grimoire() {
    let mut w = identified(crumbling(HALL, 10, None, Some(100)));
    knows(&mut w, "frost", FAILS);
    run(&mut w, "read:c");
    assert_eq!(last(&w), "The grimoire crumbles to dust.");
    assert_eq!(carried(&w, "grimoire_of_frost"), 1);
    assert_eq!(known(&w, "frost"), Some(FAILS));
}

/// Known at value 10 with nothing in the map, until it is deepened.
#[test]
fn a_class_spell_is_deepened_like_any_other() {
    let mut w = kitted("wizard");
    set_decipher(&mut w, 200);
    assert!(w.state.player().spells.is_empty());
    assert_eq!(known(&w, "magic_missile"), Some(Trained::at(10)));
    assert_eq!(known(&w, "fireball"), None, "not known");
    let item = gives(&mut w, "grimoire_of_magic_missile", 1);
    let studies = w.perception().studies();
    let study = studies.iter().find(|s| s.item == item).expect("listed");
    assert!(study.deepens);
    run(&mut w, &format!("read:{item}"));
    assert!(w.state.player().spells[&spell_id("magic_missile")].value > 10);
}

/// An elf wizard (her race counts marks whole) with mana to spend, Magic missile learned at
/// value 10.
fn elf_wizard() -> World {
    let spec: CharacterSpec = "elf,wizard".parse().expect("a character");
    let content = kitted("wizard").content().clone();
    let mut w = showcase_caster_of(content, &spec);
    w.player_mut()
        .spells
        .insert(spell_id("magic_missile"), Trained::at(10));
    w
}

#[test]
fn an_own_cast_marks_the_spell_and_a_scroll_or_a_wand_does_not() {
    let mut w = elf_wizard();
    let ray = spell_id("magic_missile");
    let marks = w.content.spell_rules().cast_marks;
    let kobold = kobold_at(&mut w, (2, 0), 1000);
    let at = w.state.actors[&kobold].pos;
    let out = w.apply(&Action::Cast("magic_missile".into(), Some(at)));
    assert!(out.took_turn, "cast: {}", last(&w));
    let known = w.state.player().spell_value(&w.content, ray);
    assert_eq!(
        known,
        Some(Trained { value: 10, marks }),
        "an entry, marked"
    );
    // A scroll and a wand cast it at value 10 and mark nothing in it.
    for object in ["scroll_of_magic_missile", "wand_of_magic_missile"] {
        let mut w = elf_wizard();
        let kobold = kobold_at(&mut w, (2, 0), 1000);
        let at = w.state.actors[&kobold].pos;
        let item = gives(&mut w, object, 1);
        let use_it = if object.starts_with("wand") {
            run(&mut w, &format!("equip:missile_weapon:{item}"));
            format!("fire:{},{}", at.x, at.y)
        } else {
            format!("read:{item}:{},{}", at.x, at.y)
        };
        let out = act(&mut w, &use_it);
        assert!(out.took_turn, "{object}: {:?}", last(&w));
        let known = w.state.player().spell_value(&w.content, ray);
        assert_eq!(known, Some(Trained::at(10)), "{object}");
    }
}

/// [`elf_wizard`] with a level's rolls due and Magic missile as `held`.
fn due_a_roll(held: Trained) -> (World, u8) {
    let mut w = elf_wizard();
    let next = w.player_level() + 1;
    level_to(&mut w, next);
    knows(&mut w, "magic_missile", held);
    let rolls = w.due().expect("rolls due").rolls;
    assert!(rolls > 1);
    (w, rolls)
}

/// The skills' own roll: the ladder's die at what its marks count for.
#[test]
fn advance_spends_a_level_roll_on_a_spell() {
    let held = Trained {
        value: 40,
        marks: 128,
    };
    let (mut w, rolls) = due_a_roll(held);
    let content = w.content.clone();
    let (ladder, rules) = (content.ladder(), content.skill_rolls());
    let roll = (w.perception().spell_roll(spell_id("magic_missile"))).expect("a roll");
    let counts = rules.counted(held.marks, held.value, roll.affinity.total());
    assert_eq!(roll.dice, ladder.die(ladder.step(counts)));
    let seed = w.state.seed;
    let mut levels = (w.state.levels_rng.clone()).unwrap_or_else(|| Rng::levels(seed));
    let mut expected = held;
    expected.grow(roll.dice.roll(&mut levels), rules);
    run(&mut w, "advance:magic_missile");
    assert_eq!(known(&w, "magic_missile"), Some(expected));
    assert_eq!(last(&w), "Your Magic missile improves.");
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls - 1, "one roll spent");
}

#[test]
fn advance_on_a_spell_at_the_top_or_not_known_spends_nothing() {
    let top = Trained {
        value: builtin().skill_rolls().most,
        marks: 9,
    };
    let (mut w, rolls) = due_a_roll(top);
    run(&mut w, "advance:magic_missile");
    assert_eq!(last(&w), "You know all there is of Magic missile.");
    assert_eq!(known(&w, "magic_missile"), Some(top));
    run(&mut w, "advance:fireball");
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls);
}

/// A wizard, every score 14, whose Arcane bolt, a 2d6 ray, gains by one point at value 50, known
/// at `value`.
fn wizard_at(value: u8) -> World {
    let content = bolt_of(
        "force",
        "shape = \"ray\"\nresolution = \"attack\"\nrange = 6\ndamage = \"2d6\"\n[spell.ranks]\n\
         5 = { to_hit = 3, threat = 1, sides = 2, dice = 1, cells = 2, mana_off = 50, time_off = 50 }",
    );
    let mut w = showcase_caster(content.content(), "wizard");
    knows(&mut w, "arcane_bolt", Trained::at(value));
    w
}

#[test]
fn what_the_value_gives_joins_an_own_cast_and_no_scrolls_or_wands() {
    let (plain, deep) = (wizard_at(10), wizard_at(50));
    let bolt = spell_id("arcane_bolt");
    let reads = |w: &World| {
        let (c, me) = (&w.content, w.state.player());
        let def = c.spell(bolt);
        let range = me.spell_reach(c, def).range.expect("a range");
        (me.spell_to_hit(c, def), me.spell_threat(c, def), range)
    };
    let (to_hit, threat, range) = reads(&plain);
    assert_eq!(reads(&deep), (to_hit + 3, threat - 1, range + 2));
    let cost = |w: &World| {
        w.state
            .player()
            .spell_cost(&w.content, w.content.spell(bolt))
    };
    assert_eq!(cost(&deep), cost(&plain) / 2);
    let roll = |w: &World, by: CastBy| {
        let def = w.content.spell(bolt);
        let roll = w.state.player().spell_roll(&w.content, def, by);
        roll.expect("rolls").to_string()
    };
    assert_eq!(roll(&plain, CastBy::Own), "2d6");
    assert_eq!(roll(&deep, CastBy::Own), "3d8");
    // A scroll or a wand casts at value 10.
    for by in [CastBy::Scroll(0), CastBy::Wand(0)] {
        assert_eq!(roll(&deep, by), "2d6", "{by:?}");
    }
    let view = deep.perception();
    assert_eq!(view.own_spell(bolt), Some(Trained::at(50)));
    let words = english_of(
        deep.content(),
        &view.own_spell_roll(bolt).expect("a roll").text,
    );
    assert!(words.starts_with("3d8 "), "{words}");
}

#[test]
fn the_values_radius_widens_a_burst_by_whole_cells_only() {
    let body = "shape = \"burst\"\nresolution = \"area\"\nrange = 6\nradius = 1\ndamage = \"2d6\"\n\
                [spell.ranks]\n5 = { radius = 1 }";
    let mut w = showcase_caster(bolt_of("force", body).content(), "wizard");
    for (value, radius) in [(10, 1), (49, 1), (50, 2)] {
        knows(&mut w, "arcane_bolt", Trained::at(value));
        let def = w.content.spell(spell_id("arcane_bolt"));
        let reach = w.state.player().spell_reach(&w.content, def);
        assert_eq!(reach.radius, Some(radius), "value {value}");
    }
}

#[test]
fn the_tables_time_off_shortens_the_cast() {
    let cast = |value| {
        let mut w = wizard_at(value);
        let at = w.player_pos().step(Dir::E).step(Dir::E);
        w.apply(&Action::Cast("arcane_bolt".into(), Some(at)))
            .elapsed
    };
    let full = cast(10);
    assert!(!full.is_zero());
    assert_eq!(cast(50).as_seconds() * 2, full.as_seconds());
}

#[test]
fn the_dumps_and_the_read_list_say_the_value() {
    use crate::dump::{json, layer_rows, parse_layers};
    let spells = parse_layers("spells").expect("layer")[0];
    let w = knowing_frost(40, 30);
    let row = &layer_rows(&w, spells)[0];
    assert!(row.contains(", value 30, marks 0, "), "{row}");
    let shown = &json(&w, &[spells], false)["spells"][0];
    assert_eq!(
        (&shown["id"], &shown["value"]),
        (&"frost".into(), &30.into())
    );
    let frost = spell_id("frost");
    let studies = w.perception().studies();
    assert!(studies.iter().any(|s| s.spell == frost));
    assert!(studies.iter().all(|s| s.deepens == (s.spell == frost)));
}

/// At the most a value may be there is nothing left to read for.
#[test]
fn a_spell_known_fully_is_offered_no_study() {
    let w = knowing_frost(40, 255);
    let frost = spell_id("frost");
    assert_eq!(w.player_study_odds(frost), None);
    assert!(w.perception().studies().iter().all(|s| s.spell != frost));
}

#[test]
fn a_grimoires_description_says_what_it_would_teach_its_reader() {
    for (item, value, stands) in [
        (0, 30, "You do not know it: reading it is a study."),
        (2, 30, "You know it: reading it would deepen it."),
        (2, 255, "You know it fully: it has nothing more to teach."),
    ] {
        let w = knowing_frost(40, value);
        let lines = w
            .perception()
            .describe_item(&w.state.player().inventory[item]);
        let lines: Vec<String> = lines.iter().map(|l| l.english(w.content())).collect();
        assert!(lines.contains(&stands.to_string()), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("Teaches ")), "{lines:?}");
    }
}
