//! The one Pray (`world/faith/pray.rs`): each
//! use at its standing, the priority order, the answers a band gives, the refusals, the price in
//! piety and the standing that gates it, the strain and its pace, the face by faith, the faiths
//! that answer nothing, and saves and replays. The bands' names, the curse and identify uses:
//! `favour_tests.rs`. The wrath a prayer that asks too much brings: `wrath_tests.rs`.

use super::pray::Strain;
use super::test_chapel::{devout, healed, hurt, piety};
use crate::ability::Ability;
use crate::alignment::Score;
use crate::content::Standing;
use crate::dump::{self, Layer};
use crate::test_support::{
    CONTENT as BUILTIN, alone, draws, english_of, last, level_to_spent, profess, replays_and_saves,
    run, said, scene, showcase_caster,
};
use crate::time::Duration;
use crate::world::*;

/// A human priest of `level` (every score 14), Neutral, at full hit points and mana, Not
/// hungry, with no strain, and devout (a piety of 5000, Chosen: every prayer of a test is
/// answered, and answers everything; a test that wants less sets the piety). Without Ordained:
/// the price is everyone's (Ordained's own test takes it back).
pub(super) fn priest(level: u8) -> World {
    let mut w = showcase_caster(BUILTIN.clone(), "priest");
    if level > 1 {
        level_to_spent(&mut w, level);
    }
    w.player_forgets("ordained");
    let me = w.player_mut();
    me.rare_mut().alignment = Some(Score::new(0));
    me.hp = me.max_hp();
    me.mana = me.max_mana();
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

fn hungry(w: &mut World) {
    let hungry = w.content().hunger().states.hungry;
    if let Some(s) = w.edit_player().satiation() {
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

/// A god spares one whom healing wounds (Inside out) its healing: the bleeding stops, no more.
#[test]
fn a_prayer_for_wounds_only_stops_the_bleeding_of_one_inside_out() {
    let mut w = priest(1);
    run(&mut w, "gift:inside_out");
    w.player_mut().hp = 1;
    run(&mut w, "afflict:bleeding pray");
    assert!(!has(&w, "bleeding"));
    assert_eq!((w.state.player().hp, w.death().is_none()), (1, true));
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
    assert!(healed(&w));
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
    assert_eq!(w.strain_now(), BUILTIN.prayer().strain);
    assert_eq!(piety(&w), 5000 - BUILTIN.prayer().price.at(5000));
}

#[test]
fn an_answered_prayer_takes_its_price_whole_below_0_too() {
    // What a prayer at -1 meets: `a_god_that_does_not_hear_the_player_is_silent`.
    for from in [0, 20, 1000] {
        let mut w = priest(1);
        devout(&mut w, from);
        hurt(&mut w);
        let before = draws(&w);
        run(&mut w, "pray");
        assert!(healed(&w), "{from}");
        assert_eq!(draws(&w), before, "{from}: nothing drawn");
        let price = BUILTIN.prayer().price.at(from);
        assert!(price > 20);
        assert_eq!(piety(&w), from - price, "{from}");
        // Paid below 0, the next goes unheard, and costs nothing.
        if from < price {
            hurt(&mut w);
            rested(&mut w);
            run(&mut w, "pray");
            assert!(!healed(&w), "{from}");
            assert_eq!(piety(&w), from - price, "{from}: unheard");
        }
    }
}

#[test]
fn nothing_to_pray_for_is_refused_free() {
    let mut w = priest(1);
    let (turn, time) = (w.state.turn, w.state.time);
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!((w.state.turn, w.state.time), (turn, time));
    assert_eq!((piety(&w), strain(&w)), (5000, None), "nothing taken");
    // Hungry and only Heard: the hunger use is Favoured's.
    devout(&mut w, 0);
    hungry(&mut w);
    run(&mut w, "pray");
    assert!(last(&w).starts_with("You have nothing to pray for."));
    assert_eq!(strain(&w), None);
}

#[test]
fn each_use_comes_at_its_standing() {
    use crate::hunger::Hunger;
    use crate::stats::Stat::{Strength, Toughness};
    /// What ails the player, whether it is mended, and the line of it.
    type Row = (Standing, fn(&mut World), fn(&World) -> bool, &'static str);
    let uses: [Row; 4] = [
        (
            Standing::Favoured,
            hungry,
            |w| hunger(w) == Hunger::Satiated,
            "You feel fed.",
        ),
        (
            Standing::Blessed,
            |w| {
                run(w, "afflict:webbed afflict:ill_wished");
            },
            |w| !has(w, "webbed") && !has(w, "ill_wished"),
            "You are released.",
        ),
        (
            Standing::Exalted,
            |w| {
                let content = w.content().clone();
                let me = w.player_mut();
                (me.edit(&content).rare().damage).take(Strength, 2, 14);
                me.rare_mut().drained[Toughness] = 1;
            },
            |w| {
                let lost = w.state.player().rare();
                !lost.damage.is_damaged() && crate::world::turn::actor::undrained(&lost.drained)
            },
            "You feel whole again.",
        ),
        (
            Standing::Exalted,
            |w| w.player_mut().mana = 3,
            |w| w.state.player().mana == w.state.player().max_mana(),
            "Your mind is filled.",
        ),
    ];
    for (standing, ail, mended, line) in uses {
        let least = BUILTIN.piety().band(standing).from;
        let prayed = |piety: i32| {
            let mut w = priest(1);
            devout(&mut w, piety);
            ail(&mut w);
            assert!(!mended(&w), "{line}");
            run(&mut w, "pray");
            (mended(&w), said(&w))
        };
        // Paid for, the prayer may leave the standing: that line comes last.
        let (whole, lines) = prayed(least);
        assert!(
            whole && lines.iter().any(|l| l == line),
            "{standing:?}: {lines:?}"
        );
        let (whole, lines) = prayed(least - 1);
        assert!(!whole, "{standing:?}: {line}");
        assert_eq!(
            lines.last().map(String::as_str),
            Some("You have nothing to pray for.")
        );
    }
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
    assert!(has(&w, "poisoned") && !healed(&w));
    assert_eq!(last(&w), "The sickness leaves you.");
    rested(&mut w);
    run(&mut w, "pray");
    assert!(!has(&w, "poisoned") && !healed(&w));
    assert_eq!(last(&w), "The poison leaves you.");
    rested(&mut w);
    run(&mut w, "pray");
    assert!(healed(&w));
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
    assert!(!has(&w, "poisoned") && healed(&w), "poison, then wounds");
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
    assert!(!has(&w, "poisoned") && !has(&w, "webbed") && healed(&w));
    assert_eq!(me.mana, me.max_mana());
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
    let rules = BUILTIN.prayer();
    let at = crate::time::GameTime::from_seconds(1000);
    let s = Strain {
        value: 180,
        at,
        pace: None,
    };
    let points = |n: u64| Duration::seconds(rules.decay.as_seconds() * n);
    assert_eq!(s.now(rules, at + points(6)), 174);
    assert_eq!(
        s.now(
            rules,
            at + Duration::seconds(rules.decay.as_seconds() * 7 - 1)
        ),
        174
    );
    assert_eq!(s.now(rules, at + points(180)), 0);
    // Swīge's pace, twice as fast.
    let swift = Strain {
        pace: Some(200),
        ..s
    };
    assert_eq!(swift.now(rules, at + points(6)), 168);
    // A prayer half an hour after another finds less, the same in one wait or in many.
    let pray_after = |cuts: u64| {
        let mut w = priest(1);
        hurt(&mut w);
        run(&mut w, "pray");
        for _ in 0..cuts {
            w.rest_until(
                w.time() + Duration::seconds(30 * 60 / cuts),
                &mut Vec::new(),
            );
        }
        let time = w.state.time;
        strain(&w).expect("strained").now(rules, time)
    };
    assert_eq!(pray_after(1), pray_after(3));
    assert!(pray_after(1) < rules.strain);
}

#[test]
fn three_quick_prayers_are_answered_without_a_draw_and_then_the_god_is_tired() {
    let mut w = priest(1);
    devout(&mut w, 1000);
    // Nobody about to hear the prayers (a hearing check draws).
    alone(&mut w);
    let rng = draws(&w);
    for n in 1..=3 {
        hurt(&mut w);
        run(&mut w, "pray");
        assert!(healed(&w), "prayer {n} answered");
    }
    assert_eq!(
        draws(&w),
        rng,
        "asking no more than the god bears draws nothing"
    );
    assert_eq!(w.state.progress.wrath, 0);
    // The god is tired now: the strain above its patience, said in words on Pray.
    let state = w.prayer_state().expect("held");
    assert!(
        state.strain > BUILTIN.prayer().patience && state.tired,
        "{}",
        state.strain
    );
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

/// Every standing's title: `favour_tests.rs`.
#[test]
fn the_faith_picks_the_face_whatever_the_alignment() {
    // The Dark says none of its own words: the face's; the Howl's own.
    for (faith, alignment, title, opens, wounds) in [
        (
            "mynster",
            -150,
            "Orison",
            "You kneel and pray.",
            "Your wounds close.",
        ),
        (
            "dark",
            300,
            "Whisper",
            "You whisper to the dark.",
            "Your wounds close, cold to the touch.",
        ),
        (
            "howl",
            0,
            "Whisper",
            "You howl, and something howls back.",
            "Your wounds close, cold to the touch.",
        ),
    ] {
        let mut w = priest(1);
        profess(&mut w, faith);
        devout(&mut w, 500);
        w.player_mut().rare_mut().alignment = Some(Score::new(alignment));
        let row = pray_row(&w);
        assert!(row.starts_with(&format!("{title} (faith)")), "{row}");
        hurt(&mut w);
        run(&mut w, "pray");
        assert!(
            said(&w).iter().any(|l| l == opens),
            "{faith}: {:?}",
            said(&w)
        );
        assert_eq!(last(&w), wounds, "{faith}");
    }
    let mut w = priest(1);
    profess(&mut w, "dark");
    devout(&mut w, 750);
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to ask of the dark.");
}

#[test]
fn a_god_that_does_not_hear_the_player_is_silent() {
    // A sister of the Mynster the Light has cooled toward (piety): a cast's time, the faith's
    // words, no strain, no draw.
    let mut w = priest(1);
    devout(&mut w, -1);
    hurt(&mut w);
    let (turn, rng) = (w.state.turn, draws(&w));
    run(&mut w, "pray");
    assert_eq!(last(&w), "You pray, but the Light does not know you.");
    assert_eq!(w.state.turn, turn + 1, "a cast's time");
    assert_eq!(draws(&w), rng);
    assert_eq!(strain(&w), None);
    assert!(!healed(&w));
    let state = w.prayer_state().expect("held");
    assert_eq!(state.standing, crate::content::Standing::Unheard);
    // Nothing to pray for is still refused free, heard or not.
    w.player_mut().hp = w.state.player().max_hp();
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!(w.state.turn, turn);
    // A lapsed cultist of the Dark, in the dark face's words.
    let mut w = priest(1);
    profess(&mut w, "dark");
    devout(&mut w, -1);
    hurt(&mut w);
    run(&mut w, "pray");
    assert_eq!(last(&w), "The dark does not know you.");
    assert_eq!(strain(&w), None);
}

#[test]
fn everyone_prays_alike_by_their_standing() {
    let mut w = showcase_caster(BUILTIN.clone(), "warrior");
    devout(&mut w, 0);
    assert!(Ability::Pray.had_by(w.state.player(), w.content()));
    // Poison is Favoured's: Heard, it is nothing to pray for, and nothing is spent.
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    run(&mut w, "afflict:poisoned");
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(last(&w), "You have nothing to pray for.");
    assert_eq!(w.state.turn, turn);
    // Hurt, the wounds close and it stays.
    hurt(&mut w);
    run(&mut w, "pray");
    assert!(healed(&w));
    assert!(said(&w).contains(&"Your wounds close.".to_string()));
    assert!(has(&w, "poisoned"));
    // At the strain and the price of a priest's.
    let rules = BUILTIN.prayer();
    assert_eq!(
        (w.strain_now(), piety(&w)),
        (rules.strain, -rules.price.at(0))
    );
    // Exalted, the warrior holds what a priest holds there.
    devout(&mut w, 2000);
    let mut priest = priest(1);
    devout(&mut priest, 2000);
    let uses = |w: &World| w.prayer_state().map(|s| (s.uses, s.answers));
    assert_eq!(uses(&w), uses(&priest));
}

#[test]
fn a_faith_that_answers_nothing_greys_pray_and_spends_nothing() {
    for (faith, why) in [
        ("frogs", "the Frogs do not answer"),
        ("big_ones", "nothing big is listening"),
    ] {
        let mut w = showcase_caster(BUILTIN.clone(), "warrior");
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
    let mut w = showcase_caster(BUILTIN.clone(), "warrior");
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
    assert!(!healed(&w));
    assert_eq!(strain(&w), None);
}

/// A human priest's prayers, bleeding before the first two: the first answered, the rest
/// unheard.
const PRAYERS: &str = "profess:mynster afflict:bleeding*3 wait*20 pray afflict:bleeding*3 \
                       wait*20 pray pray";

fn hall() -> World {
    let hall = scene("#####\n#.@.#\n#####").character("human,priest").kit();
    hall.world()
}

#[test]
fn prayers_replay_and_save() {
    let (_, w) = replays_and_saves(hall(), PRAYERS);
    assert!(strain(&w).is_some(), "prayed");
}

#[test]
fn the_progress_dump_shows_the_prayer_strain() {
    let mut w = hall();
    run(&mut w, PRAYERS);
    let progress = dump::layer_rows(&w, Layer::Progress);
    assert!(
        progress.iter().any(|r| r.starts_with("prayer strain ")),
        "{progress:?}"
    );
}

#[test]
fn ordained_takes_its_percent_off_the_price() {
    let mut w = priest(1);
    w.player_takes("ordained", None);
    let percent =
        (w.state.player().talent_mods(w.content()).faith.prayer_price).expect("Ordained held");
    let mut plain = w.clone();
    plain.player_forgets("ordained");
    let price = |w: &mut World| {
        hurt(w);
        let before = piety(w);
        run(w, "pray");
        assert!(healed(w), "answered");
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
