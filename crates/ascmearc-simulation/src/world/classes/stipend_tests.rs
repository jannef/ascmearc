//! The aristocrat's stipend and servant (`world/classes/stipend.rs`): the class ability from
//! level 1, the servant in Cēaptūn only in an aristocrat's run (a butler, speaking by race), the
//! stipend's growth with every level, Landed noble's larger stipend, the handover (to the pack,
//! or at the feet), a save, and a replay. Its rate of finds is a balance probe
//! (`xtask/src/balance/classes.rs`), not a test.

use crate::character::CharacterSpec;
use crate::talent::TalentMods;
use crate::test_support::{
    CONTENT, carried, last_text, object, replays_and_saves, run as act, scene, take, texts,
    times_said_part,
};
use crate::world::*;

use super::stipend::of_level;

/// A run in Cēaptūn as `character`.
fn run(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::with_character(CONTENT.clone(), "ceaptun", None, Some(&spec)).expect("a run in Cēaptūn")
}

/// A new human aristocrat, their butler west of them.
fn parlour() -> World {
    scene("#####\n#s@.#\n#####")
        .in_campaign("ascmearc")
        .legend('s', "creature = \"butler\", npc = \"servant\"")
        .character("human,aristocrat")
        .world()
}

/// Whether a new `character` is offered Landed noble.
fn offered_landed(character: &str) -> bool {
    let spec: CharacterSpec = character.parse().expect("a character");
    let draft = World::draft(CONTENT.clone(), "showcase", None, &spec).expect("a draft");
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
        let w = run(character);
        let s = servant(&w).unwrap_or_else(|| panic!("{character}: a servant"));
        assert_eq!(w.content().creature(s.creature).id, "butler", "{character}");
        assert_eq!(s.rare().npc.as_deref(), Some(npc), "{character}");
        let towns = w.content().towns().iter().flat_map(|t| &t.servants);
        let post = towns
            .clone()
            .find(|t| t.talent == "stipend")
            .expect("the post");
        assert_eq!([s.pos.x, s.pos.y], post.at, "{character}");
        assert_eq!(w.called(s), "your butler");
    }
}

/// By what each level puts by, and it is told.
#[test]
fn every_level_grows_the_stipend() {
    let mut w = parlour();
    assert!(w.state.stipend.is_empty());
    act(&mut w, "xp:5000");
    let level = w.player_level();
    assert!(level > 3, "level {level}");
    let mods = w.state.player().talent_mods(&w.content).clone();
    let of = |l| of_level(w.view(), w.state.seed, l, &mods);
    let (gold, items): (Vec<u32>, Vec<_>) = (2..=level).map(of).unzip();
    let purse = w
        .content
        .stipend()
        .purse
        .coins
        .expect("a purse of coins")
        .dice;
    let purse = purse.min() as u32..=purse.max() as u32;
    assert!(gold.iter().all(|g| purse.contains(g)), "{gold:?}");
    assert_eq!(w.state.stipend.gold, gold.iter().sum::<u32>());
    // In one pile, like with like.
    let mut pile = Vec::new();
    crate::object::add_to_pile(&mut pile, &items.concat(), &w.content);
    let count = |pile: &[Stack]| pile.iter().map(|s| s.count).sum::<u32>();
    assert_eq!(count(&w.state.stipend.items), count(&pile));
    assert!(
        pile.iter().all(|s| w.state.stipend.items.contains(s)),
        "{pile:?}"
    );
    assert_eq!(times_said_part(&w, "your stipend has grown"), 1);
}

/// [`parlour`] with `gold` and a dagger put by.
fn holding(gold: u32) -> World {
    let mut w = parlour();
    w.state.stipend.gold = gold;
    w.state.stipend.items = vec![Stack::one(object(&w, "dagger"))];
    w
}

#[test]
fn the_servant_hands_over_all_that_was_put_by() {
    let mut w = holding(300);
    let had = (carried(&w, "gold_coin"), carried(&w, "dagger"));
    act(&mut w, "chat:W");
    assert!(w.state.stipend.is_empty());
    let has = (carried(&w, "gold_coin"), carried(&w, "dagger"));
    assert_eq!(has, (had.0 + 300, had.1 + 1));
    let words = texts(&w);
    let handover = "Your butler says: \"Yer family's sent";
    let says = |m: &String| m.starts_with(handover) && m.contains("guv'nor");
    assert!(words.iter().any(says), "{words:?}");
    assert!(
        words.iter().any(|m| m.starts_with("You receive ")),
        "{words:?}"
    );
}

/// A one-liner, addressed.
#[test]
fn a_servant_with_nothing_put_by_just_talks() {
    let mut w = parlour();
    act(&mut w, "chat:W");
    let last = last_text(&w);
    assert!(
        last.starts_with("Your butler says:") && !last.contains('{'),
        "{last}"
    );
}

#[test]
fn a_level_gained_again_puts_nothing_by() {
    let mut w = parlour();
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

/// Far more gold than anyone carries.
#[test]
fn what_would_overload_the_player_is_set_down_at_their_feet() {
    let mut w = holding(1_000_000);
    act(&mut w, "chat:W");
    let coin = object(&w, "gold_coin");
    let here = w.state.current().objects_at(w.player_pos());
    let gold = here
        .iter()
        .find(|s| s.object == coin)
        .expect("at their feet");
    assert_eq!(gold.count, 1_000_000);
    assert!(texts(&w).iter().any(|m| m.starts_with("Too much to carry")));
    assert!(w.state.stipend.is_empty());
}

/// The talent mods of an aristocrat with Landed noble.
fn landed_mods() -> TalentMods {
    let mut w = parlour();
    take(&mut w, "landed_noble");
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

#[test]
fn a_stipend_grown_and_handed_over_replays_and_is_saved() {
    let (w, _) = replays_and_saves(parlour(), "xp:5000 levelup:auto chat:W");
    assert!(w.state.stipend.is_empty(), "handed over");
    assert_eq!(times_said_part(&w, "You receive "), 1, "{:?}", texts(&w));
}

/// The servant in the run already, placing it again reads no other actor: it is found by its npc
/// id, never in the whole map.
#[test]
fn a_servant_in_the_run_is_found_by_its_npc_id_alone() {
    let mut w = run("human,aristocrat");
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
