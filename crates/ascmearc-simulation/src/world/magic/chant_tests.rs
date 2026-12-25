//! A cast paid in mana costs and sounds the same whoever makes it (`World::cast_at`): the
//! spell's `casts`, and a chant where its caster stands for a spell of words, none for one of
//! gestures alone, spread once the spell has gone off or fizzled.

use super::fizzle_tests::fizzle_content;
use crate::action::ReadTarget;
use crate::content::ActionKind;
use crate::noise::SoundKind;
use crate::test_support::{
    Scene, first_of, kobold_at, lull, noticed, scene, showcase_caster, spell_id, times_said, train,
};
use crate::world::*;

/// The player, a shaman, and two kobolds, `a` within a spell's reach of both casters.
const HALL: &str = "\
###########
#.........#
#.@.a.s...#
#....b....#
###########
";

fn hall() -> Scene {
    scene(HALL)
        .level("ambient = [200, 200, 200, 0]")
        .legend('s', "creature = \"kobold+shaman\"")
        .legend('a', "creature = \"kobold\"")
        .legend('b', "creature = \"kobold\"")
        .character("human,wizard")
        .without_miscasts()
        .without_hearing_checks()
}

/// The hall, everyone knowing of the others, with mana for any spell.
fn world() -> World {
    let mut w = hall().world();
    noticed(&mut w);
    for id in [w.state.player, first_of(&w, "kobold+shaman")] {
        w.state.actors.get_mut(&id).expect("a caster").mana = 500;
    }
    w
}

/// The player and the shaman of `w`.
fn casters(w: &World) -> [ActorId; 2] {
    [w.state.player, first_of(w, "kobold+shaman")]
}

/// Who stands at `(x, y)`.
fn at(w: &World, x: i32, y: i32) -> ActorId {
    let there = w.state.actor_at(&w.state.current_level, Pos::new(x, y));
    there.expect("someone").id
}

/// `by` casts `spell` at `on`; what it cost.
fn cast(w: &mut World, by: ActorId, spell: &str, on: Pos) -> i64 {
    let spell = spell_id(spell);
    w.cast_at(by, (spell, ReadTarget::Cell(on)), &mut Vec::new())
}

/// The cells `id` places a chant on.
fn chants(w: &World, id: ActorId) -> Vec<Pos> {
    (w.state.actors[&id].heard.iter())
        .filter(|h| h.kind == SoundKind::Chanting)
        .map(|h| h.at)
        .collect()
}

#[test]
fn whoever_casts_a_spell_of_two_casts_pays_for_both() {
    let mut w = world();
    for id in casters(&w) {
        let here = w.state.actors[&id].pos;
        let one = w.price_of(id, ActionKind::Cast);
        let both = i64::from(w.content.spell(spell_id("cure_wounds")).casts) * one;
        assert!(both > one);
        assert_eq!(cast(&mut w, id, "cure_wounds", here), both);
    }
}

#[test]
fn words_are_heard_once_where_they_are_spoken_and_gestures_never() {
    for (spell, spoken) in [("spark", true), ("evil_eye", false)] {
        for i in 0..2 {
            let mut w = world();
            let (by, listener) = (casters(&w)[i], at(&w, 5, 3));
            let here = w.state.actors[&by].pos;
            cast(&mut w, by, spell, Pos::new(4, 2));
            let heard = if spoken { vec![here] } else { Vec::new() };
            assert_eq!(chants(&w, listener), heard, "{spell} by caster {i}");
        }
    }
}

#[test]
fn a_fizzled_chant_is_heard() {
    let mut w = showcase_caster(fizzle_content(), "wizard");
    let listener = kobold_at(&mut w, (2, 0), 10_000);
    // Sharp of ear: it hears the words on any roll.
    train(&mut w, listener, "listen", Some(200));
    let on = w.state.actors[&listener].pos;
    let (player, here) = (w.state.player, w.player_pos());
    cast(&mut w, player, "spark", on);
    assert_eq!(w.state.actors[&listener].hp, 10_000, "it fizzled");
    assert_eq!(chants(&w, listener), [here]);
}

/// The spark kills the sleeper it is cast at: had the chant come first, it would have woken. The
/// one lying beside it wakes.
#[test]
fn the_spell_lands_before_its_words_wake_anyone() {
    for i in 0..2 {
        let mut w = world();
        let (struck, other) = (at(&w, 4, 2), at(&w, 5, 3));
        for id in [struck, other] {
            lull(&mut w, id);
        }
        w.state.actors.get_mut(&struck).expect("the kobold").hp = 1;
        let by = casters(&w)[i];
        cast(&mut w, by, "spark", Pos::new(4, 2));
        let dead = (w.state.actors.get(&struck)).is_none_or(|a| a.hp <= 0);
        assert!(dead, "caster {i}");
        assert!(!w.asleep(other), "caster {i}");
        assert_eq!(times_said(&w, "The kobold wakes up."), 1, "caster {i}");
    }
}

#[test]
fn whom_a_spell_lulls_its_own_words_do_not_wake() {
    for i in 0..2 {
        let mut w = world();
        let struck = at(&w, 4, 2);
        // Sharp of ear: it hears the words on any roll.
        train(&mut w, struck, "listen", Some(200));
        let by = casters(&w)[i];
        cast(&mut w, by, "slumber", Pos::new(4, 2));
        assert!(w.asleep(struck), "caster {i}");
    }
}
