//! Feet that know the floor (`trapwise.rs`): Tiptoe's Trapwise and Hushfoot's bare
//! feet. No trap springs under the wearer's step, the player's or a creature's, and it stays
//! armed; Tiptoe finds every hidden trap within 5 cells, Hushfoot's bare feet those beside them
//! (not a door's); Hushfoot's silent steps and Dodge come and go with what is on the feet; and the
//! load refuses the powers where they do not belong.

use crate::action::{Action, Event};
use crate::combat::Category;
use crate::geom::{Dir, Pos};
use crate::magic::LootGrade;
use crate::noise::Act;
use crate::test_support::{
    drawing, made, object, refused_files, run, said, scene, stand_and_look, wear,
};
use crate::world::*;

/// The player; a hidden pit two cells east and a hidden spear trap four east of it; a hidden pit
/// ten cells off; a trapped door south-east of the start; a kobold in the far corner. Lit.
fn world() -> World {
    scene(
        "
###############
#@.p.s.......q#
#..d..........#
#............k#
###############",
    )
    .level("ambient = [200, 200, 200, 0]")
    .legend('p', "trap = \"pit\"")
    .legend('s', "trap = \"spear\"")
    .legend('q', "trap = \"pit\"")
    .legend('d', "terrain = \"door_closed\", trap = \"spear\"")
    .legend('k', "creature = \"kobold\"")
    .start("vision = \"normal\"")
    .seed(1)
    .world()
}

fn unique(w: &World, id: &str) -> crate::object::Stack {
    w.content().unique(id).expect(id).stack.clone()
}

fn known(w: &World, at: Pos) -> bool {
    (w.state.current().traps.get(&at)).is_some_and(|t| t.known)
}

fn sprung(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::TrapSprung { .. }))
}

const PIT: Pos = Pos::new(3, 1);
const SPEAR: Pos = Pos::new(5, 1);
const FAR_PIT: Pos = Pos::new(13, 1);
const DOOR: Pos = Pos::new(3, 2);

/// Tiptoe: every hidden trap within 5 cells is found after a turn (not the one 12 off, and a
/// door's within reach too); a step onto a trap springs nothing, says so, and leaves it armed.
#[test]
fn tiptoe_finds_the_traps_near_and_springs_none() {
    let mut w = world();
    let me = w.player_id();
    let stack = unique(&w, "tiptoe");
    wear(&mut w, me, stack);
    run(&mut w, "wait");
    assert!(known(&w, PIT) && known(&w, SPEAR) && known(&w, DOOR));
    assert!(!known(&w, FAR_PIT), "12 cells off: beyond its 5");
    let before = w.state.player().hp;
    let mut events = Vec::new();
    for out in run(&mut w, "move:E move:E move:E move:E") {
        events.extend(out.events);
    }
    assert_eq!(w.player_pos(), SPEAR);
    assert!(!sprung(&events), "{events:?}");
    assert_eq!(w.state.player().hp, before);
    assert!(w.state.current().traps.contains_key(&PIT), "it stays armed");
    let text = said(&w);
    assert!(
        text.iter()
            .any(|t| t.starts_with("You tread over") && t.ends_with("and it does not spring.")),
        "{text:?}"
    );
}

/// Without it, the same step springs the pit (the control).
#[test]
fn without_tiptoe_the_pit_springs() {
    let mut w = world();
    let mut events = Vec::new();
    for out in run(&mut w, "move:E move:E") {
        events.extend(out.events);
    }
    assert!(sprung(&events));
}

/// A creature wearing Tiptoe springs nothing either, and the trap stays for the next one.
#[test]
fn a_creature_wearing_tiptoe_springs_nothing() {
    let mut w = world();
    let kobold = (w.state.actors.values())
        .find(|a| a.id != w.player_id())
        .map(|a| a.id)
        .expect("a kobold");
    let mut events = Vec::new();
    let stack = unique(&w, "tiptoe");
    wear(&mut w, kobold, stack);
    w.step_onto_trap(FAR_PIT, kobold, &mut events);
    assert!(!sprung(&events), "{events:?}");
    assert!(w.state.current().traps.contains_key(&FAR_PIT));
    // Barefoot without Hushfoot: the trap springs.
    crate::test_support::outfit(&mut w, kobold, []);
    w.step_onto_trap(FAR_PIT, kobold, &mut events);
    assert!(sprung(&events));
}

/// The player in Hushfoot alone, or with shoes on too.
fn hushfoot(shod: bool) -> World {
    let mut w = world();
    let me = w.player_id();
    let (shoes, waistcoat) = (object(&w, "shoes"), unique(&w, "hushfoot"));
    if shod {
        wear(&mut w, me, crate::object::Stack::one(shoes));
    }
    wear(&mut w, me, waistcoat);
    w
}

/// How loud the player's step east is, and their Dodge.
fn step_and_dodge(w: &World) -> (u16, i32) {
    let (me, to) = (w.state.player(), w.player_pos().step(Dir::E));
    let burden = w.load_of(me.id).penalty();
    let noise = crate::noise::noise(w.content(), w.state.current(), me, burden, Act::Step(to));
    let defence = me.defence(w.content(), burden, w.player_race());
    (
        noise.map_or(0, |n| n.loudness),
        defence.bonus(Category::Dodge),
    )
}

/// Barefoot, their steps are silent and their Dodge is Hushfoot's better; with shoes on it is a
/// waistcoat.
#[test]
fn hushfoot_silences_and_quickens_bare_feet_only() {
    let mut plain = world();
    let me = plain.player_id();
    let shoes = object(&plain, "shoes");
    wear(&mut plain, me, crate::object::Stack::one(shoes));
    let (loud, dodge) = step_and_dodge(&plain);
    assert!(loud > 0);
    let shod = hushfoot(true);
    assert_eq!(step_and_dodge(&shod), (loud, dodge), "shod");
    let quiet = crate::skills::Effect::Quiet;
    assert!(
        shod.state.player().skill_effect(shod.content(), quiet) > 0,
        "shod, its Stealth works all the same"
    );
    // Against bare feet without it, so what shoes themselves do is left out.
    let (loud, dodge) = step_and_dodge(&world());
    assert!(loud > 0);
    let bare = hushfoot(false);
    let power = (bare.state.player().barefoot(bare.content())).expect("Hushfoot's");
    assert!(power.dodge > 0);
    assert_eq!(step_and_dodge(&bare), (0, dodge + power.dodge));
}

/// Barefoot, the hidden traps beside the player are found: not a door's, nor one two cells off.
#[test]
fn hushfoots_bare_feet_feel_the_traps_beside_them() {
    for (shod, felt) in [(true, false), (false, true)] {
        let mut w = hushfoot(shod);
        stand_and_look(&mut w, PIT.step(Dir::W));
        // What the player may have noticed by their own skills is hidden again.
        for t in w.state.current_mut().traps.values_mut() {
            t.known = false;
        }
        w.feel_traps();
        assert_eq!(known(&w, PIT), felt, "shod: {shod}");
        assert!(!known(&w, DOOR), "a door's trap is no floor's");
        assert!(!known(&w, SPEAR), "three cells off");
    }
}

/// Barefoot, a hidden trap never springs under them, and stays armed.
#[test]
fn hushfoots_bare_feet_spring_no_hidden_trap() {
    for (shod, springs) in [(true, true), (false, false)] {
        let mut w = hushfoot(shod);
        stand_and_look(&mut w, PIT.step(Dir::W));
        w.state
            .current_mut()
            .traps
            .get_mut(&PIT)
            .expect("a pit")
            .known = false;
        let out = w.apply(&Action::Move(Dir::E));
        assert_eq!(w.player_pos(), PIT);
        assert_eq!(sprung(&out.events), springs, "shod: {shod}");
        assert!(
            springs || w.state.current().traps.contains_key(&PIT),
            "armed"
        );
    }
}

/// The load refuses each power where it does not belong, and `kind` on a base that has one.
#[test]
fn the_load_refuses_the_powers_out_of_place() {
    let bad =
        |body: &str| format!("[[unique]]\nid = \"zz_bad\"\nname = \"Bad\"\nlevel = 20\n{body}\n");
    let rows = [
        (
            "object = \"leather_boots\"\nkind = \"boots\"\naffixes = [\"nimble=1\"]",
            "a kind of their own",
        ),
        (
            "object = \"footwraps\"\nkind = \"weapon\"\naffixes = [\"nimble=1\"]",
            "cannot be",
        ),
        (
            "object = \"footwraps\"\naffixes = [\"nimble=1\"]",
            "cannot be magic",
        ),
        (
            "object = \"footwraps\"\nkind = \"boots\"\naffixes = [\"nimble=1\"]\n\
             power = { barefoot = \"feet\", phrase = \"x\" }",
            "own slot",
        ),
        (
            "object = \"leather_boots\"\naffixes = [\"nimble=1\"]\n\
             power = { trapwise = 5, dodge = 3, phrase = \"x\" }",
            "belong to `barefoot`",
        ),
    ];
    refused_files(&rows.map(|(body, why)| ("data/uniques/zz_bad.toml", bad(body), why)));
}

#[test]
fn clothing_is_never_magic() {
    let w = world();
    let mut rng = drawing("clothing", &[]);
    let footwraps = object(&w, "footwraps");
    let stack = made(w.content(), &mut rng, footwraps, 1, 40, LootGrade::Rare);
    assert!(stack.magic().is_none(), "{stack:?}");
}
