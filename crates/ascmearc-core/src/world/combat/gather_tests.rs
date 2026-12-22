//! Two unique boots that keep a count on their wearer (`gather.rs`): Lēohtfōt's Momentum,
//! built by steps and spent by a bare-handed blow, and Fǣgerfōt's Gather, every miss
//! against the wearer a point of Dodge until a blow lands.

use crate::action::AttackKind;
use crate::combat::{Blow, Category, Strike};
use crate::object::Stack;
use crate::test_support::{CONTENT, Rolled, blow_label, last_text, rig_each, run, scene};
use crate::world::*;

/// A lit hall: the player at the west end, an adder far down it, and room to step.
const HALL: &str = "
##########################
#@......................a#
##########################";

/// A biter with hit points to spare that never stirs (asleep is not needed: deaf and blind).
const ADDER: &str = r##"
[[creature]]
id = "adder"
level = 1
xp = 1
name = "adder"
glyph = "s"
fg = "#808080"
faction = "vermin"
vision = "normal"
sight = 1
ears = 6
weight = 2000
base_hp = 500
stats = { strength = 10 }
[creature.attack]
damage = "2d4"
name = "bite"
verb = "bites"
"##;

fn world(seed: u64) -> World {
    let hall = scene(HALL)
        .legend('a', "creature = \"adder\"")
        .start("hp = 300");
    let mut w = (hall.file("data/creatures/adder.toml", ADDER).seed(1)).world();
    w.reseed(seed);
    w
}

fn unique(id: &str) -> Stack {
    CONTENT.unique(id).expect(id).stack.clone()
}

/// The player wears `stack` on their feet, and carries nothing else.
fn wear(w: &mut World, stack: Stack) {
    let content = w.content.clone();
    let feet = CONTENT.slot_id("feet").expect("the feet");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .set_stacks(vec![stack], &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).inventory.put_on(&[feet], 0, &content);
}

/// The adder, moved beside the player (east of them).
fn adder_beside(w: &mut World) -> ActorId {
    let player = w.state.player;
    let at = w.player_pos().step(crate::geom::Dir::E);
    let id = (w.state.actors.values())
        .find(|a| a.id != player)
        .map(|a| a.id)
        .expect("the adder");
    w.state.actors.get_mut(&id).expect("the adder").pos = at;
    id
}

fn gathered(w: &World) -> Option<Gathered> {
    w.state.player().rare().gathered
}

fn hit(damage: i32) -> Blow {
    Blow {
        strike: Strike::Hit { critical: false },
        damage,
        kind: None,
    }
}

#[test]
fn each_step_builds_momentum_to_three_and_any_other_action_empties_it() {
    let mut w = world(1);
    let content = w.content.clone();
    wear(&mut w, unique("leohtfot"));
    run(&mut w, "move:E");
    assert_eq!(gathered(&w), Some(Gathered::Momentum(1)));
    run(&mut w, "move:E");
    assert_eq!(gathered(&w), Some(Gathered::Momentum(2)));
    run(&mut w, "move:E move:W move:E");
    assert_eq!(gathered(&w), Some(Gathered::Momentum(3)), "three at most");
    run(&mut w, "wait");
    assert_eq!(gathered(&w), None, "standing still empties it");
    run(&mut w, "move:E");
    assert_eq!(gathered(&w), Some(Gathered::Momentum(1)));
    // Without the boots, nothing builds.
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    run(&mut w, "move:E");
    assert_eq!(gathered(&w), None);
}

#[test]
fn a_bare_handed_hit_adds_a_d6_a_point_and_full_tilt_drives_the_foe_back() {
    let mut w = world(1);
    wear(&mut w, unique("leohtfot"));
    let foe = adder_beside(&mut w);
    let player = w.state.player;
    // Two points: two dice, no tilt.
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(2));
    let blow = w.momentum_blow((player, foe), (AttackKind::Melee, None), hit(5));
    assert!((7..=17).contains(&blow.damage), "{}", blow.damage);
    assert_eq!(gathered(&w), None, "spent");
    assert!(!w.full_tilt(player));
    // Three: three dice, the flurry free, and the foe driven a cell back once the attack ends.
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(3));
    let blow = w.momentum_blow((player, foe), (AttackKind::Melee, None), hit(5));
    assert!((8..=23).contains(&blow.damage), "{}", blow.damage);
    assert!(w.full_tilt(player));
    let at = w.state.actors[&foe].pos;
    w.perceive(&mut Vec::new());
    w.tilt_knock(&mut Vec::new());
    assert_eq!(w.state.actors[&foe].pos, at.step(crate::geom::Dir::E));
    assert!(last_text(&w).contains("driven back"), "{}", last_text(&w));
    assert!(!w.full_tilt(player), "once");
}

#[test]
fn an_armed_blow_a_shot_or_a_miss_adds_nothing() {
    let mut w = world(1);
    let content = w.content.clone();
    wear(&mut w, unique("leohtfot"));
    let foe = adder_beside(&mut w);
    let player = w.state.player;
    // A miss spends it, adds nothing, and drives no one.
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(3));
    let missed = Blow::missed(Some(Category::Dodge));
    let blow = w.momentum_blow((player, foe), (AttackKind::Melee, None), missed);
    assert_eq!(blow, missed);
    assert_eq!(gathered(&w), None);
    let at = w.state.actors[&foe].pos;
    w.tilt_knock(&mut Vec::new());
    assert_eq!(w.state.actors[&foe].pos, at);
    // A shot or a blow with a shield keeps it.
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(3));
    let shot = w.momentum_blow((player, foe), (AttackKind::Ranged, None), hit(5));
    assert_eq!(shot.damage, 5);
    assert_eq!(gathered(&w), Some(Gathered::Momentum(3)));
    // A wielded dagger: nothing either.
    let dagger = Stack::one(CONTENT.object_id("dagger").expect("a dagger"));
    let hand = CONTENT.slot_id("main_hand").expect("the main hand");
    let me = w.player_mut();
    me.edit(&content).inventory.push(dagger, &content);
    me.edit(&content).inventory.put_on(&[hand], 1, &content);
    let armed = w.momentum_blow((player, foe), (AttackKind::Melee, None), hit(5));
    assert_eq!(armed.damage, 5);
}

#[test]
fn a_bump_after_steps_spends_it_in_play() {
    let mut w = world(3);
    wear(&mut w, unique("leohtfot"));
    run(&mut w, "move:E*3");
    assert_eq!(gathered(&w), Some(Gathered::Momentum(3)));
    adder_beside(&mut w);
    let outcomes = run(&mut w, "move:E");
    assert_eq!(gathered(&w), None, "an attack empties it");
    let hit = (outcomes.iter().flat_map(|o| &o.events)).any(|e| {
        matches!(e, crate::action::Event::Attacked { attacker, strike: Some(Strike::Hit { .. }), .. }
            if *attacker == w.state.player)
    });
    // Driven back (it steps up again on its own turn).
    let driven = (w.messages().iter()).any(|m| m.text.contains("driven back"));
    assert_eq!(
        driven, hit,
        "a hit at full tilt drives it back, a miss does not"
    );
    assert!(hit, "seed 3 hits");
}

#[test]
fn full_tilt_pays_for_the_flurry() {
    use crate::world::classes::class_active_tests::{beside, world as class_world};
    let mut w = class_world("ascetic");
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    let feet = CONTENT.slot_id("feet").expect("the feet");
    let boots = w
        .content()
        .unique("leohtfot")
        .expect("Lēohtfōt")
        .stack
        .clone();
    let me = w.player_mut();
    me.edit(&content).inventory.push(boots, &content);
    let at = me.inventory.len() - 1;
    me.edit(&content).inventory.put_on(&[feet], at, &content);
    let stamina = w.content().resource_id("stamina").expect("stamina");
    w.player_mut().rare_mut().resources.set(stamina, 5);
    let kobold = beside(&mut w, "kobold", 500);
    let player = w.state.player;
    let held = |w: &World| {
        w.state
            .player()
            .rare()
            .resources
            .get(stamina)
            .map(|p| p.value)
    };
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(3));
    w.momentum_blow((player, kobold), (AttackKind::Melee, None), hit(1));
    assert!(w.flurry(player, kobold, &mut Vec::new()).is_some());
    assert_eq!(held(&w), Some(5), "the run-up paid");
    // The action over, the next flurry pays its point.
    w.gather_turn(player);
    assert!(w.flurry(player, kobold, &mut Vec::new()).is_some());
    assert_eq!(held(&w), Some(4));
}

#[test]
fn misses_gather_dodge_without_a_cap_until_a_blow_lands() {
    let mut w = world(1);
    let content = w.content.clone();
    wear(&mut w, unique("faegerfot"));
    let player = w.state.player;
    let dodge = |w: &World| w.target_of(player).defence.bonus(Category::Dodge);
    let base = dodge(&w);
    let missed = Some(Blow::missed(Some(Category::Dodge)));
    for _ in 0..30 {
        w.gather_on(player, AttackKind::Melee, missed);
    }
    w.gather_on(player, AttackKind::Ranged, missed);
    w.gather_on(player, AttackKind::Thrown, Some(Blow::missed(None)));
    assert_eq!(gathered(&w), Some(Gathered::Dodge(32)));
    assert_eq!(dodge(&w), base + 32, "no cap, all of it");
    assert_eq!(
        w.perception().own_gathered(),
        Some(crate::perception::OwnGathered::Dodge(32))
    );
    // A spell neither feeds nor breaks it.
    w.gather_on(player, AttackKind::Spell, missed);
    w.gather_on(player, AttackKind::Spell, Some(hit(3)));
    assert_eq!(gathered(&w), Some(Gathered::Dodge(32)));
    // It lasts between fights, through rests and waits.
    run(&mut w, "wait*5");
    assert_eq!(gathered(&w), Some(Gathered::Dodge(32)));
    // A blow that lands, soaked to nothing too, loses it all.
    w.gather_on(player, AttackKind::Melee, Some(Blow::missed(None)));
    w.gather_on(
        player,
        AttackKind::Melee,
        Some(Blow {
            strike: Strike::Soaked,
            damage: 0,
            kind: None,
        }),
    );
    assert_eq!(gathered(&w), None);
    assert_eq!(dodge(&w), base);
    // Taken off, it is gone.
    w.gather_on(player, AttackKind::Melee, missed);
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    run(&mut w, "wait");
    assert_eq!(gathered(&w), None);
}

#[test]
fn a_sneak_attack_that_lands_loses_the_gathering() {
    let mut w = world(1);
    wear(&mut w, unique("faegerfot"));
    let player = w.state.player;
    let adder = adder_beside(&mut w);
    w.player_mut().rare_mut().gathered = Some(Gathered::Dodge(7));
    // A sneak attack that misses keeps it; a plain hit is `gather_on`'s.
    let missed = Blow::missed(Some(Category::Dodge));
    w.ambushed((adder, player), true, Some(missed));
    assert_eq!(gathered(&w), Some(Gathered::Dodge(7)), "missed: kept");
    w.ambushed((adder, player), false, Some(hit(3)));
    assert_eq!(gathered(&w), Some(Gathered::Dodge(7)), "not a sneak attack");
    // One that lands (a spell's too: `ambushed` is the shared path) loses it all.
    w.ambushed((adder, player), true, Some(hit(3)));
    assert_eq!(gathered(&w), None);
}

/// `attacker`'s bare melee blow at `target`, who also wears the Masterpiece: rigged to hit, and
/// the hit to be negated.
fn negated_hit(w: &mut World, attacker: ActorId, target: ActorId) {
    let content = w.content.clone();
    let body = CONTENT.slot_id("body").expect("the body");
    let me = w.state.actors.get_mut(&target).expect("the target");
    let at = me.inventory.len();
    (me.edit(&content).inventory).push(unique("masterpiece"), &content);
    me.edit(&content).inventory.put_on(&[body], at, &content);
    let strike = blow_label(w, attacker, target);
    let negate = format!("negate/{}", w.state.actors.key(target));
    rig_each(
        w,
        &[
            (&strike, &|r| Rolled::Hit.rolls(r)),
            (&negate, &|r| r.chance(50)),
        ],
    );
    let mut profile = w.state.actors[&attacker].melee(&content);
    // Past the mail's Protection.
    profile.bonus += 20;
    let kind = AttackKind::Melee;
    let blow = w.attack_with(attacker, target, kind, Some(profile), &mut Vec::new());
    let by = Some(Category::Armour);
    assert_eq!(blow.expect("a blow").strike, Strike::Missed { by });
}

#[test]
fn a_negated_sneak_attack_adds_to_the_gathering() {
    let mut w = world(1);
    wear(&mut w, unique("faegerfot"));
    let (player, adder) = (w.state.player, adder_beside(&mut w));
    let stunned = CONTENT.status_id("stunned").expect("stunned");
    w.afflict(player, stunned, 1, None, &mut Vec::new());
    w.player_mut().rare_mut().gathered = Some(Gathered::Dodge(7));
    negated_hit(&mut w, adder, player);
    assert_eq!(gathered(&w), Some(Gathered::Dodge(8)));
}

#[test]
fn a_negated_blow_at_full_tilt_drives_no_one_back() {
    let mut w = world(1);
    wear(&mut w, unique("leohtfot"));
    let (player, adder) = (w.state.player, adder_beside(&mut w));
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(3));
    let at = w.state.actors[&adder].pos;
    negated_hit(&mut w, player, adder);
    assert_eq!(gathered(&w), None, "spent, as by any miss");
    w.tilt_knock(&mut Vec::new());
    assert_eq!(w.state.actors[&adder].pos, at);
}

/// The adder's bite at the player in Fǣgerfōt, its attack roll rigged to `natural` (2: a
/// fumble, a miss; 24: a hit): how many points of Dodge are gathered after it.
fn bitten(w: &mut World, natural: i32) -> u16 {
    let (foe, player) = (adder_beside(w), w.state.player);
    let label = format!(
        "fight/strike/{}/{}",
        w.state.actors.key(foe),
        w.state.actors.key(player)
    );
    crate::test_support::rig(w, &label, |r| crate::combat::roll_natural(r) == natural);
    let profile = w.state.actors[&foe].melee(w.content());
    let blow = (w.attack_with(
        foe,
        player,
        AttackKind::Melee,
        Some(profile),
        &mut Vec::new(),
    ))
    .expect("a blow");
    assert_eq!(blow.strike.is_hit(), natural == 24);
    gathered(w).map_or(0, |g| match g {
        Gathered::Dodge(n) => n,
        Gathered::Momentum(_) => panic!("Fǣgerfōt gathers no momentum"),
    })
}

#[test]
fn a_bite_that_misses_gathers_a_point_of_dodge() {
    let mut w = world(5);
    wear(&mut w, unique("faegerfot"));
    assert_eq!(bitten(&mut w, 2), 1);
    assert_eq!(bitten(&mut w, 2), 2);
}

#[test]
fn a_bite_that_lands_resets_what_was_gathered() {
    let mut w = world(5);
    wear(&mut w, unique("faegerfot"));
    bitten(&mut w, 2);
    assert_eq!(bitten(&mut w, 24), 0);
}
