//! The fear of a spell, a rod, a drink, and a miscast by the fear rule (`fear.rs`): each source's
//! Willpower difficulty is its data's; a spell's fear passes the mindless by, but Rebuke's takes
//! them with no check; the loaders ask fear for its difficulty and refuse one on anything else. The
//! casts themselves: `spell_rule_tests.rs` (Fear, Rebuke), `rod_tests.rs`,
//! `flask_content_tests.rs`; the aura's ward message: `unique_tests.rs`.

use crate::content::{Draught, MishapEffect, Trait};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    Noticed, beside, draws, object, refused, rig_check, run, scene, severity,
};
use crate::world::classes::class_active_tests::world;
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
    w.edit_actor(id).expect("there").stats =
        Stats::new(PerStat::splat(score), PerStat::splat(score));
}

#[test]
fn a_spells_fear_passes_the_mindless_by_and_draws_nothing() {
    let mut w = world("berserker");
    let player = w.state.player;
    let bones = beside(&mut w, "skeleton", Dir::E, 50, Noticed::ByPlayer);
    let before = draws(&w);
    let f = spell_fear(&w, "fear");
    assert_eq!(
        w.frighten(Some(player), bones, f, &mut Vec::new()),
        Fright::NoHeed
    );
    assert_eq!(draws(&w), before, "no draw");
    assert!(severity(&w, bones, "frightened").is_none());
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
    assert!(severity(&w, bones, "frightened").is_some());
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
    assert!(!w.has_trait(spawn, Trait::Mindless));
    let f = spell_fear(&w, "rebuke");
    let modifier = w.state.actors[&spawn].check_modifier(w.content(), Stat::Willpower);
    let label = format!("fear/{}/{}", f.source, w.state.actors.key(spawn));
    rig_check(&mut w, &label, modifier, f.difficulty, made);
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
    for made in [true, false] {
        let mut w = world("berserker");
        let player = w.state.player;
        run(&mut w, "wish:vial_of_nightmares");
        let vial = w.content().object(object(&w, "vial_of_nightmares"));
        let Some(Draught::Harm { difficulty, .. }) = vial.drink.as_ref().map(|d| &d.does) else {
            panic!("a harm");
        };
        let difficulty = difficulty.expect("fear's");
        let modifier = w
            .state
            .player()
            .check_modifier(w.content(), Stat::Willpower);
        rig_check(&mut w, "fear/drink/player", modifier, difficulty, made);
        let last = w.state.player().inventory.len() - 1;
        run(
            &mut w,
            &format!("eat:{}", crate::action::position_text(last)),
        );
        assert_eq!(severity(&w, player, "frightened").is_none(), made);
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
        severity: degrees,
        difficulty,
    } = flinch.effect
    else {
        panic!("a status");
    };
    let mut w = world("berserker");
    let player = w.state.player;
    // Will 40 (+15) always reaches 14.
    will(&mut w, player, 40);
    let fear = w.fear_of("miscast", (status, degrees), difficulty, false);
    assert_eq!(
        w.lay_status(None, player, (status, degrees), fear, &mut Vec::new()),
        Some(Fright::Stands)
    );
    assert!(severity(&w, player, "frightened").is_none());
    // A skeleton that miscasts pays its own flinch no heed.
    let bones = beside(&mut w, "skeleton", Dir::E, 50, Noticed::ByPlayer);
    assert_eq!(
        w.lay_status(None, bones, (status, degrees), fear, &mut Vec::new()),
        Some(Fright::NoHeed)
    );
}

#[test]
fn the_loaders_ask_fear_for_its_difficulty_and_refuse_one_elsewhere() {
    for (path, difficulty) in [
        ("data/spells/fear.toml", ", difficulty = 17"),
        ("data/rod_effects/terror.toml", "\ndifficulty = 17"),
        ("data/objects/vial_of_nightmares.toml", "\ndifficulty = 17"),
        ("data/miscasts/flinch.toml", ", difficulty = 14"),
    ] {
        refused(&[
            (path, difficulty, "", "is fear"),
            (path, "\"frightened\"", "\"drowsy\"", "only fear"),
        ]);
    }
    let said = (scene("").rewrite("spells", |text| match text.contains("id = \"fear\"") {
        true => text
            .replace(", difficulty = 17", ", takes_mindless = true")
            .replace("\"frightened\"", "\"drowsy\""),
        false => text.into(),
    }))
    .refusal();
    assert!(
        said.contains("only fear"),
        "takes_mindless with no fear: {said}"
    );
}
