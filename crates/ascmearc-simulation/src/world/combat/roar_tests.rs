//! The Roar power (`roar.rs`): Gorthak's kills roar; the foes within 6 cells who see the
//! wielder check their nerve and the failed are Frightened and flee, once a fight; the undead
//! and those beyond the radius pay no heed; a kick never roars; the roar is a noise.

use crate::action::AttackKind;
use crate::content::{Power, Trigger};
use crate::noise::SoundKind;
use crate::test_support::{Rolled, actor_at, draws, rig_blow, scene, texts};
use crate::world::combat::blow::Made;
use crate::world::combat::powers::{Moments, Situation};
use crate::world::test_actors::made;
use crate::world::*;

const AXE: &str = "gorthak";

// A lit hall: the player, a kobold beside them (the one to kill), another (`r`, the "rat" below)
// three cells off and a skeleton two (within the radius), and a third twelve cells off (beyond it).
// A real rat would pay no heed: vermin have no mind.
fn world() -> World {
    let hall = scene(
        "
###############
#@k.r.........#
#..s.........r#
###############",
    )
    .legend('k', "creature = \"kobold\"")
    .legend('r', "creature = \"kobold\"")
    .legend('s', "creature = \"skeleton\"");
    // A threat no kobold stands: Strength 40.
    let you = "stats = { strength = 40, dexterity = 30, toughness = 12 }";
    let mut w = hall.start(you).seed(3).world();
    crate::test_support::noticed(&mut w);
    let stack = w.content().unique(AXE).expect(AXE).stack.clone();
    let player = w.state.player;
    crate::test_support::wear(&mut w, player, stack);
    w
}

fn frightened(w: &World, id: ActorId) -> bool {
    let status = w.content().status_id("frightened").expect("frightened");
    w.state.actors[&id].effects.has(status)
}

/// The player's blow `made` so, with a weapon of `power`, kills, as far as its powers go.
fn kill(w: &mut World, made: Made, power: Option<Power>) {
    let player = w.state.player;
    let on = Situation {
        owner: player,
        moment: Moments::on(Trigger::Kill),
        other: player,
        made,
        power: power.as_ref(),
        blow: None,
    };
    w.trigger(on, &mut Vec::new());
}

#[test]
fn a_kill_with_it_roars_and_frightens_the_foes_who_see_it() {
    let mut w = world();
    let (kobold, rat, skeleton, far) = (
        actor_at(&w, 2, 1),
        actor_at(&w, 4, 1),
        actor_at(&w, 3, 2),
        actor_at(&w, 13, 2),
    );
    w.state.actors.get_mut(&kobold).expect("kobold").hp = 1;
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    w.apply(&Action::Move(Dir::E));
    assert!(!w.state.actors.contains_key(&kobold), "the kobold is dead");
    let said = texts(&w);
    assert!(
        said.iter()
            .any(|t| t == "A great shout goes up as your blow falls!"),
        "{said:?}"
    );
    assert!(frightened(&w, rat), "the rat quails");
    assert!(w.state.actors[&rat].mind.heard_roar);
    assert!(
        said.iter().any(|t| t == "The kobold quails and flees."),
        "{said:?}"
    );
    assert!(!frightened(&w, skeleton), "the undead pay no heed");
    assert!(!frightened(&w, far), "beyond the radius");
}

#[test]
fn a_foe_that_quailed_is_not_checked_again_this_fight() {
    let mut w = world();
    let player = w.state.player;
    let (kobold, rat) = (actor_at(&w, 2, 1), actor_at(&w, 4, 1));
    // Only the rat stands within reach.
    w.state.actors.remove(&kobold);
    w.state.actors.retain(|_, a| a.pos.x < 10 || a.id == player);
    let skeleton = actor_at(&w, 3, 2);
    w.state.actors.remove(&skeleton);
    // Beside the player, where a kobold's duller ears hear the roar.
    w.state.actors.get_mut(&rat).expect("rat").pos = Pos::new(2, 1);
    let axe = made(&w, player, AttackKind::Melee);
    let power = w.state.player().melee(w.content()).power;
    kill(&mut w, axe, power);
    assert!(frightened(&w, rat));
    assert!(
        (w.state.actors[&rat].heard.iter()).any(|h| h.kind == SoundKind::Roar),
        "the roar is a noise"
    );
    let before = draws(&w);
    let power = w.state.player().melee(w.content()).power;
    kill(&mut w, axe, power);
    assert_eq!(draws(&w), before, "no second check");
    // Back to its routine, it may be checked again.
    w.state.actors.get_mut(&rat).expect("rat").mind.heard_roar = false;
    let power = w.state.player().melee(w.content()).power;
    kill(&mut w, axe, power);
    assert!(draws(&w) > before);
}

#[test]
fn a_kick_or_another_weapon_never_roars() {
    let mut w = world();
    let content = w.content.clone();
    let player = w.state.player;
    let rat = actor_at(&w, 4, 1);
    let before = draws(&w);
    let kick = Made {
        hand: None,
        ..made(&w, player, AttackKind::Melee)
    };
    let power = w.state.player().kick(&content).power;
    kill(&mut w, kick, power);
    assert_eq!(draws(&w), before);
    assert!(!frightened(&w, rat));
    // A great axe of no power: nothing.
    let mut w = world();
    let axe = w.content().object_id("great_axe").expect("great axe");
    let item = w.state.player().weapon_item(w.content()).expect("wielded");
    w.edit_player()
        .inventory
        .change(item, &content, |s| *s = crate::object::Stack::new(axe, 1));
    let struck = made(&w, player, AttackKind::Melee);
    let power = w.state.player().melee(&content).power;
    kill(&mut w, struck, power);
    assert!(!frightened(&w, actor_at(&w, 4, 1)));
    assert!(!texts(&w).iter().any(|t| t.contains("shout")));
}

/// A goblin with Gorthak kills the player's wolf, which stands between them in the corridor, in its
/// own turn, and the player quails.
fn roars_at_player(w: &mut World, goblin: ActorId) {
    let player = w.state.player;
    let wolf = w.content.creature_id("wolf").expect("wolf");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let beside = w.state.actors[&goblin].pos.step(Dir::W);
    let wolf = w.make_ally(wolf, beside, source, None);
    crate::test_support::noticed(w);
    crate::test_support::lull(w, wolf);
    w.state.actors.get_mut(&wolf).expect("it").hp = 1;
    // Ready to act now, at the second rigged: a swing of Gorthak takes longer than a wait.
    w.state.actors.get_mut(&goblin).expect("it").energy = 0;
    let fear = w.content.status_id("frightened").expect("it");
    w.end_statuses(player, &[fear], &mut Vec::new());
    let blow = crate::test_support::blow_label(w, goblin, wolf);
    let wanted: [crate::test_support::Wanted<'_>; 2] = [
        (&blow, &|rng| {
            crate::combat::roll_natural(rng) >= crate::combat::SURE_HIT
        }),
        ("fear/roar/player", &|rng| {
            crate::combat::roll_natural(rng) == crate::combat::FUMBLE
        }),
    ];
    crate::test_support::rig_each(w, &wanted);
    crate::test_support::run(w, "wait");
    assert!(!w.state.actors.contains_key(&wolf), "it is dead");
}

/// The player hears its roar once a fight, as a creature does, and is told of it first.
#[test]
fn a_creature_s_roar_frightens_the_player_once_a_fight() {
    let mut w = scene("###########\n#@........#\n###########")
        .level("ambient = [200, 200, 200, 0]")
        .world();
    let goblin = crate::test_support::spawn_at(
        &mut w,
        "goblin",
        Pos::new(5, 1),
        400,
        crate::test_support::Noticed::Each,
    );
    let gorthak = w.content.unique(AXE).expect(AXE).stack.clone();
    crate::test_support::outfit(&mut w, goblin, vec![gorthak]);
    let player = w.state.player;
    roars_at_player(&mut w, goblin);
    assert!(frightened(&w, player));
    crate::test_support::said_in_order(&w, "A great shout goes up", "You are frightened.");
    // Not again while the fight lasts.
    roars_at_player(&mut w, goblin);
    assert!(!frightened(&w, player));
    // Out of the player's sight, it is over.
    let gone = w.state.actors.remove(&goblin);
    crate::test_support::run(&mut w, "wait");
    assert!(!w.state.player().mind.heard_roar);
    w.state.actors.insert(goblin, gone.expect("it"));
    crate::test_support::noticed(&mut w);
    w.perceive(&mut Vec::new());
    roars_at_player(&mut w, goblin);
    assert!(frightened(&w, player), "{:?}", texts(&w));
}

#[test]
fn a_creature_back_at_its_routine_may_quail_again() {
    let mut w = scene("###########\n#.........#\n#####.#####\n#@........#\n###########").world();
    let kobold = crate::test_support::spawn_at(
        &mut w,
        "kobold",
        Pos::new(9, 1),
        10,
        crate::test_support::Noticed::ByPlayer,
    );
    w.state.actors.get_mut(&kobold).expect("it").mind.heard_roar = true;
    crate::test_support::run(&mut w, "wait");
    assert!(!w.state.actors[&kobold].mind.heard_roar);
}
