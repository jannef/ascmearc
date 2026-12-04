//! Spell components (the spell components design §3, §4): a status that `denies` a component
//! refuses every spell needing it, the player's (no time, no mana, said per spell) and a
//! creature's (its AI never picks one); a spell needing only what is left still goes.

use super::caster_tests::{quiet, sp, world_with};
use crate::ability::{Ability, Unavailable};
use crate::content::StatusId;
use crate::test_support::{last, run};
use crate::world::*;

/// A human wizard who knows `spells`, with plenty of mana, suffering `status` (none when empty).
fn caster(spells: &[&str], status: &str) -> World {
    let mut w = world_with(Arc::new(quiet()), "wizard");
    for spell in spells {
        w.player_mut().spells.insert(sp(spell), 1);
    }
    if !status.is_empty() {
        run(&mut w, &format!("afflict:{status}"));
        assert!(w.state.player().effects.has(id(&w, status)), "{status}");
    }
    w
}

fn id(w: &World, status: &str) -> StatusId {
    w.content.status_id(status).expect("a status")
}

/// Why the abilities menu greys out `spell`, if it does.
fn greyed(w: &World, spell: &str) -> Option<Unavailable> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(sp(spell)))
        .expect("listed")
        .unavailable
}

/// Casts `action`; whether it took time, and whether mana was spent.
fn cast(w: &mut World, action: &str) -> (bool, bool) {
    let mana = w.state.player().mana;
    let out = run(w, action).remove(0);
    (out.took_turn, w.state.player().mana < mana)
}

#[test]
fn a_silenced_player_casts_blink() {
    let mut w = caster(&["blink"], "silenced");
    let from = w.player_pos();
    assert_eq!(greyed(&w, "blink"), None, "a sign, no words");
    assert_eq!(cast(&mut w, "use:blink"), (true, true));
    assert_ne!(w.player_pos(), from, "blinked away");
    assert_eq!(last(&w), "You blink.");
}

#[test]
fn a_silenced_player_is_refused_spark() {
    let mut w = caster(&["spark"], "silenced");
    let silenced = id(&w, "silenced");
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::While(silenced)));
    let (turn, time) = (w.state.turn, w.state.time);
    assert_eq!(cast(&mut w, "use:spark"), (false, false));
    assert_eq!((w.state.turn, w.state.time), (turn, time), "no time");
    assert_eq!(last(&w), "You cannot cast Spark while silenced.");
}

#[test]
fn webbed_refuses_gestures_and_leaves_words() {
    let mut w = caster(&["blink", "spark", "blessing"], "webbed");
    let webbed = id(&w, "webbed");
    for spell in ["blink", "spark"] {
        assert_eq!(
            greyed(&w, spell),
            Some(Unavailable::While(webbed)),
            "{spell}"
        );
    }
    assert_eq!(cast(&mut w, "use:blink"), (false, false));
    assert_eq!(last(&w), "You cannot cast Blink while webbed.");
    assert_eq!(greyed(&w, "blessing"), None, "words only");
    assert_eq!(cast(&mut w, "use:blessing"), (true, true));
}

#[test]
fn engulfed_takes_the_voice_and_swallowed_every_spell() {
    let w = caster(&["blink", "spark"], "engulfed");
    let engulfed = id(&w, "engulfed");
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::While(engulfed)));
    assert_eq!(greyed(&w, "blink"), None, "a sign still goes");
    let w = caster(&["blink", "spark"], "swallowed");
    let swallowed = id(&w, "swallowed");
    for spell in ["blink", "spark"] {
        assert_eq!(
            greyed(&w, spell),
            Some(Unavailable::While(swallowed)),
            "{spell}"
        );
    }
}

#[test]
fn a_status_that_blocks_casting_still_refuses_every_spell() {
    // Swallowed blocks `cast`, as Raging does: even a sign. Its hold makes the try a struggle
    // (`world/health/hold.rs`), so time passes, but no spell goes and no mana is spent.
    let mut w = caster(&["blink"], "swallowed");
    let swallowed = id(&w, "swallowed");
    assert_eq!(greyed(&w, "blink"), Some(Unavailable::While(swallowed)));
    let here = w.player_pos();
    let (_, spent) = cast(&mut w, "use:blink");
    assert!(!spent, "no mana");
    assert_eq!(w.player_pos(), here, "no blink");
}

/// The spell components design §3.1: words only, signs only, and everything else both.
#[test]
fn every_spell_has_the_components_the_design_lists() {
    use crate::content::Component::{Somatic, Verbal};
    let words = ["benison", "blessing", "brand", "fear", "unbinding"];
    let signs = ["blink", "evil_eye", "mesmerise", "silence", "thunderclap"];
    let content = quiet();
    assert_eq!(content.spells().len(), 72);
    for def in content.spells() {
        let wanted = match def.id.as_str() {
            id if words.contains(&id) => vec![Verbal],
            id if signs.contains(&id) => vec![Somatic],
            _ => vec![Verbal, Somatic],
        };
        assert_eq!(def.components, wanted, "{}", def.id);
    }
}

#[test]
fn a_spell_without_components_does_not_load() {
    let mut files = crate::content::ContentFiles::builtin();
    let spark = include_str!("../../../../../assets/data/spells/spark.toml");
    for (body, error) in [
        (
            spark.replacen("components = [\"verbal\", \"somatic\"]\n", "", 1),
            "components",
        ),
        (
            spark.replacen("[\"verbal\", \"somatic\"]", "[]", 1),
            "at least one",
        ),
        (
            spark.replacen("[\"verbal\", \"somatic\"]", "[\"verbal\", \"verbal\"]", 1),
            "twice",
        ),
        (
            spark.replacen("[\"verbal\", \"somatic\"]", "[\"material\"]", 1),
            "material",
        ),
    ] {
        files.insert("data/spells/spark.toml", &body);
        let err = Content::load(&files).expect_err("refused").to_string();
        assert!(err.contains(error), "{err}");
    }
}

#[test]
fn a_status_denies_components_once_each() {
    let mut files = crate::content::ContentFiles::builtin();
    let webbed = include_str!("../../../../../assets/data/status/480-webbed.toml");
    let twice = webbed.replacen("[\"somatic\"]", "[\"somatic\", \"somatic\"]", 1);
    files.insert("data/status/480-webbed.toml", &twice);
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(err.contains("denies"), "{err}");
}
