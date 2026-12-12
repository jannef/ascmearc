//! The one Pray (`world/faith/pray.rs`; the design `docs/design/prayer-streamlined.md`): each
//! use at its standing, the priority order, the answers a band gives, the refusals, the price in
//! piety and the standing that gates it, the strain and its pace, the face by faith, the faiths
//! that answer nothing, and saves and replays. The bands' names, the curse and identify uses:
//! `favour_tests.rs`. The wrath a prayer that asks too much brings: `wrath_tests.rs`.

use super::pray::Strain;
use crate::ability::Ability;
use crate::action::parse_actions;
use crate::alignment::Score;
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::test_support::draws;
use crate::test_support::{CONTENT as BUILTIN, english_of, last, run, said};
use crate::time::Duration;
use crate::world::magic::caster_tests::{reach, world_with};
use crate::world::*;

/// A human priest of `level` (every score 14), Neutral, at full hit points and mana, Not
/// hungry, with no strain, and devout (a piety of 5000, Chosen: every prayer of a test is
/// answered, and answers everything; a test that wants less sets the piety). Without Ordained:
/// the price is everyone's (Ordained's own test takes it back).
pub(super) fn priest(level: u8) -> World {
    let mut w = world_with(BUILTIN.clone(), "priest");
    if level > 1 {
        reach(&mut w, level);
    }
    w.player_mut().rare_mut().talents.forget("ordained");
    let content = w.content().clone();
    let me = w.player_mut();
    me.rare_mut().alignment = Some(Score::new(0));
    me.hp = me.max_hp(&content);
    me.mana = me.max_mana(&content);
    devout(&mut w, 5000);
    w
}

fn has(w: &World, id: &str) -> bool {
    let status = w.content().status_id(id).expect("a status");
    w.state.player().effects.has(status)
}

fn strain(w: &World) -> Option<Strain> {
    w.state.progress.prayer
}

/// The player hurt to half their hit points.
pub(super) fn hurt(w: &mut World) {
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max / 2;
}

pub(super) fn full_hp(w: &World) -> bool {
    let me = w.state.player();
    me.hp == me.max_hp(w.content())
}

fn hungry(w: &mut World) {
    let hungry = w.content().hunger().expect("hunger").states.hungry;
    if let Some(s) = w
        .player_mut()
        .rare_held_mut()
        .and_then(|r| r.satiation.as_mut())
    {
        s.nutrition = hungry;
    }
}

fn hunger(w: &World) -> crate::hunger::Hunger {
    w.state.player().hunger(w.content()).expect("hungers")
}

/// The strain cleared, as if a long while had passed: the next prayer asks nothing too much.
fn rested(w: &mut World) {
    w.state.progress.prayer = None;
}

/// The player's piety with their own faith set to `value`.
pub(super) fn devout(w: &mut World, value: i32) {
    let faith = w.state.player().rare().faith.expect("a faith");
    (w.state.progress.piety).insert(faith, crate::piety::Piety::new(value));
}

/// The player's piety with their own faith now.
pub(super) fn piety(w: &World) -> i32 {
    w.piety_score(w.state.player().rare().faith.expect("a faith"))
}

#[test]
fn the_priests_prayer_closes_wounds_for_a_casts_time() {
    let mut w = priest(1);
    let ability = Ability::Pray;
    assert!(ability.had_by(w.state.player(), w.content()));
    hurt(&mut w);
    run(&mut w, "afflict:bleeding*2");
    let (turn, time, rng) = (w.state.turn, w.state.time, draws(&w));
    run(&mut w, "pray");
    assert!(full_hp(&w));
    assert!(!has(&w, "bleeding"));
    let lines = said(&w);
    assert!(
        lines.contains(&"You kneel and pray.".to_string()),
        "{lines:?}"
    );
    assert_eq!(last(&w), "Your wounds close.");
    assert!(
        !lines.contains(&"The bleeding stops.".to_string()),
        "the prayer's line covers it"
    );
    assert_eq!(w.state.turn, turn + 1, "one action");
    assert!(w.state.time > time, "it takes time");
    assert_eq!(draws(&w), rng, "a prayer draws nothing");
    assert_eq!(strain(&w).map(|s| s.value), Some(100));
    // Paid for: the price is 5 % of 5000, 250.
    assert_eq!(piety(&w), 4750);
}

#[test]
fn a_prayer_is_answered_at_0_and_not_at_minus_1() {
    for (from, answered) in [(0, true), (-1, false)] {
        let mut w = priest(1);
        devout(&mut w, from);
        hurt(&mut w);
        let rng = draws(&w);
        run(&mut w, "pray");
        assert_eq!(full_hp(&w), answered, "{from}");
        assert_eq!(draws(&w), rng, "{from}: no draw either way");
        match answered {
            true => assert_eq!((piety(&w), strain(&w).map(|s| s.value)), (-50, Some(100))),
            // Unheard: a cast's time, nothing taken, no strain.
            false => assert_eq!((piety(&w), strain(&w)), (-1, None)),
        }
    }
}

#[test]
fn the_price_is_50_at_0_and_at_1000_and_the_last_prayer_empties_the_purse() {
    for from in [0, 1000] {
        let mut w = priest(1);
        devout(&mut w, from);
        hurt(&mut w);
        run(&mut w, "pray");
        assert_eq!(piety(&w), from - 50, "{from}");
    }
    // A priest at the start of 20: one prayer answered, below 0, and the next unheard.
    let mut w = priest(1);
    devout(&mut w, 20);
    hurt(&mut w);
    run(&mut w, "pray");
    assert!(full_hp(&w));
    assert_eq!(piety(&w), -30);
    hurt(&mut w);
    rested(&mut w);
    run(&mut w, "pray");
    assert!(!full_hp(&w));
    assert_eq!(last(&w), "You pray, but the Light does not know you.");
    assert_eq!(piety(&w), -30, "an unheard prayer takes nothing");
}

#[test]
fn nothing_to_pray_for_is_refused_free() {
    let mut w = priest(1);
    let (turn, time) = (w.state.turn, w.state.time);
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!((w.state.turn, w.state.time), (turn, time));
    assert_eq!(strain(&w), None);
    // Hungry and only Heard: the hunger use is Favoured's.
    devout(&mut w, 249);
    hungry(&mut w);
    run(&mut w, "pray");
    assert!(last(&w).starts_with("You have nothing to pray for."));
    assert_eq!(strain(&w), None);
}

#[test]
fn each_use_comes_at_its_standing() {
    // Favoured: hungry, fed to Satiated.
    let mut w = priest(1);
    devout(&mut w, 500);
    hungry(&mut w);
    run(&mut w, "pray");
    assert_eq!(hunger(&w), crate::hunger::Hunger::Satiated);
    assert_eq!(last(&w), "You feel fed.");
    // Release at Blessed, not at Favoured.
    let mut w = priest(1);
    devout(&mut w, 749);
    run(&mut w, "afflict:webbed pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    let mut w = priest(1);
    devout(&mut w, 1000);
    run(&mut w, "afflict:webbed afflict:ill_wished pray");
    assert!(!has(&w, "webbed") && !has(&w, "ill_wished"));
    assert_eq!(last(&w), "You are released.");
    // Restoration at Exalted: stat damage and drained points.
    let mut w = priest(1);
    devout(&mut w, 2000);
    let content = w.content().clone();
    let me = w.player_mut();
    me.rare_mut()
        .damage
        .take(crate::stats::Stat::Strength, 2, 14);
    me.rare_mut().drained[crate::stats::Stat::Toughness] = 1;
    run(&mut w, "pray");
    let me = w.state.player();
    assert!(!me.rare().damage.is_damaged());
    assert!(crate::world::turn::actor::undrained(&me.rare().drained));
    assert_eq!(last(&w), "You feel whole again.");
    // Mana at Exalted, not at Blessed.
    let mut w = priest(1);
    devout(&mut w, 1749);
    w.player_mut().mana = 3;
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    devout(&mut w, 2000);
    run(&mut w, "pray");
    let me = w.state.player();
    assert_eq!(me.mana, me.max_mana(&content));
    assert_eq!(last(&w), "Your mind is filled.");
}

#[test]
fn the_most_pressing_comes_first_one_answer_a_prayer() {
    // Blessed: one answer a prayer (the three prayers keep the priest Blessed).
    let mut w = priest(1);
    devout(&mut w, 1500);
    hurt(&mut w);
    run(&mut w, "infect:the_shakes afflict:poisoned*3");
    // Brought to show at once.
    let shakes = w.content().disease_id("the_shakes").expect("a disease");
    w.player_mut()
        .rare_mut()
        .diseases
        .get_mut(shakes)
        .expect("caught")
        .shown = true;
    run(&mut w, "pray");
    assert!(w.state.player().rare().diseases.is_empty());
    assert!(has(&w, "poisoned") && !full_hp(&w));
    assert_eq!(last(&w), "The sickness leaves you.");
    rested(&mut w);
    run(&mut w, "pray");
    assert!(!has(&w, "poisoned") && !full_hp(&w));
    assert_eq!(last(&w), "The poison leaves you.");
    rested(&mut w);
    run(&mut w, "pray");
    assert!(full_hp(&w));
}

#[test]
fn a_brewing_disease_alone_is_nothing_and_goes_with_a_shown_one() {
    let mut w = priest(1);
    devout(&mut w, 1500);
    run(&mut w, "infect:the_shakes");
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!(strain(&w), None);
    // A second, shown: both go, and neither is named.
    run(&mut w, "infect:filth_fever");
    let fever = w.content().disease_id("filth_fever").expect("a disease");
    w.player_mut()
        .rare_mut()
        .diseases
        .get_mut(fever)
        .expect("caught")
        .shown = true;
    run(&mut w, "pray");
    assert!(w.state.player().rare().diseases.is_empty());
    assert_eq!(last(&w), "The sickness leaves you.");
}

#[test]
fn exalted_answers_two_and_chosen_all_and_every_pool() {
    let mut w = priest(1);
    devout(&mut w, 2000);
    hurt(&mut w);
    run(&mut w, "afflict:poisoned afflict:ill_wished");
    w.player_mut().mana = 1;
    run(&mut w, "pray");
    assert!(!has(&w, "poisoned") && full_hp(&w), "poison, then wounds");
    assert!(has(&w, "ill_wished"), "not a third");
    assert!(w.state.player().mana < 5, "nor a fourth");
    let mut w = priest(1);
    devout(&mut w, 3500);
    hurt(&mut w);
    hungry(&mut w);
    run(&mut w, "afflict:poisoned afflict:webbed");
    w.player_mut().mana = 1;
    let stamina = w.content().resource_id("stamina").expect("stamina");
    let max = w.resource_max(w.state.player, stamina);
    if w.state.player().rare().resources.has(stamina) {
        w.player_mut().rare_mut().resources.set(stamina, 0);
    }
    run(&mut w, "pray");
    let me = w.state.player();
    assert!(!has(&w, "poisoned") && !has(&w, "webbed") && full_hp(&w));
    assert_eq!(me.mana, me.max_mana(w.content()));
    assert_eq!(hunger(&w), crate::hunger::Hunger::Satiated);
    if let Some(pool) = me.rare().resources.get(stamina) {
        assert_eq!(pool.value, max, "every pool filled");
    }
    let names: Vec<String> = dump::layer_rows(&w, Layer::Abilities);
    assert!(
        names.iter().any(|r| r.starts_with("Miracle (faith)")),
        "{names:?}"
    );
}

#[test]
fn the_strain_passes_by_the_clock_however_it_is_cut() {
    let rules = BUILTIN.prayer().expect("rules");
    let at = crate::time::GameTime::from_seconds(1000);
    let s = Strain {
        value: 180,
        at,
        pace: None,
    };
    // A point every 5 minutes.
    assert_eq!(s.now(rules, at + Duration::seconds(30 * 60 + 299)), 174);
    assert_eq!(s.now(rules, at + Duration::seconds(180 * 5 * 60)), 0);
    // Swīge's pace, twice as fast.
    let swift = Strain {
        pace: Some(200),
        ..s
    };
    assert_eq!(swift.now(rules, at + Duration::seconds(30 * 60)), 168);
    // A prayer half an hour after another finds 94, in one wait or in many.
    let pray_after = |cuts: &str| {
        let mut w = priest(1);
        hurt(&mut w);
        run(&mut w, "pray");
        run(&mut w, cuts);
        let time = w.state.time;
        strain(&w).expect("strained").now(rules, time)
    };
    assert_eq!(
        pray_after("rest:30m"),
        pray_after("rest:10m rest:10m rest:10m")
    );
    assert_eq!(pray_after("rest:30m"), 94);
}

#[test]
fn three_quick_prayers_are_answered_without_a_draw_and_then_the_god_is_tired() {
    let mut w = priest(1);
    devout(&mut w, 1000);
    // Nobody about to hear the prayers (a hearing check draws).
    crate::test_support::alone(&mut w);
    let rng = draws(&w);
    for n in 1..=3 {
        hurt(&mut w);
        run(&mut w, "pray");
        assert!(full_hp(&w), "prayer {n} answered");
        assert_eq!(piety(&w), 1000 - 50 * n);
    }
    assert_eq!(
        draws(&w),
        rng,
        "asking no more than the god bears draws nothing"
    );
    assert_eq!(w.state.progress.wrath, 0);
    // The god is tired now: the strain above 200, said in words on Pray.
    let state = w.prayer_state().expect("held");
    assert!(state.strain > 200 && state.tired, "{}", state.strain);
    let tired = w
        .perception()
        .pray_tired()
        .map(|m| english_of(w.content(), &m));
    assert_eq!(
        tired.as_deref(),
        Some("Your god has heard much from you of late.")
    );
    let progress = dump::layer_rows(&w, Layer::Progress);
    assert!(
        (progress.iter()).any(|r| r.starts_with("prayer strain ") && r.contains("(tired)")),
        "{progress:?}"
    );
    // Rested, it is not.
    rested(&mut w);
    assert!(w.perception().pray_tired().is_none());
}

/// The player's Pray row in the `abilities` dump.
pub(super) fn pray_row(w: &World) -> String {
    (dump::layer_rows(w, Layer::Abilities).into_iter())
        .find(|r| r.contains(" (faith): "))
        .unwrap_or_default()
}

/// The player's god `id` has cooled toward them: unheard (`world/faith/piety.rs`).
fn lapse(w: &mut World, id: &str) {
    let faith = w.content().faiths().id(id).expect("a faith");
    (w.state.progress.piety).insert(faith, crate::piety::Piety::new(-12));
}

/// The player turned to faith `id`.
fn profess(w: &mut World, id: &str) {
    let faith = w.content().faiths().id(id);
    assert!(faith.is_some(), "{id}");
    w.player_mut().rare_mut().faith = faith;
}

#[test]
fn the_faith_picks_the_face_and_its_titles() {
    // A Callous sister of the Mynster is still the Light's, and heard (Favoured: the Orison).
    let mut w = priest(1);
    devout(&mut w, 500);
    assert!(
        pray_row(&w).starts_with("Orison (faith)"),
        "{}",
        pray_row(&w)
    );
    w.player_mut().rare_mut().alignment = Some(Score::new(-150));
    assert!(
        pray_row(&w).starts_with("Orison (faith)"),
        "{}",
        pray_row(&w)
    );
    hurt(&mut w);
    run(&mut w, "pray");
    assert_eq!(last(&w), "Your wounds close.");
    // A Kind priest of the Dark is the dark's, in the face's words (the Dark says none of its
    // own).
    let mut w = priest(1);
    profess(&mut w, "dark");
    devout(&mut w, 500);
    w.player_mut().rare_mut().alignment = Some(Score::new(300));
    assert!(
        pray_row(&w).starts_with("Whisper (faith)"),
        "{}",
        pray_row(&w)
    );
    hurt(&mut w);
    run(&mut w, "pray");
    let lines = said(&w);
    assert!(
        lines.contains(&"You whisper to the dark.".to_string()),
        "{lines:?}"
    );
    assert_eq!(last(&w), "Your wounds close, cold to the touch.");
    let mut w = priest(1);
    profess(&mut w, "dark");
    devout(&mut w, 750);
    assert!(
        pray_row(&w).starts_with("Invocation (faith)"),
        "{}",
        pray_row(&w)
    );
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to ask of the dark.");
    // A faith's own words: the Howl's.
    let mut w = priest(1);
    profess(&mut w, "howl");
    devout(&mut w, 1000);
    hurt(&mut w);
    run(&mut w, "pray");
    let lines = said(&w);
    assert!(
        lines.contains(&"You howl, and something howls back.".to_string()),
        "{lines:?}"
    );
}

#[test]
fn a_god_that_does_not_hear_the_player_is_silent() {
    // A sister of the Mynster the Light has cooled toward (piety): a cast's time, the faith's
    // words, no strain, no draw.
    let mut w = priest(1);
    lapse(&mut w, "mynster");
    hurt(&mut w);
    let (turn, rng) = (w.state.turn, draws(&w));
    run(&mut w, "pray");
    assert_eq!(last(&w), "You pray, but the Light does not know you.");
    assert_eq!(w.state.turn, turn + 1, "a cast's time");
    assert_eq!(draws(&w), rng);
    assert_eq!(strain(&w), None);
    assert!(!full_hp(&w));
    let state = w.prayer_state().expect("held");
    assert_eq!(state.standing, crate::content::Standing::Unheard);
    // Nothing to pray for is still refused free, heard or not.
    w.player_mut().hp = w.state.player().max_hp(w.content());
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!(w.state.turn, turn);
    // A lapsed cultist of the Dark, in the dark face's words.
    let mut w = priest(1);
    profess(&mut w, "dark");
    lapse(&mut w, "dark");
    hurt(&mut w);
    run(&mut w, "pray");
    assert_eq!(last(&w), "The dark does not know you.");
    assert_eq!(strain(&w), None);
}

#[test]
fn everyone_prays_alike_by_their_standing() {
    let mut w = world_with(BUILTIN.clone(), "warrior");
    devout(&mut w, 0);
    let content = w.content().clone();
    w.player_mut().rare_mut().alignment = Some(Score::new(0));
    w.player_mut().hp = w.state.player().max_hp(&content);
    assert!(Ability::Pray.had_by(w.state.player(), &content));
    assert!(pray_row(&w).starts_with("Bede (faith)"), "{}", pray_row(&w));
    // Poisoned and unhurt: poison is Favoured's, so nothing is spent.
    run(&mut w, "afflict:poisoned");
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!(w.state.turn, turn);
    // Hurt: the wounds close, at the same strain and price as a priest's (and the price takes
    // the warrior below 0: Unheard, said as a note).
    hurt(&mut w);
    run(&mut w, "pray");
    assert!(full_hp(&w));
    assert!(said(&w).contains(&"Your wounds close.".to_string()));
    assert_eq!(strain(&w).map(|s| s.value), Some(100));
    assert_eq!(piety(&w), -50);
    assert!(has(&w, "poisoned"));
    // Exalted, the warrior holds what a priest holds there.
    devout(&mut w, 2000);
    let mut priest = priest(1);
    devout(&mut priest, 2000);
    assert!(
        pray_row(&w).starts_with("Litany (faith)"),
        "{}",
        pray_row(&w)
    );
    let uses = |w: &World| w.prayer_state().map(|s| (s.uses, s.answers));
    assert_eq!(uses(&w), uses(&priest));
}

#[test]
fn a_faith_that_answers_nothing_greys_pray_and_spends_nothing() {
    for (faith, why) in [
        ("frogs", "the Frogs do not answer"),
        ("big_ones", "nothing big is listening"),
    ] {
        let mut w = world_with(BUILTIN.clone(), "warrior");
        profess(&mut w, faith);
        hurt(&mut w);
        assert!(
            pray_row(&w).starts_with(&format!("Pray (faith): {why}")),
            "{}",
            pray_row(&w)
        );
        let turn = w.state.turn;
        run(&mut w, "pray");
        assert_eq!(last(&w), format!("You cannot: {why}."));
        assert_eq!((w.state.turn, strain(&w)), (turn, None));
        assert!(w.prayer_state().is_none());
    }
    // Faithless: greyed too.
    let mut w = world_with(BUILTIN.clone(), "warrior");
    w.player_mut().rare_mut().faith = None;
    hurt(&mut w);
    assert!(
        pray_row(&w).starts_with("Pray (faith): you have no god yet"),
        "{}",
        pray_row(&w)
    );
    run(&mut w, "pray");
    assert_eq!(last(&w), "You cannot: you have no god yet.");
}

#[test]
fn a_swallowed_priest_cannot_pray() {
    // A status that blocks casting; Silenced no longer does (the spell components design §4).
    let mut w = priest(1);
    hurt(&mut w);
    run(&mut w, "afflict:swallowed");
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(w.state.turn, turn, "refused");
    assert!(!full_hp(&w));
    assert_eq!(strain(&w), None);
}

/// A human priest in the showcase who professed the Mynster and prayed three times, bleeding
/// before the first two (the first answered, the rest unheard), with the replay of it.
fn prayed() -> (World, Replay) {
    let spec: crate::character::CharacterSpec = "human,female,priest".parse().expect("a character");
    let mut w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut replay = Replay::new(&w);
    let actions = "profess:mynster afflict:bleeding*3 wait*20 pray afflict:bleeding*3 wait*20 pray \
                   pray";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(strain(&w).is_some(), "prayed");
    (w, replay)
}

#[test]
fn prayers_replay_the_same() {
    let (w, replay) = prayed();
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(BUILTIN.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn prayers_survive_a_save() {
    let (w, _) = prayed();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
}

#[test]
fn the_progress_dump_shows_the_prayer_strain() {
    let (w, _) = prayed();
    let progress = dump::layer_rows(&w, Layer::Progress);
    assert!(
        progress.iter().any(|r| r.starts_with("prayer strain ")),
        "{progress:?}"
    );
}

#[test]
fn ordained_takes_its_percent_off_the_price() {
    let mut w = priest(1);
    w.player_mut().rare_mut().talents.take("ordained", None);
    let percent =
        (w.state.player().talent_mods(w.content()).faith.prayer_price).expect("Ordained held");
    let mut plain = w.clone();
    plain.player_mut().rare_mut().talents.forget("ordained");
    let price = |w: &mut World| {
        hurt(w);
        let before = piety(w);
        run(w, "pray");
        assert!(full_hp(w), "answered");
        before - piety(w)
    };
    let (ordained, plain) = (price(&mut w), price(&mut plain));
    assert_ne!(
        plain * i32::from(percent) % 100,
        0,
        "a price whose share rounds"
    );
    assert_eq!(ordained, (plain * i32::from(percent) + 99) / 100);
}
