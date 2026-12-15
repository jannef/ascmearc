//! The errand's log entry (`errand.rs`): listed first from turn 0, `bearing` while the unique it
//! names is carried (in the pack or worn), `seeking` otherwise, and counted by no tally.

use crate::content::QuestKind;
use crate::test_support::{english_of, run, world};
use crate::world::World;

/// The log's first entry: its kind, and its status in English.
fn first(w: &World) -> (QuestKind, String) {
    let log = w.perception().quests();
    let q = log.first().expect("an entry");
    (q.kind, english_of(w.content(), &q.status))
}

const SEEKING: &str = "You have not found Stonebiter.";
const BEARING: &str = "You carry Stonebiter. The cart road lies open.";

#[test]
fn the_errand_is_listed_first_from_the_first_turn() {
    let w = world("quarry");
    let log = w.perception().quests();
    assert_eq!(log.len(), 1, "the errand alone");
    let q = &log[0];
    assert_eq!((q.id.as_str(), q.kind), ("errand", QuestKind::Errand));
    assert!(q.active && !q.failed && q.giver.is_none());
    assert_eq!(first(&w), (QuestKind::Errand, SEEKING.to_string()));
    assert_eq!(
        english_of(w.content(), &q.objective),
        "Find Stonebiter, the quarry's notched dagger, and carry it out by the cart road. \
         It lies in the quarry, beside the pick-axe."
    );
}

#[test]
fn the_errand_is_borne_while_its_unique_is_carried_or_worn() {
    let mut w = world("quarry");
    run(&mut w, "move:W pickup");
    assert_eq!(first(&w).1, BEARING, "in the pack");
    run(&mut w, "equip:main_hand:d");
    assert_eq!(first(&w).1, BEARING, "worn");
    run(&mut w, "remove:main_hand drop:d");
    assert_eq!(first(&w).1, SEEKING, "dropped");
}

#[test]
fn the_errand_stays_first_before_the_quests_and_after_them() {
    // The hub's hermit's quest, taken up beside him: the errand is still the log's first entry.
    let mut w = world("showcase");
    run(&mut w, "goto:77,17 ask:SE:quest-rats");
    let kinds: Vec<QuestKind> = (w.perception().quests().iter()).map(|q| q.kind).collect();
    assert_eq!(kinds, [QuestKind::Errand, QuestKind::Kill]);
}

#[test]
fn no_tally_counts_the_errand() {
    let mut w = world("quarry");
    let before = w.perception().own_experience();
    run(&mut w, "move:W pickup equip:main_hand:d");
    assert_eq!(first(&w).1, BEARING);
    assert_eq!(
        w.quests().records().count(),
        0,
        "no record, so no `completed` nor goodwill"
    );
    assert!(
        w.quests().guild_ranks(w.content()).is_empty(),
        "no guild rank"
    );
    assert_eq!(w.perception().own_experience(), before, "no experience");
}

#[test]
fn the_motive_is_the_storys_and_a_save_keeps_it() {
    // A kitted run on Beorggeat tells the Ascmearc's story: its motive is the tag the errand
    // chapter's told line sets that the campaign's errand words its objective by.
    let spec: crate::character::CharacterSpec = "human,female,paladin".parse().expect("spec");
    let content = crate::test_support::CONTENT.clone();
    let w = World::start_run(
        content.clone(),
        "ascmearc",
        Some(3),
        Some(&spec),
        None,
        true,
    )
    .expect("a run");
    let told = &w.state().character.as_ref().expect("a character").story;
    let told = told
        .iter()
        .find(|t| t.chapter == "errand")
        .expect("why you came");
    let line = (content.background().expect("stories"))
        .chapter("ascmearc", "errand")
        .and_then(|c| c.line(&told.line))
        .expect("the told line");
    let motives = &content.errand("ascmearc").expect("the errand").motives;
    let want = line.tags.iter().find(|t| motives.contains_key(*t));
    assert!(want.is_some(), "{} sets a motive", told.line);
    assert_eq!(w.perception().motive(), want.map(String::as_str));
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.perception().motive(), want.map(String::as_str));
}

#[test]
fn the_motive_is_read_from_the_errand_chapter_only() {
    // An errand that also words its objective by `sent`, a tag the leaving chapter sets, told
    // before the errand chapter: the motive is still the errand line's own.
    use crate::background::Told;
    use crate::content::{Content, ContentFiles};
    const ERRAND: &str = "campaigns/ascmearc/data/endings/errand.toml";
    let mut files = ContentFiles::builtin();
    let (_, errand) = (files.table("endings"))
        .find(|(path, _)| *path == ERRAND)
        .expect("the errand");
    let text = format!("{errand}sent = \"S\"\n");
    files.insert(ERRAND, &text);
    let content = std::sync::Arc::new(Content::load(&files).expect("valid"));
    let spec: crate::character::CharacterSpec = "human,female,paladin".parse().expect("spec");
    let mut w =
        World::start_run(content, "ascmearc", Some(3), Some(&spec), None, true).expect("a run");
    let told = |chapter: &str, line: &str| Told {
        chapter: chapter.into(),
        line: line.into(),
    };
    let character = w.state_mut().character.as_mut().expect("a character");
    character.story = vec![told("leaving", "sent"), told("errand", "the_wrong_people")];
    assert_eq!(w.perception().motive(), Some("debt"));
}
