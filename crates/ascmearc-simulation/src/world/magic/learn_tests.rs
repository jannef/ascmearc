//! Learning spells from grimoires: refusals, the one check against the spell's difficulty, the
//! time, interruption, the grimoire crumbling, what each mishap does. Deepening a known spell by
//! reading its grimoire again is `spell_value_tests.rs`.

use super::learn::Lesson;
use crate::content::{Band, Mishap, MishapEffect, SpellId, Stance, drawn_among};
use crate::skills::Effect;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    act, affixed, builtin, carried, draws, english_of, gives, hp_lost, last, object, rig_trial,
    run, said, said_in_order, scene, severity, spell_id, status, take, trained, wear,
};
use crate::world::*;
use std::collections::BTreeSet;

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
/// study rules' own); every spell takes 100 turns to learn, ten minutes.
pub(super) fn crumbling(map: &str, mana: u16, seed: Option<u64>, crumble: Option<u8>) -> World {
    let mut place = scene(map)
        .legend('r', "creature = \"rat\"")
        .start(&format!("hp = 500\nmana = {mana}\n{PACK}"))
        .edit("study", "[78, 1500]", "[78, 100]");
    if let Some(crumble) = crumble {
        let to = format!("crumble = {crumble}\n");
        place = place.edit("study", "crumble = 25\n", &to);
    }
    let mut w = World::new(place.content(), "scene", seed).expect("world");
    // Trained in Decipher script, at nothing: allowed to study, with no points on the check.
    set_decipher(&mut w, 0);
    w
}

/// The player is trained in Decipher script, the skill of learning, at `value`.
pub(super) fn set_decipher(w: &mut World, value: u8) {
    trained(w, "decipher_script", Some(value));
}

/// The player knows `spell` at `value`.
fn knows(w: &mut World, spell: &str, value: u8) {
    let trained = crate::skills::Trained::at(value);
    w.player_mut().spells.insert(spell_id(spell), trained);
}

pub(super) const HALL: &str = "#######\n#.....#\n#..@..#\n#.....#\n#######\n";

fn world() -> World {
    world_with(HALL, 10)
}

/// Knows every scroll type carried (the dev identify).
pub(super) fn identified(mut w: World) -> World {
    run(&mut w, "identify");
    w
}

#[test]
fn refusals_take_no_time_and_keep_the_grimoire() {
    let mut top = world();
    knows(&mut top, "frost", 255);
    let mut giftless = identified(world_with(HALL, 0));
    giftless.edit_player().mana_base = -100;
    for (w, action, said) in [
        (&world(), "read:z", "You carry no such thing."),
        (&world(), "read:e", "You cannot read a dagger."),
        (
            &world(),
            "read:c:3,1",
            "A grimoire is read, not aimed: `read:a`.",
        ),
        (&top, "read:c", "You know all there is of Frost."),
        (&giftless, "read:c", "You have no gift for magic."),
    ] {
        let mut w = w.clone();
        assert!(!act(&mut w, action).took_turn, "{action}");
        assert_eq!(last(&w), said, "{action}");
        assert_eq!(carried(&w, "grimoire_of_frost"), 2, "kept");
    }
}

#[test]
fn a_study_is_helped_by_intelligence_decipher_script_and_quick_study() {
    let bonus = |change: fn(&mut World)| {
        let mut w = world();
        change(&mut w);
        w.player_study_odds(spell_id("frost"))
            .expect("odds")
            .check
            .0
    };
    let plain = bonus(|_| ());
    let intelligence = bonus(|w| {
        let mut scores = PerStat::splat(10);
        scores[Stat::Intelligence] = 16;
        w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    });
    assert_eq!(intelligence, plain + 3);
    assert!(bonus(|w| set_decipher(w, 100)) > plain);
    let w = &mut world();
    take(w, "quick_study");
    let added = w.state.player().talent_mods(&w.content).magic.study_bonus;
    assert!(added > 0);
    assert_eq!(bonus(|w| take(w, "quick_study")), plain + added);
}

/// Decipher script whose `study` points (+22) make Frost's and Fireball's checks certain.
const CERTAIN: u8 = 200;

/// The reader of [`world`], sure to learn Frost, once they have read its grimoire.
fn learned_frost() -> (World, Outcome) {
    let mut w = identified(world());
    set_decipher(&mut w, CERTAIN);
    let out = act(&mut w, "read:c");
    (w, out)
}

#[test]
fn a_spell_within_reach_is_learned_for_certain_in_its_time() {
    let (w, out) = learned_frost();
    assert_eq!(out.elapsed, Duration::minutes(10));
    let frost = spell_id("frost");
    let known = w.state.player().spell_value(&w.content, frost);
    assert_eq!(known, Some(crate::skills::Trained::at(10)));
    let ability = crate::ability::Ability::Spell(frost);
    let listed = w.perception().abilities();
    assert!(listed.iter().any(|a| a.ability == ability));
}

/// A read that teaches uses its grimoire up: one of the stack of two.
#[test]
fn a_spell_learned_is_said_and_its_grimoire_crumbles() {
    let (w, _) = learned_frost();
    assert_eq!(carried(&w, "grimoire_of_frost"), 1);
    said_in_order(
        &w,
        "You begin to read the grimoire of frost.",
        "you have learned Frost.",
    );
    said_in_order(&w, "you have learned Frost.", CRUMBLES);
}

#[test]
fn a_study_takes_its_spells_turns_less_the_talents_percent_and_at_least_one() {
    let content = scene("").edit("study", "[78, 1500]", "[78, 800]").content();
    // 100 turns at difficulty 8, and ten more a point: 160 at 14.
    let turns = |percent| study_turns(content.study_rules(), 14, percent);
    assert_eq!([turns(0), turns(-50), turns(-100)], [160, 80, 1]);
}

#[test]
fn quick_study_halves_the_time() {
    let mut w = identified(world());
    set_decipher(&mut w, CERTAIN);
    take(&mut w, "quick_study");
    assert_eq!(act(&mut w, "read:c").elapsed, Duration::minutes(5));
}

#[test]
fn a_blow_interrupts_the_study() {
    let mut w = identified(world_with("#####\n#@r.#\n#####\n", 10));
    set_decipher(&mut w, CERTAIN);
    let read = |w: &mut World| act(w, "read:c");
    let hurt = |w: &World| hp_lost(w, w.player_id()) > 0;
    rig_trial(&mut w, read, |w, _| hurt(w));
    let out = read(&mut w);
    assert!(out.took_turn && out.elapsed < Duration::minutes(10));
    assert_eq!(last(&w), "You stop reading.");
    assert_eq!(carried(&w, "grimoire_of_frost"), 2, "kept");
    assert!(w.state.player().spells.is_empty());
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
    let at = gives(&mut w, "grimoire_of_sunfire", 1);
    let (bonus, difficulty) = w
        .player_study_odds(spell_id("sunfire"))
        .expect("odds")
        .check;
    let rules = w.content.study_rules();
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

const CRUMBLES: &str = "The grimoire crumbles to dust.";

#[test]
fn at_a_crumble_chance_of_100_a_failed_read_crumbles_its_grimoire() {
    let mut w = failing_lightning(identified(crumbling(HALL, 10, Some(1), Some(100))));
    run(&mut w, "read:b");
    assert_eq!(
        carried(&w, "grimoire_of_lightning"),
        0,
        "the stack of one gone"
    );
    assert!(said(&w).iter().any(|m| m == CRUMBLES));
}

#[test]
fn at_a_crumble_chance_of_0_a_failed_read_keeps_its_grimoire_to_read_again() {
    let mut w = failing_lightning(identified(crumbling(HALL, 10, Some(1), Some(0))));
    run(&mut w, "read:b");
    assert_eq!(carried(&w, "grimoire_of_lightning"), 1, "kept");
    assert!(said(&w).iter().all(|m| m != CRUMBLES));
    assert!(act(&mut w, "read:b").took_turn, "read again");
}

#[test]
fn mishaps_are_drawn_by_band_beside_the_lucky_ones() {
    let mut w = world();
    let content = w.content.clone();
    for band in [Band::Slight, Band::Bad, Band::Terrible] {
        let among: BTreeSet<Band> = drawn_among(content.mishaps(), band)
            .map(|m| m.band)
            .collect();
        assert_eq!(among, BTreeSet::from([band, Band::Lucky]));
        for _ in 0..10 {
            let before = draws(&w);
            let m = w.draw_mishap(band).expect("drawn");
            assert!(among.contains(&m.band));
            assert_eq!(draws(&w), before + 1);
        }
    }
}

/// The reader of [`world`] with 8 mana, `effect` having befallen them over the grimoire of Frost
/// (`fireball` for a burst's).
fn mishap(mut w: World, spell: &str, effect: MishapEffect) -> World {
    w.player_mut().mana = 8;
    let lesson = Lesson {
        item: 0,
        object: object(&w, &format!("grimoire_of_{spell}")),
        spell: spell_id(spell),
        deepens: false,
        turns: 1,
    };
    let mishap = Mishap {
        effect,
        ..w.content.mishaps()[0].clone()
    };
    w.mishap(&mishap, lesson, &mut Vec::new());
    w
}

#[test]
fn a_mishap_is_said_and_may_lay_a_status() {
    let w = world();
    let sluggish = status(&w, "sluggish");
    let effect = MishapEffect::Status {
        status: sluggish,
        severity: 2,
        difficulty: None,
    };
    let w = mishap(w, "frost", effect);
    let player = w.player_id();
    assert_eq!(severity(&w, player, "sluggish"), Some(2));
    assert_eq!(last(&w), w.content.mishaps()[0].message);
}

#[test]
fn a_mishap_may_drain_a_share_of_the_mana_or_teach_after_all() {
    let w = mishap(world(), "frost", MishapEffect::Mana { percent: 75 });
    assert_eq!(w.state.player().mana, 2);
    let w = mishap(world(), "frost", MishapEffect::Learn);
    assert!(w.state.player().spells.contains_key(&spell_id("frost")));
}

#[test]
fn a_mishap_may_take_or_give_a_mark() {
    let marks = |w: &World, stat| w.state.player().rare().stat_marks[stat];
    let mut w = world();
    w.player_mut().rare_mut().stat_marks[Stat::Strength] = 1;
    let w = mishap(w, "frost", MishapEffect::LoseMark);
    assert_eq!(marks(&w, Stat::Strength), 0);
    let stat = Stat::Intelligence;
    let w = mishap(w, "frost", MishapEffect::Mark { stat });
    assert_eq!(marks(&w, stat), 1);
}

#[test]
fn a_mishap_may_move_the_reader() {
    let w = world();
    let from = w.player_pos();
    assert_ne!(
        mishap(w, "frost", MishapEffect::Teleport).player_pos(),
        from
    );
}

#[test]
fn a_reader_the_mishap_sent_away_sees_where_they_are_at_once() {
    let mut w = identified(world());
    let from = w.player_pos();
    let read = |w: &mut World| run(w, "read:b");
    rig_trial(&mut w, read, |w, _| w.player_pos() != from);
    read(&mut w);
    assert_eq!(w.perception().viewer(), w.player_pos());
}

#[test]
fn a_mishap_may_summon_a_hostile_beside_the_reader() {
    let w = world();
    let creature = w.content.creature_id("dretch").expect("dretches");
    let w = mishap(w, "frost", MishapEffect::Summon { creature });
    let player = w.player_id();
    let mut others = w.state.actors.values().filter(|a| a.id != player);
    let came = others.next().expect("summoned");
    assert_eq!((came.creature, others.count()), (creature, 0));
    assert_eq!(came.pos.chebyshev(w.player_pos()), 1);
    assert_eq!(w.stance(came.id, player), Stance::Hostile);
}

#[test]
fn a_mishap_may_set_the_grimoires_spell_off_on_its_reader() {
    let w = mishap(world(), "fireball", MishapEffect::Backfire { full: false });
    assert!(hp_lost(&w, w.player_id()) > 0);
}

#[test]
fn learning_and_deepening_replay_and_save() {
    // By a character trained by their class: Magic missile is theirs, Lightning is not.
    let wizard: CharacterSpec = "human,wizard".parse().expect("a character");
    let content = scene(HALL)
        .start("carry = [\"grimoire_of_magic_missile*2\", \"grimoire_of_light\"]")
        .edit("study", "[78, 1500]", "[78, 100]")
        .content();
    let w = World::with_character(content, "scene", None, Some(&wizard)).expect("world");
    crate::test_support::replays_and_saves(w, "identify read:a wait read:b read:a");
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
    knows(&mut w, "blessing", 10);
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
    knows(&mut w, "identify", 255);
    let studies = w.perception().studies();
    // Fireball, lightning, and frost, each to learn; not identify, known at the top value.
    let items: Vec<usize> = studies.iter().map(|s| s.item).collect();
    assert_eq!(items, vec![0, 1, 2]);
    assert!(studies.iter().all(|s| !s.deepens));
    assert_eq!(studies[2].chance, crate::msg::words::CHANCE_STRUGGLE);
    // Known below it, identify's grimoire is listed to deepen it.
    knows(&mut w, "identify", 30);
    let studies = w.perception().studies();
    assert_eq!(studies[3].item, 3);
    assert!(studies[3].deepens);
}

/// A reader trained in nothing, the grimoires and scrolls identified.
fn untrained() -> World {
    let mut w = identified(world());
    w.edit_player().skills = crate::skills::Skills::default();
    w
}

#[test]
fn untrained_in_decipher_script_a_study_is_refused_with_no_time() {
    let mut w = untrained();
    let (time, spells) = (w.state.time, w.state.player().spells.clone());
    assert!(!act(&mut w, "read:c").took_turn);
    assert_eq!(last(&w), english_of(w.content(), &UNTRAINED.into()));
    assert_eq!((w.state.time, &w.state.player().spells), (time, &spells));
    assert_eq!(carried(&w, "grimoire_of_frost"), 2, "the grimoire kept");
}

#[test]
fn untrained_in_decipher_script_no_study_is_offered() {
    let w = untrained();
    assert!(w.perception().studies().is_empty());
    assert_eq!(w.player_study_odds(spell_id("spark")), None);
}

#[test]
fn untrained_in_decipher_script_a_scroll_still_reads_by_the_check() {
    // To cast it, by the check (`decipher_tests.rs`): a natural 24 makes it.
    let mut w = untrained();
    crate::test_support::rig(&mut w, "decipher/player", |rng| {
        crate::combat::roll_natural(rng) == crate::combat::HIGHEST
    });
    assert!(act(&mut w, "read:f:3,1").took_turn);
    assert_eq!(carried(&w, "scroll_of_frost"), 1);
}

#[test]
fn a_bonus_alone_opens_nothing_and_counts_for_the_trained() {
    let mut w = untrained();
    let ring = affixed(&w.content, "iron_ring", &[("of_the_scholar", 50)]);
    let player = w.player_id();
    wear(&mut w, player, ring);
    assert!(!act(&mut w, "read:c").took_turn);
    assert_eq!(last(&w), english_of(w.content(), &UNTRAINED.into()));
    // Once trained, the ring counts as so much more of the skill.
    let study = |w: &World| w.state.player().skill_effect(&w.content, Effect::Study);
    set_decipher(&mut w, 0);
    let ringed = study(&w);
    run(&mut w, "remove:left_ring");
    set_decipher(&mut w, 50);
    assert_eq!(ringed, study(&w));
}

/// A level-1 `class` with its kit (spells from the class's table).
pub(super) fn kitted(class: &str) -> World {
    let content = builtin();
    crate::test_support::showcase_caster(content, class)
}

/// The classes whose kit carries a cantrip's scroll may study, another's may not.
#[test]
fn a_priest_and_a_wizard_may_study_from_the_start_and_a_warrior_may_not() {
    for (class, may) in [("priest", true), ("wizard", true), ("warrior", false)] {
        let w = kitted(class);
        assert_eq!(w.state.player().can_study(&w.content), may, "{class}");
    }
}

#[test]
fn a_class_spell_is_known_whatever_the_decipher_script() {
    let mut w = kitted("wizard");
    w.edit_player().skills = crate::skills::Skills::default();
    let me = w.state.player();
    assert!(me.knows_spell(&w.content, spell_id("magic_missile")));
}

#[test]
fn learning_a_spell_pays_its_experience_once() {
    let mut w = world();
    let frost = spell_id("frost");
    let pays = w
        .content
        .experience()
        .spell_xp(w.content.spell(frost).difficulty);
    assert!(pays > 0);
    for _ in 0..2 {
        w.learn_spell(frost);
        assert_eq!(w.state.experience, pays);
    }
    assert_eq!(learned_frost().0.state.experience, pays, "by a study too");
}

#[test]
fn knowing_other_spells_does_not_raise_the_difficulty_of_frost() {
    let mut w = world();
    let content = w.content.clone();
    let frost = |w: &World| study_odds(w.state.player(), &content, spell_id("frost"));
    let before = frost(&w).expect("odds");
    let others: Vec<SpellId> = (content.spells_by_difficulty().into_iter())
        .filter(|&s| s != spell_id("frost"))
        .collect();
    w.player_mut().spells.extend(
        others
            .into_iter()
            .map(|s| (s, crate::skills::Trained::at(10))),
    );
    assert_eq!(frost(&w), Some(before));
}
