//! Grades: the draw, the four rules reads, the types with
//! none, the save and the hash, and the dumps.

use super::*;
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

/// The grade of `spawn` in the run whose grade draw for it comes to `at` of `ONE_IN`.
fn graded_on(spawn: &CreatureSpawn, at: u32) -> i8 {
    let seed = crate::test_support::rig_seed("grade/k", |r| r.below(ONE_IN) == at);
    draw(&CONTENT, seed, "k", spawn)
}

/// A creature is lesser on the lowest of `ONE_IN` draws, greater on the highest, and neither
/// on any between: one in `ONE_IN` each. A unique character and a type without grades are
/// neither on every one.
#[test]
fn one_draw_in_one_in_is_lesser_and_one_greater() {
    let kobold = spawn(&CONTENT, "kobold");
    let mut named = kobold.clone();
    named.npc = Some("someone".into());
    let villager = spawn(&CONTENT, "villager");
    for (at, grade) in [(0, -1), (1, 0), (ONE_IN - 2, 0), (ONE_IN - 1, 1)] {
        assert_eq!(graded_on(&kobold, at), grade, "draw {at}");
        assert_eq!(graded_on(&named, at), 0, "named, draw {at}");
        assert_eq!(graded_on(&villager, at), 0, "a villager, draw {at}");
    }
}

#[test]
fn uniques_people_mimics_and_animated_things_but_the_blades_have_no_grades() {
    let factions = CONTENT.factions();
    let people = ["peaceful", "merchants"].map(|f| factions.id(f).expect(f));
    let mut found = [0; 5];
    for def in CONTENT.creature_defs() {
        let blade = def.id.starts_with("animated_blade_");
        let ungraded = [
            def.unique,
            def.mimic.is_some(),
            def.animated.is_some() && !blade,
            def.faction.is_some_and(|f| people.contains(&f)),
        ];
        assert!(
            !ungraded.contains(&true) || !def.grades,
            "{} has grades",
            def.id
        );
        assert!(!blade || def.grades, "{}", def.id);
        for (n, is) in found.iter_mut().zip(ungraded.into_iter().chain([blade])) {
            *n += usize::from(is);
        }
    }
    assert!(!found.contains(&0), "every kind is among them: {found:?}");
}

#[test]
fn the_words_are_the_types_own_else_its_tags_else_small_and_big() {
    let own = ["scrawny", "stout"].map(str::to_string);
    assert_eq!(words(Some(own.clone()), true), own);
    assert_eq!(words(None, true), UNDEAD_WORDS);
    assert_eq!(words(None, false), DEFAULT_WORDS);
    let of = |id: &str| CONTENT.creature(CONTENT.creature_id(id).expect(id));
    assert_ne!(of("kobold").grade_words, DEFAULT_WORDS, "its file's own");
    assert_eq!(of("zombie").grade_words, UNDEAD_WORDS);
    assert_eq!(of("rat").grade_words, DEFAULT_WORDS);
    let mut def = of("kobold").clone();
    def.grade_words = own;
    assert_eq!(
        (word(&def, -1), word(&def, 0), word(&def, 1)),
        (Some("scrawny"), None, Some("stout"))
    );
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

/// The actors layer and a seen creature's JSON name its grade by its word, and say nothing of
/// one that has none.
#[test]
fn the_actors_dump_and_the_json_say_the_grade() {
    let w = arena();
    let seen = w
        .perception()
        .actors()
        .first()
        .expect("a creature in sight")
        .id;
    let id = (w.state().actors.values().map(|a| a.id))
        .find(|id| *id == seen)
        .expect("it");
    let def = CONTENT.creature(w.state().actors[&id].creature);
    for grade in [-1, 0, 1] {
        let mut state = w.state().clone();
        state
            .actors
            .get_mut(&id)
            .expect("actor")
            .edit(&CONTENT)
            .grade = grade;
        let w = World::from_state(CONTENT.clone(), state).expect("world");
        let word = word(def, grade);
        let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Actors);
        let row = rows.iter().find(|r| r.starts_with(&format!("#{} ", id.0)));
        let row = row.expect("a row");
        match word {
            Some(word) => assert!(row.contains(&format!("; grade {word};")), "{row}"),
            None => assert!(!row.contains("; grade "), "{row}"),
        }
        let json = crate::dump::json(&w, &[], false);
        let seen = json["seen_actors"].as_array().expect("seen");
        let entry = seen.iter().find(|v| v["id"] == serde_json::json!(id));
        assert_eq!(entry.expect("seen")["grade"].as_str(), word, "{entry:?}");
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
