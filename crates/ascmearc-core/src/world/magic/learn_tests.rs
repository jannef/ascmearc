//! Learning spells from grimoires: refusals, the one check against the spell's difficulty, the
//! time, interruption, the grimoire crumbling (#1742), mishaps by
//! band, saves and replays. Deepening a known spell by reading its grimoire again (#3359) is
//! `spell_value_tests.rs`.

use super::caster_tests::sp;
use super::learn::Lesson;
use crate::action::parse_actions;
use crate::content::{Band, ContentFiles, SpellId, drawn_among};
use crate::replay::Replay;
use crate::skills::Effect;
use crate::stats::Stat;
use crate::test_support::{builtin, english_of, last, run};
use crate::world::*;

/// The pack: a, two grimoires of fireball (Fireball, difficulty 19); b, one of lightning (Lightning
/// bolt, difficulty 19); c, two of frost (Frost, difficulty 14); d, one of identify; e, a dagger; f, two
/// scrolls of frost.
const PACK: &str = "carry = [\"grimoire_of_fireball*2\", \"grimoire_of_lightning\", \
     \"grimoire_of_frost*2\", \"grimoire_of_identify\", \"dagger\", \"scroll_of_frost*2\"]";

/// A lit hall of `map` (`@` the player, `r` a giant rat), the player with `mana` base mana.
pub(super) fn world_with(map: &str, mana: u16) -> World {
    seeded(map, mana, None)
}

pub(super) fn seeded(map: &str, mana: u16, seed: Option<u64>) -> World {
    crumbling(map, mana, seed, None)
}

/// [`seeded`], a failed read crumbling its grimoire `crumble` percent of the time (`None`: the
/// study rules' own).
pub(super) fn crumbling(map: &str, mana: u16, seed: Option<u64>, crumble: Option<u8>) -> World {
    let mut files = ContentFiles::builtin();
    if let Some(crumble) = crumble {
        let to = format!("crumble = {crumble}\n");
        files.replace_in_table("study", "crumble = 25\n", &to);
    }
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/hall.toml",
        &format!("name = \"Hall\"\nstart_level = \"hall\"\nhp = 500\nmana = {mana}\n{PACK}\n"),
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "hall", seed).expect("world");
    // Trained in Decipher script, at nothing: allowed to study, with no points on the check.
    set_decipher(&mut w, 0);
    w
}

/// The player is trained in Decipher script, the skill of learning (#1270), at `value`.
pub(super) fn set_decipher(w: &mut World, value: u16) {
    let decipher = decipher(w);
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let by = i32::from(value) - skills.value(decipher).map_or(0, i32::from);
    skills.add(decipher, by);
    drop(edit);
}

fn decipher(w: &World) -> crate::skills::SkillId {
    w.content.skill_id("decipher_script").expect("skill")
}

pub(super) const HALL: &str = "#######\n#.....#\n#..@..#\n#.....#\n#######\n";

fn world() -> World {
    world_with(HALL, 10)
}

pub(super) fn count(w: &World, object: &str) -> u32 {
    let id = w.content.object_id(object).expect("object");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

/// Knows every scroll type carried (the dev identify).
pub(super) fn identified(mut w: World) -> World {
    run(&mut w, "identify");
    w
}

#[test]
fn refusals_take_no_time_and_keep_the_grimoire() {
    let mut w = world();
    let refused = |w: &mut World, action: &str, said: &str| {
        let out = run(w, action).remove(0);
        assert!(!out.took_turn, "{action}");
        assert_eq!(last(w), said, "{action}");
    };
    refused(&mut w, "read:z", "You carry no such thing.");
    refused(&mut w, "read:e", "You cannot read a dagger.");
    refused(
        &mut w,
        "read:c:3,1",
        "A grimoire is read, not aimed: `read:a`.",
    );
    // The grimoire of identify teaches Identify (#592); known at the top value, it has nothing
    // more to teach (below it, a reading deepens the spell: `spell_value_tests.rs`).
    let mut knows = w.clone();
    knows
        .player_mut()
        .spells
        .insert(sp("identify"), crate::skills::Trained::at(255));
    refused(&mut knows, "read:d", "You know all there is of Identify.");
    w.player_mut()
        .spells
        .insert(sp("frost"), crate::skills::Trained::at(255));
    refused(&mut w, "read:c", "You know all there is of Frost.");
    assert_eq!(count(&w, "grimoire_of_frost"), 2, "kept");
    // No mana at all: no gift for magic.
    let mut w = identified(world_with(HALL, 0));
    w.edit_player().mana_base = -100;
    refused(&mut w, "read:c", "You have no gift for magic.");
}

#[test]
fn quick_study_adds_its_bonus_to_the_check() {
    let mut w = world();
    let content = w.content.clone();
    let bonus = |w: &World| {
        let me = w.state.player();
        study_odds(me, &content, sp("frost")).expect("odds").check.0
    };
    let before = bonus(&w);
    w.player_takes("quick_study", None);
    let added = w.state.player().talent_mods(&content).magic.study_bonus;
    assert_eq!(bonus(&w), before + added);
}

/// Decipher script whose `study` points (+22) make Frost's and Fireball's checks certain.
const CERTAIN: u16 = 200;

#[test]
fn a_spell_within_reach_is_learned_for_certain_in_its_time() {
    let mut w = identified(world());
    set_decipher(&mut w, CERTAIN);
    assert_eq!(w.player_study_odds(sp("frost")).expect("odds").ways(), 144);
    assert!(w.state.player().max_mana() > 0);
    let hash = w.state_hash();
    let out = run(&mut w, "read:c").remove(0);
    assert_ne!(w.state_hash(), hash);
    // Frost is difficulty 14: 100 + (14 − 8) × 20 = 220 turns, 22 minutes.
    assert_eq!(out.elapsed, crate::time::Duration::minutes(22));
    assert!(w.state.player().spells.contains_key(&sp("frost")));
    // A read that teaches uses its grimoire up: one of the stack of two (#1742).
    assert_eq!(count(&w, "grimoire_of_frost"), 1, "one crumbled");
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        said.iter()
            .any(|m| m == "You begin to read the grimoire of frost.")
    );
    assert!(
        said.iter().any(|m| m.ends_with("you have learned Frost.")),
        "{said:?}"
    );
    assert!(said.iter().any(|m| m == "The grimoire crumbles to dust."));
    // It is in the abilities menu at value 10, and the grimoire now deepens it (a reading twice
    // as long; `spell_value_tests.rs`).
    let abilities = w.perception().abilities();
    assert!(
        abilities
            .iter()
            .any(|a| a.ability == crate::ability::Ability::Spell(sp("frost")))
    );
    assert_eq!(
        w.state.player().spell_value(&w.content, sp("frost")),
        Some(crate::skills::Trained::at(10))
    );
    let again = run(&mut w, "read:c").remove(0);
    assert!(again.took_turn);
    assert_eq!(again.elapsed, crate::time::Duration::minutes(44));
    // A scroll of a known spell still reads (wherever the grimoires crumbled have left it).
    let scroll = w.content.object_id("scroll_of_frost").expect("object");
    let at = (w.state.player().inventory.iter())
        .position(|s| s.object == scroll)
        .expect("carried");
    assert!(run(&mut w, &format!("read:{at}:3,1"))[0].took_turn);
}

#[test]
fn quick_study_halves_the_time() {
    let mut w = identified(world());
    set_decipher(&mut w, CERTAIN);
    w.player_takes("quick_study", None);
    let out = run(&mut w, "read:c").remove(0);
    assert_eq!(out.elapsed, crate::time::Duration::minutes(11));
}

#[test]
fn a_blow_interrupts_the_study() {
    let map = "#######\n#.....#\n#..@r.#\n#.....#\n#######\n";
    let mut w = identified(world_with(map, 10));
    set_decipher(&mut w, 40);
    let out = run(&mut w, "read:c").remove(0);
    assert!(out.took_turn);
    assert!(out.elapsed < crate::time::Duration::minutes(22));
    assert_eq!(last(&w), "You stop reading.");
    assert_eq!(count(&w, "grimoire_of_frost"), 2, "kept");
    assert!(!w.state.player().spells.contains_key(&sp("frost")));
}

const TWIST: &str = "The words twist away from you.";

/// `w`'s run seed set to the first under which its read of the grimoire of lightning (b) fails.
fn failing_lightning(mut w: World) -> World {
    crate::test_support::rig_trial(
        &mut w,
        |w| {
            run(w, "read:b");
        },
        |w, ()| said(w).iter().any(|m| m == TWIST),
    );
    w
}

#[test]
fn a_study_missed_by_terrible_from_or_more_draws_a_terrible_or_a_lucky_mishap() {
    // Sunfire, with no points on the check: even the best roll misses by terrible_from or more.
    let mut w = identified(seeded(HALL, 10, Some(1)));
    let at = given(&mut w, "grimoire_of_sunfire");
    let (bonus, difficulty) = w.player_study_odds(sp("sunfire")).expect("odds").check;
    let rules = w.content.study_rules().expect("the study rules");
    let best = crate::combat::HIGHEST;
    assert!(
        difficulty - bonus - best >= rules.terrible_from,
        "every miss is terrible"
    );
    run(&mut w, &format!("read:{at}"));
    let messages: Vec<&str> = drawn_among(w.content.mishaps(), Band::Terrible)
        .map(|m| m.message.as_str())
        .collect();
    let said = said(&w);
    assert!(said.iter().any(|m| m == TWIST), "{said:?}");
    assert!(
        said.iter().any(|m| messages.contains(&m.as_str())),
        "{said:?}"
    );
}

/// What `w` said, oldest first.
fn said(w: &World) -> Vec<String> {
    w.messages().iter().map(|m| m.display()).collect()
}

const CRUMBLES: &str = "The grimoire crumbles to dust.";

#[test]
fn at_a_crumble_chance_of_100_a_failed_read_crumbles_its_grimoire() {
    let mut w = failing_lightning(identified(crumbling(HALL, 10, Some(1), Some(100))));
    run(&mut w, "read:b");
    assert_eq!(
        count(&w, "grimoire_of_lightning"),
        0,
        "the stack of one gone"
    );
    assert!(said(&w).iter().any(|m| m == CRUMBLES));
}

#[test]
fn at_a_crumble_chance_of_0_a_failed_read_keeps_its_grimoire_to_read_again() {
    let mut w = failing_lightning(identified(crumbling(HALL, 10, Some(1), Some(0))));
    run(&mut w, "read:b");
    assert_eq!(count(&w, "grimoire_of_lightning"), 1, "kept");
    assert!(said(&w).iter().all(|m| m != CRUMBLES));
    assert!(run(&mut w, "read:b")[0].took_turn, "read again");
}

#[test]
fn mishaps_are_drawn_by_band_beside_the_lucky_ones() {
    let mut w = world();
    let content = w.content.clone();
    for band in [Band::Slight, Band::Bad, Band::Terrible] {
        let among: Vec<Band> = drawn_among(content.mishaps(), band)
            .map(|m| m.band)
            .collect();
        assert!(among.contains(&band) && among.contains(&Band::Lucky));
        assert!(among.iter().all(|&b| b == band || b == Band::Lucky));
        for _ in 0..40 {
            let m = w.draw_mishap(band).expect("drawn");
            assert!(m.band == band || m.band == Band::Lucky);
        }
    }
    assert_eq!(
        w.state.draws,
        {
            let mut again = world();
            for band in [Band::Slight, Band::Bad, Band::Terrible] {
                for _ in 0..40 {
                    again.draw_mishap(band);
                }
            }
            again.state.draws
        },
        "one draw each, deterministic"
    );
}

#[test]
fn each_mishap_does_what_it_says() {
    let mishap = |w: &World, id: &str| {
        (w.content.mishaps().iter())
            .find(|m| m.id == id)
            .cloned()
            .expect("mishap")
    };
    let lesson = |w: &World, object: &str, spell| Lesson {
        item: 0,
        object: w.content.object_id(object).expect("object"),
        spell,
        deepens: false,
        turns: 1,
    };
    let mut w = identified(world());
    let mut events = Vec::new();
    let me = w.state.player;
    let frost = lesson(&w, "grimoire_of_frost", sp("frost"));
    // A status.
    let m = mishap(&w, "swimming_head");
    w.mishap(&m, frost, &mut events);
    let sluggish = w.content.status_id("sluggish").expect("status");
    assert!(w.state.player().effects.has(sluggish));
    assert_eq!(last(&w).as_str(), m.message.as_str());
    // Mana.
    w.player_mut().mana = 8;
    w.mishap(&mishap(&w, "mana_drain"), frost, &mut events);
    assert_eq!(w.state.player().mana, 2);
    // Marks lost and won.
    w.player_mut().rare_mut().stat_marks[crate::stats::Stat::Strength] = 1;
    w.mishap(&mishap(&w, "forgetting"), frost, &mut events);
    assert_eq!(
        w.state.player().rare().stat_marks[crate::stats::Stat::Strength],
        0
    );
    w.mishap(&mishap(&w, "hard_lesson"), frost, &mut events);
    assert_eq!(
        w.state.player().rare().stat_marks[crate::stats::Stat::Intelligence],
        1
    );
    // Learned anyway.
    w.mishap(&mishap(&w, "learned_anyway"), frost, &mut events);
    assert!(w.state.player().spells.contains_key(&sp("frost")));
    // A teleport moves the reader.
    let from = w.player_pos();
    w.mishap(&mishap(&w, "twisted_space"), frost, &mut events);
    assert_ne!(w.player_pos(), from);
    // A summoned hostile stands next to them.
    let before = w.state.actors.len();
    w.mishap(&mishap(&w, "rift"), frost, &mut events);
    assert_eq!(w.state.actors.len(), before + 1);
    let summoned = w
        .state
        .actors
        .values()
        .find(|a| a.id != me)
        .expect("summoned");
    assert_eq!(summoned.pos.chebyshev(w.player_pos()), 1);
    assert_eq!(w.content.creature(summoned.creature).id, "dretch");
    // The grimoire's own spell goes off on its reader.
    let hp = w.state.player().hp;
    let fire = lesson(&w, "grimoire_of_fireball", sp("fireball"));
    w.mishap(&mishap(&w, "eruption"), fire, &mut events);
    let lost = hp - w.state.player().hp;
    assert!(lost > 0, "burnt");
}

#[test]
fn learned_spells_survive_saves_and_replays() {
    let mut w = identified(world());
    set_decipher(&mut w, CERTAIN);
    run(&mut w, "read:c");
    let json = serde_json::to_string(w.state.player()).expect("json");
    let saved = format!(
        "\"spells\":{{\"{}\":{{\"value\":10,\"marks\":0}}}}",
        sp("frost").0
    );
    assert!(json.contains(&saved), "by index, with the value: {json}");
    let back: Actor = serde_json::from_str(&json).expect("loads");
    assert_eq!(back.spells, w.state.player().spells);
    let content = w.content.clone();
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    // Replays: recorded and played back to the same state, by a character trained by their class.
    let wizard: CharacterSpec = "human,female,wizard".parse().expect("a character");
    let mut w = World::with_character(content.clone(), "hall", None, Some(&wizard)).expect("world");
    let mut replay = Replay::new(&w);
    for action in parse_actions("identify read:b wait read:c").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let played = replay.run(content).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
}

#[test]
fn the_dumps_say_the_spells_known_and_the_study_points() {
    use crate::dump::{json, layer_rows, parse_layers};
    let spells = parse_layers("spells").expect("layer")[0];
    let progress = parse_layers("progress").expect("layer")[0];
    let mut w = world();
    assert_eq!(
        layer_rows(&w, spells),
        vec!["no spells"],
        "grimoires are no spells"
    );
    w.player_mut()
        .spells
        .insert(sp("blessing"), crate::skills::Trained::at(10));
    let rows = layer_rows(&w, spells);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with("Blessing (difficulty 11, "), "{rows:?}");
    let dev = layer_rows(&w, progress);
    assert!(
        dev.iter().any(|r| r == "study +0 (Decipher script 0)"),
        "{dev:?}"
    );
    let value = json(&w, &[spells], false);
    assert_eq!(value["spells"][0]["id"], "blessing");
    assert_eq!(value["spells"][0]["difficulty"], 11);
    assert!(value.get("studies").is_none());
    // Untrained: the dev layer says why.
    w.edit_player().skills = crate::skills::Skills::default();
    let dev = layer_rows(&w, progress);
    assert!(
        dev.iter()
            .any(|r| r == "cannot learn: not trained in Decipher script"),
        "{dev:?}"
    );
}

#[test]
fn the_read_list_tells_the_chance_of_each_grimoire_to_learn() {
    let mut w = world();
    w.player_mut()
        .spells
        .insert(sp("identify"), crate::skills::Trained::at(255));
    let studies = w.perception().studies();
    // Fireball, lightning, and frost, each to learn; not identify, known at the top value.
    let items: Vec<usize> = studies.iter().map(|s| s.item).collect();
    assert_eq!(items, vec![0, 1, 2]);
    assert!(studies.iter().all(|s| !s.deepens));
    assert_eq!(studies[2].chance, crate::msg::words::CHANCE_STRUGGLE);
    // Known below it, identify's grimoire is listed to deepen it.
    w.player_mut()
        .spells
        .insert(sp("identify"), crate::skills::Trained::at(30));
    let studies = w.perception().studies();
    assert_eq!(studies[3].item, 3);
    assert!(studies[3].deepens);
}

/// A ring of the Scholar worth `value` on the player's left hand.
fn wear_scholar(w: &mut World, value: i32) {
    use crate::magic::{Affix, Magic, Rarity};
    let content = w.content.clone();
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: "of_the_scholar".into(),
            tier: 1,
            value,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let object = content.object_id("iron_ring").expect("object");
    let slot = content.slot_id("left_ring").expect("slot");
    let me = w.player_mut();
    let mut edit = me.edit(&content);
    let at = edit
        .inventory
        .push(Stack::with_magic(object, 1, magic), &content);
    edit.inventory.put_on(&[slot], at, &content);
}

/// A reader trained in nothing, the grimoires and scrolls identified.
fn untrained() -> World {
    let mut w = identified(world());
    w.edit_player().skills = crate::skills::Skills::default();
    w
}

#[test]
fn untrained_in_decipher_script_a_study_is_refused_with_no_time_cantrips_included() {
    let mut w = untrained();
    let (time, spells) = (w.state.time, w.state.player().spells.clone());
    let out = run(&mut w, "read:c").remove(0);
    assert!(!out.took_turn);
    assert_eq!(last(&w), english_of(w.content(), &UNTRAINED.into()));
    assert_eq!(w.state.time, time, "no time");
    assert_eq!(w.state.player().spells, spells);
    assert_eq!(count(&w, "grimoire_of_frost"), 2, "the grimoire kept");
}

#[test]
fn untrained_in_decipher_script_no_study_is_offered() {
    let w = untrained();
    assert!(w.perception().studies().is_empty());
    let me = w.state.player();
    assert_eq!(study_odds(me, &w.content, sp("spark")), None);
}

#[test]
fn untrained_in_decipher_script_a_scroll_still_reads_by_the_check() {
    // To cast it, by the check (`decipher_tests.rs`): a natural 24 makes it.
    let mut w = untrained();
    crate::test_support::rig(&mut w, "decipher/player", |rng| {
        crate::combat::roll_natural(rng) == crate::combat::HIGHEST
    });
    assert!(run(&mut w, "read:f:3,1")[0].took_turn);
    assert_eq!(count(&w, "scroll_of_frost"), 1);
}

#[test]
fn a_bonus_alone_opens_nothing_and_counts_for_the_trained() {
    let mut w = identified(world());
    w.edit_player().skills = crate::skills::Skills::default();
    wear_scholar(&mut w, 50);
    assert!(!w.state.player().can_study(&w.content));
    assert!(!run(&mut w, "read:c")[0].took_turn);
    assert_eq!(last(&w), english_of(w.content(), &UNTRAINED.into()));
    // Skill-raising talents do not train it either.
    let decipher = decipher(&w);
    assert_eq!(w.state.player().skills.value(decipher), None);
    // Once trained, the ring counts: 0 + 50 on the study curve.
    set_decipher(&mut w, 0);
    let curve = (w.content.skill(decipher).benefits.iter())
        .find(|b| b.effect == Effect::Study)
        .expect("the study benefit")
        .clone();
    let study = w.state.player().skill_effect(&w.content, Effect::Study);
    assert_eq!(study, curve.at(50));
}

#[test]
fn the_classes_that_learn_start_with_decipher_script() {
    let w = world();
    let content = w.content.clone();
    let decipher = decipher(&w);
    let class = |name: &str| {
        (content.classes().iter())
            .find(|c| c.id == name)
            .unwrap_or_else(|| panic!("class {name}"))
    };
    for (name, dice) in [
        ("wizard", "2d6+10"),
        ("witch", "2d6+10"),
        ("priest", "2d6+10"),
        ("druid", "2d6+10"),
        ("bard", "2d4+4"),
        ("paladin", "2d4+4"),
        ("ranger", "2d4+4"),
    ] {
        let grant = (class(name).skills.iter()).find(|(s, _)| *s == decipher);
        let dice: crate::dice::Dice = dice.parse().expect("dice");
        assert_eq!(grant.map(|&(_, d)| d), Some(dice), "{name}");
    }
    for (name, chance, dice) in [
        ("aristocrat", 35, "2d4+4"),
        ("ascetic", 20, "2d4"),
        ("merchant", 25, "2d4"),
    ] {
        let grant = (class(name).optional_skills.iter()).find(|o| o.skill == decipher);
        let grant = grant.unwrap_or_else(|| panic!("{name}"));
        let dice: crate::dice::Dice = dice.parse().expect("dice");
        assert_eq!((grant.chance, grant.dice), (chance, dice), "{name}");
    }
    // Everyone else: none, for sure or by chance.
    for name in ["berserker", "thief", "warrior", "commoner", "craftsperson"] {
        let c = class(name);
        assert!(c.skills.iter().all(|(s, _)| *s != decipher), "{name}");
        assert!(
            c.optional_skills.iter().all(|o| o.skill != decipher),
            "{name}"
        );
    }
}

/// A level-1 `class` with its kit (spells from the class's table).
pub(super) fn kitted(class: &str) -> World {
    let content = builtin();
    super::caster_tests::world_with(content, class)
}

/// Gives the player one `object` and says where it is.
pub(super) fn given(w: &mut World, object: &str) -> usize {
    let content = w.content.clone();
    let object = w.content.object_id(object).expect("object");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(object, 1), &content);
    me.inventory.len() - 1
}

#[test]
fn level_one_casters_learn_cantrips_and_keep_their_granted_spells() {
    // The two classes whose kit carries a cantrip's scroll may learn it (the check made).
    for class in ["priest", "wizard"] {
        let mut w = kitted(class);
        assert!(w.state.player().can_study(&w.content), "{class}");
        let at = given(&mut w, "grimoire_of_light");
        let read = format!("read:{at}");
        crate::test_support::rig_trial(
            &mut w,
            |w| {
                run(w, &read);
            },
            |w, ()| w.state.player().spells.contains_key(&sp("light")),
        );
        assert!(run(&mut w, &read)[0].took_turn, "{class}");
        assert!(
            w.state.player().spells.contains_key(&sp("light")),
            "{class}"
        );
    }
    // The class gives its spell whatever the Decipher script: taken away, it stays known and cast.
    let mut w = kitted("wizard");
    w.edit_player().skills = crate::skills::Skills::default();
    assert!(
        w.state
            .player()
            .knows_spell(&w.content, sp("magic_missile"))
    );
    // And a class without Decipher script is refused.
    let mut w = kitted("warrior");
    assert!(!w.state.player().can_study(&w.content));
    let at = given(&mut w, "grimoire_of_identify");
    assert!(!run(&mut w, &format!("read:{at}"))[0].took_turn);
    assert_eq!(last(&w), english_of(w.content(), &UNTRAINED.into()));
}

#[test]
fn learning_a_spell_from_a_grimoire_pays_five_experience_a_point_of_difficulty_over_8_once() {
    let mut w = identified(world());
    set_decipher(&mut w, CERTAIN);
    let before = w.state.experience;
    // Frost is difficulty 14.
    run(&mut w, "read:c");
    assert!(w.state.player().spells.contains_key(&sp("frost")));
    assert_eq!(w.state.experience - before, 30);
    // Fireball is difficulty 19: 55. A difficulty-8 spell pays 5.
    let difficulty = w
        .content
        .spell_of(sp("fireball"))
        .expect("spell")
        .difficulty;
    assert_eq!(difficulty, 19);
    let before = w.state.experience;
    w.learn_spell(sp("fireball"));
    assert_eq!(w.state.experience - before, 55);
    assert_eq!(w.content.experience().spell_xp(8), 5);
    // Learned again (a lucky mishap insight): nothing more.
    let before = w.state.experience;
    w.learn_spell(sp("fireball"));
    assert_eq!(w.state.experience, before);
}

#[test]
fn a_level_1_wizards_study_of_magic_missile_is_a_check_against_its_difficulty() {
    // The design's starting wizard (spell difficulty §9, A): Decipher script 17, and Arcane
    // training's 10 on it. A dwarf's, whose first spell is Burning hands (#3113).
    let spec: CharacterSpec = "dwarf,male,wizard".parse().expect("a character");
    let mut w = super::caster_tests::world_of(builtin(), &spec);
    set_decipher(&mut w, 17);
    let content = w.content.clone();
    let me = w.state.player();
    let missile = content.spell(sp("magic_missile"));
    let bonus = me.effective_stats().modifier(Stat::Intelligence)
        + me.skill_effect(&content, Effect::Study)
        + me.school_bonus(&content, missile.school);
    let odds = study_odds(me, &content, sp("magic_missile")).expect("odds");
    assert_eq!(odds.check, (bonus, i32::from(missile.difficulty)));
}

#[test]
fn knowing_other_spells_does_not_raise_the_difficulty_of_frost() {
    let mut w = world();
    let content = w.content.clone();
    let frost = |w: &World| study_odds(w.state.player(), &content, sp("frost"));
    let before = frost(&w).expect("odds");
    let others: Vec<SpellId> = (content.spells_by_difficulty().into_iter())
        .filter(|&s| s != sp("frost"))
        .collect();
    w.player_mut().spells.extend(
        others
            .into_iter()
            .map(|s| (s, crate::skills::Trained::at(10))),
    );
    assert_eq!(frost(&w), Some(before));
}

#[test]
fn a_study_missed_by_terrible_from_draws_a_terrible_mishap() {
    let w = world();
    let rules = w.content.study_rules().expect("the study rules");
    assert_eq!(rules.band(-rules.terrible_from), Band::Terrible);
}

#[test]
fn a_study_missed_by_one_less_than_terrible_from_draws_a_bad_mishap() {
    let w = world();
    let rules = w.content.study_rules().expect("the study rules");
    assert_eq!(rules.band(1 - rules.terrible_from), Band::Bad);
}
