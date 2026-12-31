//! The Vigour, Might, and Finesse talents: each changes the one rule it
//! names, Vigour is an ability with a cooldown, and the prerequisites that ask for any of
//! several weapon skills are checked and said in words.

use crate::ability::{Ability, Unavailable};
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::{Blow, Category, Strike};
use crate::content::{StatusId, Trap};
use crate::damage::Damage;
use crate::equipment::Equipment;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last, run, said, take};
use crate::world::test_actors::{Noticed, spawn_at};
use crate::world::turn::scratch::Long;
use crate::world::*;

/// A human warrior in the showcase, every score 14.
fn world() -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    set_scores(&mut w, 14);
    w
}

fn set_scores(world: &mut World, score: u8) {
    world.edit_player().stats = Stats::new(PerStat::splat(score), PerStat::splat(40));
}

fn status(world: &World, id: &str) -> StatusId {
    world.content().status_id(id).expect("a status")
}

fn suffers(world: &World, who: ActorId, id: &str) -> bool {
    world.state.actors[&who].effects.has(status(world, id))
}

/// A creature on the player's level.
fn creature(world: &World) -> ActorId {
    let level = *world.state.current().id();
    (world.state.actors.values())
        .find(|a| a.id != world.state.player && a.level == level)
        .map(|a| a.id)
        .expect("a creature in the showcase")
}

#[test]
fn fast_healer_heals_resting_half_again_as_fast() {
    let mut w = world();
    let id = w.state.player;
    w.action.long = Long::Rest;
    let resting = w.healing_rate(id);
    take(&mut w, "fast_healer");
    assert_eq!(w.healing_rate(id), resting * 3 / 2, "200 % becomes 300 %");
    w.action.long = Long::None;
    assert_eq!(w.healing_rate(id), resting / 2, "awake, nothing changes");
}

#[test]
fn vigour_gives_hit_points_back_then_winds() {
    let mut w = world();
    run(&mut w, "use:vigour");
    assert_eq!(last(&w), "You have no such ability.");
    assert!(!(w.perception().abilities().iter()).any(|a| a.ability == Ability::Vigour));

    take(&mut w, "vigour");
    let own = |w: &World| {
        (w.perception().abilities().into_iter())
            .find(|a| a.ability == Ability::Vigour)
            .expect("listed")
    };
    assert_eq!(own(&w).unavailable, None);
    w.player_mut().hp = 1;
    let turn = w.state.turn;
    run(&mut w, "use:vigour");
    assert!(said(&w).contains(&"Fresh vigour fills you.".to_string()));
    assert_eq!(w.state.player().hp, 9, "1 per level, at least 8");
    assert_eq!(w.state.turn, turn + 1, "it takes a turn");
    let player = w.state.player;
    assert!(suffers(&w, player, "winded"));
    let winded = status(&w, "winded");
    assert_eq!(own(&w).unavailable, Some(Unavailable::While(winded)));
    run(&mut w, "use:vigour");
    assert_eq!(last(&w), "You are still winded.");
    assert_eq!(w.state.player().hp, 9);
    assert_eq!(w.state.turn, turn + 1, "refused: no time");
}

#[test]
fn the_breath_is_back_as_winded_wears_off() {
    let mut w = world();
    take(&mut w, "vigour");
    run(&mut w, "use:vigour");
    let winded = status(&w, "winded");
    let me = w.state.player;
    let unavailable = |w: &World| {
        let own = w.perception().abilities().into_iter();
        own.filter(|a| a.ability == Ability::Vigour)
            .map(|a| a.unavailable)
            .collect::<Vec<_>>()
    };
    assert_eq!(unavailable(&w), [Some(Unavailable::While(winded))]);
    // A quarter of an hour.
    let now = w.state.time;
    w.pass_time(std::iter::once(me), now, 15 * 60, &mut Vec::new());
    assert!(!suffers(&w, me, "winded"));
    w.perceive(&mut Vec::new());
    assert_eq!(unavailable(&w), [None]);
}

#[test]
fn poison_resistance_shortens_poison_and_spares_the_scores() {
    let strength = |w: &World| w.state.player().effective_stats().score(Stat::Strength);
    let player = |w: &World| w.state.player;
    // Strong poison lowers Strength; poisoned once, it lasts its two minutes.
    let mut w = world();
    run(&mut w, "afflict:poisoned*5");
    assert!(strength(&w) < 14);
    let mut w = world();
    run(&mut w, "afflict:poisoned wait*11");
    assert!(
        suffers(&w, player(&w), "poisoned"),
        "66 s in, still poisoned"
    );
    // With the talent: not weakened, and it wears off twice as fast.
    let mut w = world();
    take(&mut w, "poison_resistance");
    run(&mut w, "afflict:poisoned*5");
    assert_eq!(strength(&w), 14);
    let mut w = world();
    take(&mut w, "poison_resistance");
    run(&mut w, "afflict:poisoned wait*11");
    assert!(!suffers(&w, player(&w), "poisoned"));
}

#[test]
fn unbowed_halves_what_statuses_take_and_keeps_what_they_give() {
    let strength = |w: &World| w.state.player().effective_stats().score(Stat::Strength);
    let mut w = world();
    run(&mut w, "afflict:exhausted");
    assert_eq!(strength(&w), 13);
    let mut w = world();
    take(&mut w, "unbowed");
    run(&mut w, "afflict:exhausted");
    assert_eq!(strength(&w), 14, "-1 halved toward 0");
    run(&mut w, "resource:rage");
    assert_eq!(strength(&w), 16, "a raise stays whole");
}

#[test]
fn clotting_stanches_a_big_hit_and_bleeding_stops_sooner() {
    let content = BUILTIN.clone();
    let mut w = world();
    take(&mut w, "clotting");
    let blow = Blow {
        strike: Strike::Hit { critical: false },
        damage: w.state.player().max_hp() / 2,
        kind: content.damage_type_id("slashing"),
        ..Blow::missed(None)
    };
    w.wounded(w.state.player, &blow, None, &mut Vec::new());
    assert!(!w.state.player().effects.has(status(&w, "bleeding")));
    let talents = w.state.player().talent_mods(&content);
    assert_eq!(talents.vigour.eases_every(status(&w, "bleeding"), 60), 30);
}

#[test]
fn strong_constitution_adds_two_to_a_disease_check() {
    let mut w = world();
    let fever = w.content().disease_id("filth_fever").expect("filth fever");
    let stat = w.content().disease(fever).check;
    let before = w.disease_modifier(w.state.player(), stat);
    take(&mut w, "strong_constitution");
    assert_eq!(w.disease_modifier(w.state.player(), stat), before + 2);
}

/// The player, with Fever-proof if `fever_proof`, carrying filth fever (two good checks in a
/// row shake it off) shown, after one of its turns whose check is made (a natural 24): whether
/// they still carry it.
fn after_one_good_check(fever_proof: bool) -> bool {
    let mut w = world();
    if fever_proof {
        take(&mut w, "fever_proof");
    }
    let fever = w.content().disease_id("filth_fever").expect("filth fever");
    assert_eq!(w.content().disease(fever).recovery, 2);
    run(&mut w, "infect:filth_fever");
    let player = w.state.player;
    (w.player_mut()
        .rare_held_mut()
        .and_then(|r| r.diseases.get_mut(fever)))
    .expect("caught")
    .shown = true;
    crate::test_support::rig(&mut w, "disease/turn/player", |r| {
        crate::combat::roll_natural(r) == crate::combat::HIGHEST
    });
    let now = w.time();
    assert!(w.disease_turn(player, fever, now, &mut Vec::new()));
    w.state.player().rare().diseases.has(fever)
}

#[test]
fn fever_proof_shakes_off_a_two_check_disease_after_one() {
    assert!(!after_one_good_check(true));
}

#[test]
fn without_fever_proof_one_good_check_leaves_it() {
    assert!(after_one_good_check(false));
}

#[test]
fn a_mighty_kick_strikes_harder_and_forces_doors() {
    let mut w = world();
    let most = |w: &World| w.state.player().kick(w.content()).damage.max();
    let (kick, force) = (most(&w), w.kick_force(w.state.player));
    take(&mut w, "mighty_kick");
    assert!(most(&w) > kick);
    assert!(w.kick_force(w.state.player) > force);
}

#[test]
fn a_crushers_kick_drives_through_protection() {
    let mut w = world();
    let penetration = |w: &World| w.state.player().kick(w.content()).penetration;
    let plain = penetration(&w);
    take(&mut w, "crusher");
    assert_eq!(penetration(&w), plain + 2, "a kick is bludgeoning");
}

#[test]
fn iron_grip_cheapens_blows_with_two_handed_weapons_only() {
    let mut w = world();
    let content = w.content().clone();
    let id = w.state.player;
    let sword = content.object_id("great_sword").expect("a great sword");
    let dagger = content.object_id("dagger").expect("a dagger");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::one(sword), &content);
    me.edit(&content)
        .inventory
        .push(Stack::one(dagger), &content);
    let (great, small) = (me.inventory.len() - 2, me.inventory.len() - 1);
    let price = |w: &World, item| {
        w.attack_price(id, ActionKind::Melee, Some(item), AttackSkills::default())
    };
    let (before, light) = (price(&w, great), price(&w, small));
    take(&mut w, "iron_grip");
    assert_eq!(price(&w, great), before * 90 / 100);
    assert_eq!(price(&w, small), light);
}

#[test]
fn a_staggering_blow_staggers_on_a_confirmed_critical_in_melee() {
    let mut w = world();
    let player = w.state.player;
    let foe = creature(&w);
    take(&mut w, "staggering_blow");
    let blow = |critical| Blow {
        strike: Strike::Hit { critical },
        damage: 1,
        kind: None,
        ..Blow::missed(None)
    };
    w.after_blow(
        player,
        foe,
        AttackKind::Ranged,
        (&blow(true), &[]),
        &mut Vec::new(),
    );
    assert!(!suffers(&w, foe, "staggered"), "a shot does not");
    w.after_blow(
        player,
        foe,
        AttackKind::Melee,
        (&blow(false), &[]),
        &mut Vec::new(),
    );
    assert!(!suffers(&w, foe, "staggered"), "a plain hit does not");
    w.after_blow(
        player,
        foe,
        AttackKind::Melee,
        (&blow(true), &[]),
        &mut Vec::new(),
    );
    assert!(suffers(&w, foe, "staggered"));
    // Staggered, its next action costs half again as much.
    let wait = w.price_of(foe, ActionKind::Wait);
    let staggered = status(&w, "staggered");
    w.edit_actor(foe).expect("foe").effects.remove(staggered);
    assert_eq!(wait, w.price_of(foe, ActionKind::Wait) * 3 / 2);
}

#[test]
fn pack_mule_raises_the_burden_cap_on_dexterity() {
    let mut w = world();
    let content = w.content.clone();
    set_scores(&mut w, 20);
    w.edit_player()
        .inventory
        .set_equipment(Equipment::default(), &content);
    let content = w.content().clone();
    let dex = |w: &World| {
        (w.state.player().defence(&content, Burden::Strained)).bonus(Category::Dexterity)
    };
    assert_eq!(dex(&w), 1, "Strained caps it at +1");
    take(&mut w, "pack_mule");
    assert_eq!(dex(&w), 2);
}

/// The world with a pit next to the player; returns the way to it.
pub(super) fn beside_a_pit(w: &mut World) -> Dir {
    beside_a_trap(w, "pit")
}

fn beside_a_trap(w: &mut World, id: &str) -> Dir {
    let content = w.content().clone();
    let here = w.player_pos();
    let level = w.state.current();
    let dir = (Dir::ALL.into_iter())
        .find(|d| {
            let to = here.step(*d);
            level.is_walkable(&content, to)
                && w.state.actor_at(level.id(), to).is_none()
                && !level.traps.contains_key(&to)
        })
        .expect("room to step");
    let kind = content.trap_id(id).expect("a trap");
    let trap = Trap::new(kind, content.trap(kind), false, None);
    w.state.current_mut().traps.insert(here.step(dir), trap);
    dir
}

#[test]
fn light_step_keeps_traps_from_going_off_under_the_player() {
    let sprung = |w: &mut World, dir: Dir| {
        let events = run(w, &format!("move:{dir}")).remove(0).events;
        events.iter().any(|e| matches!(e, Event::TrapSprung { .. }))
    };
    // Without it, the pit catches them.
    let mut w = world();
    set_scores(&mut w, 3);
    let dir = beside_a_pit(&mut w);
    assert!(sprung(&mut w, dir));
    // Another trap: a Dexterity check (this nimble a character makes it).
    let mut w = world();
    set_scores(&mut w, 40);
    take(&mut w, "light_step");
    let dir = beside_a_trap(&mut w, "arrow");
    let hp = w.state.player().hp;
    assert!(!sprung(&mut w, dir));
    assert_eq!(last(&w), "You step lightly off an arrow trap.");
    assert_eq!(w.state.player().hp, hp);
    let at = w.player_pos();
    assert!(w.state.current().traps[&at].known, "found");
    // Pits never catch them, however clumsy.
    let mut w = world();
    set_scores(&mut w, 3);
    take(&mut w, "light_step");
    let dir = beside_a_pit(&mut w);
    assert!(!sprung(&mut w, dir));
    assert_eq!(last(&w), "You step lightly off a pit.");
}

#[test]
fn light_step_keeps_a_pit_from_a_creature_too() {
    for talent in [None, Some("light_step")] {
        let mut w = world();
        let dir = beside_a_pit(&mut w);
        let at = w.player_pos().step(dir);
        let kobold = spawn_at(&mut w, "kobold", at, 10, Noticed::Each);
        if let Some(talent) = talent {
            let content = w.content.clone();
            let me = w.state.actors.get_mut(&kobold).expect("the kobold");
            me.take_talent(&content, talent, None);
        }
        let mut events = Vec::new();
        w.step_onto_trap(at, kobold, &mut events);
        let sprung = (events.iter()).any(|e| matches!(e, Event::TrapSprung { .. }));
        assert_eq!(sprung, talent.is_none(), "{talent:?}");
        let known = w.state.current().traps[&at].known;
        assert!(sprung || !known, "the player learns nothing of it");
    }
}

#[test]
fn quick_makes_the_player_quicker_once() {
    // The talent's percent is read in `Actor::speed` only: the energy gained per second
    // rises by exactly the stated percent, and prices stay what they were.
    let mut w = world();
    let id = w.state.player;
    let speed = |w: &World| w.state.player().speed();
    let wait = w.price_of(id, ActionKind::Wait);
    let base = speed(&w);
    take(&mut w, "quick");
    assert_eq!(speed(&w), base * 105 / 100);
    assert_eq!(w.price_of(id, ActionKind::Wait), wait);
}

#[test]
fn deflect_missiles_dodges_missiles_and_evasion_halves_bursts() {
    let mut w = world();
    let id = w.state.player;
    let dodge = |w: &World, missile| w.target_against(id, missile).defence.bonus(Category::Dodge);
    let (plain, shot) = (dodge(&w, false), dodge(&w, true));
    assert_eq!(plain, shot);
    take(&mut w, "deflect_missiles");
    assert_eq!((dodge(&w, false), dodge(&w, true)), (plain, plain + 2));
    let fire = w.content().damage_type_id("fire");
    assert_eq!(w.evaded(id, Damage::new(11, fire)).amount, 11);
    take(&mut w, "evasion");
    assert_eq!(w.evaded(id, Damage::new(11, fire)).amount, 5);
}

#[test]
fn a_prerequisite_may_ask_for_any_of_several_weapon_skills() {
    let mut w = world();
    let factor = w.experience_factor();
    let need = w.content().experience().threshold_for(3, factor);
    run(&mut w, &format!("xp:{need}"));
    // A warrior starts with some weapon skills; none of them at 30 yet.
    let table = w.content().weapon_skills().clone();
    w.player_mut().weapon_skills = Default::default();
    run(&mut w, "talent:cleave");
    assert_eq!(
        last(&w),
        "You cannot take Cleave: you need a melee or unarmed weapon skill 30."
    );
    run(&mut w, "talent:crusher");
    assert_eq!(
        last(&w),
        "You cannot take Crusher: you need Maces and clubs or Unarmed 30."
    );
    let axes = table.id("axes").expect("axes");
    w.player_mut().weapon_skills.raise(axes, 30);
    run(&mut w, "talent:cleave");
    assert_eq!(last(&w), "You learn Cleave.");
}
