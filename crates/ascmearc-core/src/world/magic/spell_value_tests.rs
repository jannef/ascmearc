//! How well a spell is known (#3359, `spell_value.rs`): a value and marks, as a skill's. Day one
//! reads today's ranks (value 10·r gives rank r's table, miscast ease, study time, and
//! difficulty, for every spell); a known spell's grimoire read again is the learning check, longer
//! and harder by the value held (level from 90), and made gives the study rules' `marks` and one
//! free roll at once; a failure costs the time, and the grimoire by chance (a deepening made always
//! uses it up; #1742); the top value is refused; a class's spell is deepened like any other; an own
//! cast that goes off marks the spell, a scroll's or a wand's does not; a level's roll may be
//! spent on a spell (`advance:fireball`); what the value gives joins an own cast's hooks and no
//! scroll's or wand's, level from 100; the value is saved, hashed, shown by the dumps, the read
//! list, and the grimoire's description.

use super::caster_tests::{kobold_at, sp};
use super::learn_tests::{
    HALL, count, crumbling, given, identified, kitted, seeded, set_decipher, world_with,
};
use crate::character::CharacterSpec;
use crate::content::{Factor, SpellMods};
use crate::replay::Replay;
use crate::rng::Rng;
use crate::skills::Trained;
use crate::test_support::{last, run};
use crate::time::Duration;
use crate::world::*;

/// A hall with the learning pack, Decipher script at `decipher`, Frost known at `value`.
fn knowing_frost(decipher: u16, value: u8) -> World {
    let mut w = identified(world_with(HALL, 10));
    set_decipher(&mut w, decipher);
    w.player_mut()
        .spells
        .insert(sp("frost"), Trained::at(value));
    w
}

/// What rank `rank`'s table gave before values (#1264): the entries for ranks 2 to `rank`,
/// summed.
fn rank_table(ranks: &crate::content::Ranks, rank: u8) -> SpellMods {
    let mut sum = SpellMods::default();
    for (_, mods) in ranks.steps().iter().filter(|(r, _)| *r <= rank) {
        sum.add(mods);
    }
    sum
}

#[test]
fn value_ten_r_reads_todays_rank_r_for_every_spell() {
    let content = kitted("wizard").content().clone();
    let study = content.study_rules().expect("the study rules");
    let miscast = content.miscast_rules().expect("the miscast rules");
    for spell in content.spells() {
        for rank in 1..=10u8 {
            let value = rank * 10;
            // The table: rank r's entries summed.
            let at = spell.ranks.at_value(value);
            assert_eq!(
                at,
                rank_table(&spell.ranks, rank),
                "{} at {value}",
                spell.id
            );
            // The miscast's ease: `rank_ease` for each rank above the first.
            let eased = i32::from(spell.difficulty) - miscast.rank_ease * i32::from(rank - 1);
            assert_eq!(
                miscast.difficulty(spell.difficulty, 0, value),
                eased,
                "{} at {value}",
                spell.id
            );
        }
    }
    // The deepening from rank r to r + 1: r + 1 readings, `per_rank` for each rank held.
    for rank in 1..=9u8 {
        let then = (u32::from(rank) + 1, study.per_rank * i32::from(rank));
        assert_eq!(study.deepening(rank * 10), then, "deepening rank {rank}");
    }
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
                .insert(sp("frost"), Trained::at(value)),
            None => w.player_mut().spells.remove(&sp("frost")),
        };
        let me = w.state.player();
        study_odds(me, &w.content, sp("frost")).expect("odds")
    };
    let rules = w.content.study_rules().expect("the study rules");
    let (bonus, difficulty) = odds(None).check;
    assert!(!odds(None).deepens);
    for held in [10, 45, 90, 200] {
        let deeper = odds(Some(held));
        assert!(deeper.deepens);
        let harder = difficulty + rules.deepening(held).1;
        assert_eq!(deeper.check, (bonus, harder), "value {held} held");
    }
}

#[test]
fn at_the_top_value_there_is_nothing_to_read_for() {
    let w = knowing_frost(40, 255);
    let me = w.state.player();
    assert_eq!(study_odds(me, &w.content, sp("frost")), None);
    assert!(
        w.perception()
            .studies()
            .iter()
            .all(|s| s.spell != sp("frost"))
    );
}

/// A reader at Decipher script 200 (`study` +22: the check at value 10 cannot fail) who knows
/// Frost at value 10, with two grimoires of it; no race, so marks count whole.
fn deepening_frost() -> World {
    let mut w = identified(seeded(HALL, 10, Some(1)));
    set_decipher(&mut w, 200);
    w.player_mut().spells.insert(sp("frost"), Trained::at(10));
    w
}

#[test]
fn a_known_spells_grimoire_reads_longer_by_the_value_held() {
    // Frost's learning takes 22 minutes; at value 10 twice that.
    let mut w = deepening_frost();
    let out = run(&mut w, "read:c").remove(0);
    assert_eq!(out.elapsed, Duration::minutes(44));
    // At value 90, ten times the learning; past it, no longer.
    for value in [90, 180] {
        let mut w = knowing_frost(200, value);
        let out = run(&mut w, "read:c").remove(0);
        assert_eq!(out.elapsed, Duration::minutes(22 * 10), "value {value}");
    }
}

#[test]
fn a_deepening_pays_no_experience() {
    let mut w = deepening_frost();
    let xp = w.state.experience;
    run(&mut w, "read:c");
    assert_eq!(w.state.experience, xp);
}

/// [`deepening_frost`] before and after its reading, the check made (the first seed under which
/// the grimoire is used up: it deepens).
fn deepened_frost() -> (World, World) {
    let mut w = deepening_frost();
    crate::test_support::rig_trial(
        &mut w,
        |w| {
            run(w, "read:c");
        },
        |w, ()| last(w) == "The grimoire crumbles to dust.",
    );
    let before = w.clone();
    run(&mut w, "read:c");
    (before, w)
}

#[test]
fn a_deepening_made_gives_marks_then_one_free_roll() {
    let (before, w) = deepened_frost();
    let content = w.content.clone();
    let rules = content.study_rules().expect("the study rules");
    // The roll the level-up rolls make, on the levels stream, at the marks the read gave.
    let seed = before.state.seed;
    let mut levels = (before.state.levels_rng.clone()).unwrap_or_else(|| Rng::levels(seed));
    let ladder = content.ladder();
    let mut expected = Trained {
        value: 10,
        marks: rules.marks,
    };
    let rolled = ladder.die(ladder.step(rules.marks)).roll(&mut levels);
    let rolls = content.skill_rolls();
    expected.grow(rolled, &rolls.gain, rolls);
    let frost = w.state.player().spell_value(&content, sp("frost"));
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
    // One of the stack of two (#1742).
    let (_, w) = deepened_frost();
    assert_eq!(count(&w, "grimoire_of_frost"), 1, "one crumbled");
}

#[test]
fn a_failed_deepening_costs_the_time_and_the_grimoire_by_chance() {
    // No points on the check against Frost at value 90: its difficulty and 18 more, past the
    // dice. A failure that never crumbles its grimoire (#1742; one that always does below).
    let mut w = identified(crumbling(HALL, 10, None, Some(0)));
    let held = Trained {
        value: 90,
        marks: 33,
    };
    w.player_mut().spells.insert(sp("frost"), held);
    let (hp, mana) = (w.state.player().hp, w.state.player().mana);
    let before = w.state.player().clone();
    let out = run(&mut w, "read:c").remove(0);
    assert!(out.took_turn);
    assert_eq!(last(&w), "The words add nothing new.");
    let me = w.state.player();
    let frost = me.spell_value(&w.content, sp("frost"));
    assert_eq!(frost, Some(held), "no marks, no roll");
    assert_eq!((me.hp, me.mana), (hp, mana), "no mishap");
    assert_eq!(me.pos, before.pos, "no teleport");
    assert_eq!(count(&w, "grimoire_of_frost"), 2, "kept");
    // No mishap's words were said.
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        (w.content.mishaps().iter()).all(|m| !said.contains(&m.message)),
        "{said:?}"
    );
    // It may be read again at once: no limit but the time.
    assert!(run(&mut w, "read:c")[0].took_turn);
    // One that always does: one of the stack of two goes, then the other.
    let mut w = identified(crumbling(HALL, 10, None, Some(100)));
    w.player_mut().spells.insert(sp("frost"), held);
    run(&mut w, "read:c");
    assert_eq!(last(&w), "The grimoire crumbles to dust.");
    assert_eq!(count(&w, "grimoire_of_frost"), 1, "one crumbled");
    assert_eq!(
        w.state.player().spell_value(&w.content, sp("frost")),
        Some(held)
    );
    run(&mut w, "read:c");
    assert_eq!(count(&w, "grimoire_of_frost"), 0, "the other too");
}

#[test]
fn the_top_value_is_refused_with_no_time() {
    let mut w = knowing_frost(200, 255);
    let out = run(&mut w, "read:c").remove(0);
    assert!(!out.took_turn);
    assert_eq!(last(&w), "You know all there is of Frost.");
}

#[test]
fn a_class_spell_is_deepened_like_any_other_and_kept_in_the_map() {
    // The human wizard's Magic missile comes of her class: known at value 10 with nothing in the
    // map.
    let mut w = kitted("wizard");
    set_decipher(&mut w, 200);
    let ray = sp("magic_missile");
    assert!(w.state.player().knows_spell(&w.content, ray));
    assert!(!w.state.player().spells.contains_key(&ray));
    let at_ten = w.state.player().spell_value(&w.content, ray);
    assert_eq!(at_ten, Some(Trained::at(10)));
    let item = given(&mut w, "grimoire_of_magic_missile");
    let studies = w.perception().studies();
    let study = studies.iter().find(|s| s.item == item).expect("listed");
    assert!(study.deepens);
    for _ in 0..8 {
        run(&mut w, &format!("read:{item}"));
        if w.state.player().spells.contains_key(&ray) {
            break;
        }
    }
    let known = w
        .state
        .player()
        .spell_value(&w.content, ray)
        .expect("known");
    assert!(known.value > 10, "{known:?}");
    assert!(w.state.player().knows_spell(&w.content, ray));
    // A spell not known has no value.
    assert_eq!(
        w.state.player().spell_value(&w.content, sp("fireball")),
        None
    );
}

/// An elf wizard (her race counts marks whole) with mana to spend, Magic missile learned at
/// value 10.
fn elf_wizard() -> World {
    let spec: CharacterSpec = "elf,female,wizard".parse().expect("a character");
    let content = kitted("wizard").content().clone();
    let mut w = super::caster_tests::world_of(content, &spec);
    w.player_mut()
        .spells
        .insert(sp("magic_missile"), Trained::at(10));
    w
}

#[test]
fn an_own_cast_marks_the_spell_and_a_scroll_or_a_wand_does_not() {
    let mut w = elf_wizard();
    let ray = sp("magic_missile");
    let marks = w.content.spell_rules().expect("the rules").cast_marks;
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
        let item = given(&mut w, object);
        let use_it = if object.starts_with("wand") {
            run(&mut w, &format!("equip:missile_weapon:{item}"));
            format!("fire:{},{}", at.x, at.y)
        } else {
            format!("read:{item}:{},{}", at.x, at.y)
        };
        let out = run(&mut w, &use_it).remove(0);
        assert!(out.took_turn, "{object}: {:?}", last(&w));
        let known = w.state.player().spell_value(&w.content, ray);
        assert_eq!(known, Some(Trained::at(10)), "{object}");
    }
}

/// Grants the XP that takes the player to `level`.
fn reach(w: &mut World, level: u8) {
    let spec = w.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(w.content(), spec);
    let need = w.content().experience().threshold_for(level, factor);
    let more = need - w.player_xp();
    run(w, &format!("xp:{more}"));
    assert_eq!(w.player_level(), level, "reached level {level}");
}

#[test]
fn advance_spends_a_level_roll_on_a_spell() {
    let mut w = elf_wizard();
    let next = w.player_level() + 1;
    reach(&mut w, next);
    let rolls = w.due().expect("rolls due").rolls;
    let ray = sp("magic_missile");
    let held = Trained {
        value: 40,
        marks: 128,
    };
    w.player_mut().spells.insert(ray, held);
    // The level-up roll on it is the skills' own: the ladder's die at its marks, nothing more.
    let content = w.content.clone();
    let ladder = content.ladder();
    let roll = w.perception().spell_roll(ray).expect("a roll");
    assert_eq!(roll.dice(), ladder.die(ladder.step(held.marks)));
    let seed = w.state.seed;
    let mut levels = (w.state.levels_rng.clone()).unwrap_or_else(|| Rng::levels(seed));
    let mut expected = held;
    let rules = content.skill_rolls();
    expected.grow(roll.dice().roll(&mut levels), &rules.gain, rules);
    run(&mut w, "advance:magic_missile");
    assert_eq!(w.state.player().spell_value(&content, ray), Some(expected));
    assert_eq!(last(&w), "Your Magic missile improves.");
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls - 1, "one roll spent");
    // At the top it is refused, and nothing is spent.
    let top = Trained {
        value: 255,
        marks: 9,
    };
    w.player_mut().spells.insert(ray, top);
    run(&mut w, "advance:magic_missile");
    assert_eq!(last(&w), "You know all there is of Magic missile.");
    assert_eq!(w.state.player().spell_value(&content, ray), Some(top));
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls - 1);
    // A spell not known is refused too.
    run(&mut w, "advance:fireball");
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls - 1);
}

/// A level-7 wizard at Dexterity 14 (+2) with Ray of frost at `value`, and a kobold two cells
/// east.
fn wizard_at(value: u8) -> (World, ActorId) {
    let mut w = kitted("wizard");
    w.player_mut()
        .spells
        .insert(sp("ray_of_frost"), Trained::at(value));
    let kobold = kobold_at(&mut w, (2, 0), 1000);
    (w, kobold)
}

#[test]
fn what_the_value_gives_joins_an_own_cast_and_no_scrolls_or_wands() {
    let content = kitted("wizard").content().clone();
    let ray = content.spell(sp("ray_of_frost"));
    let (plain, _) = wizard_at(10);
    let (deep, _) = wizard_at(100);
    let (me, deeper) = (plain.state.player(), deep.state.player());
    // Value 10: the table gives nothing.
    assert_eq!(me.value_mods(&content, ray), Default::default());
    // Value 100: Ray of frost's table summed (its file): +2 to hit, criticals from 20, 1s rolled
    // again, d8s, a die more, two cells farther, a quarter off the mana.
    let mods = deeper.value_mods(&content, ray);
    assert_eq!((mods.to_hit, mods.threat, mods.reroll), (2, 2, 1));
    assert_eq!(
        (mods.sides, mods.dice, mods.cells, mods.cost),
        (2, 1, 2, -25)
    );
    // Level from 100: a value past it gives no more.
    let (past, _) = wizard_at(200);
    assert_eq!(past.state.player().value_mods(&content, ray), mods);
    // The roll: 2d6 at Intelligence 14 (below its 16 rung), grown to 3d8 by the value.
    let roll = |w: &World, by: CastBy| {
        (w.state.player().spell_roll(&content, ray, by))
            .expect("rolls")
            .to_string()
    };
    assert_eq!(roll(&plain, CastBy::Own), "2d6");
    assert_eq!(roll(&deep, CastBy::Own), "3d8");
    // A scroll or a wand casts at value 10: its roll is what it was (the wizard's own scroll
    // rungs, Scroll adept's, and all), whatever the value.
    for by in [CastBy::Scroll(0), CastBy::Wand(0)] {
        assert_eq!(roll(&deep, by), roll(&plain, by), "{by:?}");
    }
    // The reach: Willpower 14 reaches the ladder's 7; the value adds two.
    let range = |w: &World| w.state.player().spell_reach(&content, ray).range;
    assert_eq!(range(&plain), Some(7));
    assert_eq!(range(&deep), Some(9));
    // The aim and the threat.
    assert_eq!(
        deeper.spell_to_hit(&content, ray),
        me.spell_to_hit(&content, ray) + 2
    );
    assert_eq!(me.spell_threat(&content, ray), 22);
    assert_eq!(deeper.spell_threat(&content, ray), 20);
    // The mana: a quarter off the floor's 4, rounded down with the talents' percents.
    assert_eq!(me.spell_cost(&content, ray), 4);
    assert_eq!(deeper.spell_cost(&content, ray), 3);
    // The menu's words follow (`own_spell_roll`, the Magic page's row).
    let view = deep.perception();
    assert_eq!(view.own_spell(sp("ray_of_frost")), Some(Trained::at(100)));
    assert_eq!(
        (view.own_spell_roll(sp("ray_of_frost")))
            .map(|r| crate::test_support::english_of(deep.content(), &r.text)),
        Some("3d8 cold, numbs".to_string())
    );
}

#[test]
fn a_cast_at_value_100_strikes_with_the_tables_dice() {
    // Ray of frost at value 100 against a kobold: 3d8 cold, past 2d8's 16 (a die more) and at
    // most 24 on a hit that is no critical. The value's aim is `value_mods`'s, above.
    let (mut w, kobold) = wizard_at(100);
    let here = w.player_pos();
    let at = Pos::new(here.x + 2, here.y);
    let cast = move |w: &mut World| {
        let hp = w.state.actors[&kobold].hp;
        w.player_mut().mana = 40;
        let out = w.apply(&Action::Cast("ray_of_frost".into(), Some(at)));
        let plain = (out.events.iter()).any(|e| {
            matches!(e, crate::action::Event::Attacked { target, strike: Some(crate::combat::Strike::Hit { critical: false }), .. } if *target == kobold)
        });
        (plain, hp - w.state.actors[&kobold].hp)
    };
    crate::test_support::rig_trial(&mut w, cast, |_, (plain, lost)| plain && lost > 16);
    let (_, lost) = cast(&mut w);
    assert!((17..=24).contains(&lost), "{lost}");
}

#[test]
fn the_tables_time_off_shortens_the_cast() {
    // Magic missile at value 100 halves the casting time: 3 seconds of the turn's 6.
    let mut w = kitted("wizard");
    w.player_mut()
        .spells
        .insert(sp("magic_missile"), Trained::at(10));
    let kobold = kobold_at(&mut w, (2, 0), 1000);
    let here = w.player_pos();
    let cast = |w: &mut World| {
        w.player_mut().mana = 40;
        let out = w.apply(&Action::Cast(
            "magic_missile".into(),
            Some(Pos::new(here.x + 2, here.y)),
        ));
        out.elapsed
    };
    let full = cast(&mut w);
    assert_eq!(full, Duration::seconds(6));
    w.player_mut()
        .spells
        .insert(sp("magic_missile"), Trained::at(100));
    assert_eq!(cast(&mut w), Duration::seconds(3));
    assert!(w.state.actors[&kobold].hp < 1000);
}

#[test]
fn values_are_saved_hashed_and_replayed() {
    let mut w = knowing_frost(200, 30);
    let hash = w.state_hash();
    let trained = Trained {
        value: 40,
        marks: 7,
    };
    w.player_mut().spells.insert(sp("frost"), trained);
    assert_ne!(w.state_hash(), hash, "the value is in the hash");
    let json = serde_json::to_string(w.state.player()).expect("json");
    let saved = format!(
        "\"spells\":{{\"{}\":{{\"value\":40,\"marks\":7}}}}",
        sp("frost").0
    );
    assert!(json.contains(&saved), "{json}");
    let content = w.content.clone();
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    // A replay with a deepening in it plays back to the same state: a wizard (Ray of frost her
    // class's) with two of its grimoire in her pack, read one after the other.
    let mut files = crate::content::ContentFiles::builtin();
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{HALL}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n"
        ),
    );
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\ncarry = [\"grimoire_of_ray_of_frost*2\"]\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let wizard: CharacterSpec = "human,female,wizard".parse().expect("a character");
    let mut w = World::with_character(content.clone(), "hall", None, Some(&wizard)).expect("world");
    let mut replay = Replay::new(&w);
    for action in crate::action::parse_actions("read:a wait read:a").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let played = replay.run(content).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
}

#[test]
fn the_dumps_the_read_list_and_the_description_say_the_value() {
    use crate::dump::{json, layer_rows, parse_layers};
    let spells = parse_layers("spells").expect("layer")[0];
    let w = knowing_frost(40, 30);
    let rows = layer_rows(&w, spells);
    assert!(
        rows[0].starts_with("Frost (difficulty 14, value 30, marks 0, "),
        "{rows:?}"
    );
    let value = json(&w, &[spells], false);
    assert_eq!(value["spells"][0]["id"], "frost");
    assert_eq!(value["spells"][0]["value"], 30);
    assert_eq!(value["spells"][0]["marks"], 0);
    // The read list: the grimoire of frost deepens; the others teach.
    let view = w.perception();
    let studies = view.studies();
    let frost = studies
        .iter()
        .find(|s| s.spell == sp("frost"))
        .expect("listed");
    assert!(frost.deepens);
    assert!(
        studies
            .iter()
            .filter(|s| s.spell != sp("frost"))
            .all(|s| !s.deepens)
    );
    // The grimoire's description: what it teaches, and where the reader stands with it.
    let text = |w: &World, item: usize| -> Vec<String> {
        let stack = w.state.player().inventory[item].clone();
        (w.perception().describe_item(&stack).into_iter())
            .map(|l| l.english(w.content()))
            .collect()
    };
    let lines = text(&w, 2);
    assert!(
        lines.iter().any(|l| l.starts_with("Teaches Frost: ")),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"You know it: reading it would deepen it.".to_string()),
        "{lines:?}"
    );
    let lines = text(&w, 0);
    assert!(
        lines.contains(&"You do not know it: reading it is a study.".to_string()),
        "{lines:?}"
    );
    let w = knowing_frost(40, 255);
    let lines = text(&w, 2);
    assert!(
        lines.contains(&"You know it fully: it has nothing more to teach.".to_string()),
        "{lines:?}"
    );
}
