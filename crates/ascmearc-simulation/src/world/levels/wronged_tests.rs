//! Whom a deed would hurt of those who mean the player no harm ([`PerceptionView::wronged`]).

use crate::ability::Ability;
use crate::action::{Action, parse_actions};
use crate::content::Stance;
use crate::geom::Pos;
use crate::test_support::{Noticed, learn, object, run, scene, spawn_at, wizard_in};
use crate::world::World;

const ROOM: &str = "
##############
#............#
#............#
#.@..........#
#............#
#............#
##############";

/// Where the player stands in [`ROOM`].
const ME: Pos = Pos::new(2, 3);

/// `w` with each of `creatures` as many cells east of the player as it says, seen.
fn with(w: &World, creatures: &[(&str, i32)]) -> World {
    let mut w = w.clone();
    for &(creature, east) in creatures {
        let at = Pos::new(ME.x + east, ME.y);
        spawn_at(&mut w, creature, at, 100, Noticed::ByPlayer);
    }
    w
}

/// How many cells east of the player the one stands whom `action` would wrong.
fn wronged(w: &World, action: &str) -> Option<i32> {
    let actions: Vec<Action> = parse_actions(action).expect(action);
    let [action] = &actions[..] else {
        panic!("one action: {actions:?}")
    };
    w.perception().wronged(action).map(|a| a.pos.x - ME.x)
}

#[test]
fn a_deed_wrongs_whom_it_would_reach_and_harm() {
    let mut w = wizard_in(scene(ROOM).still(), 7);
    (w.edit_player().mana_base, w.player_mut().mana) = (200, 200);
    for spell in ["arcane_bolt", "burning_hands", "cure_wounds", "mirk"] {
        learn(&mut w, spell);
    }
    for spell in ["rebuke", "slumber", "spark", "thunderclap", "sleep"] {
        learn(&mut w, spell);
    }
    let deer = |east| ("deer", east);
    let kobold = |east| ("kobold", east);
    type Row<'a> = (&'a [(&'a str, i32)], &'a str, Option<i32>);
    let rows: &[Row<'_>] = &[
        // A blow or a kick beside them; a step swaps places with a deer.
        (&[deer(1)], "kick:E", Some(1)),
        (&[deer(1)], "kick:W", None),
        (&[kobold(1)], "kick:E", None),
        (&[deer(1)], "move:E", None),
        // An area, whoever it is aimed at; a ray, whom it meets first.
        (&[kobold(4), deer(5)], "use:fireball:6,3", Some(5)),
        (&[kobold(4), deer(8)], "use:fireball:6,3", None),
        (&[deer(4), deer(5)], "use:fireball:7,3", Some(4)),
        (&[kobold(3), deer(4)], "use:spark:5,3", None),
        (&[deer(2), kobold(3)], "use:spark:5,3", Some(2)),
        (&[deer(2), kobold(3)], "use:magic_missile:5,3", None),
        (&[kobold(2), deer(3)], "use:arcane_bolt:4,3", Some(3)),
        (&[deer(2)], "use:burning_hands:3,3", Some(2)),
        (&[deer(1)], "use:thunderclap", Some(1)),
        (&[deer(4)], "use:sleep:6,3", Some(4)),
        // What helps, harms nobody there, or is refused.
        (&[deer(1)], "use:cure_wounds:3,3", None),
        (&[deer(4)], "use:mirk:6,3", None),
        (&[deer(4)], "use:rebuke:6,3", None),
        (&[deer(4)], "use:slumber:6,3", None),
        (&[deer(11)], "use:spark:13,3", None),
    ];
    for &(creatures, action, whom) in rows {
        let w = with(&w, creatures);
        assert_eq!(wronged(&w, action), whom, "{creatures:?} {action}");
    }
}

/// What is thrown or zapped is judged by what the player knows of it.
#[test]
fn an_item_wrongs_by_what_the_player_knows_of_it() {
    // The object, whether its type is known, and whom it wrongs, aimed at a kobold with a deer
    // beyond it, at the deer, and at the bare ground before it, where a missile comes down.
    let rows = [
        ("dagger", true, [None, Some(4), None]),
        ("flask_of_fire", true, [Some(4), Some(4), Some(4)]),
        ("flask_of_fire", false, [None, Some(4), None]),
        ("flask_of_smoke", true, [None, None, None]),
        ("flask_of_smoke", false, [None, Some(4), None]),
        ("rod_of_sleep", true, [Some(4), Some(4), Some(4)]),
        ("rod_of_digging", true, [None, None, None]),
        ("rod_of_digging", false, [None, Some(4), None]),
        ("wand_of_fireball", true, [Some(4), Some(4), Some(4)]),
    ];
    let bare = wizard_in(scene(ROOM).still(), 7);
    for (id, known, whom) in rows {
        let mut w = bare.clone();
        let stack = crate::object::Stack::one(object(&w, id));
        let content = w.content().clone();
        w.edit_player().inventory.set_stacks(vec![stack], &content);
        if known {
            run(&mut w, "identify");
        }
        let zapped = id.starts_with("rod") || id.starts_with("wand");
        if zapped {
            run(&mut w, "equip:missile_weapon:a");
        }
        let at = |x: i32| match zapped {
            true => format!("fire:{x},{}", ME.y),
            false => format!("throw:a:{x},{}", ME.y),
        };
        let both = with(&w, &[("kobold", 3), ("deer", 4)]);
        let alone = with(&w, &[("deer", 4)]);
        let got = [
            wronged(&both, &at(ME.x + 3)),
            wronged(&alone, &at(ME.x + 4)),
            wronged(&alone, &at(ME.x + 3)),
        ];
        assert_eq!(got, whom, "{id}, known: {known}");
    }
}

#[test]
fn an_ally_is_wronged_and_one_unseen_or_disguised_is_not() {
    let lit = wizard_in(scene(ROOM).still(), 7);
    let mut w = lit.clone();
    run(&mut w, &format!("goto:{},{} ally:wolf", ME.x, ME.y));
    let view = w.perception();
    let wolf = (view.actors().iter()).find(|a| a.ally).expect("a wolf");
    let way = (crate::geom::Dir::ALL.into_iter())
        .find(|&dir| ME.step(dir) == wolf.pos)
        .expect("beside");
    let struck = view.wronged(&Action::Kick(way)).map(|a| a.id);
    assert_eq!(struck, Some(wolf.id));

    let dark = scene(ROOM).level("ambient = [0, 0, 0, 0]").still();
    let w = with(&dark.world(), &[("deer", 2)]);
    assert!(w.perception().actor_at(Pos::new(ME.x + 2, ME.y)).is_none());
    assert_eq!(wronged(&w, "throw:a:4,3"), None);

    let mut w = with(&lit, &[("deer", 1)]);
    let deer = crate::test_support::first_of(&w, "deer");
    crate::test_support::afflict(&mut w, deer, "disguised", 1);
    crate::test_support::stand_and_look(&mut w, ME);
    assert_eq!(wronged(&w, "kick:E"), None);
}

/// A shot stops at the first it meets, Piercing shot at the next.
#[test]
fn a_piercing_shot_asks_of_the_one_behind_too() {
    let mut w = scene(ROOM).still().world();
    let bow = ["short_bow", "arrow"].map(|id| crate::object::Stack::one(object(&w, id)));
    let me = w.state.player;
    crate::test_support::outfit(&mut w, me, bow);
    let w = with(&w, &[("kobold", 3), ("deer", 5)]);
    assert_eq!(wronged(&w, "fire:5,3"), None);
    assert_eq!(wronged(&w, "use:gap_shot:5,3"), None);
    assert_eq!(wronged(&w, "use:piercing_shot:5,3"), Some(5));
}

/// Every spell in the game, loosed at a deer and at the ground before it: one that strikes the
/// deer, or lays anything on it, was asked about (the two agree).
#[test]
fn every_spell_that_reaches_a_deer_asks_first() {
    let bare = wizard_in(scene(ROOM).without_miscasts().still(), 7);
    let content = bare.content().clone();
    for spell in content.spells_by_difficulty() {
        let def = content.spell(spell);
        let mut w = bare.clone();
        (w.edit_player().mana_base, w.player_mut().mana) = (900, 900);
        learn(&mut w, &def.id);
        for (east, aimed) in [(1, 1), (4, 4), (4, 3)] {
            let mut w = with(&w, &[("deer", east)]);
            let deer = crate::test_support::first_of(&w, "deer");
            let ability = Ability::Spell(spell);
            let at = Pos::new(ME.x + aimed, ME.y);
            let Some(action) =
                (ability.action_at(&content, at)).or_else(|| ability.action(&content, None))
            else {
                continue;
            };
            let asks = w.perception().wronged(&action).is_some();
            let before = w.state.actors[&deer].effects.clone();
            w.apply(&action);
            let reached = (w.state.actors.get(&deer)).is_none_or(|a| {
                a.hp < 100
                    || a.effects != before
                    || w.stance(w.state.player, deer) == Stance::Hostile
            });
            assert!(asks || !reached, "{} at {aimed}, a deer at {east}", def.id);
        }
    }
}
