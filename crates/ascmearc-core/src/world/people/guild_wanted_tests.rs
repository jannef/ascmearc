//! The Weyfarers' Gilde's fourth link, "Wanted" (#426; the guild design §7.4, §8): given after the
//! scroll, it draws one of the four criminals and reveals that one's lair and no other; the dev
//! roll moves it; and Black Wystan killed, where he falls lies High Toby, and the quest handed
//! in makes the player an Iron.

use crate::action::parse_actions;
use crate::content::{Candidate, Rolled};
use crate::replay::Replay;
use crate::test_support::{rig_seed, run as act, texts};
use crate::world::*;
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// Wat One-Eye's post, by the Gildhalle's far wall.
const WAT: Pos = Pos::new(81, 27);
/// Each criminal (the variant), their name, and their lair: its id and name.
const WANTED: [(&str, &str, &str, &str); 4] = [
    ("sallow", "Mother Sallow", "wyrtholm", "Wyrtholm"),
    ("wystan", "Black Wystan", "wulfeshol", "Wulfeshol"),
    ("osrick", "Brother Osrick", "banfeld", "Bānfeld"),
    ("herrick", "Sergeant Herrick", "brocenburg", "Brocenburg"),
];
/// The links before it.
const CHAIN: [&str; 3] = ["guild_quarry", "guild_score", "guild_scroll"];

/// The built-in content.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(crate::test_support::builtin);

/// A run in Cēaptūn on run seed `seed`, with the chain's first three links done, as if handed
/// in.
fn town(seed: Option<u64>) -> World {
    let mut w = World::new(CONTENT.clone(), "ceaptun", seed).expect("a run in Cēaptūn");
    let records: Vec<String> = (CHAIN.iter())
        .map(|q| format!(r#""{q}": {{"stage": "done", "completed": 1}}"#))
        .collect();
    let json = format!(r#"{{"records": {{{}}}}}"#, records.join(", "));
    w.state.quests = serde_json::from_str(&json).expect("quests");
    w.state.quests.rebuild(&w.content);
    w
}

/// Puts the player north of Wat, so they talk to the south.
fn beside_wat(world: &mut World) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = WAT.step(Dir::N);
    world.perceive(&mut Vec::new());
}

fn variant(world: &World) -> String {
    (world.quests().record("guild_wanted"))
        .and_then(|r| r.roll.as_ref())
        .and_then(|r| r.variant.clone())
        .expect("a criminal drawn")
}

/// The variant id a draw of the wanted's pool `pool` from `rng` comes to (`quest_roll.rs`).
fn drawn(rng: &mut crate::rng::Rng, pool: &[Candidate]) -> Option<String> {
    let def = CONTENT.quest(CONTENT.quest_id("guild_wanted").expect("the wanted"));
    let Some(Rolled::Variants(variants)) = &def.roll else {
        panic!("the wanted draws a variant");
    };
    let picked = rng.weighted(pool, |c| c.weight)?;
    picked.variant.map(|i| variants[i].id.clone())
}

/// Beside Wat in a run whose wanted draws `criminal` (the run seed rigged for the quest's one
/// draw, `quest/guild_wanted`), given it.
fn wanted(criminal: &str) -> World {
    let w = town(None);
    let def = CONTENT.quest(CONTENT.quest_id("guild_wanted").expect("the wanted"));
    let pool = w.quest_pool(def);
    let seed = rig_seed("quest/guild_wanted", |rng| {
        drawn(rng, &pool).as_deref() == Some(criminal)
    });
    let mut w = town(Some(seed));
    beside_wat(&mut w);
    act(&mut w, "ask:S:quest-guild_wanted");
    assert_eq!(variant(&w), criminal);
    w
}

#[test]
fn the_wanted_follows_the_scroll() {
    let w = town(None);
    let wat = w.state.actor_at("ceaptun", WAT).expect("Wat").id;
    let topics: Vec<String> = (w.topics(wat).into_iter()).map(|t| t.id).collect();
    assert_eq!(topics, ["quest-guild_wanted", "guild", "board"]);
}

#[test]
fn each_criminal_drawn_has_their_lair_and_no_other_revealed() {
    for (criminal, _, lair, lair_name) in WANTED {
        let w = wanted(criminal);
        assert_eq!(
            w.state.revealed,
            BTreeSet::from([lair.to_string()]),
            "{criminal}"
        );
        assert_eq!(
            texts(&w).last().map(String::as_str),
            Some(format!("Wat One-Eye marks {lair_name} on your map.").as_str())
        );
    }
}

#[test]
fn each_criminal_drawn_is_named_in_the_log() {
    for (criminal, name, ..) in WANTED {
        let w = wanted(criminal);
        let log = (crate::test_support::quest_log(&w).into_iter())
            .find(|q| q.id == "guild_wanted")
            .expect("logged");
        let wants = format!("Wat One-Eye wants you to kill {name}.");
        assert!(log.objective.starts_with(&wants), "{}", log.objective);
    }
}

#[test]
fn asked_again_the_criminal_stays_the_one_drawn() {
    let mut w = wanted("osrick");
    act(&mut w, "ask:S:quest-guild_wanted");
    assert_eq!(variant(&w), "osrick");
}

#[test]
fn the_dev_roll_names_another_criminal_and_reveals_their_lair() {
    let mut w = town(None);
    beside_wat(&mut w);
    act(&mut w, "ask:S:quest-guild_wanted");
    let first = variant(&w);
    let other = (WANTED.iter()).find(|c| c.0 != first).expect("another");
    act(&mut w, &format!("quest_roll:guild_wanted:{}", other.0));
    assert_eq!(variant(&w), other.0);
    assert!(w.state.revealed.contains(other.2));
}

/// Given the wanted, drawn as Black Wystan, and down at his lair's deepest floor.
const AT_WYSTANS_LAIR: &str =
    "ask:S:quest-guild_wanted quest_roll:guild_wanted:wystan travel:wulfeshol:4";

/// Black Wystan on the player's level.
fn wystan(world: &World) -> Option<ActorId> {
    let wystan = CONTENT.creature_id("wystan").expect("Black Wystan");
    (world.state.actors.values())
        .find(|a| a.creature == wystan && a.level == world.state.current_level)
        .map(|a| a.id)
}

/// [`AT_WYSTANS_LAIR`], and Black Wystan killed by the player there.
fn wystan_killed() -> World {
    let mut w = town(None);
    beside_wat(&mut w);
    act(&mut w, AT_WYSTANS_LAIR);
    assert_eq!(w.state.current_level, "wulfeshol:4");
    let id = wystan(&w).expect("Black Wystan keeps his lair");
    super::slain::slain(&mut w, id);
    w
}

#[test]
fn black_wystan_killed_leaves_high_toby_where_he_fell() {
    let w = wystan_killed();
    let fell = (w.state.current().objects.values().flatten())
        .any(|s| s.magic().and_then(|m| m.unique.as_deref()) == Some("high_toby"));
    assert!(fell);
}

#[test]
fn black_wystan_killed_sends_the_player_back_to_wat() {
    let w = wystan_killed();
    let line = (crate::test_support::quest_log(&w).into_iter())
        .find(|q| q.id == "guild_wanted")
        .expect("logged");
    assert!(line.status.contains("Return to Wat One-Eye"), "{line:?}");
}

/// [`wystan_killed`] (the level the kill brought spent first), back to Wat and the wanted
/// handed in.
fn wanted_handed_in() -> World {
    let mut w = wystan_killed();
    act(&mut w, "levelup:auto travel:ceaptun");
    beside_wat(&mut w);
    act(&mut w, "ask:S:quest-guild_wanted");
    w
}

#[test]
fn the_wanted_handed_in_is_complete() {
    let w = wanted_handed_in();
    assert!(texts(&w).contains(&"Quest complete: Wanted.".to_string()));
}

#[test]
fn the_wanted_handed_in_makes_the_player_an_iron() {
    let before = wystan_killed();
    let rank = |w: &World| (w.perception().own_guilds().first()).map(|g| g.title().to_string());
    assert_eq!(rank(&before).as_deref(), Some("Pewter"), "no Iron before");
    let w = wanted_handed_in();
    let guilds = w.perception().own_guilds();
    assert_eq!(guilds.first().map(|g| g.title()), Some("Iron"));
    assert!(texts(&w).iter().any(|l| l.contains("names you an Iron")));
}

#[test]
fn the_wanted_given_and_its_lair_reached_replay_exactly() {
    // From the scenario's start, by action text alone: the chain's links done, beside Wat.
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    let actions = format!(
        "quest_done:guild_quarry quest_done:guild_score quest_done:guild_scroll goto:81,26 \
         {AT_WYSTANS_LAIR}"
    );
    let mut replay = Replay::new(&w);
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    assert_eq!(w.state.current_level, "wulfeshol:4");
}
