//! The Weyfarers' Gilde (the guild design §4, §7, §10): Wat One-Eye in the Gildhalle and
//! his topics, the chain's first three links given one at a time with no gate but the chain's
//! own, the ranks derived from the quests (Tin as link 1 is given, Pewter as link 2 is done, each
//! said once), the scroll handed in (an unpaid one stays on the bill), the `stats` dump, a
//! replay, and the guilds' load checks.

use crate::dump::{self, Layer};
use crate::test_support::{
    beside_person, carried, gives, quests_done, replays_and_saves, run as act, scene, texts,
};
use crate::world::*;
use std::sync::LazyLock;

/// The way to Wat One-Eye from where [`beside_wat`] puts the player.
const ASKED: Dir = Dir::S;

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| scene("").without_hunger().content());

fn town() -> World {
    World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn")
}

/// Puts the player beside Wat, on the side they ask him from ([`ASKED`]).
fn beside_wat(world: &mut World) {
    assert_eq!(beside_person(world, "wat"), ASKED);
}

fn rank(world: &World) -> Option<String> {
    let view = world.perception();
    let guilds = view.own_guilds();
    assert!(guilds.len() <= 1, "one guild");
    guilds.first().map(|g| g.title().to_string())
}

fn promotions(world: &World) -> Vec<String> {
    (texts(world).into_iter())
        .filter(|l| l.contains("names you"))
        .collect()
}

#[test]
fn being_given_the_bounty_makes_the_player_a_tin_once() {
    let mut w = town();
    assert_eq!(rank(&w), None);
    beside_wat(&mut w);
    act(&mut w, "ask:S:quest-guild_quarry");
    assert_eq!(rank(&w).as_deref(), Some("Tin"));
    assert_eq!(
        promotions(&w),
        ["Wat One-Eye names you a Tin of the Weyfarers' Gilde."]
    );
    let log = (crate::test_support::quest_log(&w).into_iter())
        .find(|q| q.id == "guild_quarry")
        .expect("logged");
    assert!(
        log.objective.starts_with("Wat One-Eye wants you to kill "),
        "{}",
        log.objective
    );
    // Asked again: the reminder, and no second promotion.
    act(&mut w, "ask:S:quest-guild_quarry");
    assert_eq!(promotions(&w).len(), 1);
    let stats = dump::layer_rows(&w, Layer::Stats);
    assert!(
        stats.contains(&"Guild Weyfarers' Gilde, Tin".to_string()),
        "{stats:?}"
    );
}

#[test]
fn the_score_and_five_done_makes_the_player_a_pewter() {
    let mut w = town();
    quests_done(&mut w, &["guild_quarry"]);
    assert_eq!(rank(&w).as_deref(), Some("Tin"), "done counts as given");
    beside_wat(&mut w);
    act(&mut w, "ask:S:quest-guild_score");
    assert!(promotions(&w).is_empty(), "already Tin");
    let tag = (w
        .quests()
        .record("guild_score")
        .and_then(|r| r.roll.clone()))
    .expect("drawn")
    .target;
    let tag = tag.strip_prefix("trait:").unwrap_or(&tag);
    let member = (CONTENT.kinds_tagged(tag).next()).unwrap_or_else(|| panic!("a member of {tag}"));
    for _ in 0..25 {
        w.tally_kill(member, "cealdhlaw");
    }
    act(&mut w, "ask:S:quest-guild_score");
    assert!(
        texts(&w).contains(&"Quest complete: A score and five.".to_string()),
        "{:?}",
        texts(&w)
    );
    assert_eq!(rank(&w).as_deref(), Some("Pewter"));
    assert_eq!(
        promotions(&w),
        ["Wat One-Eye names you a Pewter of the Weyfarers' Gilde."]
    );
    assert!(carried(&w, "potion_of_healing") >= 2);
    let stats = dump::layer_rows(&w, Layer::Stats);
    assert!(stats.contains(&"Guild Weyfarers' Gilde, Pewter".to_string()));
}

#[test]
fn the_scroll_handed_in_leaves_the_pack_and_an_unpaid_one_stays_billed() {
    let mut w = town();
    quests_done(&mut w, &["guild_quarry", "guild_score"]);
    beside_wat(&mut w);
    act(
        &mut w,
        "ask:S:quest-guild_scroll quest_roll:guild_scroll:scroll_of_identify",
    );
    // Three of them carried, on the general store's bill.
    let identify = CONTENT.object_id("scroll_of_identify").expect("a scroll");
    gives(&mut w, "scroll_of_identify", 3);
    let bill = &mut w.state.current_mut().shops[0].unpaid;
    bill.push(Stack::new(identify, 3));
    let billed = |w: &World| {
        (w.state.current().shops[0].unpaid.iter())
            .filter(|s| s.object == identify)
            .map(|s| s.count)
            .sum::<u32>()
    };
    assert_eq!((carried(&w, "scroll_of_identify"), billed(&w)), (3, 3));
    beside_wat(&mut w);
    act(&mut w, "ask:S:quest-guild_scroll");
    assert!(
        texts(&w).contains(&"Quest complete: A scroll for the Gilde.".to_string()),
        "{:?}",
        texts(&w)
    );
    assert_eq!(carried(&w, "scroll_of_identify"), 2, "one handed in");
    assert_eq!(billed(&w), 3, "still owed for");
    assert_eq!(
        rank(&w).as_deref(),
        Some("Pewter"),
        "no rank for the scroll"
    );
}

#[test]
fn joining_the_gilde_replays_and_saves() {
    let mut there = town();
    beside_wat(&mut there);
    let at = there.player_pos();
    let asked = "chat:S ask:S:guild ask:S:board ask:S:quest-guild_quarry";
    let (w, loaded) = replays_and_saves(town(), &format!("goto:{},{} {asked}", at.x, at.y));
    assert_eq!(rank(&w).as_deref(), Some("Tin"));
    assert_eq!(rank(&loaded).as_deref(), Some("Tin"));
}

/// Content with `guild` added to the Ascmearc's guilds, or the error it is refused with.
fn with_guild(guild: &str) -> Result<Content, String> {
    scene("")
        .file("campaigns/ascmearc/data/guilds/test.toml", guild)
        .load()
        .map_err(|e| e.message)
}

#[test]
fn guilds_are_checked_at_load() {
    let guild = |ranks: &str| {
        format!(
            "[[guild]]\nid = \"test\"\nname = \"the Test\"\nmaster = \"wat\"\nranks = [{ranks}]\n"
        )
    };
    with_guild(&guild(
        r#"{ title = "Tin", material = "tin", given = "guild_quarry" }"#,
    ))
    .expect("a valid guild");
    for (ranks, error) in [
        (
            r#"{ title = "Orichalcum", material = "orichalcum" }"#,
            "unknown material `orichalcum`",
        ),
        (
            r#"{ title = "Tin", material = "tin", given = "nothing" }"#,
            "unknown quest `nothing`",
        ),
        (
            r#"{ title = "Tin", material = "tin", given = "barrow_rats", done = "barrow_rats" }"#,
            "not both",
        ),
    ] {
        let err = with_guild(&guild(ranks)).expect_err(ranks);
        assert!(err.contains(error), "{ranks}: {err}");
    }
    let nobody = r#"[[guild]]
id = "test"
name = "the Test"
master = "nobody"
ranks = [{ title = "Tin", material = "tin" }]
"#;
    assert!(
        with_guild(nobody)
            .expect_err("no master")
            .contains("`master`")
    );
}

#[test]
fn another_campaigns_guild_is_never_joined() {
    let guild = "[[guild]]\nid = \"test\"\nname = \"the Test\"\nmaster = \"gardener\"\n\
                 ranks = [{ title = \"Tin\", material = \"tin\", given = \"rats\" }]\n";
    let mut w = World::new(
        scene("")
            .file("campaigns/showcase/data/guilds/test.toml", guild)
            .content(),
        "ceaptun",
        None,
    )
    .expect("a run in Cēaptūn");
    quests_done(&mut w, &["rats"]);
    assert!(
        rank(&w).is_none(),
        "the Ascmearc has joined the showcase's guild"
    );
}

#[test]
fn reaching_grundleas_eleven_makes_the_player_a_steel() {
    let mut w = town();
    let chain = [
        "guild_quarry",
        "guild_score",
        "guild_scroll",
        "guild_wanted",
    ];
    quests_done(&mut w, &chain);
    assert_eq!(rank(&w).as_deref(), Some("Iron"));
    beside_wat(&mut w);
    let been_before = {
        let mut w = w.clone();
        w.reach("grundleas:12");
        act(&mut w, "ask:S:quest-guild_deep ask:S:quest-guild_deep");
        rank(&w)
    };
    assert_eq!(
        been_before.as_deref(),
        Some("Steel"),
        "deeper, before Wat asked"
    );
    act(&mut w, "ask:S:quest-guild_deep");
    assert!(promotions(&w).is_empty(), "already Iron");
    // Floor 10 does not count, floor 11 does; the endless branch keeps no floor, the reach stays.
    w.reach("grundleas:10");
    act(&mut w, "ask:S:quest-guild_deep");
    assert!(!texts(&w).contains(&"Quest complete: Eleven floors down.".to_string()));
    w.reach("grundleas:11");
    w.state.levels.remove("grundleas:11");
    act(&mut w, "ask:S:quest-guild_deep");
    assert!(
        texts(&w).contains(&"Quest complete: Eleven floors down.".to_string()),
        "{:?}",
        texts(&w)
    );
    assert_eq!(rank(&w).as_deref(), Some("Steel"));
    assert_eq!(
        promotions(&w),
        ["Wat One-Eye names you a Steel of the Weyfarers' Gilde."]
    );
}
