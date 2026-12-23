//! Sic 'em (`sic.rs`): the ranger's level 40, the hunt that follows its quarry,
//! Savage's critical hits and speed, the refusals, and that it never crosses Hunter's bond.

use crate::action::AttackKind;
use crate::combat::Strike;
use crate::content::{ActionKind, ClassActive};
use crate::geom::Pos;
use crate::test_support::{
    Noticed, Rolled, Scene, first_of, held, in_retinue, last, replays_and_saves, rig_blow, run,
    scene, severity, spawn_at, take, times_said_part,
};
use crate::world::creatures::ai::Plan;
use crate::world::*;

const ME: Pos = Pos::new(7, 6);

/// A lit, open hall, a shut door north of its middle to a closet; the player the kitted ranger
/// at [`ME`], their companion beside them.
fn hall() -> Scene {
    let map = "
#####################
#######.#############
#######+#############
#...................#
#...................#
#...................#
#......@............#
#...................#
#...................#
#...................#
#####################";
    let hall = scene(map).legend('+', "terrain = \"door_closed\"");
    hall.character("human,ranger").kit().seed(7)
}

/// The ranger in the hall with Sic 'em and stamina for two.
fn ranger() -> World {
    let mut w = hall().world();
    take(&mut w, "sic");
    set_stamina(&mut w, 10);
    w
}

/// [`ranger`]'s companion set on a kobold at (11, 6), four cells east of the player: the world
/// and the kobold.
fn set_on_a_kobold() -> (World, ActorId) {
    let mut w = ranger();
    let foe = foe_at(&mut w, "kobold", Pos::new(11, 6));
    w.use_class_at(ClassActive::Sic, Pos::new(11, 6), &mut Vec::new());
    assert_eq!(quarry(&w), Some(foe));
    (w, foe)
}

/// A creature of type `id` at `at` that the player has noticed, with hit points to spare.
fn foe_at(w: &mut World, id: &str, at: Pos) -> ActorId {
    spawn_at(w, id, at, 100_000, Noticed::ByPlayer)
}

/// The degrees of Savage on the companion.
fn savage(w: &World) -> u16 {
    severity(w, pet(w), "savage").unwrap_or(0)
}

fn set_stamina(w: &mut World, value: u16) {
    let stamina = w.content().resource_id("stamina").expect("stamina");
    w.player_mut().rare_mut().resources.set(stamina, value);
}

fn stamina(w: &World) -> u16 {
    held(w, "stamina").expect("the pool")
}

fn pet(w: &World) -> ActorId {
    w.companion().expect("a companion")
}

fn order(w: &World) -> Order {
    w.state.actors[&pet(w)]
        .rare()
        .ally
        .as_ref()
        .expect("an ally")
        .order
}

fn quarry(w: &World) -> Option<ActorId> {
    w.state.actors[&pet(w)].companion().expect("data").quarry
}

fn sic(at: Pos) -> Action {
    Action::UseAt(ClassActive::Sic, at)
}

#[test]
fn it_sets_the_companion_on_the_creature_for_stamina_and_a_wait() {
    let mut w = ranger();
    let at = Pos::new(11, 6);
    let foe = foe_at(&mut w, "kobold", at);
    let price = w.price_of(w.state.player, ActionKind::Wait);
    let spent = w.use_class_at(ClassActive::Sic, at, &mut Vec::new());
    assert!(
        matches!(spent, Spent::Turn(p) if p == price),
        "a wait's time"
    );
    assert_eq!(stamina(&w), 5);
    assert_eq!((quarry(&w), order(&w)), (Some(foe), Order::Hunt { at }));
    assert_eq!(savage(&w), 3);
    let player = w.state.player;
    assert_eq!(severity(&w, player, "savage"), None, "the beast's alone");
    let name = &w.state.actors[&pet(&w)].companion().unwrap().name;
    assert_eq!(
        times_said_part(&w, &format!("{name} goes for the kobold's throat.")),
        1
    );
}

#[test]
fn the_oath_pays_for_it_in_blood() {
    use crate::world::classes::{class_active_tests::active_cost, oath_paid_tests::short_at};
    let mut w = ranger();
    let at = Pos::new(11, 6);
    foe_at(&mut w, "kobold", at);
    let short = short_at(&mut w, ClassActive::Sic, at, 2);
    assert_eq!(short, i32::from(active_cost(&w, "sic").amount) - 2);
}

#[test]
fn it_is_refused_with_no_time_and_no_stamina_spent() {
    let mut w = ranger();
    let turn = w.state.turn;
    let check = |w: &mut World, at: Pos, line: &str| {
        w.apply(&sic(at));
        assert!(last(w).contains(line), "{} for {line}", last(w));
        assert_eq!(w.state.turn, turn, "no time for {line}");
        assert_eq!(savage(w), 0, "no Savage for {line}");
        assert_eq!(quarry(w), None, "no hunt for {line}");
    };
    // Nobody there, oneself, out of reach.
    check(&mut w, Pos::new(12, 4), "nothing there");
    check(&mut w, ME, "cannot");
    check(&mut w, Pos::new(7 + 11, 6), "out of range");
    // No one to set it on but itself.
    let at = w.state.actors[&pet(&w)].pos;
    check(&mut w, at, "nothing there");
    assert_eq!(stamina(&w), 10);
    // Short of stamina.
    set_stamina(&mut w, 4);
    check(&mut w, Pos::new(12, 4), "short of breath");
    set_stamina(&mut w, 10);
    // In the retinue it is not here.
    let id = pet(&w);
    in_retinue(&mut w, id);
    check(&mut w, Pos::new(12, 4), "no companion");
    assert_eq!(stamina(&w), 10);
}

#[test]
fn a_creature_not_hostile_may_not_be_its_quarry() {
    let mut w = ranger();
    foe_at(&mut w, "deer", Pos::new(11, 4));
    let turn = w.state.turn;
    w.apply(&sic(Pos::new(11, 4)));
    assert!(last(&w).contains("no quarrel"), "{}", last(&w));
    assert_eq!((w.state.turn, stamina(&w)), (turn, 10));
}

#[test]
fn the_menu_says_when_there_is_no_companion_here() {
    let mut w = ranger();
    let active = crate::ability::Ability::Class(ClassActive::Sic);
    let why = |w: &World| {
        (w.perception().abilities().into_iter())
            .find(|a| a.ability == active)
            .expect("listed")
            .unavailable
    };
    assert_eq!(why(&w), None);
    assert_eq!(
        active.source(),
        crate::ability::Source::Ally,
        "with the orders"
    );
    set_stamina(&mut w, 4);
    assert!(matches!(
        why(&w),
        Some(crate::ability::Unavailable::Short(_))
    ));
    set_stamina(&mut w, 10);
    let id = pet(&w);
    w.state.actors.remove(&id);
    run(&mut w, "wait");
    assert_eq!(why(&w), Some(crate::ability::Unavailable::NoCompanion));
    assert_eq!(
        crate::test_support::english_of(
            w.content(),
            &crate::ability::Unavailable::NoCompanion.reason(w.content())
        ),
        "no companion here"
    );
    assert_eq!(active.reach(w.content()), Some(10));
}

/// The kobold beside the companion set on it: the world, the companion, and the kobold.
fn savage_set() -> (World, ActorId, ActorId) {
    let (w, foe) = set_on_a_kobold();
    let id = pet(&w);
    assert_eq!(savage(&w), 3);
    (w, id, foe)
}

/// One blow of the pet at the kobold, rigged to come to `rolled`: what it came to.
fn bite(w: &mut World, (id, foe): (ActorId, ActorId), rolled: Rolled) -> Strike {
    rig_blow(w, (id, foe), rolled);
    let profile = w.state.actors[&id].melee(w.content());
    let blow = w.attack_with(id, foe, AttackKind::Melee, profile, &mut Vec::new());
    blow.expect("a bite").strike
}

#[test]
fn under_savage_every_hit_is_a_critical_and_spends_a_degree() {
    let (mut w, id, foe) = savage_set();
    bite(&mut w, (id, foe), Rolled::Miss);
    assert_eq!(savage(&w), 3, "a miss spends none");
    // Each hit rigged short of a critical (its confirmation a natural 2).
    for left in [2, 1, 0] {
        let strike = bite(&mut w, (id, foe), Rolled::Hit);
        assert_eq!(strike, Strike::Hit { critical: true });
        assert_eq!(savage(&w), left);
    }
    assert_eq!(severity(&w, id, "savage"), None);
    let strike = bite(&mut w, (id, foe), Rolled::Hit);
    assert_eq!(strike, Strike::Hit { critical: false }, "without Savage");
}

#[test]
fn savage_makes_the_beast_half_again_as_fast() {
    let w = ranger();
    let step = w.price_of(pet(&w), ActionKind::Step);
    let (w, _) = set_on_a_kobold();
    let id = pet(&w);
    assert_eq!(w.price_of(id, ActionKind::Step), (step * 67 + 99) / 100);
    assert!(!w.disturbs_rest(&w.state.actors[&id]));
}

#[test]
fn savage_eases_by_the_minute_with_no_hits() {
    let (mut w, foe) = set_on_a_kobold();
    // Nothing to bite: the kobold gone, the beast called to heel.
    w.state.actors.remove(&foe);
    run(&mut w, "order:follow");
    assert_eq!(savage(&w), 3);
    run(&mut w, "rest:1m wait");
    assert_eq!(savage(&w), 2);
    run(&mut w, "rest:3m wait");
    assert_eq!(savage(&w), 0);
}

/// The companion set on a kobold across the hall with a nearer one beside it: the world, the
/// companion, and the quarry.
fn hunting() -> (World, ActorId, ActorId) {
    let mut w = ranger();
    let id = pet(&w);
    w.state.actors.get_mut(&id).unwrap().pos = Pos::new(7, 5);
    foe_at(&mut w, "kobold", Pos::new(6, 4));
    let far = foe_at(&mut w, "kobold", Pos::new(12, 8));
    w.use_class_at(ClassActive::Sic, Pos::new(12, 8), &mut Vec::new());
    assert_eq!(quarry(&w), Some(far));
    (w, id, far)
}

/// `who` stands at `at`, and the player has looked again.
fn put(w: &mut World, who: ActorId, at: Pos) {
    w.state.actors.get_mut(&who).unwrap().pos = at;
    *w.perception = w.computed_perception();
}

#[test]
fn the_hunt_leaves_a_nearer_foe_for_its_quarry() {
    let (mut w, id, far) = hunting();
    assert!(matches!(w.ally_decides(id), Plan::Step(_)));
    // Beside it, it bites it, the other still at its side.
    put(&mut w, far, Pos::new(8, 6));
    let plan = w.ally_decides(id);
    assert!(
        matches!(plan, Plan::Attack { target, .. } if target == far),
        "{plan:?}"
    );
}

#[test]
fn the_hunts_cell_moves_with_the_quarry_only_where_the_player_sees() {
    let (mut w, id, far) = hunting();
    let there = Pos::new(13, 9);
    put(&mut w, far, there);
    w.ally_decides(id);
    assert_eq!(order(&w), Order::Hunt { at: there });
    // Beyond the shut door, smelled: the beast goes for it, and the cell, which the dumps show,
    // tells the player nothing.
    let beyond = Pos::new(7, 1);
    put(&mut w, id, Pos::new(7, 3));
    put(&mut w, far, beyond);
    assert!(!w.perception.is_visible(beyond));
    w.ally_decides(id);
    assert_eq!(
        (order(&w), quarry(&w)),
        (Order::Hunt { at: there }, Some(far))
    );
}

#[test]
fn a_new_order_ends_the_hunt() {
    let (mut w, _) = set_on_a_kobold();
    run(&mut w, "order:follow");
    assert_eq!((order(&w), quarry(&w)), (Order::Follow, None));
}

#[test]
fn a_hunt_whose_quarry_is_gone_ends_at_its_cell() {
    let (mut w, foe) = set_on_a_kobold();
    w.state.actors.remove(&foe);
    let id = pet(&w);
    w.ally_decides(id);
    assert_eq!(
        order(&w),
        Order::Hunt {
            at: Pos::new(11, 6)
        },
        "on its way there"
    );
    put(&mut w, id, Pos::new(11, 6));
    run(&mut w, "wait");
    assert_eq!((order(&w), quarry(&w)), (Order::Follow, None));
}

#[test]
fn a_hunt_keeps_through_a_save_and_a_replay() {
    let hall = hall().without_noticing();
    let hall = hall.edit(
        "levels/scene.toml",
        "#...................#\n#####",
        "#................k..#\n#####",
    );
    let w = hall.legend('k', "creature = \"ogre\"").world();
    let ogre = first_of(&w, "ogre");
    let (w, loaded) = replays_and_saves(w, "xp:90000000 levelup:auto use:sic:17,9");
    assert_eq!(
        quarry(&w),
        Some(ogre),
        "{:?}",
        crate::test_support::said(&w)
    );
    assert_eq!((quarry(&loaded), order(&loaded)), (quarry(&w), order(&w)));
}

#[test]
fn the_companion_goes_for_a_gate_on_its_own_and_when_set_on_it() {
    // A rift is hostile to the player's side alone.
    for set_on in [false, true] {
        let mut w = ranger();
        let gate = foe_at(&mut w, "rift", Pos::new(11, 6));
        if set_on {
            w.use_class_at(ClassActive::Sic, Pos::new(11, 6), &mut Vec::new());
            assert_eq!(quarry(&w), Some(gate));
        }
        let id = pet(&w);
        put(&mut w, id, Pos::new(10, 6));
        let plan = w.ally_decides(id);
        let struck = matches!(plan, Plan::Attack { target, .. } if target == gate);
        assert!(struck, "set on it {set_on}: {plan:?}");
    }
}
