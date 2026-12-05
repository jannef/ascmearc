//! Cēaptūn's quests (#340; docs/design/campaign.md §6.2): the three chains of Reeve Leofric,
//! Sister Hild, and Factor Wulfrun, each offered one at a time; the two reveals (Fennmynster as
//! the fen minster is accepted, Fyrdelf as the lost shaft is, which waits for the barrow's
//! heart); the chalice handed in; the branches' arrival lines; and a replay.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::dump::{self, Layer};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::plain_marks;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

const HILD: Pos = Pos::new(27, 25);
const GODGIFU: Pos = Pos::new(46, 26);
const LEOFRIC: Pos = Pos::new(60, 26);
const WULFRUN: Pos = Pos::new(72, 26);

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn town() -> World {
    World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn")
}

/// Puts the player west of `npc`, so they talk to the east.
fn beside(world: &mut World, npc: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = npc.step(Dir::W);
    world.perceive(&mut Vec::new());
}

fn topics(world: &World, npc: Pos) -> Vec<String> {
    let id = (world.state.actor_at("ceaptun", npc))
        .expect("someone there")
        .id;
    (world.topics(id).into_iter()).map(|t| t.id).collect()
}

fn carried(world: &World, object: &str) -> u32 {
    let object = world.content().object_id(object).expect("an object");
    crate::world::people::shop::count_of(&world.state().player().inventory, object)
}

/// Marks `done` quests done, as if handed in.
fn done(world: &mut World, done: &[&str]) {
    let records: Vec<String> = (done.iter())
        .map(|q| format!(r#""{q}": {{"stage": "done", "completed": 1}}"#))
        .collect();
    let json = format!(r#"{{"records": {{{}}}}}"#, records.join(", "));
    world.state.quests = serde_json::from_str(&json).expect("quests");
}

/// Grants the player experience, a little at a time, until they reach `level`.
fn up_to(world: &mut World, level: u8) {
    while world.player_level() < level {
        act(world, "xp:10 levelup:auto");
    }
    assert_eq!(world.player_level(), level);
}

#[test]
fn each_giver_offers_the_first_quest_of_their_chain() {
    let w = town();
    assert_eq!(
        topics(&w, HILD),
        [
            "quest-grave_goods",
            "mynster",
            "fen",
            "cure",
            "mend",
            "decurse"
        ]
    );
    assert_eq!(
        topics(&w, LEOFRIC),
        ["quest-barrow_rats", "town", "barrow", "duke"]
    );
    // Wulfrun's chain waits for the barrow's heart.
    assert_eq!(
        topics(&w, WULFRUN),
        ["diggings", "trade", "appraisal", "identify"]
    );
    // Godgifu gives none.
    assert_eq!(
        topics(&w, GODGIFU),
        ["barrows", "marsh", "mines", "volcano", "pass", "seat"]
    );
    // Each chain goes on once its quest before is done.
    let mut w = town();
    done(&mut w, &["grave_goods", "barrow_rats"]);
    assert_eq!(topics(&w, HILD)[0], "quest-fen_minster");
    assert_eq!(topics(&w, LEOFRIC)[0], "quest-barrow_heart");
    done(
        &mut w,
        &["grave_goods", "fen_minster", "barrow_rats", "barrow_heart"],
    );
    assert_eq!(topics(&w, HILD)[0], "quest-water_keeps");
    assert_eq!(topics(&w, LEOFRIC)[0], "quest-wight");
}

#[test]
fn the_lost_shaft_waits_for_the_barrows_heart() {
    let mut w = town();
    done(&mut w, &["barrow_rats"]);
    assert_eq!(topics(&w, WULFRUN)[0], "diggings");
}

#[test]
fn the_barrows_heart_done_wulfrun_offers_the_lost_shaft() {
    let mut w = town();
    done(&mut w, &["barrow_rats", "barrow_heart"]);
    assert_eq!(topics(&w, WULFRUN)[0], "quest-lost_shaft");
}

/// The lost shaft's level, below which Wulfrun will not give it.
fn shafts_level() -> u8 {
    let def = CONTENT.quest(CONTENT.quest_id("lost_shaft").expect("the quest"));
    def.min_level.as_ref().expect("a level it waits for").0
}

/// The barrow's heart done, the player at `level`, beside Wulfrun, asking for the lost shaft.
fn asked_for_the_shaft_at(level: u8) -> World {
    let mut w = town();
    done(&mut w, &["barrow_rats", "barrow_heart"]);
    beside(&mut w, WULFRUN);
    up_to(&mut w, level);
    act(&mut w, "ask:E:quest-lost_shaft");
    w
}

#[test]
fn asked_too_early_she_thinks_the_player_not_ready() {
    let w = asked_for_the_shaft_at(shafts_level() - 1);
    assert!(
        texts(&w)
            .last()
            .unwrap()
            .starts_with("Factor Wulfrun says: \"The old diggings? Oh, I think not, not yet.")
    );
}

#[test]
fn asked_too_early_she_gives_nothing() {
    let w = asked_for_the_shaft_at(shafts_level() - 1);
    assert!(
        w.perception()
            .quests()
            .iter()
            .all(
                |q| crate::messages::english_arg(w.content(), &q.name, "bare") != "The lost shaft"
            )
    );
}

#[test]
fn asked_too_early_she_marks_nothing() {
    let w = asked_for_the_shaft_at(shafts_level() - 1);
    assert!(w.state.revealed.is_empty());
}

#[test]
fn asked_too_early_she_is_still_asked_about_it() {
    let w = asked_for_the_shaft_at(shafts_level() - 1);
    assert_eq!(topics(&w, WULFRUN)[0], "quest-lost_shaft");
}

#[test]
fn asked_at_its_level_she_marks_fyrdelf() {
    let w = asked_for_the_shaft_at(shafts_level());
    assert!(w.state.revealed.contains("fyrdelf"));
    assert_eq!(
        texts(&w).last().unwrap(),
        "Factor Wulfrun marks Fyrdelf on your map."
    );
}

#[test]
fn asked_at_its_level_the_log_says_where_the_shaft_lies() {
    let w = asked_for_the_shaft_at(shafts_level());
    let log = &crate::test_support::quest_log(&w)[0];
    assert_eq!(
        log.objective,
        "Factor Wulfrun wants you to reach Fyrdelf 2. The shaft lies in Ascdūn, in the hills under Fyrbeorg, north of the ford."
    );
}

/// The overworld made after the reveal, the player out on it.
fn out_after_the_shaft() -> World {
    let mut w = asked_for_the_shaft_at(shafts_level());
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = Pos::new(45, 17);
    act(&mut w, "ascend"); // the quick leave: nobody in town is hostile
    assert_eq!(w.perception().level_id(), "ascmearc");
    w
}

#[test]
fn out_on_the_overworld_fyrdelfs_way_in_is_known() {
    let w = out_after_the_shaft();
    let known = dump::layer_rows(&w, Layer::Locations).join("\n");
    assert!(known.contains("(97, 21) Fyrdelf"), "{known}");
}

#[test]
fn out_on_the_overworld_a_way_in_not_marked_stays_unknown() {
    let w = out_after_the_shaft();
    let known = dump::layer_rows(&w, Layer::Locations).join("\n");
    assert!(!known.contains("Fennmynster"), "{known}");
}

#[test]
fn the_fen_minster_is_marked_as_sister_hild_sends_the_player() {
    let mut w = town();
    beside(&mut w, HILD);
    // The chalice first: brought from the barrow and handed in.
    act(&mut w, "ask:E:quest-grave_goods");
    let chalice = CONTENT.object_id("silver_chalice").expect("the chalice");
    let id = w.state.player;
    (w.state.actors.get_mut(&id).expect("player").inventory).push(Stack::new(chalice, 1));
    act(&mut w, "ask:E:quest-grave_goods");
    assert_eq!(carried(&w, "silver_chalice"), 0);
    assert_eq!(carried(&w, "gold_coin"), 40);
    assert!(w.state.revealed.is_empty());

    act(&mut w, "ask:E:quest-fen_minster");
    assert!(w.state.revealed.contains("fennmynster"));
    let lines = texts(&w);
    let n = lines.len();
    assert!(lines[n - 2].contains("Here, let me show you"));
    assert_eq!(lines[n - 1], "Sister Hild marks Fennmynster on your map.");
    let active = (crate::test_support::quest_log(&w).into_iter())
        .find(|q| q.name == "The fen minster")
        .expect("in the log");
    assert_eq!(
        active.objective,
        "Sister Hild wants you to reach Fennmynster 3. The minster lies in Micelfenn, east of Fennhām."
    );
    // Asking again reminds, and marks nothing twice.
    act(&mut w, "ask:E:quest-fen_minster");
    assert!(!texts(&w).last().unwrap().contains("marks"));
}

/// Hands Sister Hild the chalice for Grave goods (#1329).
fn hand_in_the_chalice(w: &mut World) {
    beside(w, HILD);
    act(w, "ask:E:quest-grave_goods");
    let chalice = CONTENT.object_id("silver_chalice").expect("the chalice");
    let id = w.state.player;
    (w.state.actors.get_mut(&id).expect("player").inventory).push(Stack::new(chalice, 1));
    act(w, "ask:E:quest-grave_goods");
}

#[test]
fn grave_goods_trains_heal_in_one_untrained() {
    let heal = CONTENT.skill_id("heal").expect("heal");
    let mut w = town();
    assert_eq!(w.state.player().skills.get(heal), None);
    let levels = w.state.levels_rng.clone();
    hand_in_the_chalice(&mut w);
    let value = (w.state.player().skills.value(heal)).expect("trained now");
    assert!((1..=4).contains(&value), "1d4: {value}");
    assert_eq!(w.state.player().skills.get(heal).expect("heal").marks, 0);
    assert_ne!(w.state.levels_rng, levels, "rolled on the levels stream");
    let log = texts(&w);
    assert!(
        log.contains(&"Sister Hild shows you how to dress a wound.".to_string()),
        "{log:?}"
    );
    assert!(!log.iter().any(|m| m.contains("more of healing")));
}

#[test]
fn grave_goods_gives_a_trained_healer_a_hundred_marks() {
    let heal = CONTENT.skill_id("heal").expect("heal");
    let mut w = town();
    plain_marks(&mut w);
    w.player_mut().skills.add(heal, 30);
    w.player_mut().skills.mark(heal);
    hand_in_the_chalice(&mut w);
    // 101 marks reach `[rolls] auto_at` (100): Heal rolls once at once (#1328), and the roll
    // spends its share of the marks.
    let rules = CONTENT.skill_rolls();
    assert_eq!(rules.auto_at, 100);
    let trained = w.state.player().skills.get(heal).expect("heal");
    assert!(trained.value > 30, "the automatic roll raised Heal");
    assert_eq!(trained.marks, 101 - rules.spent(101));
    assert!(trained.marks < rules.auto_at, "one roll, not two");
    let log = texts(&w);
    let learn = log.iter().position(|m| m == "You learn more of healing.");
    let improves = log.iter().position(|m| m == "Your heal improves.");
    assert!(learn.is_some() && learn < improves, "{log:?}");
    assert!(!log.iter().any(|m| m.contains("dress a wound")));
}

#[test]
fn a_reward_naming_an_unknown_skill_is_refused() {
    let hild = "campaigns/ascmearc/data/quests/hild.toml";
    let text = include_str!("../../../../../assets/campaigns/ascmearc/data/quests/hild.toml");
    let mut files = ContentFiles::builtin();
    for (from, expect) in [
        ("skills = { healing = ", "reward: unknown skill `healing`"),
        (
            "skills = { heal = { taught = \"T.\" }, heal_x = ",
            "reward: skill `heal` needs `start` or `marks`",
        ),
    ] {
        files.insert(hild, &text.replace("skills = { heal = ", from));
        let err = Content::load(&files).expect_err(expect);
        assert!(err.to_string().contains(expect), "{err}");
    }
}

#[test]
fn kills_in_cealdhlaw_count_for_the_reeve() {
    let mut w = town();
    w.state.quests = serde_json::from_str(
        r#"{"kills": {"cealdhlaw:1": {"rat": 3}, "cealdhlaw:3": {"rat": 2}}}"#,
    )
    .expect("quests");
    beside(&mut w, LEOFRIC);
    act(&mut w, "ask:E:quest-barrow_rats ask:E:quest-barrow_rats");
    assert_eq!(
        carried(&w, "gold_coin"),
        25,
        "five rats on any of its levels"
    );
    assert_eq!(topics(&w, LEOFRIC)[0], "quest-barrow_heart");
}

#[test]
fn the_branches_say_their_arrival_lines_on_their_first_level() {
    for (level, line) in [
        ("cealdhlaw:1", "Cold air breathes up from the mound."),
        ("fennmynster:1", "The water is up to the third step."),
        ("fyrdelf:1", "The galleries smell of sulphur."),
    ] {
        assert_eq!(CONTENT.arrival(level), Some(line));
        let mut w = town();
        w.travel(level, None).expect("travels");
        // Said on arrival (a hint of the level's hidden wealth may follow it).
        assert!(
            texts(&w).iter().any(|t| t == line),
            "{level}: {:?}",
            texts(&w)
        );
    }
    assert_eq!(CONTENT.arrival("cealdhlaw:2"), None, "the first level only");
    assert_eq!(
        CONTENT.arrival("ceaptun"),
        Some("Market day in Cēaptūn: the square is loud.")
    );
}

#[test]
fn taking_up_the_chalice_replays_exactly() {
    let mut w = town();
    let mut replay = Replay::new(&w);
    let actions = "move:SW*4 move:W*15 open:SW move:SW move:S*2 chat:SE \
                   ask:SE:quest-grave_goods";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(crate::test_support::quest_log(&w)[0].name, "Grave goods");
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
