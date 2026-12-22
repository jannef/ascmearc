//! The races' magic (races.toml `talents`, granted racial talents): gnomes know Glamour, drow
//! Fume, and duergar fade from sight as the duergar monsters do (`use:fade`, the same rule and
//! cooldown); Gnomish illusionist cheapens the illusion school, which Glamour moved into.

use crate::ability::{Ability, Unavailable};
use crate::character::CharacterSpec;
use crate::content::{Content, School, Trait};
use crate::test_support::{CONTENT, no_miscasts, run, said, scene, showcase_caster, spell_id};
use crate::world::*;
use std::sync::{Arc, LazyLock};

static QUIET: LazyLock<Arc<Content>> = LazyLock::new(no_miscasts);

/// A kitted run of the showcase as `character`, its creation picks at random.
fn kitted(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::start_run(
        CONTENT.clone(),
        "showcase",
        Some(3),
        Some(&spec),
        None,
        true,
    )
    .expect("starts")
}

fn knows(w: &World, spell: &str) -> bool {
    w.state.player().knows_spell(w.content(), spell_id(spell))
}

/// The abilities the player has now, as the menu lists them.
fn abilities(w: &World) -> Vec<(Ability, Option<Unavailable>)> {
    (w.perception().abilities().into_iter())
        .map(|a| (a.ability, a.unavailable))
        .collect()
}

#[test]
fn a_new_gnome_knows_glamour_and_a_new_drow_fume_whatever_their_class() {
    for class in ["warrior", "wizard"] {
        let gnome = kitted(&format!("gnome,{class}"));
        assert!(knows(&gnome, "glamour"), "a gnome {class}");
        assert!(!knows(&gnome, "fume"));
        let drow = kitted(&format!("drow,{class}"));
        assert!(knows(&drow, "fume"), "a drow {class}");
        assert!(!knows(&drow, "glamour"));
        let listed = |w: &World, s: &str| {
            abilities(w)
                .iter()
                .any(|(a, _)| *a == Ability::Spell(spell_id(s)))
        };
        assert!(listed(&gnome, "glamour") && listed(&drow, "fume"));
    }
    // Others know neither.
    let human = kitted("human,warrior");
    assert!(!knows(&human, "glamour") && !knows(&human, "fume"));
}

#[test]
fn a_racial_spell_is_cast_and_paid_as_any_and_known_at_value_ten() {
    let mut w = kitted("gnome,wizard");
    let me = w.state.player();
    let known = me.spell_value(w.content(), spell_id("glamour"));
    assert_eq!(known, Some(crate::skills::Trained::at(10)));
    // Fume is the drow's at its full price: no discount.
    let drow = kitted("drow,wizard");
    let fume = drow.content().spell(spell_id("fume"));
    let cost = drow.state.player().spell_cost(drow.content(), fume);
    assert_eq!(cost, drow.content().spell_rules().mana(fume, 0));
    w.player_mut().mana = 100;
    run(&mut w, "use:glamour");
    let glamoured = w.content().status_id("glamoured").expect("status");
    assert!(w.state.player().effects.has(glamoured));
}

/// An empty lit room, the player in it, holding the duergar's Invisibility.
fn room() -> World {
    let mut w = scene("########\n#@.....#\n########").seed(7).world();
    w.player_takes("duergar_invisibility", None);
    w
}

fn has(w: &World, status: &str) -> bool {
    let id = w.content().status_id(status).expect("the status");
    w.state.player().effects.has(id)
}

#[test]
fn a_duergar_fades_for_no_time_and_not_again_until_the_monsters_cooldown_is_off() {
    let mut w = room();
    let before = w.state.time;
    run(&mut w, "use:fade");
    assert_eq!(w.state.time, before, "no time");
    assert!(has(&w, "invisible") && has(&w, "invisibility"));
    assert!(w.state.player().is(Trait::Invisible));
    assert!(said(&w).iter().any(|l| l == "You fade from sight."));
    // The duergar monsters' own fading: the same statuses, the same degrees of the cooldown.
    let warrior = w.content().creature_id("duergar_warrior").expect("type");
    let Some(theirs) = w.content().creature(warrior).fades else {
        panic!("the duergar warrior fades");
    };
    let mine = (w.state.player().talent_mods(w.content()).stealth.fade).expect("the talent");
    assert_eq!(mine, theirs);
    // Refused again at once, taking no time, and greyed out in the menu.
    run(&mut w, "use:fade");
    assert_eq!(w.state.time, before);
    let row = abilities(&w).into_iter().find(|(a, _)| *a == Ability::Fade);
    assert!(
        matches!(row, Some((_, Some(Unavailable::While(_))))),
        "{row:?}"
    );
    // Two minutes on it wears off; the cooldown holds to five from the fading.
    let mut gone = None;
    let mut ready = None;
    for _ in 0..80 {
        run(&mut w, "wait");
        if gone.is_none() && !has(&w, "invisible") {
            gone = Some(w.state.time.since(before).as_seconds());
        }
        if !has(&w, "invisibility") {
            ready = Some(w.state.time.since(before).as_seconds());
            break;
        }
        run(&mut w, "use:fade");
        assert!(
            !has(&w, "invisible") || gone.is_none(),
            "never again while spent"
        );
    }
    let gone = gone.expect("it wears off");
    assert!((114..=132).contains(&gone), "two minutes: {gone}");
    let ready = ready.expect("the cooldown ends");
    assert!((294..=312).contains(&ready), "five minutes: {ready}");
    assert!(
        said(&w)
            .iter()
            .any(|l| l == "You can fade from sight again.")
    );
    run(&mut w, "use:fade");
    assert!(has(&w, "invisible"), "and then again");
}

#[test]
fn a_duergar_who_cannot_cast_cannot_fade() {
    // A status that blocks casting (Swallowed); Silenced no longer does (the spell components
    // design §4: it denies spoken spells only, and fading is no spell).
    let mut w = room();
    let swallowed = w.content().status_id("swallowed").expect("status");
    let player = w.state.player;
    w.afflict(player, swallowed, 1, None, &mut Vec::new());
    run(&mut w, "use:fade");
    assert!(!has(&w, "invisible"));
    let row = abilities(&w).into_iter().find(|(a, _)| *a == Ability::Fade);
    assert_eq!(
        row,
        Some((Ability::Fade, Some(Unavailable::While(swallowed))))
    );
}

#[test]
fn glamour_is_an_illusion_and_gnomish_illusionist_takes_a_quarter_off_it() {
    assert_eq!(QUIET.spell(spell_id("glamour")).school, School::Illusion);
    let mut w = showcase_caster(QUIET.clone(), "wizard");
    let cost = |w: &World, spell: &str| {
        let def = w.content().spell(spell_id(spell));
        w.state.player().spell_cost(w.content(), def)
    };
    let (glamour, frost) = (cost(&w, "glamour"), cost(&w, "frost"));
    assert_eq!(glamour, 8, "a level-8 spell");
    w.player_takes("gnomish_illusionist", None);
    assert_eq!(cost(&w, "glamour"), 6, "a quarter off 8");
    assert_eq!(cost(&w, "frost"), frost, "other schools are untouched");
}

#[test]
fn school_focus_follows_glamour_into_illusion() {
    let cost = |w: &World| {
        let def = w.content().spell(spell_id("glamour"));
        w.state.player().spell_cost(w.content(), def)
    };
    let mut w = showcase_caster(QUIET.clone(), "wizard");
    w.player_takes("school_focus", Some("abjuration"));
    assert_eq!(cost(&w), 8, "no longer abjuration");
    w.player_takes("school_focus", Some("illusion"));
    assert!(cost(&w) < 8);
    // Illusion is a school a choice may name, and its glow has a colour.
    let options = crate::content::Choice::School.options(&QUIET);
    assert!(options.iter().any(|o| o == "illusion"), "{options:?}");
    let glamoured = QUIET.status_id("glamoured").expect("status");
    let row = QUIET.spell_glow().of(glamoured).expect("glows");
    assert_eq!(row.school, School::Illusion);
}
