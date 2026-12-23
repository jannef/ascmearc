//! Background stories in a run (`world/character/background.rs`): each effect lands where it should, the
//! story comes after the picks, who has one, and its ids through replays and saves.

use super::*;
use crate::character::CharacterSpec;
use crate::content::Rarity;
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, replays_and_saves, scene};
use crate::world::{Actor, WorldError};
use std::sync::Arc;
use std::sync::LazyLock;

static STORYLESS: LazyLock<Arc<Content>> =
    LazyLock::new(|| crate::test_support::scene("").without_stories().content());

/// The built-in content with its chapters replaced by `chapters` (`(file name, text)`).
fn only_chapters(chapters: &[(&str, &str)]) -> Arc<Content> {
    let bare = crate::test_support::scene("")
        .without("data/background/")
        .without("campaigns/ascmearc/data/background/")
        .without("campaigns/showcase/data/background/");
    (chapters.iter())
        .fold(bare, |s, (name, text)| {
            s.file(&format!("data/background/{name}"), text)
        })
        .content()
}

/// A chapter `id` of `paragraph` whose one forced line (`only`, asking nothing else) has
/// `body` (its `effects` and the rest).
fn forced(id: &str, paragraph: u8, body: &str) -> String {
    format!(
        "[chapter]\nid = \"{id}\"\nname = \"{id}\"\nparagraph = {paragraph}\n\n\
         [[line]]\nid = \"plain\"\ntier = \"common\"\nweight = 1\ntext = \"Nothing.\"\n\n\
         [[line]]\nid = \"told\"\ntier = \"common\"\nweight = 1\ntext = \"Told of {id}.\"\nonly = true\n{body}\n"
    )
}

fn kitted(content: &Arc<Content>, character: &str, talents: &[&str]) -> Result<World, WorldError> {
    let spec: CharacterSpec = character.parse().expect("a character");
    let spec = spec.with_talents(talents.iter().map(|t| t.to_string()).collect());
    World::start_run(
        content.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
}

fn gold(w: &World) -> u32 {
    let coin = w.content().object_id(crate::content::GOLD).expect("gold");
    crate::world::people::shop::count_of(&w.state().player().inventory, coin)
}

fn story(w: &World) -> Vec<String> {
    let c = w.state().character.as_ref().expect("a character");
    c.story.iter().map(|t| t.id()).collect()
}

/// A human warrior in the showcase before and after a story of one line with `effects`.
fn told_of(effects: &str) -> (World, World) {
    let line = forced("tale", 1, &format!("effects = [{effects}]"));
    let content = only_chapters(&[("01-tale.toml", &line)]);
    let [before, after] =
        [&STORYLESS, &content].map(|c| kitted(c, "human,warrior", &[]).expect("starts"));
    assert!(story(&before).is_empty());
    assert_eq!(story(&after), ["tale/told"]);
    // The picks are the same: the story comes after them.
    let talents = |w: &World| w.state().player().rare().talents.clone();
    assert_eq!(talents(&before), talents(&after));
    (before, after)
}

#[test]
fn a_storys_stat_moves_the_score_and_its_potential_together() {
    let (before, after) =
        told_of("{ stat = { strength = 2, dexterity = -2 } }, { stat = { intelligence = -1 } }");
    let (was, is) = (before.state().player(), after.state().player());
    for (stat, by) in [
        (Stat::Strength, 2),
        (Stat::Dexterity, -2),
        (Stat::Intelligence, -1),
    ] {
        let moved = |s: u8| i32::from(s) + by;
        assert_eq!(
            i32::from(is.stats.score(stat)),
            moved(was.stats.score(stat))
        );
        let (now, then) = (is.stats.potential(stat), was.stats.potential(stat));
        assert_eq!(i32::from(now), moved(then), "{stat:?}");
    }
    assert_eq!(is.mana, is.max_mana());
}

#[test]
fn a_storys_toughness_starts_with_the_hit_points_it_brings() {
    let (before, after) = told_of("{ stat = { toughness = 6 } }");
    let (was, is) = (before.state().player(), after.state().player());
    assert!(is.max_hp() > was.max_hp());
    assert_eq!(is.hp, is.max_hp());
}

#[test]
fn a_storys_gold_skill_marks_and_alignment_are_added() {
    let (before, after) = told_of(
        "{ gold = 10 }, { skill = { heal = \"2d4\" } }, { weapon_marks = { spears = 3 } }, \
         { alignment = 50 }",
    );
    let (was, is) = (before.state().player(), after.state().player());
    assert_eq!(gold(&after), gold(&before) + 10);
    let heal = |a: &Actor| {
        let heal = BUILTIN.skill_id("heal").expect("heal");
        a.skills.value(heal).unwrap_or(0)
    };
    let gained = heal(is) - heal(was);
    assert!((2..=8).contains(&gained), "{gained}");
    let spears = BUILTIN.weapon_skills().id("spears").expect("spears");
    // Marks through the one hook: a skill not held appears at 1, too few to roll.
    let (now, then) = (is.weapon_skills.get(spears), was.weapon_skills.get(spears));
    assert_eq!(now.value, then.value.max(1), "no roll");
    assert_eq!(now.marks, then.marks + 3);
    let score = |a: &Actor| a.rare().alignment.expect("an alignment").value();
    assert_eq!(score(is), score(was) + 50);
}

#[test]
fn a_storys_items_are_carried_worn_and_known() {
    let (before, after) = told_of(
        "{ item = { wear = \"iron_ring\" } }, \
         { item = { carry = \"long_sword\", magic = \"rare\" } }, \
         { item = \"scroll_of_light\" }",
    );
    let (was, is) = (before.state().player(), after.state().player());
    // The story's own, after the kit's (a warrior's long sword).
    let find = |name: &str| {
        let object = BUILTIN.object_id(name).expect(name);
        (is.inventory.iter().rposition(|s| s.object == object)).expect(name)
    };
    let ring = find("iron_ring");
    assert!(is.equipment().holds(ring), "worn, a ring finger free");
    let sword = &is.inventory[find("long_sword")];
    assert!(sword.is_identified(), "{sword:?}");
    assert_eq!(sword.rarity(), Rarity::Rare);
    let scroll = BUILTIN.object_id("scroll_of_light").expect("scroll");
    assert!(after.state().known_scrolls.contains(&scroll));
    assert!(!before.state().known_scrolls.contains(&scroll));
    // What the kit wore and wielded is worn and wielded still.
    for (slot, item) in was.equipment().iter() {
        let now = is.equipment().get(slot).expect("still held");
        assert_eq!(is.inventory[now].object, was.inventory[item].object);
    }
}

#[test]
fn a_story_takes_gold_down_to_none() {
    let content = only_chapters(&[(
        "01-loss.toml",
        &forced("loss", 1, "effects = [{ gold = -100 }]"),
    )]);
    let before = kitted(&STORYLESS, "human,warrior", &[]).expect("starts");
    let after = kitted(&content, "human,warrior", &[]).expect("starts");
    assert!(
        gold(&before) > 0 && gold(&before) < 100,
        "{}",
        gold(&before)
    );
    assert_eq!(gold(&after), 0);
    let (was, is) = (before.state().player(), after.state().player());
    assert_eq!(
        is.inventory.len() + 1,
        was.inventory.len(),
        "the coins' stack is gone"
    );
    for (slot, item) in was.equipment().iter() {
        let now = is.equipment().get(slot).expect("still held");
        assert_eq!(is.inventory[now].object, was.inventory[item].object);
    }
}

#[test]
fn the_story_comes_after_the_picks() {
    // A story's Toughness point is no help to a pick that needs it (Hardy wants 11): the picks
    // are made first, and the story reads them.
    let content = only_chapters(&[(
        "01-hardy.toml",
        &forced(
            "hardy",
            1,
            "when = { talents = [\"hardy\"] }\neffects = [{ stat = { toughness = 1 } }]",
        ),
    )]);
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let date = content.scenario("showcase").expect("showcase").start;
    let toughness = |seed| {
        let s = spec.start(&content, seed, date).expect("starts");
        s.stats.score(Stat::Toughness)
    };
    let picks = |w: &World| {
        w.state()
            .character
            .as_ref()
            .expect("c")
            .spec
            .talents
            .clone()
    };
    let tough = |w: &World| w.state().player().stats.score(Stat::Toughness);
    let seed = (0..200)
        .find(|&s| toughness(s) == 10)
        .expect("a seed of Toughness 10");
    let run = |content: &Arc<Content>, talents: &[&str]| {
        let spec = spec
            .clone()
            .with_talents(talents.iter().map(|t| t.to_string()).collect());
        World::start_run(
            content.clone(),
            "showcase",
            Some(seed),
            Some(&spec),
            None,
            true,
        )
    };
    let err = run(&content, &["hardy"])
        .map(|_| ())
        .expect_err("Hardy refused");
    assert!(err.to_string().contains("talent `hardy`"), "{err}");
    // Picked by a character tough enough, the line that asks for it is told.
    let seed11 = (0..200)
        .find(|&s| toughness(s) == 11)
        .expect("a seed of Toughness 11");
    let spec11 = spec
        .clone()
        .with_talents(vec!["hardy".into(), "lean".into(), "keen_ears".into()]);
    let w = World::start_run(
        content.clone(),
        "showcase",
        Some(seed11),
        Some(&spec11),
        None,
        true,
    )
    .expect("starts");
    assert_eq!(story(&w), ["hardy/told"]);
    assert!(picks(&w).contains(&"hardy".to_string()));
    assert!(tough(&w) >= 12, "11 and the story's point");
    let plain = run(&content, &["lean", "keen_ears", "pious"]).expect("starts");
    assert_eq!(story(&plain), ["hardy/plain"]);
}

#[test]
fn only_a_chosen_character_with_the_kit_has_a_story() {
    let spec: CharacterSpec = "human,thief".parse().expect("a character");
    for (with, without) in [
        (
            World::new(BUILTIN.clone(), "showcase", None).expect("world"),
            World::new(STORYLESS.clone(), "showcase", None).expect("world"),
        ),
        (
            World::with_character(BUILTIN.clone(), "showcase", Some(3), Some(&spec))
                .expect("world"),
            World::with_character(STORYLESS.clone(), "showcase", Some(3), Some(&spec))
                .expect("world"),
        ),
    ] {
        assert!(story(&with).is_empty());
        assert_eq!(
            with.state_hash(),
            without.state_hash(),
            "nothing drawn, nothing saved"
        );
    }
    let kitted = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(3),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    assert!(!story(&kitted).is_empty());
}

#[test]
fn the_player_perceives_their_story_as_paragraphs() {
    let content = only_chapters(&[
        ("01-first.toml", &forced("first", 1, "")),
        ("02-second.toml", &forced("second", 1, "")),
        ("03-third.toml", &forced("third", 2, "")),
    ]);
    let w = kitted(&content, "human,warrior", &[]).expect("starts");
    let told: Vec<String> = (w.perception().story().iter())
        .map(|paragraph| crate::test_support::english_of(&content, paragraph))
        .collect();
    assert_eq!(told, ["Told of first. Told of second.", "Told of third."]);
    let plain = World::new(BUILTIN.clone(), "showcase", None).expect("world");
    assert!(plain.perception().story().is_empty(), "a scenario's own");
}

/// A dwarf warrior's run of the campaign, just begun, with a story.
fn told_run() -> World {
    let spec: CharacterSpec = "dwarf,warrior".parse().expect("a character");
    let content = BUILTIN.clone();
    let w = World::start_run(content, "ascmearc", Some(11), Some(&spec), None, true);
    let w = w.expect("world");
    assert!(!story(&w).is_empty());
    w
}

#[test]
fn a_story_replays_and_saves() {
    let begun = told_run();
    let told = story(&begun);
    let (w, loaded) = replays_and_saves(begun, "wait wait");
    assert_eq!((story(&w), story(&loaded)), (told.clone(), told));
}

#[test]
fn an_edited_sentence_reaches_the_saved_character() {
    let world = told_run();
    let bytes = crate::save::encode(&world);
    let character = world.state().character.clone().expect("a character");
    let first = character.story[0].clone();
    let chapter = (BUILTIN.view("ascmearc"))
        .chapter(&first.chapter)
        .expect("chapter");
    let text = chapter.line(&first.line).expect("line").text.clone();
    let edited = scene("")
        .edit("background", &text, "You were someone else entirely.")
        .content();
    let loaded = crate::save::decode(&bytes, edited.clone()).expect("loads");
    let c = loaded.state().character.as_ref().expect("a character");
    assert!(
        crate::background::retell(edited.view("ascmearc"), c)[0]
            .starts_with("You were someone else entirely.")
    );
}

#[test]
fn a_save_holding_a_line_gone_is_refused() {
    let world = told_run();
    let bytes = crate::save::encode(&world);
    let character = world.state().character.clone().expect("a character");
    let first = character.story[0].clone();
    let id = format!("id = \"{}\"", first.line);
    let renamed = scene("")
        .edit("background", &id, "id = \"renamed_line\"")
        .content();
    let refused = crate::save::decode(&bytes, renamed)
        .err()
        .map(|e| e.to_string());
    let why = format!("story line `{}` is not in this content", first.id());
    assert!(
        refused.as_ref().is_some_and(|e| e.contains(&why)),
        "{refused:?}"
    );
}

/// Creation picks no test of a story talent reads (a human's three).
const PICKS: [&str; 3] = ["keen_ears", "lean", "healthy"];

fn talent_rows(w: &World) -> Vec<String> {
    crate::dump::layer_rows(w, crate::dump::Layer::Talents)
}

#[test]
fn a_story_talent_is_given_and_kept() {
    let content = only_chapters(&[(
        "01-blessed.toml",
        &forced(
            "blessed",
            1,
            "effects = [{ talent = \"hardy\" }, { stat = { presence = -1 } }]",
        ),
    )]);
    let character = "human,warrior";
    let before = kitted(&STORYLESS, character, &PICKS).expect("starts");
    let w = kitted(&content, character, &PICKS).expect("starts");
    assert_eq!(story(&w), ["blessed/told"]);
    let me = w.state().player();
    assert!(me.rare().talents.holds("hardy", None));
    let boons: Vec<&str> = me.rare().boons.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(boons, ["hardy"]);
    // What it hands out (Hardy's hit points at level 1), and the pool full.
    let was = before.state().player().max_hp();
    assert!(me.max_hp() > was, "{} > {was}", me.max_hp());
    assert_eq!(me.hp, me.max_hp());
    assert!(talent_rows(&w).contains(&"Hardy (story)".to_string()));
    let own = w.perception().own_talents();
    let hardy = own.iter().find(|t| t.name == "Hardy").expect("held");
    assert!(hardy.story && !hardy.boon && !hardy.granted);
    // A save and a restore keep it.
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    let again = loaded.state().player();
    assert!(again.rare().talents.holds("hardy", None));
    assert_eq!(again.max_hp(), me.max_hp());
    assert!(talent_rows(&loaded).contains(&"Hardy (story)".to_string()));
}

#[test]
fn a_held_talent_is_never_given_by_a_story() {
    let content = only_chapters(&[
        (
            "01-first.toml",
            &forced(
                "first",
                1,
                "effects = [{ talent = \"lean\" }, { stat = { presence = -1 } }]",
            ),
        ),
        (
            "02-again.toml",
            &forced(
                "again",
                1,
                "effects = [{ talent = \"lean\" }, { stat = { presence = -1 } }]",
            ),
        ),
    ]);
    let character = "human,warrior";
    // Given once: the second line, giving it again, does not fit, and its chapter is plain.
    let w = kitted(&content, character, &["keen_ears", "healthy", "pious"]).expect("starts");
    assert_eq!(story(&w), ["first/told", "again/plain"]);
    assert_eq!(w.state().player().rare().boons.len(), 1);
    // Picked at creation: neither line is told.
    let picked = kitted(&content, character, &PICKS).expect("starts");
    assert_eq!(story(&picked), ["first/plain", "again/plain"]);
    assert!(picked.state().player().rare().boons.is_empty());
    assert!(picked.state().player().rare().talents.holds("lean", None));
}

#[test]
fn a_class_table_naming_a_story_talent_later_gives_a_pick_in_its_place() {
    let content = only_chapters(&[(
        "01-nimble.toml",
        &forced(
            "nimble",
            1,
            "effects = [{ talent = \"evasion\" }, { stat = { presence = -1 } }]",
        ),
    )]);
    let mut w = kitted(&content, "human,thief", &PICKS).expect("starts");
    assert_eq!(story(&w), ["nimble/told"]);
    let held = |w: &World| {
        (w.state().player().rare().talents.iter())
            .filter(|t| t.id == "evasion")
            .count()
    };
    assert_eq!(held(&w), 1);
    // The thief's table gives Evasion at level 18: held already, it gives a talent pick in its
    // place, beside the level's own.
    let factor = w.experience_factor();
    let need = w.content().experience().threshold_for(18, factor);
    let more = need - w.player_xp();
    for action in crate::action::parse_actions(&format!("xp:{more}")).expect("actions") {
        w.apply(&action);
    }
    assert_eq!(w.player_level(), 18);
    assert_eq!(held(&w), 1);
    let at = |w: &World, level: u8| {
        (w.state().progress.due.iter())
            .find(|d| d.level == level)
            .map(|d| d.talents)
    };
    assert_eq!((at(&w, 15), at(&w, 18)), (Some(1), Some(2)));
    let me = w.state().player();
    assert!(me.rare().talents.holds("evasion", None));
    assert_eq!(me.rare().boons.len(), 1);
    assert!(talent_rows(&w).contains(&"Evasion (story)".to_string()));
}

#[test]
fn a_story_flaw_is_a_sign_flaw_marked_as_the_storys() {
    let content = only_chapters(&[(
        "01-sickly.toml",
        &forced("sickly", 1, "effects = [{ flaw = \"thin_skinned\" }]"),
    )]);
    let w = kitted(&content, "human,warrior", &PICKS).expect("starts");
    assert_eq!(story(&w), ["sickly/told"]);
    let me = w.state().player();
    assert!(me.rare().talents.holds("thin_skinned", None));
    assert_eq!(me.rare().boons.len(), 1);
    let own = w.perception().own_talents();
    let frail = own.iter().find(|t| t.name == "Thin-skinned").expect("held");
    assert!(frail.story && frail.flaw && !frail.boon);
    assert!(talent_rows(&w).contains(&"Thin-skinned (story, flaw)".to_string()));
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
}
