//! Background stories' data: how a line reads, the hidden-number rule, and every refusal.

use super::*;
use crate::content::table::tests::in_builtin;
use crate::test_support::{CONTENT, refused_by};

const SHARED: &str = "data/background/test.toml";

/// The chapters of `files` (`(path, text)`), an epilogue's or an opening story's, read by the
/// built-in content.
fn read(files: &[(&str, String)], epilogue: bool) -> Result<Vec<Chapter>, String> {
    let files = files.iter().map(|(path, text)| (*path, text.as_str()));
    in_builtin(|| CONTENT.story_chapters(files, epilogue)).map_err(|e| e.message)
}

/// A chapter file of id `id`, with `head` more of its own and `lines`.
fn chapter(id: &str, head: &str, lines: &str) -> String {
    format!("[chapter]\nid = \"{id}\"\nname = \"Test\"\nparagraph = 4\n{head}\n{lines}")
}

/// The opening story's chapter `test` with `lines`.
fn opening(lines: &str) -> Result<Vec<Chapter>, String> {
    read(&[(SHARED, chapter("test", "", lines))], false)
}

/// A line `x` with `body` (its `tier` and the rest).
fn line(body: &str) -> String {
    format!("[[line]]\nid = \"x\"\nweight = 1\ntext = \"A thing.\"\n{body}\n")
}

#[test]
fn a_campaigns_own_chapters_come_after_the_shared_ones() {
    let ids = |campaign: &str| -> Vec<&str> {
        (CONTENT.view(campaign).chapters().map(|c| c.id.as_str())).collect()
    };
    let chapters = &CONTENT.background().chapters;
    let shared: Vec<&str> = (chapters.iter().filter(|c| c.campaign.is_none()))
        .map(|c| c.id.as_str())
        .collect();
    let road = ids("ascmearc");
    assert!(road.len() > shared.len());
    assert_eq!(road[..shared.len()], shared[..]);
    assert_eq!(ids(""), shared, "a story outside every campaign");
}

#[test]
fn an_effect_reads_as_its_kind() {
    let bows = CONTENT.weapon_skills().id("bows").expect("bows");
    let stealth = CONTENT.skill_id("stealth").expect("stealth");
    let dice = |text: &str| text.parse::<Dice>().expect("dice");
    for (text, effect) in [
        ("stat = { strength = -1 }", Effect::Stat(Stat::Strength, -1)),
        ("gold = \"-15\"", Effect::Gold(dice("-15"))),
        (
            "skill = { stealth = \"1d4\" }",
            Effect::Skill(stealth, dice("1d4")),
        ),
        (
            "weapon_marks = { bows = 20 }",
            Effect::WeaponMarks(Marks::Skill(bows), 20),
        ),
        (
            "weapon_marks = { best = 20 }",
            Effect::WeaponMarks(Marks::Best, 20),
        ),
        ("alignment = 5", Effect::Alignment(5)),
        ("talent = \"hardy\"", Effect::Talent("hardy".into(), None)),
    ] {
        let line = line(&format!("tier = \"common\"\neffects = [{{ {text} }}]"));
        let read = opening(&line).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(read[0].lines[0].effects, [effect], "{text}");
    }
    // An item is a line of a kit (`kit.rs`).
    let item = line("tier = \"common\"\neffects = [{ item = { wield = \"dagger\" } }]");
    let read = opening(&item).expect("valid");
    let Effect::Item(item) = &read[0].lines[0].effects[0] else {
        panic!("{:?}", read[0].lines[0].effects);
    };
    let dagger = CONTENT.object_id("dagger");
    assert_eq!(item.keep, crate::content::Keep::Wield);
    assert_eq!(Some(item.one_of[0][0].object), dagger);
}

#[test]
fn texts_hide_the_numbers() {
    // Words only (design §8.3): no stat's name, no number, nothing of how a story is drawn.
    let b = CONTENT.background();
    let banned = [
        "seed",
        "rare",
        "tier",
        "talent",
        "bonus",
        "rolled",
        "generated",
    ];
    for line in b.chapters.iter().chain(&b.epilogue).flat_map(|c| &c.lines) {
        let text = line.text.to_lowercase();
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
        for stat in Stat::ALL {
            let name = CONTENT.english_word(stat.name(), "bare");
            assert!(!text.contains(&name), "{}: {name}", line.id);
        }
        for word in banned {
            assert!(!words.contains(&word), "{}: `{word}`", line.id);
        }
        assert!(
            !text.chars().any(|c| c.is_ascii_digit()),
            "{}: a number",
            line.id
        );
        assert!(!text.contains(['+', '−']), "{}: a sign", line.id);
    }
}

#[test]
fn slots_are_the_known_ones() {
    assert_eq!(
        slots_of("{They} met {guardian} at {home}."),
        Ok(vec!["They", "guardian", "home"])
    );
    assert!(
        slots_of("{uncle}")
            .unwrap_err()
            .contains("unknown slot `{uncle}`")
    );
    assert!(slots_of("{home").unwrap_err().contains("without its `}`"));
    assert!(slots_of("home}").unwrap_err().contains("without its `{`"));
}

#[test]
fn bad_lines_are_refused() {
    refused_by(
        |body| opening(&line(body)),
        &[
            ("tier = \"legendary\"", "unknown variant"),
            (
                "tier = \"common\"\nwhen = { talents = [\"no_such\"] }",
                "unknown talent `no_such`",
            ),
            (
                "tier = \"common\"\nwhen = { race = [\"troll\"] }",
                "unknown race `troll`",
            ),
            (
                "tier = \"common\"\nwhen = { animal = [\"dragon\"] }",
                "unknown animal `dragon`",
            ),
            (
                "tier = \"common\"\nwhen = { skills = [\"juggling\"] }",
                "unknown skill `juggling`",
            ),
            (
                "tier = \"common\"\nwhen = { campaign = [\"nowhere\"] }",
                "unknown campaign `nowhere`",
            ),
            (
                "tier = \"common\"\neffects = [{ talent = \"no_such\" }]",
                "unknown talent `no_such`",
            ),
            (
                "tier = \"common\"\neffects = [{ talent = \"weapon_focus\" }]",
                "is chosen for a weapon skill",
            ),
            (
                "tier = \"common\"\neffects = [{ talent = \"weapon_focus:lances\" }]",
                "`lances` is no choice",
            ),
            (
                "tier = \"common\"\neffects = [{ talent = \"hardy:axes\" }]",
                "takes no choice",
            ),
            (
                "tier = \"common\"\neffects = [{ gold = 5, alignment = 5 }]",
                "names one kind",
            ),
            (
                "tier = \"common\"\neffects = [{ item = \"spork\" }]",
                "unknown object `spork`",
            ),
            (
                "tier = \"common\"\neffects = [{ weapon_marks = { lances = 2 } }]",
                "unknown weapon skill",
            ),
            (
                "tier = \"common\"\nset = { uncle = \"Bob\" }",
                "not a slot a line sets",
            ),
            ("only = false", "`tier` is missing"),
            // The epilogue's keys (design §7.2) are refused in an opening chapter.
            (
                "tier = \"common\"\nwhen = { ending = [\"the_cart_road\"] }",
                "`when.ending` is the epilogue's",
            ),
            (
                "tier = \"common\"\nwhen = { outcome = \"victory\" }",
                "`when.outcome` is the epilogue's",
            ),
            (
                "tier = \"common\"\nwhen = { slain = [\"quarrel_maker\"] }",
                "`when.slain` is the epilogue's",
            ),
            (
                "tier = \"common\"\nwhen = { faith = [\"mynster\"] }",
                "`when.faith` is the epilogue's",
            ),
            (
                "tier = \"common\"\nwhen = { doomed = true }",
                "`when.doomed` is the epilogue's",
            ),
        ],
    );
    let slot = line("tier = \"common\"").replace("A thing.", "{uncle}");
    let twice = line("tier = \"common\"").repeat(2);
    refused_by(
        opening,
        &[(slot, "unknown slot"), (twice, "used twice in the chapter")],
    );
}

#[test]
fn a_chapters_id_is_its_campaigns_own_and_no_shared_ones() {
    let (one, other) = (
        "campaigns/ascmearc/data/background/test.toml",
        "campaigns/showcase/data/background/test.toml",
    );
    let a = || chapter("a", "", "");
    let both = read(&[(one, a()), (other, a())], false).expect("each campaign its own");
    assert_eq!(both.len(), 2);
    for epilogue in [false, true] {
        for path in [one, SHARED] {
            let err = read(&[(SHARED, a()), (path, a())], epilogue).expect_err(path);
            assert!(err.contains("the id is used twice"), "{path}: {err}");
        }
    }
}

#[test]
fn an_effects_worth_follows_the_points_and_a_draws_tier_the_odds() {
    let points = Points {
        stat: 2,
        gold_per: 25,
        ..CONTENT.background().points
    };
    let gold = |text: &str| Effect::Gold(text.parse().expect("dice")).worth(&points);
    assert_eq!(gold("4d6+10"), (1, 0)); // a mean of 24
    assert_eq!(gold("6d6+10"), (2, 0)); // 31
    assert_eq!(gold("-15"), (0, 1));
    assert_eq!(gold("-100"), (0, 4));
    assert_eq!(Effect::Stat(Stat::Strength, -2).worth(&points), (0, 4));
    let tiers = Tiers {
        uncommon: 120,
        rare: 30,
        fateful: 5,
    };
    use Tier::{Common, Fateful, Rare, Uncommon};
    assert_eq!(
        [0, 4, 5, 34, 35, 154, 155, 999].map(|roll| tiers.of(roll)),
        [
            Fateful, Fateful, Rare, Rare, Uncommon, Uncommon, Common, Common
        ]
    );
}

#[test]
fn the_epilogue_is_a_second_chapter_list() {
    let b = CONTENT.view("showcase");
    assert!(b.chapters().all(|c| !c.epilogue));
    let crossing = b.epilogue_chapter("crossing").expect("crossing");
    assert!(crossing.epilogue && b.chapter("crossing").is_none());
    assert_eq!(
        crossing.line_key("empty_handed"),
        "epilogue:showcase.crossing.empty_handed"
    );
    assert!(crossing.line("with_stonebiter").is_some());
    let english = CONTENT.english().data_lines();
    assert!(english.get("epilogue:showcase.remembered.plain").is_some());
}

#[test]
fn an_epilogue_is_refused_what_the_opening_has() {
    let epilogue = |head: &str, lines: &str| {
        let path = "campaigns/showcase/data/epilogue/test.toml";
        read(&[(path, chapter("test", head, lines))], true)
    };
    refused_by(
        |body| epilogue("", &line(body)),
        &[
            ("tier = \"common\"", "has no `tier`"),
            ("effects = [{ gold = 5 }]", "has no `effects`"),
            ("set = { home = \"the hills\" }", "sets no words"),
            (
                "when = { ending = [\"no_such\"] }",
                "unknown ending `no_such`",
            ),
            (
                "when = { slain = [\"goblin\"] }",
                "`goblin` is no unique creature type",
            ),
            (
                "when = { faith = [\"no_such\"] }",
                "unknown faith `no_such`",
            ),
            ("when = { outcome = \"draw\" }", "unknown variant"),
        ],
    );
    refused_by(
        |head| epilogue(head, ""),
        &[
            ("defaults = { home = \"home\" }", "has no `defaults`"),
            (
                "when = { slain = [\"goblin\"] }",
                "chapter `test`: `when.slain`",
            ),
        ],
    );
    // A chapter's `when` may ask the end's keys too; the opening story's may not.
    let deeds = "when = { outcome = \"victory\", ending = [\"stonebiters_road\"], \
                 slain = [\"quarrel_maker\"], faith = [\"mynster\"] }";
    let chapters = epilogue(deeds, &line("when = { outcome = \"loss\" }")).expect("valid");
    assert_eq!(chapters[0].when.deeds.faith, ["mynster"]);
    let err = read(&[(SHARED, chapter("test", deeds, ""))], false).expect_err("opening");
    assert!(err.contains("`when.ending` is the epilogue's"), "{err}");
}

#[test]
fn the_load_checks_both_stories() {
    for path in [SHARED, "campaigns/showcase/data/epilogue/99-test.toml"] {
        let bad = chapter("test", "defaults = { uncle = \"Bob\" }", "");
        crate::test_support::refused_files(&[(path, bad, "`defaults`")]);
    }
}
