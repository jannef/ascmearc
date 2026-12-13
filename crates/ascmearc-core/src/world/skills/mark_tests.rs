//! Survival's Mark (#3146; `world/skills/mark.rs`, `data/rules/mark.toml`): offered from the
//! rules' `from`; a marked foe's bonus to hit and damage, the player's and, from the `allies`
//! rung of Handle animal, their allies'; the oldest mark ending past the count; the cost by
//! Survival; Fēolaga's arrow marking for nothing.

use crate::ability::Ability;
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::{Blow, Profile, Strike};
use crate::content::{BASE_TURN, CreatureSpawn, MarkingRules, price};
use crate::geom::Pos;
use crate::perception::Perception;
use crate::skills::Trained;
use crate::test_support::CONTENT as BUILTIN;
use crate::world::*;

/// A kitted human ranger in the showcase's lit, open hall (seed 7), their companion beside them,
/// Survival at `survival`; holding Fēolaga when `bow`.
fn ranger(survival: u16, bow: bool) -> World {
    let spec: CharacterSpec = "human,male,ranger".parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "healthy".into()]);
    let mut w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    skill_at(&mut w, "survival", survival);
    if bow {
        let content = w.content().clone();
        let me = w.player_mut();
        me.edit(&content).inventory.push(
            content.unique("feolaga").expect("Fēolaga").stack.clone(),
            &content,
        );
        let item = me.inventory.len() - 1;
        let slot = content.slot_id("missile_weapon").expect("slot");
        let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
        me.edit(&content).inventory.put_on(&taken, item, &content);
    }
    w
}

/// The player's skill `id` set to `value`, trained.
fn skill_at(w: &mut World, id: &str, value: u16) {
    let skill = w.content().skill_id(id).expect("a skill");
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((
        skill,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
}

fn rules(w: &World) -> MarkingRules {
    w.content().mark().expect("marking is in the game").clone()
}

/// A kobold at `p` on the current level, with hit points to spare, seen.
fn kobold_at(w: &mut World, p: Pos) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("kobold").expect("a kobold"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let foe = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    w.state.actors.get_mut(&foe).unwrap().hp = 100_000;
    *w.perception = Perception::compute(&w.state, &w.content, &mut w.lights);
    foe
}

fn marked(w: &World, id: ActorId) -> bool {
    w.state.actors[&id].effects.has(rules(w).status)
}

/// The player marks the creature at `at`.
fn mark(w: &mut World, at: Pos) -> Spent {
    w.mark(at, &mut Vec::new())
}

fn base() -> Profile {
    Profile::melee(
        &crate::combat::Attack::unarmed(None),
        &crate::stats::Stats::default(),
    )
}

/// What the mark adds to `attacker`'s attack at `target`: (to hit, damage).
fn bonus(w: &World, attacker: ActorId, target: ActorId) -> (i32, i32) {
    let p = w.marked_blow(attacker, target, base());
    (p.to_hit - base().to_hit, p.bonus - base().bonus)
}

#[test]
fn marking_at_the_least_survival_gives_the_bonus_to_hit_and_damage() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, Pos::new(11, 15));
    let player = w.state.player;
    assert_eq!(bonus(&w, player, foe), (0, 0), "unmarked");
    assert!(matches!(mark(&mut w, Pos::new(11, 15)), Spent::Turn(_)));
    let b = rules(&w).bonus_at(30);
    assert!(b > 0);
    assert_eq!(bonus(&w, player, foe), (b, b));
}

#[test]
fn below_the_least_survival_it_is_not_offered() {
    let content = BUILTIN.clone();
    let from = content.mark().expect("marking").from;
    let below = ranger(from - 1, false);
    assert!(!Ability::Mark.had_by(below.state.player(), &content));
    let at = ranger(from, false);
    assert!(Ability::Mark.had_by(at.state.player(), &content));
}

#[test]
fn an_allys_attack_gets_the_bonus_only_from_the_handle_animal_rung() {
    let mut w = ranger(30, false);
    let (_, from) = rules(&w).allies;
    let pet = w.companion().expect("a companion");
    let foe = kobold_at(&mut w, Pos::new(11, 15));
    mark(&mut w, Pos::new(11, 15));
    skill_at(&mut w, "handle_animal", from - 1);
    assert_eq!(bonus(&w, pet, foe), (0, 0));
    skill_at(&mut w, "handle_animal", from);
    let b = rules(&w).bonus_at(30);
    assert_eq!(bonus(&w, pet, foe), (b, b));
}

#[test]
fn a_mark_past_the_count_ends_the_oldest() {
    let mut w = ranger(30, false);
    assert_eq!(w.marks_held(), 1);
    let first = kobold_at(&mut w, Pos::new(11, 15));
    let second = kobold_at(&mut w, Pos::new(11, 17));
    mark(&mut w, Pos::new(11, 15));
    mark(&mut w, Pos::new(11, 17));
    assert!(!marked(&w, first), "the oldest ended");
    assert!(marked(&w, second));
    assert_eq!(w.state.marks, [second]);
}

#[test]
fn the_cost_falls_with_survival() {
    let price_at = |survival| {
        let mut w = ranger(survival, false);
        kobold_at(&mut w, Pos::new(11, 15));
        let spent = mark(&mut w, Pos::new(11, 15));
        let player = w.state.player;
        let cost = rules(&w).cost_at(survival);
        assert_eq!(
            spent,
            Spent::Turn(w.burdened(player, price(cost, BASE_TURN)))
        );
        spent
    };
    let (low, high) = (price_at(30), price_at(90));
    let (Spent::Turn(low), Spent::Turn(high)) = (low, high) else {
        panic!("both take time");
    };
    assert!(high < low, "{high} < {low}");
}

#[test]
fn feolagas_hit_marks_for_nothing() {
    // Below Mark's least Survival, Fēolaga's arrow marks all the same, taking no time.
    let mut w = ranger(0, true);
    let foe = kobold_at(&mut w, Pos::new(11, 15));
    let (time, energy) = (w.state.time, w.state.player().energy);
    let hit = Blow {
        strike: Strike::Hit { critical: false },
        damage: 1,
        kind: None,
    };
    let player = w.state.player;
    w.mark_struck(
        (player, foe),
        AttackKind::Ranged,
        Some(hit),
        &mut Vec::new(),
    );
    assert!(marked(&w, foe));
    assert_eq!((w.state.time, w.state.player().energy), (time, energy));
}

#[test]
fn feolaga_adds_its_extra_marks_to_the_count() {
    let with = ranger(30, true);
    let without = ranger(30, false);
    assert!(with.marks_held() > without.marks_held());
}

#[test]
fn a_mark_shows_on_a_creature_the_player_sees() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, Pos::new(11, 15));
    mark(&mut w, Pos::new(11, 15));
    w.perceive(&mut Vec::new());
    let status = rules(&w).status;
    assert!(w.perception().effects_of(foe).any(|s| s == status));
}

#[test]
fn leaving_the_level_ends_every_mark() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, Pos::new(11, 15));
    mark(&mut w, Pos::new(11, 15));
    w.travel("depths:1", None).expect("down");
    assert!(!marked(&w, foe));
    assert!(w.state.marks.is_empty());
}

#[test]
fn feolagas_mark_on_an_unseen_creature_is_silent() {
    let mut w = ranger(0, true);
    let unseen = (0..40)
        .flat_map(|y| (0..80).map(move |x| Pos::new(x, y)))
        .find(|&p| !w.perception.sees_actors_at(p))
        .expect("a cell out of sight");
    let foe = kobold_at(&mut w, unseen);
    assert!(!w.perception.sees_actors_at(unseen));
    let hit = Blow {
        strike: Strike::Hit { critical: false },
        damage: 1,
        kind: None,
    };
    let player = w.state.player;
    w.mark_struck(
        (player, foe),
        AttackKind::Ranged,
        Some(hit),
        &mut Vec::new(),
    );
    assert!(marked(&w, foe), "marked all the same");
    assert!(w.news.is_empty(), "{:?}", w.news);
}
