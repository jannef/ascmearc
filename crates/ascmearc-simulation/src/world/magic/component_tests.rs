//! Spell components (the spell components design §3, §4): a status that `denies` a component
//! refuses every spell needing it, the player's (no time, no mana, said per spell) and a
//! creature's (its AI never picks one); a spell needing only what is left still goes.

use crate::ability::{Ability, Unavailable};
use crate::content::StatusId;
use crate::test_support::{
    act, last, learn, no_miscasts, refuses, run, scene, showcase_caster, spell_id,
};
use crate::world::*;

/// A human wizard who knows `spells`, with plenty of mana, suffering `status` (none when empty).
fn caster(spells: &[&str], status: &str) -> World {
    let mut w = showcase_caster(no_miscasts(), "wizard");
    for spell in spells {
        learn(&mut w, spell);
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
        .find(|a| a.ability == Ability::Spell(spell_id(spell)))
        .expect("listed")
        .unavailable
}

/// Casts `action`; whether it took time, and whether mana was spent.
fn cast(w: &mut World, action: &str) -> (bool, bool) {
    let mana = w.state.player().mana;
    let out = act(w, action);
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
    let line = "You cannot cast Spark while silenced.";
    refuses(&mut w, "use:spark", line);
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
    let line = "You cannot cast Blink while webbed.";
    refuses(&mut w, "use:blink", line);
    assert_eq!(greyed(&w, "blessing"), None, "words only");
    assert_eq!(cast(&mut w, "use:blessing"), (true, true));
}

#[test]
fn engulfed_takes_the_voice() {
    let w = caster(&["blink", "spark"], "engulfed");
    let engulfed = id(&w, "engulfed");
    assert_eq!(greyed(&w, "spark"), Some(Unavailable::While(engulfed)));
    assert_eq!(greyed(&w, "blink"), None, "a sign still goes");
}

/// It blocks `cast`, as Raging does: even a sign. Its hold makes the try a struggle
/// (`world/health/hold.rs`), so time passes, but no spell goes and no mana is spent.
#[test]
fn swallowed_takes_every_spell() {
    let mut w = caster(&["blink", "spark"], "swallowed");
    let swallowed = Some(Unavailable::While(id(&w, "swallowed")));
    assert_eq!([greyed(&w, "blink"), greyed(&w, "spark")], [swallowed; 2]);
    let here = w.player_pos();
    let (_, spent) = cast(&mut w, "use:blink");
    assert!(!spent, "no mana");
    assert_eq!(w.player_pos(), here, "no blink");
}

#[test]
fn a_spells_components_are_checked_as_it_loads() {
    let spark = include_str!("../../../../../assets/data/spells/spark.toml");
    let line = "components = [\"verbal\", \"somatic\"]\n";
    assert!(spark.contains(line));
    for (with, error) in [
        ("", "components"),
        ("components = []\n", "at least one"),
        ("components = [\"verbal\", \"verbal\"]\n", "twice"),
        ("components = [\"material\"]\n", "material"),
    ] {
        let body = spark.replacen(line, with, 1);
        let err = scene("").file("data/spells/spark.toml", &body).refusal();
        assert!(err.contains(error), "{err}");
    }
}

#[test]
fn a_status_denies_components_once_each() {
    let webbed = include_str!("../../../../../assets/data/status/480-webbed.toml");
    let twice = webbed.replacen("[\"somatic\"]", "[\"somatic\", \"somatic\"]", 1);
    let err = scene("")
        .file("data/status/480-webbed.toml", &twice)
        .refusal();
    assert!(err.contains("denies"), "{err}");
}
