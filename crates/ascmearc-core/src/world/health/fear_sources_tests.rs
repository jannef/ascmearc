//! The fear of a spell, a rod, a drink, and a miscast by the fear rule (#2633,
//! `fear.rs`): each source's Willpower difficulty is its data's; a spell's fear passes the
//! mindless by, but Rebuke's takes them with no check; the loaders ask fear for its difficulty
//! and refuse one on anything else. The casts themselves: `spell_rule_tests.rs` (Fear, Rebuke),
//! `rod_tests.rs`, `flask_content_tests.rs`; the aura's ward
//! message: `unique_tests.rs`.

use crate::content::{ContentFiles, Draught, MishapEffect, RodDoes};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, draws, run};
use crate::world::classes::class_active_tests::{beside, suffers, world};
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::health::fear::{Fear, Fright};
use crate::world::*;

fn frightened(w: &World) -> StatusId {
    w.content().status_id("frightened").expect("frightened")
}

/// Spell `id`'s fear at 2 degrees, as every cast of it lays it.
fn spell_fear(w: &World, id: &str) -> Fear {
    let def = w.content().spell(w.content().spell_id(id).expect(id));
    w.spell_fear(def, (frightened(w), 2)).expect("fear")
}

fn will(w: &mut World, id: ActorId, score: u8) {
    w.state.actors.get_mut(&id).expect("there").stats =
        Stats::new(PerStat::splat(score), PerStat::splat(score));
}

#[test]
fn each_source_takes_its_difficulty_from_its_data() {
    let c = &*BUILTIN;
    let fear = &c.spell(c.spell_id("fear").expect("fear")).effect;
    assert_eq!((fear.difficulty, fear.takes_mindless), (Some(17), false));
    let rebuke = &c.spell(c.spell_id("rebuke").expect("rebuke")).effect;
    assert_eq!((rebuke.difficulty, rebuke.takes_mindless), (Some(18), true));
    let terror = c.rod_effect(c.rod_effect_index("terror").expect("terror"));
    assert!(matches!(
        terror.does,
        RodDoes::Status {
            difficulty: Some(17),
            ..
        }
    ));
    let vial = c.object(c.object_id("vial_of_nightmares").expect("vial"));
    let drink = vial.drink.as_ref().expect("drunk");
    assert!(matches!(
        drink.does,
        Draught::Harm {
            difficulty: Some(17),
            ..
        }
    ));
    let flinch = (c.miscasts().iter())
        .find(|m| m.id == "flinch")
        .expect("flinch");
    assert!(matches!(
        flinch.effect,
        MishapEffect::Status {
            difficulty: Some(14),
            ..
        }
    ));
}

#[test]
fn a_spells_fear_passes_the_mindless_by_and_draws_nothing() {
    let mut w = world("berserker");
    let player = w.state.player;
    let bones = beside(&mut w, "skeleton", 50);
    let before = draws(&w);
    let f = spell_fear(&w, "fear");
    assert_eq!(
        w.frighten(Some(player), bones, f, &mut Vec::new()),
        Fright::NoHeed
    );
    assert_eq!(draws(&w), before, "no draw");
    assert!(!suffers(&w, bones, "frightened"));
}

#[test]
fn rebuke_takes_the_mindless_dead_with_no_check() {
    let mut w = world("berserker");
    let player = w.state.player;
    let at = w.player_pos().step(Dir::E);
    // An iron will is no help to the mindless.
    let bones = foe_at(&mut w, "skeleton", at, 40);
    let f = spell_fear(&w, "rebuke");
    let before = draws(&w);
    assert_eq!(
        w.frighten(Some(player), bones, f, &mut Vec::new()),
        Fright::Quails
    );
    assert!(suffers(&w, bones, "frightened"));
    assert_eq!(draws(&w), before, "no draw");
}

/// A vampire spawn (one of the dead that think) beside the player with Willpower 10, Rebuke's
/// Willpower check against its difficulty (`fear/<source>/<spawn>`) rigged to be `made` at its
/// edge or failed by one: how it took the fright.
fn rebuked_thinking_dead(made: bool) -> Fright {
    let mut w = world("berserker");
    let player = w.state.player;
    let at = w.player_pos().step(Dir::E);
    let spawn = foe_at(&mut w, "vampire_spawn", at, 10);
    assert!(w.has_mind(spawn));
    let f = spell_fear(&w, "rebuke");
    let modifier = w.state.actors[&spawn].check_modifier(w.content(), Stat::Willpower);
    let label = format!("fear/{}/{}", f.source, w.state.actors.key(spawn));
    crate::test_support::rig_check(&mut w, &label, modifier, f.difficulty, made);
    w.frighten(Some(player), spawn, f, &mut Vec::new())
}

#[test]
fn rebuke_takes_a_thinking_undead_whose_will_fails() {
    assert_eq!(rebuked_thinking_dead(false), Fright::Quails);
}

#[test]
fn a_thinking_undead_whose_will_holds_stands_against_rebuke() {
    assert_eq!(rebuked_thinking_dead(true), Fright::Stands);
}

#[test]
fn another_spells_fear_passes_the_mindless_dead_by() {
    let mut w = world("berserker");
    let player = w.state.player;
    let at = w.player_pos().step(Dir::E);
    let bones = foe_at(&mut w, "skeleton", at, 40);
    let f = spell_fear(&w, "fear");
    assert_eq!(
        w.frighten(Some(player), bones, f, &mut Vec::new()),
        Fright::NoHeed
    );
}

#[test]
fn a_vial_of_nightmares_drunk_is_resisted_by_willpower() {
    // Will 40 (+15) always reaches 17; Will 1 (-5) only on a natural 22 or better (1 in 24), so
    // of three vials at least one frightens it, whatever the seed's dice (1 in 13,824 not).
    for (score, afraid) in [(40, false), (1, true)] {
        let mut w = world("berserker");
        let player = w.state.player;
        run(&mut w, "wish:vial_of_nightmares:3");
        will(&mut w, player, score);
        let mut took = false;
        for _ in 0..3 {
            let item = (w.state.player().inventory.iter())
                .position(|s| w.content().object(s.object).id == "vial_of_nightmares")
                .expect("carried");
            let letter = crate::action::letter(item).expect("a letter");
            run(&mut w, &format!("eat:{letter}"));
            took |= suffers(&w, player, "frightened");
        }
        assert_eq!(took, afraid, "Willpower {score}");
    }
}

#[test]
fn a_flinch_is_resisted_by_willpower_and_the_mindless_never_flinch() {
    let w = world("berserker");
    let flinch = (w.content().miscasts().iter())
        .find(|m| m.id == "flinch")
        .cloned()
        .expect("flinch");
    let MishapEffect::Status {
        status,
        severity,
        difficulty,
    } = flinch.effect
    else {
        panic!("a status");
    };
    let mut w = world("berserker");
    let player = w.state.player;
    // Will 40 (+15) always reaches 14.
    will(&mut w, player, 40);
    let fear = w.fear_of("miscast", (status, severity), difficulty, false);
    assert_eq!(
        w.lay_status(None, player, (status, severity), fear, &mut Vec::new()),
        Some(Fright::Stands)
    );
    assert!(!suffers(&w, player, "frightened"));
    // A skeleton that miscasts pays its own flinch no heed.
    let bones = beside(&mut w, "skeleton", 50);
    assert_eq!(
        w.lay_status(None, bones, (status, severity), fear, &mut Vec::new()),
        Some(Fright::NoHeed)
    );
}

/// The built-in content with data file `path` (under `data/`) passed through `edit`.
fn load_with(path: &str, edit: impl Fn(&str) -> String) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    let text = std::fs::read_to_string(format!(
        "{}/../../assets/data/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the file");
    let edited = edit(&text);
    assert_ne!(edited, text, "the edit took");
    files.insert(&format!("data/{path}"), &edited);
    Content::load(&files).map_err(|e| e.to_string())
}

#[test]
fn the_loaders_ask_fear_for_its_difficulty_and_refuse_one_elsewhere() {
    for (path, from) in [
        ("spells/fear.toml", ", difficulty = 17"),
        ("rod_effects/terror.toml", "\ndifficulty = 17"),
        ("objects/vial_of_nightmares.toml", "\ndifficulty = 17"),
        ("miscasts/flinch.toml", ", difficulty = 14"),
    ] {
        let err = load_with(path, |t| t.replace(from, "")).expect_err(path);
        assert!(err.contains("is fear"), "{path}: {err}");
        let err = load_with(path, |t| t.replace("\"frightened\"", "\"drowsy\"")).expect_err(path);
        assert!(err.contains("only fear"), "{path}: {err}");
    }
    let err = load_with("spells/fear.toml", |t| {
        t.replace("difficulty = 17", "difficulty = 17, takes_mindless = true")
            .replace("\"frightened\"", "\"drowsy\"")
            .replace(", difficulty = 17", "")
    })
    .expect_err("takes_mindless with no fear");
    assert!(err.contains("only fear"), "{err}");
}
