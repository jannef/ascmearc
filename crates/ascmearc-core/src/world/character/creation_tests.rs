//! Creation picks: a character the player chose takes its talents at
//! creation, named or at random, and records them; nothing is said and nothing waits.

use crate::character::CharacterSpec;
use crate::replay::Replay;
use crate::test_support::CONTENT;
use crate::world::*;

fn spec(text: &str) -> CharacterSpec {
    text.parse().expect("a character")
}

/// A kitted run of the showcase as `character` with `talents` named (none: Random).
fn start(character: &str, talents: &[&str], seed: u64) -> Result<World, WorldError> {
    let spec = spec(character).with_talents(talents.iter().map(|t| t.to_string()).collect());
    World::start_run(
        CONTENT.clone(),
        "showcase",
        Some(seed),
        Some(&spec),
        None,
        true,
    )
}

/// The talents picked, not given (the class's and the sign's are granted).
fn picked(world: &World) -> Vec<String> {
    let book = world.content().talents();
    // Not what the class's table gives (the bard's Lore is a Scholar talent).
    let class =
        (world.state().character.as_ref()).and_then(|c| world.content().class(&c.spec.class));
    let given = |id: &str| class.is_some_and(|c| c.abilities.iter().any(|(_, t)| t == id));
    // Nor a birth gift of a tree others pick from (the Griffin's Keen ears).
    let sign = (world.state().character.as_ref()).map_or(Vec::new(), |c| c.grants(world.content()));
    (world.state().player().rare().talents.iter())
        .filter(|t| book.id(&t.id).is_some_and(|id| !book.get(id).granted))
        .filter(|t| !given(&t.id) && !sign.contains(&t.id.as_str()))
        .map(|t| crate::world::pick_text(&t.id, t.choice.as_deref()))
        .collect()
}

#[test]
fn a_chosen_character_takes_its_random_picks_and_records_them() {
    let world = start("dwarf,female,warrior", &[], 3).expect("starts");
    let named = &world.character().expect("a character").spec.talents;
    // The two everyone picks and Old grudges' free Sworn foe.
    assert_eq!(named.len(), 3, "{named:?}");
    assert_eq!(&picked(&world), named);
    assert_eq!(world.due(), None, "nothing waits");
    assert!(
        !(world.messages().iter()).any(|m| m.text.starts_with("You learn")),
        "nothing is said"
    );
    // The same seed and character pick the same; the draft's Random row says what they are.
    let again = start("dwarf,female,warrior", &[], 3).expect("starts");
    assert_eq!(picked(&again), *named);
    let draft = World::draft(
        CONTENT.clone(),
        "showcase",
        Some(3),
        &spec("dwarf,female,warrior"),
    )
    .expect("a draft");
    assert_eq!(draft.random_creation(), *named);
    // Another seed may pick otherwise, but always two of the talents they may take.
    for seed in 0..20 {
        let world = start("elf,male,wizard", &[], seed).expect("starts");
        assert_eq!(picked(&world).len(), 2, "seed {seed}");
    }
}

#[test]
fn the_bard_picks_one_more_and_the_scenarios_own_character_none() {
    let bard = start("elf,other,bard", &[], 1).expect("starts");
    assert_eq!(picked(&bard).len(), 3);
    assert_eq!(creation_count(bard.content(), &spec("elf,other,bard")), 3);
    // A human bard four: Versatile adds one more (racial_tests.rs).
    assert_eq!(creation_count(bard.content(), &spec("human,other,bard")), 4);
    // A dev launch on the scenario's own character, without the kit, takes none.
    let plain = World::new(CONTENT.clone(), "showcase", None).expect("starts");
    assert!(picked(&plain).is_empty());
    assert!(
        plain
            .character()
            .expect("the showcase's")
            .spec
            .talents
            .is_empty()
    );
}

#[test]
fn named_picks_are_taken_in_order_and_checked() {
    // A dwarf's free Sworn foe (Old grudges) is one of the picks named.
    const FOE: &str = "sworn_foe:kobold";
    let world = start("dwarf,male,warrior", &[FOE, "healthy", "keen_ears"], 1).expect("starts");
    assert_eq!(picked(&world), [FOE, "healthy", "keen_ears"]);
    // A chain within the picks: Fast healer needs Healthy (and Toughness 13, a dwarf's).
    let chain = start("dwarf,male,warrior", &[FOE, "healthy", "fast_healer"], 1).expect("a chain");
    assert_eq!(picked(&chain), [FOE, "healthy", "fast_healer"]);
    let Err(WorldError::Character(why)) = start("dwarf,male,warrior", &[FOE, "fast_healer"], 1)
    else {
        panic!("Fast healer without Healthy is refused");
    };
    assert!(why.contains("fast_healer"), "{why}");
    let Err(WorldError::Character(why)) = start("dwarf,male,warrior", &[FOE, "healthy"], 1) else {
        panic!("too few");
    };
    assert!(why.contains("1 more"), "{why}");
    assert!(
        start(
            "dwarf,male,warrior",
            &[FOE, "healthy", "lean", "keen_ears"],
            1
        )
        .is_err()
    );
    assert!(start("dwarf,male,warrior", &[FOE, "healthy", "nonsense"], 1).is_err());
    // A choice is written after a colon.
    let focus = start(
        "dwarf,male,warrior",
        &["weapon_focus:long_blades", "lean", FOE],
        1,
    );
    assert_eq!(
        picked(&focus.expect("a choice"))[0],
        "weapon_focus:long_blades"
    );
}

#[test]
fn a_draft_offers_what_the_next_pick_may_be() {
    let draft = World::draft(
        CONTENT.clone(),
        "showcase",
        Some(1),
        &spec("dwarf,male,warrior"),
    )
    .expect("a draft");
    let book = draft.content().talents();
    let id = |name: &str| book.id(name).expect("a talent");
    // Old grudges' free Sworn foe first, alone.
    let (left, offers) = draft.creation_offers(&[]).expect("offers");
    assert_eq!(left, 3);
    assert!(
        offers.iter().all(|(t, _)| *t == id("sworn_foe")),
        "{offers:?}"
    );
    let foe = "sworn_foe:kobold".to_string();
    let (left, offers) = draft
        .creation_offers(std::slice::from_ref(&foe))
        .expect("offers");
    assert_eq!(left, 2);
    assert!(offers.iter().any(|(t, _)| *t == id("healthy")));
    assert!(!offers.iter().any(|(t, _)| *t == id("fast_healer")));
    let (left, offers) = draft
        .creation_offers(&[foe.clone(), "healthy".into()])
        .expect("offers");
    assert_eq!(left, 1);
    // Healthy's rank is held: it is offered no more; what needed it may be.
    assert!(!offers.iter().any(|(t, _)| *t == id("healthy")));
    let (left, offers) =
        (draft.creation_offers(&[foe, "healthy".into(), "lean".into()])).expect("offers");
    assert_eq!((left, offers.len()), (0, 0));
    assert!(draft.creation_offers(&["fast_healer".into()]).is_err());
}

#[test]
fn replays_and_saves_carry_the_picks() {
    let world = start("halfling,female,thief", &[], 5).expect("starts");
    let replay = Replay::new(&world);
    let text = replay.to_json();
    assert!(text.contains("\"talents\""), "{text}");
    let back = Replay::from_json(&text).expect("parses");
    let again = back.start(CONTENT.clone()).expect("starts");
    assert_eq!(again.state_hash(), world.state_hash());
    // An old replay of a run without picks (no `talents`) starts without them.
    let old = spec("halfling,female,thief");
    let json = serde_json::to_string(&old).expect("json");
    assert!(!json.contains("talents"), "{json}");
}

/// A wizard starts with the spell of the raced row that names its race, and no other raced
/// row's (the wizard design §4.1, #3113).
#[test]
fn a_wizard_starts_with_the_spell_of_its_race() {
    let content = CONTENT.clone();
    let wizard = content.class("wizard").expect("wizard");
    assert!(!wizard.raced.is_empty(), "the wizard has raced rows");
    for race in &content.races().list {
        let world = start(&format!("{},male,wizard", race.id), &[], 5).expect("starts");
        let player = world.state().player();
        for (talent, races) in &wizard.raced {
            let mine = races.contains(&race.id);
            assert_eq!(
                player.rare().talents.holds(talent, None),
                mine,
                "{} {talent}",
                race.id
            );
        }
    }
}
