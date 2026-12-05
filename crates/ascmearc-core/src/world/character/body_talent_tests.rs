//! The Vigour, Might, and Finesse talents (#237): each changes the one rule it
//! names, Second wind is an ability with a cooldown, and the prerequisites that ask for any of
//! several weapon skills are checked and said in words.

use crate::ability::{Ability, Unavailable};
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::{Blow, Category, Strike};
use crate::content::{ContentFiles, Factor, StatusId, Trap};
use crate::damage::Damage;
use crate::equipment::Equipment;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last, run, said};
use crate::world::*;

/// A human warrior in the showcase, every score 14.
fn world() -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    set_scores(&mut w, 14);
    w
}

fn set_scores(world: &mut World, score: u8) {
    world.player_mut().stats = Stats::new(PerStat::splat(score), PerStat::splat(40));
}

/// The player takes talent `id`, without a level to pick it at.
fn give(world: &mut World, id: &str) {
    world.player_mut().talents.take(id, None);
}

fn status(world: &World, id: &str) -> StatusId {
    world.content().status_id(id).expect("a status")
}

fn suffers(world: &World, who: ActorId, id: &str) -> bool {
    world.state.actors[&who].effects.has(status(world, id))
}

/// A creature on the player's level.
fn creature(world: &World) -> ActorId {
    let level = world.state.current().id.clone();
    (world.state.actors.values())
        .find(|a| a.id != world.state.player && a.level == level)
        .map(|a| a.id)
        .expect("a creature in the showcase")
}

#[test]
fn fast_healer_heals_resting_half_again_as_fast() {
    let mut w = world();
    let id = w.state.player;
    w.resting = true;
    let resting = w.healing_rate(id);
    give(&mut w, "fast_healer");
    assert_eq!(w.healing_rate(id), resting * 3 / 2, "200 % becomes 300 %");
    w.resting = false;
    assert_eq!(w.healing_rate(id), resting / 2, "awake, nothing changes");
}

#[test]
fn second_wind_gives_hit_points_back_then_winds() {
    let mut w = world();
    run(&mut w, "use:second_wind");
    assert_eq!(last(&w), "You have no second wind to catch.");
    assert!(!(w.perception().abilities().iter()).any(|a| a.ability == Ability::SecondWind));

    give(&mut w, "second_wind");
    let own = |w: &World| {
        (w.perception().abilities().into_iter())
            .find(|a| a.ability == Ability::SecondWind)
            .expect("listed")
    };
    assert_eq!(own(&w).unavailable, None);
    w.player_mut().hp = 1;
    let turn = w.state.turn;
    run(&mut w, "use:second_wind");
    assert!(said(&w).contains(&"You catch your second wind.".to_string()));
    assert_eq!(w.state.player().hp, 9, "1 per level, at least 8");
    assert_eq!(w.state.turn, turn + 1, "it takes a turn");
    let player = w.state.player;
    assert!(suffers(&w, player, "winded"));
    let winded = status(&w, "winded");
    assert_eq!(own(&w).unavailable, Some(Unavailable::While(winded)));
    run(&mut w, "use:second_wind");
    assert_eq!(last(&w), "You are still winded.");
    assert_eq!(w.state.player().hp, 9);
    assert_eq!(w.state.turn, turn + 1, "refused: no time");
    // A quarter of an hour later the breath is back.
    run(&mut w, "wait*151");
    assert!(!suffers(&w, player, "winded"));
    assert_eq!(own(&w).unavailable, None);
}

#[test]
fn poison_resistance_shortens_poison_and_spares_the_scores() {
    let strength = |w: &World| {
        w.state
            .player()
            .effective_stats(w.content())
            .score(Stat::Strength)
    };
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
    give(&mut w, "poison_resistance");
    run(&mut w, "afflict:poisoned*5");
    assert_eq!(strength(&w), 14);
    let mut w = world();
    give(&mut w, "poison_resistance");
    run(&mut w, "afflict:poisoned wait*11");
    assert!(!suffers(&w, player(&w), "poisoned"));
}

#[test]
fn unbowed_halves_what_statuses_take_and_keeps_what_they_give() {
    let strength = |w: &World| {
        w.state
            .player()
            .effective_stats(w.content())
            .score(Stat::Strength)
    };
    let mut w = world();
    run(&mut w, "afflict:exhausted");
    assert_eq!(strength(&w), 13);
    let mut w = world();
    give(&mut w, "unbowed");
    run(&mut w, "afflict:exhausted");
    assert_eq!(strength(&w), 14, "-1 halved toward 0");
    run(&mut w, "resource:rage");
    assert_eq!(strength(&w), 16, "a raise stays whole");
}

#[test]
fn clotting_stanches_big_hits_and_criticals_and_bleeding_stops_sooner() {
    let content = BUILTIN.clone();
    let slashing = content.damage_type_id("slashing");
    let bleeding = |w: &World| {
        let id = status(w, "bleeding");
        w.state.player().effects.get(id).map_or(0, |e| e.severity)
    };
    let hit = |w: &mut World, critical: bool| {
        let player = w.state.player;
        let max = w.state.player().max_hp(w.content());
        let blow = Blow {
            strike: Strike::Hit { critical },
            damage: max / 2,
            kind: slashing,
        };
        w.wounded(player, &blow, None, &mut Vec::new());
    };
    let mut w = world();
    hit(&mut w, false);
    assert_eq!(bleeding(&w), 1, "a big hit bleeds");
    let mut w = world();
    hit(&mut w, true);
    assert_eq!(bleeding(&w), 2, "a critical bleeds more");
    let mut w = world();
    give(&mut w, "clotting");
    hit(&mut w, false);
    assert_eq!(bleeding(&w), 0);
    hit(&mut w, true);
    assert_eq!(bleeding(&w), 1, "a degree less");
    let talents = w.state.player().talent_mods(&content);
    assert_eq!(talents.vigour.eases_every(status(&w, "bleeding"), 60), 30);
}

#[test]
fn strong_constitution_and_fever_proof_are_vigour_talents() {
    let mut w = world();
    give(&mut w, "strong_constitution");
    give(&mut w, "fever_proof");
    let talents = w.state.player().talent_mods(w.content());
    assert_eq!(
        (
            talents.vigour.disease_checks,
            talents.vigour.disease_recovery
        ),
        (2, 1)
    );
}

#[test]
fn strong_constitution_adds_two_to_a_disease_check() {
    let mut w = world();
    let fever = w.content().disease_id("filth_fever").expect("filth fever");
    let stat = w.content().disease(fever).check;
    let before = w.disease_modifier(w.state.player(), stat);
    give(&mut w, "strong_constitution");
    assert_eq!(w.disease_modifier(w.state.player(), stat), before + 2);
}

/// The player, with Fever-proof if `fever_proof`, carrying filth fever (two good checks in a
/// row shake it off) shown, after one of its turns whose check is made (a natural 24): whether
/// they still carry it.
fn after_one_good_check(fever_proof: bool) -> bool {
    let mut w = world();
    if fever_proof {
        give(&mut w, "fever_proof");
    }
    let fever = w.content().disease_id("filth_fever").expect("filth fever");
    assert_eq!(w.content().disease(fever).recovery, 2);
    run(&mut w, "infect:filth_fever");
    let player = w.state.player;
    (w.player_mut().diseases.get_mut(fever))
        .expect("caught")
        .shown = true;
    crate::test_support::rig(&mut w, "disease/turn/player", |r| {
        crate::combat::roll_natural(r) == crate::combat::HIGHEST
    });
    let now = w.time();
    assert!(w.disease_turn(player, fever, now, &mut Vec::new()));
    w.state.player().diseases.has(fever)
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
fn mighty_kick_and_crusher_change_kicks_and_breaker_digs_faster() {
    let mut w = world();
    let content = w.content().clone();
    let kick = |w: &World| w.state.player().kick(&content);
    assert_eq!((kick(&w).damage.max(), kick(&w).penetration), (3, 0));
    give(&mut w, "mighty_kick");
    assert_eq!(kick(&w).damage.max(), 6);
    give(&mut w, "crusher");
    assert_eq!(kick(&w).penetration, 2, "a kick is bludgeoning");
    let talents = w.state.player().talent_mods(&content);
    assert_eq!(
        (talents.delving.door_kick, talents.delving.dig_percent),
        (4, 0)
    );
    give(&mut w, "breaker");
    let talents = w.state.player().talent_mods(&content);
    assert_eq!(
        (talents.delving.door_kick, talents.delving.dig_percent),
        (4, 25)
    );
}

#[test]
fn iron_grip_cheapens_blows_with_two_handed_weapons_only() {
    let mut w = world();
    let content = w.content().clone();
    let id = w.state.player;
    let sword = content.object_id("great_sword").expect("a great sword");
    let dagger = content.object_id("dagger").expect("a dagger");
    let me = w.player_mut();
    me.inventory.push(Stack::one(sword));
    me.inventory.push(Stack::one(dagger));
    let (great, small) = (me.inventory.len() - 2, me.inventory.len() - 1);
    let price = |w: &World, item| {
        w.attack_price(id, ActionKind::Melee, Some(item), AttackSkills::default())
    };
    let (before, light) = (price(&w, great), price(&w, small));
    give(&mut w, "iron_grip");
    assert_eq!(price(&w, great), before * 90 / 100);
    assert_eq!(price(&w, small), light);
}

#[test]
fn a_staggering_blow_staggers_on_a_confirmed_critical_in_melee() {
    let mut w = world();
    let player = w.state.player;
    let foe = creature(&w);
    give(&mut w, "staggering_blow");
    let blow = |critical| Blow {
        strike: Strike::Hit { critical },
        damage: 1,
        kind: None,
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
    w.state
        .actors
        .get_mut(&foe)
        .expect("foe")
        .effects
        .remove(staggered);
    assert_eq!(wait, w.price_of(foe, ActionKind::Wait) * 3 / 2);
}

#[test]
fn pack_mule_raises_the_burden_cap_on_dexterity() {
    let mut w = world();
    set_scores(&mut w, 20);
    w.player_mut().equipment = Equipment::default();
    let content = w.content().clone();
    let dex = |w: &World| {
        (w.state.player().defence(&content, Burden::Strained, None)).bonus(Category::Dexterity)
    };
    assert_eq!(dex(&w), 1, "Strained caps it at +1");
    give(&mut w, "pack_mule");
    assert_eq!(dex(&w), 2);
}

/// The world with a pit next to the player; returns the way to it.
fn beside_a_pit(w: &mut World) -> Dir {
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
                && w.state.actor_at(&level.id, to).is_none()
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
    // Without it, the pit catches them.
    let mut w = world();
    let dir = beside_a_pit(&mut w);
    run(&mut w, &format!("move:{dir}"));
    assert!(!said(&w).iter().any(|m| m.contains("step lightly")));
    // Another trap: a Dexterity check (this nimble a character makes it).
    let mut w = world();
    set_scores(&mut w, 40);
    give(&mut w, "light_step");
    let dir = beside_a_trap(&mut w, "arrow");
    let hp = w.state.player().hp;
    run(&mut w, &format!("move:{dir}"));
    assert_eq!(last(&w), "You step lightly off an arrow trap.");
    assert_eq!(w.state.player().hp, hp);
    let at = w.player_pos();
    assert!(w.state.current().traps[&at].known, "found");
    // Pits never catch them, however clumsy.
    let mut w = world();
    set_scores(&mut w, 3);
    give(&mut w, "light_step");
    let dir = beside_a_pit(&mut w);
    run(&mut w, &format!("move:{dir}"));
    assert_eq!(last(&w), "You step lightly off a pit.");
}

#[test]
fn quick_makes_the_player_quicker_once() {
    // The talent's percent is read in `Actor::speed` only (#581): the energy gained per second
    // rises by exactly the stated percent, and prices stay what they were.
    let mut w = world();
    let id = w.state.player;
    let speed = |w: &World| w.state.player().speed(&w.content);
    let wait = w.price_of(id, ActionKind::Wait);
    let base = speed(&w);
    give(&mut w, "quick");
    assert_eq!(speed(&w), base * 105 / 100);
    assert_eq!(w.price_of(id, ActionKind::Wait), wait);
    // Creatures have no talents: unchanged.
    let rat = (w.state.actors.iter())
        .find(|(a, _)| **a != id)
        .map(|(_, a)| a.clone())
        .expect("a creature");
    assert_eq!(
        rat.speed(&w.content),
        w.content.creature(rat.creature).speed
    );
}

#[test]
fn deflect_missiles_dodges_missiles_and_evasion_halves_bursts() {
    let mut w = world();
    let id = w.state.player;
    let dodge = |w: &World, missile| w.target_against(id, missile).defence.bonus(Category::Dodge);
    let (plain, shot) = (dodge(&w, false), dodge(&w, true));
    assert_eq!(plain, shot);
    give(&mut w, "deflect_missiles");
    assert_eq!((dodge(&w, false), dodge(&w, true)), (plain, plain + 2));
    let fire = w.content().damage_type_id("fire");
    assert_eq!(w.evaded(id, Damage::new(11, fire)).amount, 11);
    give(&mut w, "evasion");
    assert_eq!(w.evaded(id, Damage::new(11, fire)).amount, 5);
}

#[test]
fn free_blow_talents_switch_their_blows_on() {
    let mut w = world();
    for id in ["cleave", "great_cleave", "riposte", "opportunist"] {
        give(&mut w, id);
    }
    let blows = w.free_blows_of(w.state.player());
    assert!(blows.cleave && blows.great_cleave && blows.riposte && blows.opportunist);
}

#[test]
fn a_prerequisite_may_ask_for_any_of_several_weapon_skills() {
    let mut w = world();
    let spec = w.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(w.content(), spec);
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

#[test]
fn every_talent_of_the_three_trees_loads_with_its_effects() {
    let files = ContentFiles::builtin();
    let content = Content::load(&files).expect("content");
    let book = content.talents();
    let count = |tree: &str| book.of_tree(book.tree_id(tree).expect("tree")).count();
    // The design's 28, Battle trance and Inner calm (the class resources, R5) among them,
    // stamina's Deep lungs (#560), protection's Armour-breaker (#563), stat training's Hard
    // training (#562), the chests' Deft breaker, and potions' Lasting draughts (#567), the mimics' Slick, and the berserker's Wild guard (#680),
    // surprise's Hair trigger (#687, cut again in #2650), and stat training's Late bloomer (#726);
    // less the cull's
    // Second breath, Bellows, and Gifted (#774), and Deft breaker and Slick, merged into
    // Lockbreaker and Chest-wise of the delver tree (#775), Hard training and Late bloomer,
    // whose marks no one sees (#791), Second blade's rend (#965), and Nimble, folded into the
    // burden line (#1198).
    assert_eq!(count("vigour") + count("might") + count("finesse"), 31);
}
