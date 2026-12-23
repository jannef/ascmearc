//! Grades: the draw, the four rules reads, the types with
//! none, the save and the hash, and the dumps.

use super::*;
use crate::content::CreatureId;
use crate::test_support::CONTENT;
use crate::world::{ActorKind, World};

fn spawn(content: &Content, creature: &str) -> CreatureSpawn {
    CreatureSpawn {
        creature: content.creature_id(creature).expect(creature),
        faction: None,
        alignment: None,
        npc: None,
        pos: crate::geom::Pos::new(1, 1),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    }
}

/// The arena, its creatures made as the run begins.
fn arena() -> World {
    World::new(CONTENT.clone(), "arena", Some(7)).expect("world")
}

/// The grade of a kobold keyed `key` in the run whose grade draw comes to `draw` of `ONE_IN`.
fn graded_on(draw_at: u32) -> i8 {
    let kobold = spawn(&CONTENT, "kobold");
    let seed = crate::test_support::rig_seed("grade/k", |r| r.below(ONE_IN) == draw_at);
    draw(&CONTENT, seed, "k", &kobold)
}

/// A creature is lesser on the lowest of `ONE_IN` draws, greater on the highest, and neither
/// on any between: one in `ONE_IN` each.
#[test]
fn one_draw_in_one_in_is_lesser_and_one_greater() {
    assert_eq!(graded_on(0), -1);
    assert_eq!(graded_on(1), 0);
    assert_eq!(graded_on(ONE_IN - 2), 0);
    assert_eq!(graded_on(ONE_IN - 1), 1);
}

/// The same run and actor draw the same.
#[test]
fn the_same_run_and_actor_draw_the_same_grade() {
    let kobold = spawn(&CONTENT, "kobold");
    for i in 0..50 {
        let key = i.to_string();
        assert_eq!(
            draw(&CONTENT, 11, &key, &kobold),
            draw(&CONTENT, 11, &key, &kobold)
        );
    }
}

#[test]
fn a_unique_character_and_a_type_without_grades_are_never_graded() {
    let mut named = spawn(&CONTENT, "kobold");
    named.npc = Some("someone".into());
    let villager = spawn(&CONTENT, "villager");
    for i in 0..600 {
        assert_eq!(draw(&CONTENT, 3, &i.to_string(), &named), 0);
        assert_eq!(draw(&CONTENT, 3, &i.to_string(), &villager), 0);
    }
}

#[test]
fn uniques_people_mimics_and_animated_things_but_the_blades_have_no_grades() {
    let factions = CONTENT.factions();
    let people = ["peaceful", "merchants"].map(|f| factions.id(f).expect(f));
    let mut ungraded = Vec::new();
    for (i, def) in CONTENT.creature_defs().iter().enumerate() {
        let id = CreatureId(u16::try_from(i).expect("few types"));
        let person = def.faction.is_some_and(|f| people.contains(&f));
        let blade = def.id.starts_with("animated_blade_");
        let none = def.unique
            || def.mimic.is_some()
            || (def.animated.is_some() && !blade)
            || CONTENT.animated_body(id).is_some()
            || person;
        if none {
            assert!(!def.grades, "{} has grades", def.id);
            ungraded.push(def.id.as_str());
        }
    }
    // Every kind the rule names is among them.
    for id in ["villager", "shopkeeper", "fire_drake"] {
        assert!(ungraded.contains(&id), "{id}");
    }
    assert!(
        CONTENT
            .creature_defs()
            .iter()
            .any(|d| d.mimic.is_some() && !d.grades)
    );
    assert!(
        CONTENT
            .creature_defs()
            .iter()
            .any(|d| d.animated.is_some() && !d.grades)
    );
    // The rest have them: a kobold, a rat, a zombie, and every blade (the dread design §13).
    for id in [
        "kobold",
        "rat",
        "zombie",
        "animated_blade_5",
        "animated_blade_20",
    ] {
        let def = CONTENT.creature(CONTENT.creature_id(id).expect(id));
        assert!(def.grades, "{id}");
    }
}

#[test]
fn the_words_are_the_types_else_its_tags_else_small_and_big() {
    let words = |id: &str| {
        let def = CONTENT.creature(CONTENT.creature_id(id).expect(id));
        (word(def, -1), word(def, 0), word(def, 1))
    };
    assert_eq!(words("kobold"), (Some("scrawny"), None, Some("big")));
    assert_eq!(words("zombie"), (Some("withered"), None, Some("ancient")));
    assert_eq!(words("rat"), (Some("small"), None, Some("big")));
    // The blades' are their family's own.
    let blade = (Some("notched"), None, Some("keen"));
    assert_eq!(words("animated_blade_5"), blade);
    assert_eq!(words("animated_blade_20"), blade);
}

#[test]
fn a_grade_changes_hit_points_the_blow_and_speed() {
    let content = crate::test_support::builtin();
    let w = arena();
    let kobold = CONTENT.creature_id("kobold").expect("kobold");
    let plain = (w.state().actors.values())
        .find(|a| a.creature == kobold)
        .expect("a kobold")
        .clone();
    let graded = |grade| {
        let mut a = plain.clone();
        a.edit(&content).grade = grade;
        a
    };
    let (base, greater, lesser) = (graded(0), graded(1), graded(-1));
    let hp = base.max_hp();
    assert_eq!(greater.max_hp(), hp * 125 / 100);
    assert_eq!(lesser.max_hp(), hp * 75 / 100);
    assert_eq!(greater.lasting_max_hp(&CONTENT), hp * 125 / 100);
    let blow = base.melee(&CONTENT);
    assert_eq!(greater.melee(&CONTENT).to_hit, blow.to_hit + 1);
    assert_eq!(greater.melee(&CONTENT).bonus, blow.bonus + 2);
    assert_eq!(lesser.melee(&CONTENT).to_hit, blow.to_hit - 1);
    assert_eq!(lesser.melee(&CONTENT).bonus, blow.bonus - 2);
    let speed = base.speed();
    assert_eq!(greater.speed(), speed * 90 / 100);
    assert_eq!(lesser.speed(), speed * 110 / 100);
}

#[test]
fn the_grade_is_saved_and_hashed() {
    let content = crate::test_support::builtin();
    let w = arena();
    let state = w.state().clone();
    let (&id, plain) = (state.actors.iter())
        .find(|(_, a)| a.kind == ActorKind::Creature && a.grade == 0)
        .expect("an ungraded creature");
    let mut greater = plain.clone();
    greater.edit(&content).grade = 1;
    let text = serde_json::to_string(&greater).expect("json");
    assert!(text.contains("\"grade\":1"), "{text}");
    let back: crate::world::Actor = serde_json::from_str(&text).expect("back");
    assert_eq!(back.grade, 1);
    // The hash tells the two apart.
    let mut changed = state.clone();
    changed
        .actors
        .get_mut(&id)
        .expect("actor")
        .edit(&content)
        .grade = 1;
    let changed = World::from_state(CONTENT.clone(), changed).expect("world");
    let again = World::from_state(CONTENT.clone(), state).expect("world");
    assert_eq!(again.state_hash(), w.state_hash());
    assert_ne!(changed.state_hash(), w.state_hash());
}

#[test]
fn the_actors_dump_and_the_json_say_the_grade() {
    let w = arena();
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Actors);
    for a in w.state().actors.values() {
        let def = CONTENT.creature(a.creature);
        let row = (rows.iter())
            .find(|r| r.starts_with(&format!("#{} ", a.id.0)))
            .expect("a row");
        match word(def, a.grade) {
            Some(word) => assert!(row.contains(&format!("; grade {word};")), "{row}"),
            None => assert!(!row.contains("; grade "), "{row}"),
        }
    }
    assert!(
        rows.iter().any(|r| r.contains("; grade ")),
        "some are graded"
    );
    // The JSON names a seen one's grade in its word.
    let json = crate::dump::json(&w, &[], false);
    let view = w.perception();
    for seen in view.actors() {
        let def = CONTENT.creature(seen.creature);
        let entry = (json["seen_actors"].as_array().expect("seen").iter())
            .find(|v| v["id"] == serde_json::json!(seen.id))
            .expect("seen");
        assert_eq!(entry["grade"].as_str(), word(def, seen.grade), "{entry}");
    }
}

#[test]
fn a_kept_beast_reads_as_ungraded() {
    let content = crate::test_support::builtin();
    let w = arena();
    let mut a = (w.state().actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("a creature")
        .clone();
    a.edit(&content).grade = 1;
    assert_eq!(a.graded(), 1);
    a.edit(&content).rare().ally = Some(crate::world::Ally {
        master: w.state().player,
        source: crate::world::AllySource::Companion(crate::world::CompanionData {
            name: "Snel".into(),
            grade: 1,
            lift: 0,
            scent: None,
            quarry: None,
        }),
        order: crate::world::Order::Follow,
        retinue: false,
        until: None,
        rooted: false,
    });
    assert_eq!(a.graded(), 0);
}
