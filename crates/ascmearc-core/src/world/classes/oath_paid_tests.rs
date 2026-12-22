//! The Oath (`oath_paid.rs`): a paladin who wields it may use an ability paid in stamina
//! with too little, its hit points a point short, which may kill them; and its melee hits build a
//! point of stamina.

use super::class_active_tests::{active_cost, held_stamina, set_stamina, world};
use crate::ability::{Ability, Unavailable};
use crate::action::AttackKind;
use crate::content::{ClassActive, CreatureSpawn};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::test_support::{Noticed, beside, epitaph, said};
use crate::world::*;

/// A paladin with hit points to spare, carrying nothing, `oath` in hand if so (else a plain long
/// sword).
fn paladin(oath: bool) -> World {
    let mut w = world("paladin");
    let content = w.content().clone();
    let sword = match oath {
        true => content.unique("oath").expect("the Oath").stack.clone(),
        false => Stack::new(content.object_id("long_sword").expect("a sword"), 1),
    };
    wielding(&mut w, sword);
    w
}

/// The player with hit points to spare, carrying nothing but `sword`, in hand.
fn wielding(w: &mut World, sword: Stack) {
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).hp_base = 200;
    let hand = content.hand_slots().next().expect("a hand");
    let slots = crate::equipment::slots_taken(&content, sword.object, hand);
    let me = w.player_mut();
    me.edit(&content).inventory.push(sword, &content);
    me.edit(&content).inventory.put_on(&slots, 0, &content);
    let max = w.state.player().max_hp();
    w.player_mut().hp = max - 50;
}

/// Uses `active` at `at` wielding the Oath with `held` stamina: the points it was short, by the
/// hit points paid.
pub(in crate::world) fn short_at(w: &mut World, active: ClassActive, at: Pos, held: u16) -> i32 {
    let oath = w.content().unique("oath").expect("the Oath").stack.clone();
    wielding(w, oath);
    set_stamina(w, held);
    let before = w.state.player().hp;
    let spent = w.use_class_at(active, at, &mut Vec::new());
    assert!(matches!(spent, Spent::Turn(_)), "{:#?}", said(w));
    (before - w.state.player().hp) / hp_per_point(w)
}

fn unavailable(w: &World, active: ClassActive) -> Option<Unavailable> {
    Ability::Class(active).unavailable(w.state.player(), w.content())
}

/// The hit points the wielded Oath takes a point short.
fn hp_per_point(w: &World) -> i32 {
    let content = w.content();
    let oath = content.unique("oath").expect("the Oath");
    match oath.power.as_ref().expect("its power") {
        crate::content::Power::Oath { hp_per_point, .. } => i32::from(*hp_per_point),
        _ => panic!("an Oath"),
    }
}

/// [`paladin`] beside a kobold of many hit points, holding `short` stamina less than a smite
/// costs, smiting it east: the ability alone, no turn of the kobold's.
fn smiting_short(short: u16, hp: Option<i32>) -> World {
    let mut w = paladin(true);
    beside(&mut w, "kobold", Dir::E, 10_000, Noticed::ByPlayer);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost - short);
    if let Some(hp) = hp {
        w.player_mut().hp = hp;
    }
    w.use_class(ClassActive::Smite, Some(Dir::E), &mut Vec::new());
    w
}

#[test]
fn without_the_oath_too_little_stamina_is_too_little() {
    let mut w = paladin(false);
    set_stamina(&mut w, 2);
    let stamina = w.content().resource_id("stamina").expect("stamina");
    assert_eq!(
        unavailable(&w, ClassActive::Smite),
        Some(Unavailable::Short(stamina))
    );
}

#[test]
fn the_oath_pays_what_is_short_in_blood_once_the_ability_is_done() {
    let before = paladin(true).state.player().hp;
    let w = smiting_short(2, None);
    let lines = said(&w);
    let smite = lines.iter().position(|l| l == "You smite!");
    let blood = (lines.iter()).position(|l| l == "You pay the rest of your oath in blood.");
    assert!(smite.is_some() && blood > smite, "{lines:?}");
    assert_eq!(w.state.player().hp, before - 2 * hp_per_point(&w));
}

#[test]
fn the_oath_takes_no_blood_when_enough_is_held() {
    let before = paladin(true).state.player().hp;
    let w = smiting_short(0, None);
    assert_eq!(w.state.player().hp, before);
}

#[test]
fn nothing_protects_the_wielder_paying_may_kill() {
    let w = smiting_short(3, Some(1));
    let death = w.death().expect("the oath took the last of them");
    assert_eq!(death.cause, Some(Cause::Oath));
    assert_eq!(epitaph(w.content(), Cause::Oath), "Paid an oath in blood");
}

#[test]
fn its_melee_hits_build_a_point_of_stamina() {
    for (oath, built) in [(false, 0), (true, 1)] {
        let mut w = paladin(oath);
        let at = w.player_pos();
        let spawn = CreatureSpawn {
            creature: w.content().creature_id("goblin").expect("a goblin"),
            faction: None,
            alignment: None,
            npc: None,
            pos: Pos::new(at.x + 1, at.y),
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        };
        let (content, level) = (w.content.clone(), w.state.current_level.clone());
        let foe =
            crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
        w.state.actors.get_mut(&foe).expect("made").hp = 10_000;
        set_stamina(&mut w, 0);
        let player = w.state.player;
        let mut profile = w.state.player().melee(w.content());
        profile.to_hit += 200;
        let blow = w.attack_with(
            player,
            foe,
            AttackKind::Melee,
            Some(profile),
            &mut Vec::new(),
        );
        assert!(blow.is_some_and(|b| b.strike.is_hit()));
        assert_eq!(held_stamina(&w), Some(built), "the Oath: {oath}");
    }
}
