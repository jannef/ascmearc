//! Telling a story (`background.rs`): the tiers' odds, the floor, the fallback, `only`, slots,
//! each condition, and determinism.

use super::*;
use crate::character::{CharacterSpec, Gender, Start};
use crate::content::{ContentFiles, DeedsWhen, EndingOutcome, StoryTier, When};
use crate::test_support::CONTENT;
use std::collections::BTreeMap;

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

    fn witness<'a>(&'a self, content: &Content, campaign: &'a str) -> Witness<'a> {
        let date = content.scenario("ascmearc").expect("ascmearc").start;
        let c = &self.start.character;
        Witness {
            character: c,
            lineage: &c.spec.race,
            age: c.age_on(date),
            lucky: c.lucky(content).is_some(),
            band: content.alignment().map(|r| r.band(self.start.alignment)),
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
                eyes: Some(&self.start.vision),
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
    let b = CONTENT.background().expect("stories");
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

#[test]
fn no_score_falls_below_one() {
    // Every race, gender, and class, on a thousand stories each: a story's stat points stop at
    // the floor, however they fall (no caps, one floor; gold's is `world/character/background_tests.rs`).
    for race in &CONTENT.races().list {
        for class in CONTENT.classes() {
            for gender in crate::character::Gender::ALL {
                let character = format!("{},{},{}", race.id, gender.id(), class.id);
                let seen = Seen::new(&CONTENT, &character, 1, &[]);
                let witness = seen.witness(&CONTENT, "ascmearc");
                for seed in 0..1000 {
                    let mut stats = seen.start.stats;
                    for effect in tell(&CONTENT, seed, &witness).effects {
                        if let Rolled::Stat(stat, by) = effect {
                            stats.gift(stat, by);
                        }
                    }
                    for stat in Stat::ALL {
                        assert!(stats.score(stat) >= 1, "{character} {seed}");
                        assert!(stats.potential(stat) >= stats.score(stat));
                    }
                }
            }
        }
    }
}

/// The built-in content with its chapters replaced by `chapters` (`(file name, text)`), every
/// campaign's too, and `data/background.toml` rewritten by `settings`.
fn with_chapters(chapters: &[(&str, &str)], settings: impl FnMut(&str) -> String) -> Content {
    let mut files = ContentFiles::builtin();
    files.remove("data/background/");
    files.remove("campaigns/ascmearc/data/background/");
    files.remove("campaigns/showcase/data/background/");
    files.edit_table("background", settings);
    for (name, text) in chapters {
        files.insert(&format!("data/background/{name}"), text);
    }
    Content::load(&files).expect("valid stories")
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
        ("human,male,warrior", "one/plain"),
        ("kobold,male,warrior", "one/kobolds_luck"),
    ] {
        let seen = Seen::new(&content, character, 1, &[]);
        let witness = seen.witness(&content, "");
        for seed in 0..20 {
            assert_eq!(ids(&tell(&content, seed, &witness)), [told], "{character}");
        }
    }
}

#[test]
fn the_heritage_talents_force_their_lines() {
    let seen = |talents: &[&str]| Seen::new(&CONTENT, "human,female,aristocrat", 3, talents);
    let (wealth, sword, neither) = (
        seen(&["family_wealth"]),
        seen(&["fathers_sword"]),
        seen(&[]),
    );
    for seed in 0..300 {
        let told = |s: &Seen| ids(&tell(&CONTENT, seed, &s.witness(&CONTENT, "ascmearc")));
        let rich = told(&wealth);
        assert!(rich.contains(&"parents/old_money".to_string()), "{rich:?}");
        assert!(
            !rich.contains(&"fortune/the_bequest".to_string()),
            "no second inheritance"
        );
        let heir = told(&sword);
        assert!(
            heir.contains(&"fortune/fathers_blade_told".to_string()),
            "{heir:?}"
        );
        let plain = told(&neither);
        assert!(
            !plain
                .iter()
                .any(|l| l == "parents/old_money" || l == "fortune/fathers_blade_told")
        );
    }
}

#[test]
fn a_story_never_takes_a_score_a_held_talent_needs() {
    // #3054: one holding a talent that needs exactly the score they have is never told a line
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
        let mut seen = Seen::new(&content, "human,male,warrior", 1, talents);
        let by = i32::from(score) - i32::from(seen.start.stats.score(stat));
        seen.start.stats.gift(stat, by);
        seen
    };
    let told = |s: &Seen| ids(&tell(&content, 1, &s.witness(&content, "")));
    assert_eq!(told(&at_the_need(&[])), ["one/fever"], "the control");
    assert!(told(&at_the_need(&[talent])).is_empty(), "{talent}");
}

#[test]
fn texts_fill_their_slots() {
    let mut c = start(&CONTENT, "dwarf,female,warrior", 1).character;
    c.name = "Brakka".into();
    let story = |lines: &[&str]| -> Vec<Told> {
        (lines.iter())
            .map(|l| {
                let (chapter, line) = l.split_once('/').expect("chapter/line");
                Told {
                    chapter: chapter.into(),
                    line: line.into(),
                }
            })
            .collect()
    };
    // A slot nothing set reads the chapter's default; a set one, what was set, capitalised at a
    // sentence's start.
    c.story = story(&["parents/plain_folk", "birth/quiet_birth"]);
    let told = retell(&CONTENT, "ascmearc", &c);
    assert_eq!(told.len(), 1, "one paragraph: {told:?}");
    assert!(
        told[0].contains("which your family counted a mercy."),
        "{told:?}"
    );
    c.story = story(&[
        "parents/smiths_child",
        "birth/quiet_birth",
        "trial/the_debt",
    ]);
    let told = retell(&CONTENT, "ascmearc", &c);
    assert!(
        told[0].contains("which your father counted a mercy"),
        "{told:?}"
    );
    assert!(told[1].starts_with("Your father died owing"), "{told:?}");
    // A line's own `set` is read from the next line on.
    c.story = story(&["parents/foundling", "birth/quiet_birth"]);
    assert!(retell(&CONTENT, "ascmearc", &c)[0].contains("which the sisters counted"));
    // The lines and their words are a translation's (#2062): the slot words in their cases.
    let shown = CONTENT.shown_chain("fi");
    let chain = shown.chain();
    let in_fi = |msg: &crate::lang::Msg| {
        let entry = crate::lang::Entry::new(0, msg.clone());
        crate::lang::render_entry(&chain, &entry, CONTENT.lexicon(), &crate::lang::written_key)
    };
    let told = retold(&CONTENT, "ascmearc", &c);
    assert!(
        in_fi(&told[0]).contains("minkä sisarkunta katsoi armoksi."),
        "{}",
        in_fi(&told[0])
    );
    c.story = story(&["parents/smiths_child", "trial/the_debt"]);
    let told = retold(&CONTENT, "ascmearc", &c);
    assert!(
        in_fi(&told[1]).starts_with("Isä kuoli velkaisena"),
        "{}",
        in_fi(&told[1])
    );
    // The name and the gender's pronouns.
    let text = "{They} told {them} {their} name, {name}, at {Home}.";
    let template = crate::content::story_template(text);
    assert_eq!(
        template,
        "{who:They} told {who:them} {who:their} name, {who:name}, at {home:Bare}."
    );
    let fill = |c: &Character| {
        let who = crate::lang::Phrase::literal(&c.name).gender(c.spec.gender.spoken());
        let args = BTreeMap::from([
            ("who".into(), crate::lang::Arg::from(who)),
            (
                "home".into(),
                crate::lang::Phrase::id("word:the farm").into(),
            ),
        ]);
        let line = crate::lang::Template::Line(crate::lang::Line::parse(&template));
        (CONTENT.english())
            .try_line(&line, &args, CONTENT.lexicon(), &crate::lang::written_key)
            .expect("renders")
    };
    assert_eq!(fill(&c), "She told her her name, Brakka, at The farm.");
    c.spec.gender = Gender::Other;
    assert!(fill(&c).starts_with("They told them their name"));
    // A line the content does not have is skipped, and named (a save holding it is refused).
    c.story = story(&[
        "parents/plain_folk",
        "birth/gone_line",
        "childhood/ordinary_child",
    ]);
    let told = retell(&CONTENT, "ascmearc", &c);
    assert_eq!(told.len(), 2);
    assert!(!told[0].contains("mercy"));
    assert_eq!(
        unknown_line(&CONTENT, "ascmearc", &c).as_deref(),
        Some("birth/gone_line")
    );
    // The road is the campaign's: outside the Ascmearc its line is not there.
    c.story = story(&["road/the_last_cart"]);
    assert_eq!(retell(&CONTENT, "ascmearc", &c).len(), 1);
    assert!(retell(&CONTENT, "", &c).is_empty());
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

#[test]
fn every_condition_reads_the_witness() {
    let seen = Seen::new(&CONTENT, "dwarf,female,warrior", 1, &["hardy"]);
    let w = seen.witness(&CONTENT, "ascmearc");
    let c = &seen.start.character;
    let sign = c.sign.clone().expect("a sign");
    let no_tags = BTreeSet::new();
    let fits = |when: When| w.fits(&asking(when), &no_tags);
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(fits(When::default()));
    assert!(fits(When {
        race: ids(&["elf", "dwarf"]),
        ..When::default()
    }));
    assert!(!fits(When {
        race: ids(&["elf"]),
        ..When::default()
    }));
    assert!(fits(When {
        class: ids(&["warrior"]),
        ..When::default()
    }));
    assert!(!fits(When {
        class: ids(&["thief"]),
        ..When::default()
    }));
    assert!(fits(When {
        gender: vec![Gender::Female],
        ..When::default()
    }));
    assert!(!fits(When {
        gender: vec![Gender::Male, Gender::Other],
        ..When::default()
    }));
    assert!(fits(When {
        animal: vec![sign.animal.clone()],
        ..When::default()
    }));
    assert!(!fits(When {
        animal: ids(&["no_such"]),
        ..When::default()
    }));
    assert!(fits(When {
        element: vec![sign.element.clone()],
        ..When::default()
    }));
    assert!(!fits(When {
        element: ids(&["no_such"]),
        ..When::default()
    }));
    assert!(fits(When {
        lucky: Some(w.lucky),
        ..When::default()
    }));
    assert!(!fits(When {
        lucky: Some(!w.lucky),
        ..When::default()
    }));
    let band = w.band.expect("a band");
    let at = crate::alignment::Requirement {
        min: Some(band),
        max: Some(band),
    };
    assert!(fits(When {
        band: Some(at),
        ..When::default()
    }));
    let worse = crate::alignment::Requirement {
        min: None,
        max: Some(crate::alignment::Band::Wicked),
    };
    assert!(
        band == crate::alignment::Band::Wicked
            || !fits(When {
                band: Some(worse),
                ..When::default()
            })
    );
    assert!(fits(When {
        talents: ids(&["hardy"]),
        ..When::default()
    }));
    assert!(!fits(When {
        talents: ids(&["hardy", "lean"]),
        ..When::default()
    }));
    assert!(!fits(When {
        not_talents: ids(&["hardy"]),
        ..When::default()
    }));
    assert!(fits(When {
        not_talents: ids(&["lean"]),
        ..When::default()
    }));
    let trained = seen
        .start
        .skills
        .iter()
        .next()
        .map(|(id, _)| id)
        .expect("a skill");
    let untrained = (0..CONTENT.skills().len() as u8)
        .map(crate::skills::SkillId)
        .find(|&id| seen.start.skills.value(id).is_none())
        .expect("an untrained skill");
    assert!(fits(When {
        skills: vec![trained],
        ..When::default()
    }));
    assert!(!fits(When {
        skills: vec![trained, untrained],
        ..When::default()
    }));
    let tags: BTreeSet<String> = ["orphan".to_string()].into();
    let with_tags = |when: When| w.fits(&asking(when), &tags);
    assert!(with_tags(When {
        tags: ids(&["orphan"]),
        ..When::default()
    }));
    assert!(!fits(When {
        tags: ids(&["orphan"]),
        ..When::default()
    }));
    assert!(!with_tags(When {
        not_tags: ids(&["orphan"]),
        ..When::default()
    }));
    let age = |min, max| Some(crate::content::AgeRange { min, max });
    assert!(fits(When {
        age: age(Some(w.age), Some(w.age)),
        ..When::default()
    }));
    assert!(!fits(When {
        age: age(Some(w.age + 1), None),
        ..When::default()
    }));
    assert!(!fits(When {
        age: age(None, Some(w.age - 1)),
        ..When::default()
    }));
    assert!(fits(When {
        campaign: ids(&["ascmearc"]),
        ..When::default()
    }));
    assert!(!fits(When {
        campaign: ids(&["showcase"]),
        ..When::default()
    }));
}

#[test]
fn the_same_seed_tells_the_same_story() {
    let seen = Seen::new(&CONTENT, "human,male,thief", 1, &[]);
    let w = seen.witness(&CONTENT, "ascmearc");
    for seed in 0..10 {
        assert_eq!(tell(&CONTENT, seed, &w), tell(&CONTENT, seed, &w));
    }
}

#[test]
fn content_without_stories_tells_none() {
    let seen = Seen::new(&CONTENT, "human,male,thief", 1, &[]);
    let w = seen.witness(&CONTENT, "ascmearc");
    let none = crate::background::storyless();
    assert_eq!(tell(&none, 1, &w), Story::default());
}

/// The story a kitted run of `character` named `name` on Beorggeat is told with `seed`, as the
/// player reads it (paragraphs), and its lines (`chapter/line`).
fn sample(character: &str, name: &str, seed: u64) -> (Vec<String>, Vec<String>) {
    use crate::test_support::CONTENT as SHARED;
    let spec: CharacterSpec = character.parse().expect("a character");
    let world = crate::world::World::start_run(
        SHARED.clone(),
        "ascmearc",
        Some(seed),
        Some(&spec),
        Some(name),
        true,
    )
    .expect("starts");
    let c = world.state().character.as_ref().expect("a character");
    let ids = c.story.iter().map(Told::id).collect();
    (retell(&CONTENT, &world.state().campaign, c), ids)
}

/// The design's three samples (§12), one of each kind: a common story, one with a rare line,
/// and a grim one. Their seeds were picked from `find_samples`' list.
const SAMPLES: [(&str, &str, u64); 3] = [
    ("human,male,commoner", "Edwin", 85),
    ("dwarf,female,warrior", "Brakka", 24),
    ("halfling,female,thief", "Tamsin", 21),
];

#[test]
fn the_samples_read_as_written() {
    // Each sample's story as the player reads it, pinned: a pool edit that moves which line a
    // seed tells shows here (pick new seeds with `find_samples` and read the new stories).
    let expected: [&[&str]; 3] = [
        // Common: nine common lines, three of them plain.
        &[
            "Your parents were plain folk who worked, ate, slept, and did not talk about it. You \
             were born without fuss or trouble, which your family counted a mercy. On the day \
             you were born the Moon was new and Wrecca was full.",
            "You were a strong child, broad for your age, and carried what the others could not. \
             At fourteen you stood in the levy with a borrowed spear, and found you had a taste \
             for it.",
            "Your family died owing, and you worked the debt off a shilling at a time, and \
             learned what every shilling was worth. Fortune never found your door; whatever you \
             have, you got yourself.",
            "You grew too big for home, and home said so. You came over the Grægweall with the \
             last cart before the snow, and paid for the ride with work. You owed money to the \
             wrong people beyond the mountains, and they said they would take the ring of the \
             last duke of the Ascmearc instead, if you could fetch it.",
        ],
        // With a rare line: an heirloom, a magic weapon of the kind she trains (Fortune).
        &[
            "Your parents were plain folk who worked, ate, slept, and did not talk about it. You \
             came feet first, late, and bawling, and have been hard to hurt and slow to charm \
             ever since. On the day you were born the Moon was a waning crescent and Wrecca was \
             waning gibbous.",
            "You were as stubborn as a mule and twice as hard to lead. You were set to dig as \
             soon as you could hold a pick, and learned to feel a bad tunnel before it fell.",
            "The fever came the year you were grown, and took your family. You nursed the rest of \
             the sick, and it did not take you. In the chest under the bed, when your family \
             died, you found what no one had spoken of: a weapon older than the house, with a \
             name cut into it.",
            "You left because the stories were all somewhere else. The snow caught you on the \
             high road and took your pack; you came down the far side of Beorggeat with what you \
             stood in and a new respect for weather. A buyer beyond the mountains who would not \
             give a name paid you half in advance for the ring of the dead dukes of the \
             Ascmearc; the last of them, it was said, kept it still, somewhere in the south-east \
             of the march.",
        ],
        // Grim: a foundling, bullied, maimed, with nobody to leave.
        &[
            "You were a foundling, left at the minster door in a basket of rushes; the sisters \
             raised you, and never let you forget it. You came feet first, late, and bawling, and \
             have been hard to hurt and slow to charm ever since. On the day you were born the \
             Moon was waning gibbous and Wrecca was full. Wrecca went dark and red in the \
             world's shadow.",
            "The bigger children had you for sport, and you learned to run before you learned to \
             fight. You ran with the market children, and your fingers grew light before your \
             conscience grew heavy.",
            "You lost two fingers of your left hand to a mill-wheel, and learned to do without \
             them. A dog followed you home one spring and stayed three years, and taught you more \
             about patience than any person did.",
            "There was nothing to hold you, and nobody to say goodbye to, and so you did not. You \
             came over the Grægweall with the last cart before the snow, and paid for the ride \
             with work. You owed money to the wrong people beyond the mountains, and they said \
             they would take the ring of the last duke of the Ascmearc instead, if you could \
             fetch it.",
        ],
    ];
    for ((character, name, seed), want) in SAMPLES.into_iter().zip(expected) {
        let (told, ids) = sample(character, name, seed);
        assert_eq!(told, want, "{character} {seed}: {ids:?}");
    }
}

#[test]
#[ignore = "a helper: prints stories to pick the samples' seeds from"]
fn find_samples() {
    let b = CONTENT.background().expect("stories");
    for (character, name, _) in SAMPLES {
        for seed in 0..300 {
            let (_, told) = sample(character, name, seed);
            let lines: Vec<String> = (told.iter())
                .map(|id| {
                    let (chapter, line) = id.split_once('/').expect("chapter/line");
                    let l = (b.chapter("ascmearc", chapter))
                        .and_then(|c| c.line(line))
                        .expect("a line");
                    let (boons, banes) = l.worth(&b.points);
                    format!("{line}:{}:{boons}-{banes}", l.tier.id())
                })
                .collect();
            println!("{character} {seed}: {}", lines.join(" "));
        }
    }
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
    }
}

#[test]
fn the_epilogue_reads_what_the_end_did() {
    let seen = Seen::new(&CONTENT, "dwarf,female,warrior", 1, &[]);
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
    w.deeds = Some(deeds(
        "stonebiters_road",
        EndingOutcome::Victory,
        &slain,
        Some("mynster"),
    ));
    assert!(asks.iter().all(|a| fits(&w, a)));
    let empty = BTreeSet::new();
    w.deeds = Some(deeds("the_cart_road", EndingOutcome::Loss, &empty, None));
    assert_eq!(
        asks.iter().map(|a| fits(&w, a)).collect::<Vec<_>>(),
        [true, false, false, false]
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
fn with_test_epilogue() -> Content {
    let mut files = ContentFiles::builtin();
    files.insert(
        "campaigns/showcase/data/epilogue/03-test.toml",
        "[chapter]\nid = \"test\"\nname = \"Test\"\nparagraph = 3\n\n\
         [[line]]\nid = \"plain\"\nweight = 1\ntext = \"You went on.\"\n\n\
         [[line]]\nid = \"orphaned\"\nweight = 1\nonly = true\n\
         text = \"You never went back to {home}.\"\nwhen = { tags = [\"orphan\"] }\n",
    );
    files.insert(
        "campaigns/showcase/data/epilogue/04-won.toml",
        "[chapter]\nid = \"won\"\nname = \"Won\"\nparagraph = 3\nwhen = { outcome = \"victory\" }\n\n\
         [[line]]\nid = \"plain\"\nweight = 1\ntext = \"You had won.\"\n",
    );
    Content::load(&files).expect("valid stories")
}

#[test]
fn the_epilogue_starts_from_the_opening_story() {
    let content = with_test_epilogue();
    let seen = Seen::new(&content, "dwarf,female,warrior", 1, &[]);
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
    assert_eq!(after_foundling, told(&w, &foundling), "the same each time");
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
    let text = retell_epilogue(&content, "showcase", &c, &told);
    assert!(
        text.iter()
            .any(|p| p.contains("You never went back to the minster.")),
        "{text:?}"
    );
    // Nothing without the stories.
    let none = crate::background::storyless();
    assert!(tell_epilogue(&none, 5, &w, &foundling).is_empty());
    assert_eq!(unknown_epilogue_line(&content, "showcase", &told), None);
    let lost = lines_told(&["crossing/no_such"]);
    assert_eq!(
        unknown_epilogue_line(&content, "showcase", &lost).as_deref(),
        Some("crossing/no_such")
    );
}
