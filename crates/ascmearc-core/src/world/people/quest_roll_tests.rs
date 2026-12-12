//! Rolled quests and the giving rules' named monsters (#422; the guild design
//! §5, §8.4, §11): a roll drawn as the quest is given, the same for the same seed and state,
//! never drawn again, kept by saves and replays; only branches the player can enter are drawn;
//! kills before the giving do not count; a variant reveals its own location only; the dev
//! `quest_roll`; a named monster's death counts at any hand and any time; the load checks of
//! picks, variants, and placeholders; Quarry sense and Sworn foe.

use crate::action::parse_actions;
use crate::content::{ContentFiles, TrapId};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::test_support::{builtin, run as act, texts};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// Godgifu, in the Gæsthūs: she gives the test quests.
const GODGIFU: Pos = Pos::new(46, 26);

const BOUNTY: &str = r#"
[[quest]]
id = "bounty"
name = "A bounty"
giver = "godgifu"
type = "kill"
pick = { creatures = ["cealdhlaw", "fennmynster", "fyrdelf"] }
reward = { gold = 40, xp = 60 }
offer = "There's a price on {target:a}. Counts from today, mind. {where:Name}"
reminder = "{target:A}. {where:Name}"
done = "That's the one."
where = "They're known in {branch:name}."

[[quest]]
id = "score"
name = "A score and five"
giver = "godgifu"
type = "kill"
count = 25
pick = { tags = ["kobold", "goblin"] }
offer = "A score and five {target:name}: {members:name}."
reminder = "{count:name} {target:name}."
done = "Done."

[[quest]]
id = "wanted"
name = "Wanted"
giver = "godgifu"
type = "kill"
offer = "{target:Name}?"
reminder = "Still {target:name}."
done = "Done."

[[quest.variant]]
id = "fen"
target = "giant_leech"
reveals = { location = "fennmynster" }
where = "In the fen."
offer = "The leeches of the fen. Go."

[[quest.variant]]
id = "fyr"
target = "fire_drake"
weight = 3
reveals = { location = "fyrdelf" }
where = "Under the mountain."
"#;

fn content_with(quests: &str) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.insert("campaigns/ascmearc/data/quests/roll_test.toml", quests);
    Arc::new(Content::load(&files).expect("test content is valid"))
}

/// A run in Cēaptūn with the test quests, `seed` its seed, the player beside Godgifu.
fn town(seed: u64) -> World {
    let mut w = World::new(content_with(BOUNTY), "ceaptun", Some(seed)).expect("a run in Cēaptūn");
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = GODGIFU.step(Dir::W);
    w.perceive(&mut Vec::new());
    w
}

fn roll(world: &World, id: &str) -> Option<crate::content::Roll> {
    world.quests().record(id).and_then(|r| r.roll.clone())
}

fn logged(world: &World, id: &str) -> crate::test_support::LoggedQuest {
    (crate::test_support::quest_log(world).into_iter())
        .find(|q| q.id == id)
        .expect("in the log")
}

fn def<'a>(world: &'a World, id: &str) -> &'a crate::content::QuestDef {
    let content = world.content();
    content.quest(content.quest_id(id).expect("a quest"))
}

/// The creature types of branch `branch`'s population (a family by its own id).
fn population(world: &World, branch: &str) -> Vec<String> {
    let content = world.content();
    let spawning = (content.dungeon(branch).and_then(|d| d.spawning.as_ref())).expect("lives");
    (spawning.population.iter())
        .map(|&c| content.family_key(c).to_string())
        .collect()
}

#[test]
fn a_roll_is_drawn_as_the_quest_is_given_and_never_again() {
    let mut w = town(11);
    assert_eq!(roll(&w, "bounty"), None);
    act(&mut w, "ask:E:quest-bounty");
    let first = roll(&w, "bounty").expect("drawn as it is given");
    assert_eq!((first.variant.as_deref(), first.count), (None, 1));
    // Of Cealdhlāw's population, the one branch open, and no unique.
    assert!(
        population(&w, "cealdhlaw").contains(&first.target),
        "{first:?}"
    );
    let c = w.content().creature_id(&first.target).expect("a type");
    assert!(!w.content().creature(c).unique);
    // Its words are filled; the log has the first breadcrumb and where.
    let name = w.content().creature(c).name.clone();
    let offer = texts(&w)
        .into_iter()
        .rev()
        .find(|m| m.contains("says:"))
        .expect("said");
    assert!(offer.contains(&format!(
        "a price on {} {name}.",
        crate::text::article(&name)
    )));
    assert!(!offer.contains('{'), "{offer}");
    assert!(offer.ends_with("They're known in Cealdhlāw.\""), "{offer}");
    assert_eq!(
        logged(&w, "bounty").objective,
        format!(
            "Godgifu wants you to kill {} {name}. They're known in Cealdhlāw.",
            crate::text::article(&name)
        )
    );
    assert_eq!(
        logged(&w, "bounty").target.as_deref(),
        Some(first.target.as_str())
    );
    // Asked again: the reminder, and the roll stands.
    act(&mut w, "ask:E:quest-bounty");
    assert_eq!(roll(&w, "bounty").as_ref(), Some(&first));
    // The same seed and state draw the same.
    let mut again = town(11);
    act(&mut again, "ask:E:quest-bounty");
    assert_eq!(roll(&again, "bounty"), Some(first.clone()));
    // A save keeps it.
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(roll(&loaded, "bounty"), Some(first));
    assert_eq!(loaded.perception().quests(), w.perception().quests());
}

#[test]
fn rolls_survive_a_replay_exactly() {
    // The bounty given by Sister Hild, the player put beside her (north-west of her).
    let content = content_with(&BOUNTY.replacen("giver = \"godgifu\"", "giver = \"hild\"", 1));
    let mut w = World::new(content, "ceaptun", Some(5)).expect("a run in Cēaptūn");
    let at = (w.state.actors.values())
        .find(|a| a.rare().npc.as_deref() == Some("hild") && a.level == w.state.current_level)
        .map(|a| a.pos.step(Dir::NW))
        .expect("Hild in Cēaptūn");
    let mut replay = Replay::new(&w);
    let actions = format!(
        "goto:{},{} ask:SE:quest-bounty wait ask:SE:quest-bounty wait",
        at.x, at.y
    );
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    assert!(roll(&w, "bounty").is_some());
    assert_eq!(roll(&verified, "bounty"), roll(&w, "bounty"));
}

#[test]
fn only_the_branches_the_player_can_enter_are_drawn() {
    let mut w = town(1);
    let content = w.content().clone();
    let open = population(&w, "cealdhlaw");
    let fen = population(&w, "fennmynster");
    // Uniques and animated objects are never drawn.
    let unique = |c: &String| {
        let c = content.creature_id(c).expect("a type");
        content.creature(c).unique || content.creature(c).animated.is_some()
    };
    let only_fen: Vec<&String> = (fen.iter())
        .filter(|c| !open.contains(c) && !unique(c))
        .collect();
    assert!(!only_fen.is_empty(), "the fen has its own");
    let pool = |w: &World| -> Vec<String> {
        (w.quest_pool(def(w, "bounty")).into_iter())
            .map(|c| c.target)
            .collect()
    };
    assert!(pool(&w).iter().all(|t| open.contains(t)), "{:?}", pool(&w));
    assert!(w.branch_open("cealdhlaw") && !w.branch_open("fennmynster"));
    // Revealed, the minster's creatures are drawn too.
    act(&mut w, "reveal:fennmynster");
    assert!(w.branch_open("fennmynster"));
    let now = pool(&w);
    assert!(only_fen.iter().all(|c| now.contains(c)), "{now:?}");
    // Uniques never are.
    assert!((now.iter()).all(|t| {
        let c = content.creature_id(t).expect("a type");
        !content.creature(c).unique
    }));
}

#[test]
fn kills_before_the_giving_do_not_count() {
    let mut w = town(3);
    // Two of every type the bounty may draw, killed before it is given.
    for target in (w.quest_pool(def(&w, "bounty")).into_iter()).map(|c| c.target) {
        let c = w.content().creature_id(&target).expect("a type");
        w.tally_kill(c, "cealdhlaw:1");
        w.tally_kill(c, "cealdhlaw:1");
    }
    act(&mut w, "ask:E:quest-bounty");
    assert_eq!(logged(&w, "bounty").status, "0 / 1 killed.");
    let drawn = roll(&w, "bounty").expect("drawn").target;
    let c = w.content().creature_id(&drawn).expect("a type");
    w.tally_kill(c, "cealdhlaw:2");
    assert_eq!(logged(&w, "bounty").status, "Return to Godgifu.");
}

#[test]
fn a_tag_pick_names_its_members() {
    let mut w = town(2);
    act(&mut w, "ask:E:quest-score");
    let drawn = roll(&w, "score").expect("drawn");
    assert!(
        ["tag:goblin", "tag:kobold"].contains(&drawn.target.as_str()),
        "{drawn:?}"
    );
    assert_eq!(drawn.count, 25);
    let objective = logged(&w, "score").objective;
    let expected = if drawn.target == "tag:kobold" {
        "Godgifu wants you to kill 25 kobolds: kobolds, kobold archers, and kobold shamans."
    } else {
        "Godgifu wants you to kill 25 goblins:"
    };
    assert!(objective.starts_with(expected), "{objective}");
}

/// Each variant of the test wanted: its id, its location, the other's, and their names.
const VARIANTS: [(&str, &str, &str, &str, &str); 2] = [
    ("fen", "fennmynster", "fyrdelf", "Fennmynster", "Fyrdelf"),
    ("fyr", "fyrdelf", "fennmynster", "Fyrdelf", "Fennmynster"),
];

/// [`town`] on a run seed rigged for the wanted's one draw (`quest/wanted`) to come to
/// `variant`, the wanted given.
fn wanted(variant: &str) -> World {
    let w = town(0);
    let (pool, variants) = {
        let def = def(&w, "wanted");
        let Some(crate::content::Rolled::Variants(variants)) = &def.roll else {
            panic!("the wanted draws a variant");
        };
        let ids: Vec<String> = variants.iter().map(|v| v.id.clone()).collect();
        (w.quest_pool(def), ids)
    };
    let seed = crate::test_support::rig_seed("quest/wanted", |rng| {
        (rng.weighted(&pool, |c| c.weight))
            .and_then(|c| c.variant)
            .is_some_and(|i| variants[i] == variant)
    });
    let mut w = town(seed);
    act(&mut w, "ask:E:quest-wanted");
    let drawn = roll(&w, "wanted").and_then(|r| r.variant);
    assert_eq!(drawn.as_deref(), Some(variant));
    w
}

#[test]
fn a_variant_reveals_its_own_location_and_no_other() {
    for (variant, mine, other, ..) in VARIANTS {
        let w = wanted(variant);
        assert!(w.state.revealed.contains(mine), "{variant}");
        assert!(!w.state.revealed.contains(other), "{variant}");
    }
}

#[test]
fn a_variant_drawn_marks_its_location_on_the_map() {
    for (variant, _, _, name, _) in VARIANTS {
        let w = wanted(variant);
        assert_eq!(
            texts(&w).last().unwrap(),
            &format!("Godgifu marks {name} on your map.")
        );
    }
}

#[test]
fn a_variants_objective_names_its_target_and_where() {
    for (variant, objective) in [
        (
            "fen",
            "Godgifu wants you to kill a giant leech. In the fen.",
        ),
        (
            "fyr",
            "Godgifu wants you to kill the fire drake. Under the mountain.",
        ),
    ] {
        assert_eq!(logged(&wanted(variant), "wanted").objective, objective);
    }
}

#[test]
fn a_variant_with_an_offer_of_its_own_says_it() {
    let w = wanted("fen");
    assert!(
        texts(&w)
            .iter()
            .any(|m| m.contains("The leeches of the fen. Go."))
    );
}

#[test]
fn on_the_overworld_only_the_variants_location_is_known() {
    for (variant, _, _, name, other_name) in VARIANTS {
        let mut w = wanted(variant);
        let id = w.state.player;
        w.state.actors.get_mut(&id).expect("player").pos = Pos::new(45, 17);
        act(&mut w, "ascend");
        let known = dump::layer_rows(&w, Layer::Locations).join("\n");
        assert!(known.contains(name), "{known}");
        assert!(!known.contains(other_name), "{known}");
    }
}

#[test]
fn the_truth_is_not_what_the_player_sees_of_the_overworld() {
    let mut w = wanted("fen");
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = Pos::new(45, 17);
    act(&mut w, "ascend");
    let truth = dump::layer_rows(&w, Layer::Truth).join("\n");
    let view = dump::layer_rows(&w, Layer::View).join("\n");
    assert_ne!(truth, view);
}

#[test]
fn the_dev_roll_replaces_a_roll_without_progress() {
    let mut w = town(4);
    let before = w.quests().clone();
    act(&mut w, "quest_roll:wanted:fen");
    assert_eq!(w.quests(), &before, "refused: not given yet");
    act(&mut w, "ask:E:quest-wanted");
    act(&mut w, "quest_roll:wanted:nobody");
    assert!(texts(&w).last().unwrap().contains("cannot draw"));
    act(&mut w, "quest_roll:wanted:fyr");
    assert_eq!(
        roll(&w, "wanted").and_then(|r| r.variant).as_deref(),
        Some("fyr")
    );
    assert!(w.state.revealed.contains("fyrdelf"));
    act(&mut w, "quest_roll:wanted:fen");
    assert_eq!(
        roll(&w, "wanted").and_then(|r| r.variant).as_deref(),
        Some("fen")
    );
    assert!(w.state.revealed.contains("fennmynster"));
    // A pick's target by its id, kills counted from now.
    act(&mut w, "ask:E:quest-bounty quest_roll:bounty:rat");
    assert_eq!(roll(&w, "bounty").map(|r| r.target).as_deref(), Some("rat"));
    let rat = w.content().creature_id("rat").expect("rat");
    w.tally_kill(rat, "cealdhlaw:1");
    let after = w.quests().clone();
    act(&mut w, "quest_roll:bounty:bat");
    assert_eq!(w.quests(), &after, "refused: it has got somewhere");
    assert_eq!(logged(&w, "bounty").status, "Return to Godgifu.");
}

// A named monster (a unique type): its death counts, at any hand and whenever it was.

const NAMED: &str = r#"
[[quest]]
id = "lich"
name = "The lich"
giver = "shopkeeper"
type = "kill"
target = "demilich"
offer = "The lich."
reminder = "The lich."
done = "Gone."
"#;

/// The arena with the demilich quest, and a kobold made the demilich (a unique type).
fn arena() -> (World, ActorId) {
    let mut files = ContentFiles::builtin();
    files.insert("data/quests/named_test.toml", NAMED);
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content.clone(), "arena", None).expect("run");
    let kobold = content.creature_id("kobold").expect("kobold");
    let lich = content.creature_id("demilich").expect("demilich");
    let id = (w.state.actors.values())
        .find(|a| a.creature == kobold)
        .expect("a kobold")
        .id;
    w.state.actors.get_mut(&id).expect("it").creature = lich;
    (w, id)
}

fn given(w: &mut World) {
    (w.state.quests).edit_or_new(&w.content, "lich", Stage::Active, |_| ());
}

fn lich_status(w: &World) -> String {
    logged(w, "lich").status
}

#[test]
fn a_named_monster_killed_by_a_trap_counts() {
    let (mut w, lich) = arena();
    given(&mut w);
    assert_eq!(lich_status(&w), "0 / 1 killed.");
    assert!(w.hurt(lich, 100_000, Harm::Trap(TrapId(0)), &mut Vec::new()));
    assert_eq!(lich_status(&w), "Return to the shopkeeper.");
    assert_eq!(w.quests().slain().collect::<Vec<_>>(), ["demilich"]);
    assert_eq!(w.quests().kills().count(), 0, "not the player's kill");
}

#[test]
fn a_named_monster_killed_by_another_creature_counts() {
    let (mut w, lich) = arena();
    given(&mut w);
    let rat = w.content().creature_id("rat").expect("rat");
    let by = (w.state.actors.values())
        .find(|a| a.creature == rat)
        .expect("a rat")
        .id;
    assert!(w.hurt(lich, 100_000, Harm::Actor(by), &mut Vec::new()));
    assert_eq!(lich_status(&w), "Return to the shopkeeper.");
}

#[test]
fn a_named_monster_dead_before_the_quest_is_given_counts_at_once() {
    let (mut w, lich) = arena();
    assert!(w.hurt(lich, 100_000, Harm::Trap(TrapId(0)), &mut Vec::new()));
    assert!(
        w.quests().slain().any(|s| s == "demilich"),
        "kept without a quest"
    );
    given(&mut w);
    assert_eq!(lich_status(&w), "Return to the shopkeeper.");
    // Saved and restored.
    let restored = World::from_state(w.content().clone(), w.state().clone()).expect("restores");
    assert_eq!(lich_status(&restored), "Return to the shopkeeper.");
}

#[test]
fn wulfruns_drake_dead_first_meets_the_quest_as_it_is_given() {
    let mut w = town(1);
    w.state.quests = serde_json::from_str(
        r#"{"records": {"barrow_rats": {"stage": "done", "completed": 1},
            "barrow_heart": {"stage": "done", "completed": 1},
            "lost_shaft": {"stage": "done", "completed": 1}},
            "slain": ["fire_drake"]}"#,
    )
    .expect("records");
    w.state.quests.rebuild(&w.content);
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = Pos::new(71, 26);
    w.perceive(&mut Vec::new());
    act(&mut w, "ask:E:quest-fire_deep");
    assert_eq!(
        texts(&w).last().unwrap(),
        "Quest updated: 1 / 1 fire drake. Return to Factor Wulfrun."
    );
    assert_eq!(logged(&w, "fire_deep").status, "Return to Factor Wulfrun.");
}

// Load checks.

#[test]
fn picks_variants_and_placeholders_are_checked_at_load() {
    let bad = |quests: &str, expect: &str| {
        let mut files = ContentFiles::builtin();
        files.insert("campaigns/ascmearc/data/quests/roll_test.toml", quests);
        let err = Content::load(&files).expect_err(quests);
        assert!(
            err.to_string().contains(expect),
            "{err} (expected {expect:?})"
        );
    };
    let quest = |body: &str, offer: &str| {
        format!(
            "[[quest]]\nid = \"q\"\nname = \"Q\"\ngiver = \"godgifu\"\n{body}\noffer = \"{offer}\"\n\
             reminder = \"R.\"\ndone = \"D.\"\n"
        )
    };
    let kill = "type = \"kill\"\npick = { creatures = [\"cealdhlaw\"] }";
    bad(&quest(kill, "{nobody:a}"), "unknown role `nobody`");
    bad(
        &quest(kill, "{a_target}"),
        "`{a_target}`: a slot is `{role:form}`",
    );
    // A giver speaks: the base form only.
    bad(
        &quest(kill, "{target:plural}"),
        "`{target:plural}`: a quest's text takes",
    );
    bad(
        &quest(
            "type = \"kill\"\ntarget = \"rat\"\npick = { creatures = [\"cealdhlaw\"] }",
            "O.",
        ),
        "exactly one of `target`, `pick`, and variants",
    );
    bad(
        &quest(
            "type = \"bring\"\npick = { creatures = [\"cealdhlaw\"] }",
            "O.",
        ),
        "a pick of creatures is for a kill quest",
    );
    bad(
        &quest("type = \"kill\"\npick = { creatures = [\"moon\"] }", "O."),
        "unknown dungeon branch `moon`",
    );
    bad(
        &quest("type = \"kill\"\npick = { tags = [\"dragonish\"] }", "O."),
        "no creature carries it",
    );
    bad(
        &quest(
            "type = \"bring\"\npick = { objects = { class = \"trinkets\" } }",
            "O.",
        ),
        "unknown item class `trinkets`",
    );
    bad(
        &quest(
            "type = \"reach\"\npick = { creatures = [\"cealdhlaw\"] }",
            "O.",
        ),
        "is for a kill quest",
    );
    let variants = |extra: &str| {
        format!(
            "{}\n[[quest.variant]]\nid = \"a\"\ntarget = \"rat\"\n{extra}",
            quest("type = \"kill\"", "O.")
        )
    };
    bad(
        &variants("reveals = { location = \"atlantis\" }"),
        "no hidden location `atlantis`",
    );
    bad(
        &variants("\n[[quest.variant]]\nid = \"a\"\ntarget = \"bat\""),
        "a second variant",
    );
    bad(&variants("target2 = \"x\""), "unknown field");
    // Fits: each variant's own words stand in for the quest's.
    let mut files = ContentFiles::builtin();
    files.insert(
        "campaigns/ascmearc/data/quests/roll_test.toml",
        "[[quest]]\nid = \"q\"\nname = \"Q\"\ngiver = \"godgifu\"\ntype = \"kill\"\n\
         [[quest.variant]]\nid = \"a\"\ntarget = \"rat\"\noffer = \"A.\"\nreminder = \"R.\"\n\
         done = \"D.\"\n",
    );
    assert!(Content::load(&files).is_ok());
}

// The bounties system's talents.

#[test]
fn sworn_foe_hits_its_kind_surer_and_harder() {
    let content = builtin();
    let mut w = World::new(content.clone(), "arena", None).expect("run");
    let player = w.state.player;
    let first = |w: &World, name: &str| {
        let c = content.creature_id(name).expect("a type");
        (w.state.actors.values())
            .find(|a| a.creature == c)
            .expect("one")
            .id
    };
    let (kobold, rat) = (first(&w, "kobold_archer"), first(&w, "rat"));
    let profile = w.state.player().melee(&content);
    assert_eq!(w.favoured(player, kobold, profile.clone()), profile);
    w.player_mut()
        .rare_mut()
        .talents
        .take("sworn_foe", Some("kobold"));
    let sworn = w.favoured(player, kobold, profile.clone());
    assert_eq!(
        (sworn.to_hit, sworn.bonus),
        (profile.to_hit + 1, profile.bonus + 2)
    );
    assert_eq!(w.favoured(player, rat, profile.clone()), profile);
    // Its choices are the kinds of creature (`data/rules/foes.toml`), and nothing but them: no
    // trait, role, or campaign's group a creature also carries.
    for id in ["sworn_foe", "slayers_oath"] {
        let def = content
            .talents()
            .get(content.talents().id(id).expect("a talent"));
        let kind = def.choice.expect("a choice");
        let options = kind.options(&content);
        let mut kinds = content.foe_kinds().to_vec();
        kinds.sort();
        assert_eq!(options, kinds, "{id}");
        assert!(options.contains(&"kobold".to_string()) && options.contains(&"undead".to_string()));
        for not in ["sapient", "tower_wizard", "eyeless", "cultist"] {
            assert!(content.tags().contains(&not), "{not} is a tag");
            assert!(!options.iter().any(|o| o == not), "{id}: {not} offered");
            assert_eq!(kind.name(&content, not), None, "{not}");
        }
    }
}
