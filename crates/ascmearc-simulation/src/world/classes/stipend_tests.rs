//! The aristocrat's stipend and servant (`world/classes/stipend.rs`): the class ability from
//! level 1, the servant in Cēaptūn only in an aristocrat's run (a butler, speaking by race), the
//! stipend's growth with every level, Landed noble's larger stipend, the handover (to the pack,
//! or at the feet), a save, and a replay. Its rate of finds is a balance probe
//! (`xtask/src/balance/classes.rs`), not a test.

use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::replay::Replay;
use crate::talent::TalentMods;
use crate::test_support::{CONTENT, run as act, texts};
use crate::world::*;

use super::stipend::of_level;

/// Beside the servant's cell (50, 4) in the Gæsthūs, east of it.
const BESIDE: Pos = Pos::new(51, 4);

/// A run in Cēaptūn as `character` with the creation picks `talents`, the rest filled with
/// the first offered of another tree.
fn run(character: &str, talents: &[&str]) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    let book = CONTENT.talents();
    let heritage = book.tree_id("heritage").expect("heritage");
    let draft = World::draft(CONTENT.clone(), "ceaptun", None, &spec).expect("a draft");
    let mut picks: Vec<String> = talents.iter().map(|t| t.to_string()).collect();
    loop {
        let (left, offers) = draft.creation_offers(&picks).expect("the picks hold");
        if left == 0 {
            break;
        }
        let (id, ways) = (offers.iter())
            .find(|(id, _)| book.get(*id).tree != heritage)
            .expect("a talent to pick");
        picks.push(crate::world::pick_text(
            &book.get(*id).id,
            ways[0].as_deref(),
        ));
    }
    let spec = spec.with_talents(picks);
    World::start_run(CONTENT.clone(), "ceaptun", None, Some(&spec), None, true)
        .expect("a run in Cēaptūn")
}

/// Whether a new `character` is offered Landed noble.
fn offered_landed(character: &str) -> bool {
    let spec: CharacterSpec = character.parse().expect("a character");
    let draft = World::draft(CONTENT.clone(), "ceaptun", None, &spec).expect("a draft");
    let (_, offers) = draft.creation_offers(&[]).expect("offers");
    (offers.iter()).any(|(id, _)| CONTENT.talents().get(*id).id == "landed_noble")
}

fn servant(world: &World) -> Option<&Actor> {
    let content = world.content();
    (world.state.actors.values()).find(|a| {
        content
            .dialogue_of(a.creature, a.rare().npc.as_deref())
            .is_some_and(|d| content.dialogue(d).stipend.is_some())
    })
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn gold(world: &World) -> u32 {
    let coin = world.content().object_id("gold_coin").expect("gold");
    crate::world::people::shop::count_of(&world.state().player().inventory, coin)
}

#[test]
fn every_aristocrat_has_a_butler_who_speaks_by_race() {
    // A butler for everyone, in the register of the aristocrat's race.
    for (character, npc) in [
        ("human,aristocrat", "servant"),
        ("dwarf,aristocrat", "servant_dwarf"),
        ("half_elf,aristocrat", "servant"),
        ("goblin,aristocrat", "servant_goblin"),
        ("lizardfolk,aristocrat", "servant_lizardfolk"),
    ] {
        let w = run(character, &[]);
        let s = servant(&w).unwrap_or_else(|| panic!("{character}: a servant"));
        assert_eq!(w.content().creature(s.creature).id, "butler", "{character}");
        assert_eq!(s.rare().npc.as_deref(), Some(npc), "{character}");
        assert_eq!(s.pos, Pos::new(50, 4));
        assert_eq!(w.called(s), "your butler");
    }
}

#[test]
fn every_level_grows_the_stipend_and_the_servant_hands_it_over() {
    let mut w = run("human,aristocrat", &[]);
    assert!(w.state.stipend.is_empty());
    act(&mut w, "xp:5000 levelup:auto");
    let level = w.player_level();
    assert!(level > 3, "level {level}");
    let put_by = w.state.stipend.gold;
    // About 200 a level: 150 + 10d10 each.
    let levels = u32::from(level - 1);
    assert!(
        (160 * levels..=250 * levels).contains(&put_by),
        "{put_by} for {levels}"
    );
    assert!(
        texts(&w)
            .iter()
            .any(|m| m.contains("your stipend has grown"))
    );
    let items = w.state.stipend.items.len();
    let had = gold(&w);
    let pack = w.state.player().inventory.len();
    put_player(&mut w, BESIDE);
    act(&mut w, "chat:W");
    assert!(w.state.stipend.is_empty());
    assert_eq!(gold(&w), had + put_by);
    assert!(w.state.player().inventory.len() >= pack + items.min(1).saturating_sub(1));
    let words = texts(&w);
    assert!(
        words.iter().any(
            |m| m.starts_with("Your butler says: \"Yer family's sent") && m.contains("guv'nor")
        ),
        "{words:?}"
    );
    assert!(
        words.iter().any(|m| m.starts_with("You receive ")),
        "{words:?}"
    );
    // Nothing put by: a one-liner, addressed.
    act(&mut w, "chat:W");
    let last = texts(&w).last().cloned().unwrap_or_default();
    assert!(
        last.starts_with("Your butler says:") && !last.contains('{'),
        "{last}"
    );
}

#[test]
fn a_level_gained_again_puts_nothing_by() {
    let mut w = run("human,aristocrat", &[]);
    act(&mut w, "xp:5000 levelup:auto");
    let (level, had) = (w.player_level(), w.state.experience);
    let put_by = w.state.stipend.clone();
    assert!(w.lose_level());
    w.action.news.clear();
    w.add_xp(had - w.state.experience);
    assert_eq!(w.player_level(), level);
    assert_eq!(w.state.stipend, put_by);
    assert!(
        !w.action
            .news
            .contains(&crate::msg::classes::STIPEND_GROWN.into())
    );
}

#[test]
fn what_would_overload_the_player_is_set_down_at_their_feet() {
    let mut w = run("human,aristocrat", &[]);
    // Fifty levels' gold weighs far more than anyone carries.
    act(&mut w, "xp:4000000 levelup:auto");
    put_player(&mut w, BESIDE);
    act(&mut w, "chat:W");
    let coin = w.content().object_id("gold_coin").expect("gold");
    let here = w.state.current().objects_at(BESIDE);
    assert!(
        here.iter().any(|s| s.object == coin),
        "the gold lies at their feet"
    );
    assert!(texts(&w).iter().any(|m| m.starts_with("Too much to carry")));
    assert!(w.state.stipend.is_empty());
}

/// The talent mods of an aristocrat with Landed noble.
fn landed_mods() -> TalentMods {
    let w = run("human,aristocrat", &["landed_noble"]);
    let landed = w.state.player().talent_mods(&CONTENT).clone();
    assert!(landed.fortune.stipend);
    landed
}

#[test]
fn landed_nobles_gold_percent_raises_the_gold_of_the_same_roll() {
    // The gold comes after the loot roll, whose draws Landed noble's odds move: its percent
    // alone moves the gold of the same roll.
    let content = &**CONTENT;
    let landed = landed_mods();
    let mut unpaid = landed.clone();
    unpaid.fortune.stipend_gold_percent = 0;
    let (a, _) = of_level(content.view(""), 7, 10, &unpaid);
    let (b, _) = of_level(content.view(""), 7, 10, &landed);
    let percent = u32::try_from(landed.fortune.stipend_gold_percent).expect("a percent");
    assert!(percent > 0);
    assert_eq!(b, a * (100 + percent) / 100);
}

#[test]
fn a_level_puts_by_only_the_finds_the_rules_keep() {
    let content = &**CONTENT;
    let (rules, landed) = (content.stipend(), landed_mods());
    let finds = (0..40).flat_map(|seed| of_level(content.view(""), seed, 10, &landed).1);
    let finds: Vec<Stack> = finds.collect();
    assert!(!finds.is_empty());
    for find in &finds {
        let class = content.object(find.object).class;
        assert!(rules.keeps(find.rarity(), class), "{find:?}");
    }
}

#[test]
fn an_aristocrat_is_offered_landed_noble() {
    assert!(offered_landed("human,aristocrat"));
}

#[test]
fn a_warrior_is_not_offered_landed_noble() {
    assert!(!offered_landed("human,warrior"));
}

/// An aristocrat put beside their servant after rising past level 3, the stipend put by.
fn put_by() -> World {
    let mut w = run("human,aristocrat", &[]);
    act(&mut w, "xp:5000 levelup:auto");
    put_player(&mut w, BESIDE);
    assert!(!w.state.stipend.is_empty());
    w
}

#[test]
fn the_stipend_survives_a_save() {
    let w = put_by();
    let json = serde_json::to_string(&w.state).expect("saves");
    let state: WorldState = serde_json::from_str(&json).expect("loads");
    let loaded = World::from_state(w.content.clone(), state).expect("restores");
    assert_eq!(loaded.state.stipend, w.state.stipend);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn a_run_with_a_stipend_handed_over_replays() {
    let mut w = run("human,aristocrat", &[]);
    let mut replay = Replay::new(&w);
    let steps = format!("xp:5000 levelup:auto goto:{},{} chat:W", BESIDE.x, BESIDE.y);
    for action in parse_actions(&steps).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.state.stipend.is_empty(), "handed over");
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// The servant in the run already, placing it again reads no other actor: it is found by its npc
/// id, never in the whole map.
#[test]
fn a_servant_in_the_run_is_found_by_its_npc_id_alone() {
    let mut w = run("human,aristocrat", &[]);
    let servant = servant(&w).expect("a servant").id;
    let others = (w.state.actors.keys().copied()).filter(|&id| id != servant);
    let book = CONTENT.talents();
    let given: Vec<_> = (CONTENT.towns().iter().flat_map(|t| &t.servants))
        .filter_map(|s| book.id(&s.talent))
        .collect();
    crate::world::turn::actors::probe::watch(others.collect());
    super::stipend::place_given(&mut w.state, &CONTENT, &given);
    assert_eq!(crate::world::turn::actors::probe::touched(), 0);
}
