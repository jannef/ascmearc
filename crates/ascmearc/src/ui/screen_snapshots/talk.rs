//! Screen snapshot cases (`super`): talk, quests, and messages.

use super::*;

/// Next to the hub's hermit, put there (no walk).
macro_rules! hermit {
    () => {
        "goto:77,17"
    };
}

/// Thirteen profane gifts, then a day and some hours of the doom they bring.
const DOOMED: &str = "gift:adder_quick gift:bile_spitting gift:clawed gift:craven gift:devourer \
    gift:ember_veined gift:fell_minded gift:hill_thewed gift:horned gift:hungering \
    gift:many_eyed gift:midden_gut gift:oak_hearted skip:30h";

cases! {
    // Talk, quests, messages.
    dialogue_screen: Case {
        name: "dialogue-screen",
        actions: concat!(hermit!(), " chat:SE ask:SE:rooms"),
        screen: Some("dialogue"),
        ..BASE
    },
    // A rival's offer on the first arrival at her top: the dialogue screen opens on it,
    // with the two topics.
    quarrel_offer: Case {
        name: "quarrel-offer",
        scenario: "quarrel",
        actions: "ask:E:quest-quarrel move:N move:W*2 move:N ascend",
        screen: Some("dialogue"),
        ..BASE
    },
    // Cēaptūn's Sister Hild: a proper name, topics, and two services with their prices.
    dialogue_services: Case {
        name: "dialogue-services",
        scenario: "ceaptun",
        actions: "goto:26,24 chat:SE",
        screen: Some("dialogue"),
        ..BASE
    },
    // The same temple to a drow of the Weaver (prayer S6): at a Neutral band Sister Hild
    // greets a faith the dark powers answer coldly, and serves them all the same.
    dialogue_temple_dark: Case {
        name: "dialogue-temple-dark",
        scenario: "ceaptun",
        character: Some("drow,warrior"),
        actions: "goto:26,24 chat:SE",
        screen: Some("dialogue"),
        ..BASE
    },
    // And to a dwarf of the Spark: another church of the Light, greeted as her own.
    dialogue_temple_spark: Case {
        name: "dialogue-temple-spark",
        scenario: "ceaptun",
        character: Some("dwarf,warrior"),
        actions: "goto:26,24 chat:SE",
        screen: Some("dialogue"),
        ..BASE
    },
    // Cēaptūn's Factor Wulfrun: an appraisal, priced per thing.
    dialogue_appraisal: Case {
        name: "dialogue-appraisal",
        scenario: "ceaptun",
        actions: "goto:72,25 chat:S",
        screen: Some("dialogue"),
        ..BASE
    },
    // Cēaptūn's Wat One-Eye: the guild's chain, one quest topic at a time, before his
    // own two.
    dialogue_guild: Case {
        name: "dialogue-guild",
        scenario: "ceaptun",
        actions: "goto:81,26 chat:S",
        screen: Some("dialogue"),
        ..BASE
    },
    // The arrival's line, read already and longer than a row: it wraps.
    message_line_older: Case {
        name: "message-line-older",
        scenario: "ascmearc",
        actions: "wait",
        ..BASE
    },
    message_line_older_fi: Case {
        name: "message-line-older-fi",
        scenario: "ascmearc",
        actions: "wait",
        lang: Some("fi"),
        ..BASE
    },
    // The same in Finnish: a quest's topic is named by its key, as the others are.
    dialogue_guild_fi: Case {
        name: "dialogue-guild-fi",
        scenario: "ceaptun",
        actions: "goto:81,26 chat:S",
        screen: Some("dialogue"),
        lang: Some("fi"),
        ..BASE
    },
    // Cēaptūn's smith, Eadric, the smithy's keeper: his topics, then Metalcraft taught
    // for 2000 gold.
    dialogue_smith: Case {
        name: "dialogue-smith",
        scenario: "ceaptun",
        actions: "move:NW*5 move:N*2 move:W*2 move:N chat:N",
        screen: Some("dialogue"),
        ..BASE
    },
    // An aristocrat's butler at the Gæsthūs: the stipend of a few levels handed
    // over, then a flattering one-liner, in the message history.
    servant_stipend: Case {
        name: "servant-stipend",
        scenario: "ceaptun",
        character: Some("human,aristocrat"),
        actions: "xp:3334 levelup:auto move:NE*7 move:E*2 open:N move:N*2 move:NW*4 chat:W chat:W",
        screen: Some("messages"),
        ..BASE
    },
    // Investing with Factor Wulfrun: 100 gold put in, a month gone, and the
    // dialogue screen on what the stake is worth and the deals beside her own topics.
    partner_invest: Case {
        name: "partner-invest",
        scenario: "ceaptun",
        character: Some("human,merchant"),
        actions: "goto:71,26 chat:E ask:E:invest_100 skip:24h*30 chat:E",
        screen: Some("dialogue"),
        ..BASE
    },
    // A craftsperson's patron at the Gæsthūs: a commission given with its stock, then
    // the reminder while it waits, in the message history.
    patron_commission: Case {
        name: "patron-commission",
        scenario: "ceaptun",
        character: Some("human,craftsperson"),
        talents: Some("smith,wright,healthy,lean,wortcunner"),
        actions: "xp:40000 levelup:auto move:NE*7 move:E*2 open:N move:N*2 move:E*4 chat:E chat:E",
        screen: Some("messages"),
        ..BASE
    },
    quest_offer: Case {
        name: "quest-offer",
        actions: concat!(hermit!(), " chat:SE ask:SE:quest-rats"),
        screen: Some("dialogue"),
        ..BASE
    },
    // A rolled quest: the courtyard's gardener, whose offer names what was drawn as it
    // was given.
    quest_offer_rolled: Case {
        name: "quest-offer-rolled",
        scenario: "courtyard",
        actions: "goto:22,3 ask:N:quest-slug_charm",
        screen: Some("dialogue"),
        ..BASE
    },
    // The hermit's quest, below the showcase's errand, chosen.
    quest_log: Case {
        name: "quest-log",
        actions: concat!(hermit!(), " ask:SE:quest-rats"),
        screen: Some("quests"),
        keys: Some("Down"),
        ..BASE
    },
    // A rolled quest's first breadcrumb, filled.
    quest_log_rolled: Case {
        name: "quest-log-rolled",
        scenario: "courtyard",
        actions: "goto:22,3 ask:N:quest-slug_charm",
        screen: Some("quests"),
        keys: Some("Down"),
        ..BASE
    },
    // The errand: first in the log, no giver's words, borne once Stonebiter is picked up.
    quest_log_errand: Case {
        name: "quest-log-errand",
        scenario: "quarry",
        actions: "move:W pickup",
        screen: Some("quests"),
        ..BASE
    },
    // The thirteenth profane gift's doom, below the errand, on a narrow console and a wide one,
    // and in Finnish.
    quest_log_doom: Case {
        name: "quest-log-doom",
        actions: DOOMED,
        screen: Some("quests"),
        keys: Some("Down"),
        ..BASE
    },
    quest_log_doom_narrow: Case {
        name: "quest-log-doom-narrow",
        actions: DOOMED,
        screen: Some("quests"),
        keys: Some("Down"),
        size: (80, 25),
        ..BASE
    },
    quest_log_doom_finnish: Case {
        name: "quest-log-doom-finnish",
        actions: DOOMED,
        screen: Some("quests"),
        keys: Some("Down"),
        lang: Some("fi"),
        ..BASE
    },
    // The Ascmearc's errand in the words of why the character came: a priest sent by
    // her elders (seed 1), a thief in debt (seed 1).
    quest_log_motive_charged: Case {
        name: "quest-log-motive-charged",
        scenario: "ascmearc",
        seed: Some(1),
        character: Some("human,priest"),
        run: true,
        screen: Some("quests"),
        ..BASE
    },
    quest_log_motive_debt: Case {
        name: "quest-log-motive-debt",
        scenario: "ascmearc",
        seed: Some(1),
        character: Some("human,thief"),
        run: true,
        screen: Some("quests"),
        ..BASE
    },
    message_history: Case {
        name: "message-history",
        actions: concat!(hermit!(), " chat:SE ask:SE:quest-rats"),
        screen: Some("messages"),
        ..BASE
    },
    more_prompt: Case {
        name: "more-prompt",
        actions: concat!(hermit!(), " chat:SE ask:SE:quest-rats"),
        ..BASE
    },
}

/// Factor Wulfrun asked about the lost shaft before level 5: the topic is listed, her reply
/// says the player is not ready yet, and nothing is given or marked. The content lifts the
/// quest's prerequisite (the barrow's heart, deep in Cealdhlāw), and the player stands beside
/// her.
#[test]
fn quest_refused_as_too_early() {
    let mut files = ascmearc_assets::files();
    let path = "campaigns/ascmearc/data/quests/wulfrun.toml";
    let quests = include_str!("../../../../../assets/campaigns/ascmearc/data/quests/wulfrun.toml");
    let lifted = quests.replacen("requires = \"barrow_heart\"\n", "", 1);
    assert_ne!(lifted, quests, "the lost shaft requires the barrow's heart");
    files.insert(path, &lifted);
    let content = Arc::new(Content::load(&files).expect("content"));
    let case = Case {
        name: "quest-refused-early",
        scenario: "ceaptun",
        actions: "goto:72,25 ask:S:quest-lost_shaft",
        screen: Some("dialogue"),
        ..BASE
    };
    check_with(&case, content);
}

/// The test quarrel with its goal met as it is given: its two kills lifted to none, so
/// the scholar takes it in at once, with no climb and no fight. What the parting does is
/// the same whoever fell.
fn quarrel_met() -> Arc<Content> {
    let mut files = ascmearc_assets::files();
    let path = "campaigns/showcase/data/quests/quarrel.toml";
    let quests = include_str!("../../../../../assets/campaigns/showcase/data/quests/quarrel.toml");
    let met = quests.replacen("count = 2\n", "count = 0\n", 1);
    assert_ne!(met, quests, "the quarrel asks for two kills");
    files.insert(path, &met);
    Arc::new(Content::load(&files).expect("content"))
}

/// The test quarrel's parting: the quest handed in to the scholar, and the one dialog
/// asks Leave or Betray; Esc does not close it.
#[test]
fn quarrel_parting() {
    let case = Case {
        name: "quarrel-parting",
        scenario: "quarrel",
        actions: "ask:E:quest-quarrel ask:E:quest-quarrel",
        keys: Some("Esc"),
        ..BASE
    };
    check_with(&case, quarrel_met());
}

/// The quarrel's hand-in asked on the dialogue screen, for the tests of what opens after it.
/// A level bought first, so the hand-in brings none to choose over the dialog.
fn handed_in() -> App {
    let case = Case {
        scenario: "quarrel",
        actions: "xp:1500 levelup:auto ask:E:quest-quarrel chat:E",
        screen: Some("dialogue"),
        ..BASE
    };
    let mut app = start(&case, quarrel_met());
    press_keys(&mut app, "1");
    app
}

/// Whether the run has a parting pending.
fn parting(app: &App) -> bool {
    app.game().world.perception().parting().is_some()
}

/// The other side: the quest given and not yet handed in, nothing pends.
#[test]
fn no_parting_pends_before_the_hand_in() {
    let case = Case {
        scenario: "quarrel",
        actions: "ask:E:quest-quarrel",
        ..BASE
    };
    assert!(!parting(&start(&case, quarrel_met())));
}

#[test]
fn the_hand_in_leaves_the_parting_pending() {
    assert!(parting(&handed_in()));
}

/// The scholar's thanks, on the dialogue screen still open, and nothing asked yet.
#[test]
fn the_thanks_show_before_the_parting_is_asked() {
    let app = handed_in();
    let thanks = "Two of us, and I am still talking.";
    let said = app
        .game()
        .world
        .messages()
        .iter()
        .any(|m| m.text.contains(thanks));
    assert!(said, "the thanks");
    assert!(!app.client.screens().is_empty(), "the thanks shown");
    assert!(!app.client.screens().asks_required());
}

#[test]
fn closing_the_thanks_asks_the_parting() {
    let mut app = handed_in();
    press_keys(&mut app, "Esc");
    assert!(app.client.screens().asks_required());
}

#[test]
fn the_parting_must_be_answered() {
    let mut app = handed_in();
    press_keys(&mut app, "Esc");
    press_keys(&mut app, "Esc");
    assert!(app.client.screens().asks_required());
}

#[test]
fn leave_answers_the_parting() {
    let mut app = handed_in();
    press_keys(&mut app, "Esc");
    assert!(parting(&app), "the premise: a parting asked");
    press_keys(&mut app, "Enter");
    assert!(!parting(&app));
    assert!(!app.client.screens().asks_required());
}
