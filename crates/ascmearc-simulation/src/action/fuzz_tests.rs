//! The action fuzz test (#1569): random action text, every verb with arguments in and out of
//! range (stacks past the end, cells off the map, directions into walls, ids that name nothing),
//! applied to a few scenarios. An action is refused or done, never a panic; a refused or free
//! action passes no time; and the same actions from the same start end in the same state hash.
//!
//! `cargo test -p ascmearc-simulation --lib action::fuzz_tests` runs a small fixed set (the same
//! every run, for CI); `-- --ignored` runs many more cases from a random start.

use super::Action;
use super::text::VERBS;
use crate::content::{ClassActive, Content, SignActive, TalentActive, ZoneKind};
use crate::test_support::CONTENT;
use crate::world::{EncounterChoice, World};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The scenarios fuzzed: the hub, a fight, a generated dungeon floor, and the overworld.
const SCENARIOS: [&str; 4] = ["showcase", "arena", "depths", "world"];

const DIRS: [&str; 9] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW", "X"];

/// Some of the Ascmearc's encounters, met on its overworld (scenario `world`).
const MEETINGS: [&str; 3] = ["orc_raiders", "vale_deer", "vale_kobolds"];

/// An id no table names, mixed in with the real ones.
const NOTHING: &str = "no_such_thing";

/// The ids each verb that takes one draws from: the content's.
struct Vocab(BTreeMap<&'static str, Vec<String>>);

impl Vocab {
    fn of(content: &Content) -> Self {
        fn ids<T>(rows: &[T], id: impl Fn(&T) -> &str) -> Vec<String> {
            rows.iter().map(|row| id(row).to_string()).collect()
        }
        let skills = ids(content.skills(), |s| &s.id);
        let weapon_skills = ids(content.weapon_skills().skills(), |s| &s.id);
        let spells = ids(content.spells(), |s| &s.id);
        let statuses = ids(content.status_defs(), |s| &s.id);
        let creatures = ids(content.creature_defs(), |c| &c.id);
        let slots = ids(content.slots(), |s| &s.id);
        let quests = ids(content.quests(), |q| &q.id);
        let gifts: Vec<String> = content.profane().iter().map(|g| g.id.clone()).collect();
        let mut talents: Vec<String> = (content.talents().iter())
            .map(|(_, t)| t.id.clone())
            .collect();
        talents.push("weapon_focus:long_blades".into());
        let actives = (ClassActive::ALL.iter().map(|a| a.id()))
            .chain(TalentActive::ALL.iter().map(|a| a.id()))
            .chain(SignActive::ALL.iter().map(|a| a.id()))
            .chain(["merchants_eye", "rig"])
            .map(String::from)
            .chain(ids(content.weapon_abilities(), |a| &a.id))
            .chain(spells.clone());
        let recipes = (content.skill_ids())
            .flat_map(|(skill, _)| content.recipes().of(skill))
            .map(|(_, r)| r.id.clone());
        let hidden = (content.dungeons())
            .flat_map(|d| d.hidden_locations())
            .map(|(_, h)| h.id.clone());
        let levels = (content.levels().map(|l| l.id.clone()))
            .chain(content.dungeons().map(|d| d.level_id(1)));
        Self(BTreeMap::from([
            (
                "advance",
                [skills, weapon_skills.clone(), spells.clone()].concat(),
            ),
            ("afflict", statuses.clone()),
            ("ally", creatures.clone()),
            ("craft", recipes.collect()),
            ("effect", ids(content.effects(), |e| &e.id)),
            ("equip", slots.clone()),
            ("gift", gifts.clone()),
            ("heal", statuses),
            ("infect", ids(content.disease_defs(), |d| &d.id)),
            ("lure", quests.clone()),
            (
                "profess",
                content.faiths().list().map(|(_, f)| f.id.clone()).collect(),
            ),
            ("quest_done", quests.clone()),
            ("quest_given", quests.clone()),
            ("quest_roll", quests),
            ("remove", slots),
            ("rescind", gifts),
            ("resource", ids(content.resources(), |r| &r.id)),
            ("reveal", hidden.collect()),
            (
                "rig",
                content.rigs().iter().map(|(_, r)| r.id.clone()).collect(),
            ),
            ("scribe", spells),
            (
                "sing",
                content.songs().iter().map(|(_, s)| s.id.clone()).collect(),
            ),
            ("stance", ids(content.stances().all(), |s| &s.id)),
            ("summon", creatures),
            ("talent", talents),
            ("travel", levels.collect()),
            ("use", actives.collect()),
            ("vision", ids(content.vision_profiles(), |v| &v.id)),
            ("weapon", weapon_skills),
            ("wish", ids(content.object_defs(), |o| &o.id)),
        ]))
    }

    /// An id for `verb` by `n`.
    fn id(&self, verb: &str, n: u32) -> &str {
        one(
            self.0
                .get(verb)
                .unwrap_or_else(|| panic!("no words for `{verb}`")),
            n,
        )
    }
}

/// One of `list` by `n`, now and then an id that names nothing.
fn one<S: AsRef<str>>(list: &[S], n: u32) -> &str {
    if n.is_multiple_of(13) {
        return NOTHING;
    }
    list[n as usize % list.len()].as_ref()
}

/// A stack position: mostly a letter, sometimes a number past any pack.
fn stack(n: u32) -> String {
    match n % 5 {
        0 => format!("{}", n % 300),
        _ => ((b'a' + (n % 26) as u8) as char).to_string(),
    }
}

/// A cell: mostly on or near a map, sometimes far off it, now and then past what action text
/// takes (`action::MOST_COORDINATE`, `LEAST_COORDINATE`: refused by the parser).
fn cell(a: u32, b: u32) -> String {
    let (least, most) = (
        crate::action::LEAST_COORDINATE,
        crate::action::MOST_COORDINATE,
    );
    match a % 13 {
        0 => format!("{},{}", -(b as i32 % 1000), b % 2000),
        1 => format!("{},{}", most - (b % 3) as i32, least + (b % 3) as i32),
        2 => format!("{least},{most}"),
        3 => format!(
            "{},{}",
            i32::MAX - (b % 3) as i32,
            i32::MIN + (b % 3) as i32
        ),
        _ => format!("{},{}", a % 130, b % 70),
    }
}

/// The action text of `verb` with the numbers `a`, `b`, `c` for its arguments. A verb it does not
/// name takes one of its ids, and must have some.
fn text(vocab: &Vocab, verb: &str, (a, b, c): (u32, u32, u32)) -> String {
    let d = DIRS[a as usize % DIRS.len()];
    let s = stack(b);
    let at = cell(b, c);
    let id = |n| vocab.id(verb, n);
    let argument = match verb {
        "wait" | "explore" | "ascend" | "descend" | "depart" | "use_tool" | "pray" | "drink"
        | "forage" | "rest" | "spawn" => return verb.into(),
        "move" | "open" | "close" | "kick" | "pick" | "chat" | "steal" | "tame" | "dig"
        | "disarm" | "listen" | "wedge" | "gather" => d.into(),
        "run" => one(&[d, d, d, "<", ">"], c).into(),
        "fire" | "intimidate" | "mark" | "throw_voice" | "goto" | "blood" => at,
        "pickup" | "drop" | "identify" | "decipher" => s,
        "deal" => match c % 3 {
            0 => format!("{s}:"),
            1 => format!(":{s}"),
            _ => format!("{s}={}:{}", 1 + a % 5, stack(a)),
        },
        "eat" => match c % 2 {
            0 => s,
            _ => format!("floor:{s}"),
        },
        "throw" => format!("{s}:{at}"),
        "give" => format!("{s}:{d}"),
        "read" => match c % 3 {
            0 => s,
            1 => format!("{s}:{at}"),
            _ => format!("{s}:{}", stack(a)),
        },
        "equip" => format!("{}:{s}", id(c)),
        "craft" => format!("{}:{s},{}", id(a), stack(c)),
        "heal" | "rig" => format!("{}:{d}", id(c)),
        "use" => match c % 4 {
            0 => id(a).into(),
            1 => format!("{}:{d}", id(b)),
            2 => format!("{}:{at}", id(a)),
            _ => format!("{}:{s}", id(a)),
        },
        "ask" => format!("{d}:{}", one(&["rooms", "cure", "wares", "quest-rats"], c)),
        "order" => match c % 3 {
            0 => "follow".into(),
            1 => "stay".into(),
            _ => format!("hunt:{at}"),
        },
        "search" => (1 + c % 10).to_string(),
        "encounter" => EncounterChoice::ALL[c as usize % EncounterChoice::ALL.len()]
            .id()
            .into(),
        "parting" => one(&["leave", "betray"], c).into(),
        "keep" => (c % 5).to_string(),
        "levelup" => "auto".into(),
        "xp" | "drain" => (1 + c % 5000).to_string(),
        "piety" => (c as i32 % 2000).to_string(),
        "weapon" => format!("{}:{}", id(a), c % 300),
        "skip" => one(&["30s", "10m"], c).into(),
        "weather" => one(&["clear", "overcast", "rain", "heavy"], c).into(),
        "ally" => format!("{}:{}", id(c), 1 + a % 3),
        "summon" => format!("{}@{at}:{}", id(a), 1 + a % 3),
        "wish" => format!("{}:{}", id(a), 1 + c % 30),
        "effect" => format!("{}@{at}", id(a)),
        "zone" => {
            let kind = ZoneKind::ALL[a as usize % ZoneKind::ALL.len()].id();
            format!("{kind}@{at},{}", c % 25)
        }
        "freeze" | "thaw" | "web" => format!("{at},{}", c % 25),
        "meet" => format!(
            "{}:{}",
            one(&MEETINGS, b),
            one(&["drop", "met", "ambushed", "pass"], c)
        ),
        "quest_roll" => format!("{}:{}", id(a), vocab.id("summon", c)),
        _ => id(c).into(),
    };
    format!("{verb}:{argument}")
}

/// Every verb has words here, and some of them parse as an action of that verb, so the fuzz
/// applies actions, not parse errors. A new verb fails here until [`text`] knows it.
#[test]
fn every_verb_has_words_that_parse() {
    let vocab = Vocab::of(&CONTENT);
    for (verb, _) in VERBS {
        let texts = (1..50u32).map(|n| text(&vocab, verb, (n * 7, n * 11, n * 14)));
        let parsed: Vec<Action> = texts.filter_map(|t| t.parse().ok()).collect();
        assert!(parsed.len() >= 25, "`{verb}`: {} of 49 parse", parsed.len());
    }
}

/// The state hashes after each of `texts` applied to a new run of `scenario`.
fn play(
    content: &Arc<Content>,
    scenario: &str,
    texts: &[String],
) -> Result<Vec<u64>, TestCaseError> {
    let mut w = World::new(content.clone(), scenario, None).expect("the scenario starts");
    let mut hashes = Vec::with_capacity(texts.len());
    for (i, text) in texts.iter().enumerate() {
        // Text that does not parse is refused by the parser: nothing to apply.
        let Ok(action) = text.parse::<Action>() else {
            continue;
        };
        let before = w.time();
        let outcome = w.apply(&action);
        // Only a turn passes time (a quick one may pass less than a second), but for the dev
        // `skip`, in which nobody acts.
        let may = outcome.took_turn || matches!(action, Action::SkipTime(_));
        prop_assert!(
            may || w.time() == before,
            "`{}` took no turn and {} s",
            text,
            w.time().since(before).as_seconds()
        );
        prop_assert!(w.time() >= before, "`{}` turned time back", text);
        if i % 8 == 7 {
            let _ = w.perception();
        }
        hashes.push(w.state_hash());
    }
    let _ = w.perception();
    Ok(hashes)
}

fn fuzz(scenario: &str, runner: &mut TestRunner, steps: usize) {
    let content = Arc::clone(&CONTENT);
    let vocab = Vocab::of(&content);
    // A third more draws are steps, past the verbs: the player gets about, not only refused.
    let word = (
        0..VERBS.len() + VERBS.len() / 3,
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
    );
    let strategy = proptest::collection::vec(word, 1..=steps);
    let result = runner.run(&strategy, |words| {
        let texts: Vec<String> = (words.iter())
            .map(|&(v, a, b, c)| {
                let verb = VERBS.get(v).map_or("move", |(verb, _)| verb);
                text(&vocab, verb, (a, b, c))
            })
            .collect();
        let first = play(&content, scenario, &texts)?;
        let second = play(&content, scenario, &texts)?;
        prop_assert_eq!(
            first,
            second,
            "the same actions, a different state: {:?}",
            texts
        );
        Ok(())
    });
    if let Err(e) = result {
        panic!("{scenario}: {e}");
    }
}

/// The CI run: a few cases per scenario, from a fixed start, so a failure is the same each time.
fn small(scenario: &str) {
    let config = Config {
        cases: 4,
        failure_persistence: None,
        ..Config::default()
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    fuzz(scenario, &mut TestRunner::new_with_rng(config, rng), 60);
}

#[test]
fn fuzz_showcase() {
    small(SCENARIOS[0]);
}

#[test]
fn fuzz_arena() {
    small(SCENARIOS[1]);
}

#[test]
fn fuzz_depths() {
    small(SCENARIOS[2]);
}

#[test]
fn fuzz_world() {
    small(SCENARIOS[3]);
}

/// The long run: many cases of many steps from a random start, every scenario.
#[test]
#[ignore = "slow: run by hand"]
fn fuzz_long() {
    for scenario in SCENARIOS {
        let config = Config {
            cases: 64,
            failure_persistence: None,
            ..Config::default()
        };
        fuzz(scenario, &mut TestRunner::new(config), 300);
    }
}
