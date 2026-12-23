//! Target dummies (`dummy.rs`): a dummy never acts or dies and earns no experience; blows at it
//! train weapon skills and styles slowly up to a value, shots up to another, and nothing else, and
//! a blow past that is told so; missiles at it drop beside it or are destroyed.

use super::fight::Harm;
use crate::action::AttackKind;
use crate::content::{DummyTraining, WeaponSkillId};
use crate::object::Stack;
use crate::skills::Trained;
use crate::test_support::{
    Noticed, Rolled, carried, drawing, object, outfit, rig, rig_blow, run, scene, spawn_at, texts,
    times_said,
};
use crate::world::*;

const TRAINING: DummyTraining = DummyTraining {
    percent: 50,
    melee: 20,
    ranged: 40,
    breaks: 25,
};

/// A dummy of [`TRAINING`], no enemy of the player's.
const STRAW_MAN: &str = r##"
[[creature]]
id = "straw_man"
name = "straw man"
glyph = "Y"
fg = "#c8b06a"
faction = "peaceful"
weight = 30000
level = 1
base_hp = 10
training = { percent = 50, melee = 20, ranged = 40, breaks = 25 }
"##;

const LEARNED_ALL: &str = "You have learned all the dummy can teach you.";

/// A dummy `cells` east of the player, a use's marks its earned marks; the dummy.
fn yard(cells: i32) -> (World, ActorId) {
    let yard = scene(
        "
.........
.@.......
.........",
    );
    let yard = yard.file("data/creatures/zz_straw_man.toml", STRAW_MAN);
    let mut w = yard.whole_weapon_marks().world();
    let me = w.player_pos();
    let at = Pos::new(me.x + cells, me.y);
    let dummy = spawn_at(&mut w, "straw_man", at, 10, Noticed::Each);
    (w, dummy)
}

fn skill(w: &World, id: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(id).expect(id)
}

/// Gives the player skill `id` at `value`, no marks.
fn at(w: &mut World, id: &str, value: u8) {
    let id = skill(w, id);
    let trained = Trained { value, marks: 0 };
    w.player_mut().weapon_skills.set(id, trained);
}

/// The player's marks in skill `id`.
fn marks(w: &World, id: &str) -> u8 {
    w.state.player().weapon_skills.get(skill(w, id)).marks
}

/// The player's next attack at `dummy` rigged to hit.
fn hits(w: &mut World, dummy: ActorId) {
    rig_blow(w, (w.state.player, dummy), Rolled::Hit);
}

#[test]
fn a_dummy_teaches_blows_and_shots_below_a_value_of_their_own() {
    for (kind, value, teaches) in [
        (AttackKind::Melee, 19, true),
        (AttackKind::Melee, 20, false),
        (AttackKind::Thrown, 19, true),
        (AttackKind::Thrown, 20, false),
        (AttackKind::Ranged, 39, true),
        (AttackKind::Ranged, 40, false),
    ] {
        assert_eq!(TRAINING.teaches(kind, value), teaches, "{kind:?} {value}");
    }
}

#[test]
fn a_missile_breaks_by_the_dummys_chance_else_drops_beside_it() {
    let (dummy, near, far) = (Pos::new(5, 5), Pos::new(4, 5), Pos::new(6, 5));
    let sturdy = DummyTraining {
        breaks: 0,
        ..TRAINING
    };
    for (training, free, breaks, drawn, down) in [
        (TRAINING, &[near, far][..], 1, &[(100, 24)][..], None),
        (TRAINING, &[near, far], 1, &[(100, 25), (2, 1)], Some(far)),
        // What never breaks, or a dummy that breaks nothing: no draw but the cell's.
        (TRAINING, &[near, far], 0, &[(2, 0)], Some(near)),
        (sturdy, &[near, far], 1, &[(2, 1)], Some(far)),
        (TRAINING, &[], 0, &[], Some(dummy)),
    ] {
        let mut rng = drawing("catch", drawn);
        let got = training.catches((dummy, free), breaks, &mut rng);
        assert_eq!(got, down, "{training:?} {free:?} {breaks} {drawn:?}");
    }
}

#[test]
fn a_blow_that_hits_a_dummy_hurts_and_moves_nothing_and_is_told() {
    let (mut w, dummy) = yard(1);
    assert!(!w.may_strike(w.state.player, dummy), "no enemy, but struck");
    let before = w.state.actors[&dummy].clone();
    let here = w.player_pos();
    hits(&mut w, dummy);
    run(&mut w, "move:E");
    let after = &w.state.actors[&dummy];
    assert_eq!((after.pos, after.hp), (before.pos, before.hp));
    assert_eq!(w.player_pos(), here, "it never makes way");
    let said = texts(&w);
    assert!(said.iter().any(|m| m.contains("straw man")), "{said:?}");
}

#[test]
fn a_dummy_never_acts() {
    let (mut w, dummy) = yard(1);
    let vermin = w.content().factions().id("vermin");
    let straw_man = w.state.actors.get_mut(&dummy).expect("the dummy");
    straw_man.rare_mut().faction_override = vermin;
    assert!(
        w.stance(dummy, w.state.player) == crate::content::Stance::Hostile,
        "it would strike"
    );
    let (draws, at) = (crate::test_support::draws(&w), w.state.actors[&dummy].pos);
    run(&mut w, "wait*5");
    assert_eq!(w.state.actors[&dummy].pos, at);
    assert_eq!(crate::test_support::draws(&w), draws, "no blow of its own");
}

#[test]
fn a_dummy_never_dies_and_pays_no_experience() {
    let (mut w, dummy) = yard(1);
    let (before, player) = (w.player_xp(), w.state.player);
    assert!(!w.hurt(dummy, 10_000, Harm::Actor(player), &mut Vec::new()));
    w.dies(dummy, Some(player), None, w.state.time, &mut Vec::new());
    assert!(w.state.actors.contains_key(&dummy), "still there");
    assert_eq!(w.player_xp(), before);
}

#[test]
fn a_blow_teaches_skill_and_style_the_dummys_percent_of_the_marks() {
    let (mut w, dummy) = yard(1);
    // Bare-handed in the stone stance.
    let stone = w.content().stances().find("stone").expect("a stance");
    w.player_mut().stance = stone;
    at(&mut w, "unarmed", 19);
    at(&mut w, "stone_style", 19);
    hits(&mut w, dummy);
    run(&mut w, "move:E");
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let full = rules.earned(true, 1, 19);
    let share = (full * TRAINING.percent + 50) / 100;
    assert!(0 < share && share < full, "{share} of {full}");
    for id in ["unarmed", "stone_style"] {
        assert_eq!(u32::from(marks(&w, id)), share, "{id}");
    }
    assert_eq!(times_said(&w, LEARNED_ALL), 0);
}

/// Nor a stat's mark: nothing is drawn from the training stream.
#[test]
fn blows_past_its_value_teach_nothing_and_say_so_once() {
    let (mut w, dummy) = yard(1);
    at(&mut w, "unarmed", 20);
    let training = w.state.training.clone();
    for _ in 0..3 {
        hits(&mut w, dummy);
        run(&mut w, "move:E");
    }
    assert_eq!(marks(&w, "unarmed"), 0);
    assert_eq!(w.state.training, training);
    assert_eq!(times_said(&w, LEARNED_ALL), 1);
}

/// The skill and the style of one blow are told of together, and a style that comes to the value
/// later on its own.
#[test]
fn a_skill_and_a_style_past_its_value_are_said_once_not_in_turn() {
    let (mut w, dummy) = yard(1);
    w.player_mut().stance = w.content().stances().find("stone").expect("a stance");
    at(&mut w, "unarmed", 20);
    for (style, said) in [(20, 1), (0, 1)] {
        let mut w = w.clone();
        at(&mut w, "stone_style", style);
        for _ in 0..3 {
            hits(&mut w, dummy);
            run(&mut w, "move:E");
        }
        assert_eq!(times_said(&w, LEARNED_ALL), said, "the style at {style}");
        at(&mut w, "stone_style", 20);
        hits(&mut w, dummy);
        run(&mut w, "move:E");
        let then = said + usize::from(style < 20);
        assert_eq!(times_said(&w, LEARNED_ALL), then, "from {style} to 20");
    }
}

/// An archer three cells off with ten arrows, bows at `bows`, shoots and hits.
fn shot(bows: u8) -> (World, ActorId) {
    let (mut w, dummy) = yard(3);
    let kit = [("short_bow", 1), ("arrow", 10)];
    let kit = kit.map(|(id, n)| Stack::new(object(&w, id), n));
    let player = w.state.player;
    outfit(&mut w, player, kit);
    at(&mut w, "bows", bows);
    hits(&mut w, dummy);
    (w, dummy)
}

fn shoot(w: &mut World, dummy: ActorId) {
    let at = w.state.actors[&dummy].pos;
    run(w, &format!("fire:{},{}", at.x, at.y));
}

#[test]
fn shots_go_on_teaching_where_blows_stop() {
    for (bows, teaches) in [(39, true), (40, false)] {
        let (mut w, dummy) = shot(bows);
        shoot(&mut w, dummy);
        assert_eq!(marks(&w, "bows") > 0, teaches, "{bows}");
        assert_eq!(times_said(&w, LEARNED_ALL), usize::from(!teaches), "{bows}");
    }
}

#[test]
fn an_arrow_is_broken_or_lies_beside_the_dummy() {
    let (base, dummy) = shot(0);
    let at = base.state.actors[&dummy].pos;
    let arrow = object(&base, "arrow");
    let label = format!("dummy/catch/{}", base.state.actors.key(dummy));
    for breaks in [true, false] {
        let mut w = base.clone();
        rig(&mut w, &label, |rng| rng.chance(TRAINING.breaks) == breaks);
        shoot(&mut w, dummy);
        assert_eq!(carried(&w, "arrow"), 9);
        let lie = |p: Pos| {
            let there = w.state.current().objects_at(p);
            there.iter().any(|s| s.object == arrow)
        };
        assert!(!lie(at), "never on its own cell");
        let beside = Dir::ALL.iter().filter(|d| lie(at.step(**d))).count();
        assert_eq!(beside, usize::from(!breaks));
    }
}
