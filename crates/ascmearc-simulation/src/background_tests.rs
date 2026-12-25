//! Telling a story (`background.rs`): the tiers' odds, the floor, the fallback, `only`, slots,
//! each condition.

use super::*;
use crate::character::{CharacterSpec, Start};
use crate::content::{DeedsWhen, EndingOutcome, StoryTier, When};
use crate::test_support::{CONTENT, scene};
use std::collections::BTreeMap;
use std::sync::Arc;

fn start(content: &Content, character: &str, seed: u64) -> Start {
    let spec: CharacterSpec = character.parse().expect("a character");
    let date = content.scenario("ascmearc").expect("ascmearc").start;
    spec.start(content, seed, date).expect("starts")
}

/// What a character's story may read, as `start` made them, holding `talents`.
struct Seen {
    start: Start,
    talents: Talents,
    trained: Vec<WeaponSkillId>,
}

impl Seen {
    fn new(content: &Content, character: &str, seed: u64, talents: &[&str]) -> Self {
        let start = start(content, character, seed);
        let mut held = Talents::default();
        for t in talents {
            held.take(content, true, t, None);
        }
        let trained = (start.weapon_skills.trained())
            .filter(|(_, t)| t.value > 0)
            .map(|(id, _)| id)
            .collect();
        Self {
            start,
            talents: held,
            trained,
        }
    }

    fn witness<'a>(&'a self, content: &'a Content, campaign: &'a str) -> Witness<'a> {
        let date = content.scenario("ascmearc").expect("ascmearc").start;
        let c = &self.start.character;
        Witness {
            character: c,
            lineage: &c.spec.race,
            age: c.age_on(date),
            lucky: c.lucky(content).is_some(),
            band: Some(content.alignment().band(self.start.alignment)),
            skills: &self.start.skills,
            talents: &self.talents,
            trained: &self.trained,
            candidate: Candidate {
                talents: &self.talents,
                stats: &self.start.stats,
                skills: &self.start.skills,
                weapon_skills: &self.start.weapon_skills,
                level: 1,
                race: Some(&c.spec.race),
                class: Some(&c.spec.class),
                eyes: content.race(&c.spec.race).map(|r| r.vision.as_str()),
                sign: c.sign.as_ref(),
                lucky: c.lucky(content).is_some(),
                stripped: &NONE_STRIPPED,
                eaten: 0,
            },
            campaign,
            companion: None,
            kept: false,
            deeds: None,
        }
    }
}

/// No talent stripped.
static NONE_STRIPPED: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

fn ids(story: &Story) -> Vec<String> {
    story.told.iter().map(Told::id).collect()
}

#[test]
fn a_tier_is_the_band_its_roll_falls_in_by_the_tiers_odds() {
    // A chapter's tier is its own stream's first draw of a thousand, read by `[tiers]`: each
    // tier on the first and the last roll of its band, the rarest lowest.
    let b = CONTENT.background();
    let mut from = 0;
    for tier in [
        StoryTier::Fateful,
        StoryTier::Rare,
        StoryTier::Uncommon,
        StoryTier::Common,
    ] {
        let width = b.tiers.per_mille(tier);
        if width == 0 {
            continue;
        }
        for roll in [from, from + width - 1] {
            assert_eq!(b.tiers.of(roll), tier, "roll {roll}");
        }
        from += width;
    }
    assert_eq!(from, 1000, "the bands fill the thousand");
}

/// The built-in content with its chapters replaced by `chapters` (`(file name, text)`), every
/// campaign's too, and `data/background.toml` rewritten by `settings`.
fn with_chapters(chapters: &[(&str, &str)], settings: impl FnMut(&str) -> String) -> Arc<Content> {
    let mut scene = scene("")
        .rewrite("background", settings)
        .without("data/background/")
        .without("campaigns/ascmearc/data/background/")
        .without("campaigns/showcase/data/background/");
    for (name, text) in chapters {
        scene = scene.file(&format!("data/background/{name}"), text);
    }
    scene.content()
}

const FALLBACK: &str = r#"
[chapter]
id = "one"
name = "One"
paragraph = 1
defaults = { guardian = "your aunt", home = "home", trade = "trade" }

[[line]]
id = "plain"
tier = "common"
weight = 1
text = "Nothing happened."

[[line]]
id = "kobolds_luck"
tier = "rare"
weight = 1
text = "Something did."
when = { race = ["kobold"] }
effects = [{ stat = { dexterity = 2 } }]
"#;

#[test]
fn an_empty_tier_falls_to_the_plain_line() {
    // Odds such that every draw is fateful: nothing fateful fits, so the rare line, else the
    // common one.
    let fated = |t: &str| {
        (t.replace("uncommon = 120", "uncommon = 0"))
            .replace("rare = 30", "rare = 0")
            .replace("fateful = 5", "fateful = 1000")
    };
    let content = with_chapters(&[("01-one.toml", FALLBACK)], fated);
    for (character, told) in [
        ("human,warrior", "one/plain"),
        ("kobold,warrior", "one/kobolds_luck"),
    ] {
        let seen = Seen::new(&content, character, 1, &[]);
        let witness = seen.witness(&content, "");
        assert_eq!(ids(&tell(&content, 1, &witness)), [told], "{character}");
    }
}

/// A heritage talent's line is told to who holds it, and to nobody else; Family wealth leaves no
/// second inheritance.
#[test]
fn the_heritage_talents_force_their_lines() {
    let bequest = (CONTENT.view("ascmearc").chapter("fortune"))
        .and_then(|c| c.line("the_bequest"))
        .expect("the bequest");
    let lines = ["parents/old_money", "fortune/fathers_blade_told"];
    for (talents, forced, inherits) in [
        (&["family_wealth"][..], &lines[..1], false),
        (&["fathers_sword"], &lines[1..], true),
        (&[], &[], true),
    ] {
        let seen = Seen::new(&CONTENT, "human,aristocrat", 3, talents);
        let witness = seen.witness(&CONTENT, "ascmearc");
        let mut told = ids(&tell(&CONTENT, 1, &witness));
        told.retain(|line| lines.contains(&line.as_str()));
        assert_eq!(told, forced, "{talents:?}");
        assert_eq!(
            witness.fits(bequest, &BTreeSet::new()),
            inherits,
            "{talents:?}"
        );
    }
}

#[test]
fn a_story_never_takes_a_score_a_held_talent_needs() {
    // One holding a talent that needs exactly the score they have is never told a line
    // taking a point of it (the creation picks are taken before the story); one without it is.
    let (talent, stat, score) = (CONTENT.talents().iter())
        .find_map(|(_, t)| {
            (t.needs.stats.iter())
                .find(|&(_, s)| s > 0)
                .map(|(stat, s)| (t.id.as_str(), stat, s))
        })
        .expect("a talent that needs a score");
    let chapter = format!(
        r#"
[chapter]
id = "one"
name = "One"
paragraph = 1
defaults = {{ guardian = "your aunt", home = "home", trade = "trade" }}

[[line]]
id = "fever"
tier = "common"
weight = 1
text = "A fever took something."
effects = [{{ stat = {{ {} = -1 }} }}]
"#,
        stat.id()
    );
    let content = with_chapters(&[("01-one.toml", &chapter)], str::to_string);
    let at_the_need = |talents: &[&str]| {
        let mut seen = Seen::new(&content, "human,warrior", 1, talents);
        let by = i32::from(score) - i32::from(seen.start.stats.score(stat));
        seen.start.stats.gift(stat, by);
        seen
    };
    let told = |s: &Seen| ids(&tell(&content, 1, &s.witness(&content, "")));
    assert_eq!(told(&at_the_need(&[])), ["one/fever"], "the control");
    assert!(told(&at_the_need(&[talent])).is_empty(), "{talent}");
}

/// A first chapter with the sky on the birth day, whose one line sets a word, and a second that
/// says every slot.
const SLOTS: [(&str, &str); 2] = [
    (
        "01-one.toml",
        r#"
[chapter]
id = "one"
name = "One"
paragraph = 1
sky = true
defaults = { guardian = "your aunt", home = "the farm", trade = "trade" }

[[line]]
id = "plain"
tier = "common"
weight = 1
text = "You were born."

[[line]]
id = "smith"
tier = "common"
weight = 1
text = "{Guardian} kept you."
set = { guardian = "your father" }
"#,
    ),
    (
        "02-two.toml",
        r#"
[chapter]
id = "two"
name = "Two"
paragraph = 2

[[line]]
id = "debt"
tier = "common"
weight = 1
text = "{Guardian} left {home}. {They} told {them} {their} name, {name}, at {Home}."
"#,
    ),
];

/// The lines `ids` (`chapter/line`) told to one named Brakka.
fn storied(ids: &[&str]) -> Character {
    let mut c = start(&CONTENT, "dwarf,warrior", 1).character;
    c.name = "Brakka".into();
    c.story = lines_told(ids);
    c
}

/// A slot nothing set reads the chapter's default; a set one, from the next line on, what was
/// set; each capitalised where it is written so. A character of no gender is "they". A line the
/// content does not have is skipped, and named (a save holding it is refused).
#[test]
fn texts_fill_their_slots() {
    let content = with_chapters(&SLOTS, str::to_string);
    let rest = "left the farm. They told them their name, Brakka, at The farm.";
    for (first, opening, guardian, gone) in [
        (
            "one/plain",
            "You were born. On the day you were born ",
            "Your aunt",
            None,
        ),
        (
            "one/smith",
            "Your aunt kept you. On the day you were born ",
            "Your father",
            None,
        ),
        ("one/gone", "", "Your aunt", Some("one/gone")),
    ] {
        let c = storied(&[first, "two/debt"]);
        let told = retell(content.view(""), &c);
        let (last, before) = told.split_last().expect("a paragraph");
        assert_eq!(*last, format!("{guardian} {rest}"), "{first}");
        match before {
            [] => assert_eq!(opening, "", "{first}"),
            [one] => assert!(!opening.is_empty() && one.starts_with(opening), "{one}"),
            _ => panic!("{told:?}"),
        }
        assert_eq!(
            unknown_line(content.view(""), &c).as_deref(),
            gone,
            "{first}"
        );
    }
}

/// The lines and their words are a translation's: the slot words in their cases.
#[test]
fn a_translation_says_the_slots_in_its_cases() {
    let shown = CONTENT.shown_chain("fi");
    let c = storied(&["parents/foundling", "birth/quiet_birth", "trial/the_debt"]);
    let told = retold(CONTENT.view("ascmearc"), &c);
    let in_fi: Vec<String> = (told.into_iter())
        .map(|msg| {
            let entry = crate::lang::Entry::new(0, msg);
            let key = &crate::lang::written_key;
            crate::lang::render_entry(&shown.chain(), &entry, CONTENT.lexicon(), key)
        })
        .collect();
    assert!(
        in_fi[0].contains("minkä sisarkunta katsoi armoksi."),
        "{in_fi:?}"
    );
    assert!(
        in_fi[1].starts_with("Sisarkunta kuoli velkaisena"),
        "{in_fi:?}"
    );
}

/// The road is the campaign's: outside the Ascmearc its line is not there.
#[test]
fn a_campaigns_line_is_told_in_it_alone() {
    let c = storied(&["road/the_last_cart"]);
    assert_eq!(retell(CONTENT.view("ascmearc"), &c).len(), 1);
    assert!(retell(CONTENT.view(""), &c).is_empty());
}

/// A line asking `when`, and nothing else.
fn asking(when: When) -> StoryLine {
    StoryLine {
        id: "test".into(),
        tier: StoryTier::Common,
        weight: 1,
        text: String::new(),
        when,
        only: false,
        effects: Vec::new(),
        tags: Vec::new(),
        set: BTreeMap::new(),
    }
}

/// Each field of a line's `when`, with a value the witness has and one they do not.
#[test]
fn every_condition_reads_the_witness() {
    use crate::alignment::{Band, Requirement};
    use crate::content::AgeRange;
    let seen = Seen::new(&CONTENT, "dwarf,warrior", 1, &["hardy"]);
    let mut w = seen.witness(&CONTENT, "ascmearc");
    w.band = Some(Band::Good);
    let sign = seen.start.character.sign.clone().expect("a sign");
    let (animal, element) = (sign.animal.as_str(), sign.element.as_str());
    let (lucky, age) = (w.lucky, w.age);
    let skills = &seen.start.skills;
    let (trained, _) = skills.iter().next().expect("a skill");
    let untrained = CONTENT.skill_ids().map(|(id, _)| id);
    let untrained = (untrained.into_iter().find(|&id| skills.value(id).is_none())).expect("one");
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let band = |min, max| Some(Requirement { min, max });
    let aged = |min, max| Some(AgeRange { min, max });
    let tags = BTreeSet::from(["orphan".to_string()]);
    type Change<'a> = &'a dyn Fn(&mut When);
    let rows: [(&str, Change, bool); 25] = [
        ("nothing", &|_| {}, true),
        ("race", &|w| w.race = ids(&["elf", "dwarf"]), true),
        ("race", &|w| w.race = ids(&["elf"]), false),
        ("class", &|w| w.class = ids(&["warrior"]), true),
        ("class", &|w| w.class = ids(&["thief"]), false),
        ("animal", &|w| w.animal = ids(&[animal]), true),
        ("animal", &|w| w.animal = ids(&["no_such"]), false),
        ("element", &|w| w.element = ids(&[element]), true),
        ("element", &|w| w.element = ids(&["no_such"]), false),
        ("lucky", &|w| w.lucky = Some(lucky), true),
        ("lucky", &|w| w.lucky = Some(!lucky), false),
        (
            "band",
            &|w| w.band = band(Some(Band::Good), Some(Band::Good)),
            true,
        ),
        ("band", &|w| w.band = band(None, Some(Band::Wicked)), false),
        ("talents", &|w| w.talents = ids(&["hardy"]), true),
        (
            "every talent",
            &|w| w.talents = ids(&["hardy", "lean"]),
            false,
        ),
        ("not_talents", &|w| w.not_talents = ids(&["lean"]), true),
        ("not_talents", &|w| w.not_talents = ids(&["hardy"]), false),
        ("skills", &|w| w.skills = vec![trained], true),
        (
            "every skill",
            &|w| w.skills = vec![trained, untrained],
            false,
        ),
        ("age", &|w| w.age = aged(Some(age), Some(age)), true),
        (
            "age, too young",
            &|w| w.age = aged(Some(age + 1), None),
            false,
        ),
        (
            "age, too old",
            &|w| w.age = aged(None, Some(age - 1)),
            false,
        ),
        ("campaign", &|w| w.campaign = ids(&["ascmearc"]), true),
        ("campaign", &|w| w.campaign = ids(&["showcase"]), false),
        ("tags", &|w| w.tags = ids(&["orphan", "wealthy"]), false),
    ];
    for (what, set, fits) in rows {
        let mut when = When::default();
        set(&mut when);
        assert_eq!(
            w.fits(&asking(when.clone()), &tags),
            fits,
            "{what}: {when:?}"
        );
    }
    let orphan = |tags: &[&str], not_tags: &[&str]| When {
        tags: ids(tags),
        not_tags: ids(not_tags),
        ..When::default()
    };
    for (when, with, without) in [
        (orphan(&["orphan"], &[]), true, false),
        (orphan(&[], &["orphan"]), false, true),
    ] {
        let line = asking(when);
        let fits = [w.fits(&line, &tags), w.fits(&line, &BTreeSet::new())];
        assert_eq!(fits, [with, without], "{:?}", line.when);
    }
}

#[test]
fn content_without_stories_tells_none() {
    let seen = Seen::new(&CONTENT, "human,thief", 1, &[]);
    let w = seen.witness(&CONTENT, "ascmearc");
    let none = scene("").without_stories().content();
    assert_eq!(tell(&none, 1, &w), Story::default());
}

/// The lines `ids` (`chapter/line`) as told.
fn lines_told(ids: &[&str]) -> Vec<Told> {
    (ids.iter())
        .map(|id| {
            let (chapter, line) = id.split_once('/').expect("chapter/line");
            Told {
                chapter: chapter.into(),
                line: line.into(),
            }
        })
        .collect()
}

/// The end of a run by `ending` (of `outcome`), with `slain` dead and following `faith`.
fn deeds<'a>(
    ending: &'a str,
    outcome: EndingOutcome,
    slain: &'a BTreeSet<String>,
    faith: Option<&'a str>,
) -> Deeds<'a> {
    Deeds {
        ending,
        outcome,
        slain,
        faith,
        doomed: false,
    }
}

#[test]
fn the_epilogue_reads_what_the_end_did() {
    let seen = Seen::new(&CONTENT, "dwarf,warrior", 1, &[]);
    let slain: BTreeSet<String> = ["quarrel_maker".to_string()].into();
    let mut w = seen.witness(&CONTENT, "showcase");
    let no_tags = BTreeSet::new();
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let asks = [
        DeedsWhen {
            ending: ids(&["stonebiters_road", "the_cart_road"]),
            ..DeedsWhen::default()
        },
        DeedsWhen {
            outcome: Some(EndingOutcome::Victory),
            ..DeedsWhen::default()
        },
        DeedsWhen {
            slain: ids(&["quarrel_maker"]),
            ..DeedsWhen::default()
        },
        DeedsWhen {
            faith: ids(&["hearth", "mynster"]),
            ..DeedsWhen::default()
        },
        DeedsWhen {
            doomed: true,
            ..DeedsWhen::default()
        },
    ];
    let fits = |w: &Witness, deeds: &DeedsWhen| {
        let line = w.fits(
            &asking(When {
                deeds: deeds.clone(),
                ..When::default()
            }),
            &no_tags,
        );
        let chapter = w.fits_chapter(&crate::content::ChapterWhen {
            companion: None,
            deeds: deeds.clone(),
        });
        assert_eq!(line, chapter, "a chapter's `when` reads them as a line's");
        line
    };
    // While the opening story is told, nothing of the end holds.
    assert!(asks.iter().all(|a| !fits(&w, a)));
    assert!(fits(&w, &DeedsWhen::default()));
    w.deeds = Some(Deeds {
        doomed: true,
        ..deeds(
            "stonebiters_road",
            EndingOutcome::Victory,
            &slain,
            Some("mynster"),
        )
    });
    assert!(asks.iter().all(|a| fits(&w, a)));
    let empty = BTreeSet::new();
    w.deeds = Some(deeds("the_cart_road", EndingOutcome::Loss, &empty, None));
    assert_eq!(
        asks.iter().map(|a| fits(&w, a)).collect::<Vec<_>>(),
        [true, false, false, false, false]
    );
    // `slain` holds when every one is slain.
    let both = DeedsWhen {
        slain: ids(&["quarrel_maker", "attorcoppe"]),
        ..DeedsWhen::default()
    };
    w.deeds = Some(deeds("the_cart_road", EndingOutcome::Loss, &slain, None));
    assert!(!fits(&w, &both));
}

/// The built-in content with a third showcase epilogue chapter, `test`: its plain line, and a
/// forced one after the opening story's `orphan`; and a fourth, `won`, told only for a victory.
fn with_test_epilogue() -> Arc<Content> {
    let scene = scene("").file(
        "campaigns/showcase/data/epilogue/03-test.toml",
        "[chapter]\nid = \"test\"\nname = \"Test\"\nparagraph = 3\n\n\
         [[line]]\nid = \"plain\"\nweight = 1\ntext = \"You went on.\"\n\n\
         [[line]]\nid = \"orphaned\"\nweight = 1\nonly = true\n\
         text = \"You never went back to {home}.\"\nwhen = { tags = [\"orphan\"] }\n",
    );
    let scene = scene.file(
        "campaigns/showcase/data/epilogue/04-won.toml",
        "[chapter]\nid = \"won\"\nname = \"Won\"\nparagraph = 3\nwhen = { outcome = \"victory\" }\n\n\
         [[line]]\nid = \"plain\"\nweight = 1\ntext = \"You had won.\"\n",
    );
    scene.content()
}

#[test]
fn the_epilogue_starts_from_the_opening_story() {
    let content = with_test_epilogue();
    let seen = Seen::new(&content, "dwarf,warrior", 1, &[]);
    let empty = BTreeSet::new();
    let mut w = seen.witness(&content, "showcase");
    w.deeds = Some(deeds("the_cart_road", EndingOutcome::Loss, &empty, None));
    let foundling = lines_told(&["parents/foundling"]);
    let told = |w: &Witness, opening: &[Told]| -> Vec<String> {
        (tell_epilogue(&content, 5, w, opening).iter())
            .map(Told::id)
            .collect()
    };
    // The opening's tags hold from the start: the foundling's `orphan` forces its line.
    let after_foundling = told(&w, &foundling);
    assert!(
        after_foundling.contains(&"test/orphaned".to_string()),
        "{after_foundling:?}"
    );
    assert!(told(&w, &[]).contains(&"test/plain".to_string()));
    // A chapter whose `when` asks a victory is skipped for a loss, told for a victory.
    assert!(!after_foundling.iter().any(|t| t.starts_with("won/")));
    w.deeds = Some(deeds(
        "stonebiters_road",
        EndingOutcome::Victory,
        &empty,
        None,
    ));
    let won = told(&w, &foundling);
    assert!(won.contains(&"won/plain".to_string()), "{won:?}");
    assert!(
        won.contains(&"crossing/with_stonebiter".to_string()),
        "{won:?}"
    );
    // Its words are the opening story's: the foundling's `home` is the minster.
    let mut c = seen.start.character.clone();
    c.story = foundling.clone();
    let told: Vec<Told> = tell_epilogue(&content, 5, &w, &foundling);
    let text = retell_epilogue(content.view("showcase"), &c, &told);
    assert!(
        text.iter()
            .any(|p| p.contains("You never went back to the minster.")),
        "{text:?}"
    );
    // Nothing without the stories.
    let none = scene("").without_stories().content();
    assert!(tell_epilogue(&none, 5, &w, &foundling).is_empty());
    assert_eq!(unknown_epilogue_line(content.view("showcase"), &told), None);
    let lost = lines_told(&["crossing/no_such"]);
    assert_eq!(
        unknown_epilogue_line(content.view("showcase"), &lost).as_deref(),
        Some("crossing/no_such")
    );
}
