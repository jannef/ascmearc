//! The merchant's investment with Factor Wulfrun (`world/classes/invest.rs`):
//! offered to a merchant only, the fees, the weekly return and its catching up over long time, the
//! quests' bonus, Wulfrun's death, a save, and a replay. The expected yearly return is a
//! balance probe (`xtask/src/balance/classes.rs`), not a test.

use super::invest::{self, Fund, WEEK};
use crate::test_support::{
    CONTENT, carried, last_text as last, replays_and_saves, run as act, scene, texts, times_said,
};
use crate::world::*;

/// A `character` in Factor Wulfrun's office, west of her, carrying `gold`.
fn office(character: &str, gold: u32) -> World {
    scene("#####\n#@F.#\n#####")
        .in_campaign("ascmearc")
        .legend(
            'F',
            "creature = \"mine_factor\", npc = \"wulfrun\", faction = \"ceaptun\"",
        )
        .start(&format!("carry = [\"gold_coin*{gold}\"]"))
        .character(character)
        .world()
}

/// What Wulfrun said last.
fn spoke(world: &World) -> String {
    (texts(world).into_iter().rev())
        .find(|m| m.starts_with("Factor Wulfrun says: "))
        .unwrap_or_default()
}

fn partner(world: &World) -> Option<&Actor> {
    let content = world.content();
    (world.state.actors.values()).find(|a| {
        content
            .dialogue_of(a.creature, a.rare().npc.as_deref())
            .is_some_and(|d| content.dialogue(d).partner.is_some())
    })
}

fn gold(world: &World) -> u32 {
    carried(world, "gold_coin")
}

/// A merchant beside Wulfrun with 2000 gold.
fn at_the_desk() -> World {
    office("human,merchant", 2000)
}

fn topic_ids(world: &World) -> Vec<String> {
    let id = partner(world).expect("a partner").id;
    (world.topics(id).into_iter())
        .map(|t| t.id)
        .filter(|t| t.starts_with("invest_") || t.starts_with("withdraw_"))
        .collect()
}

/// Sets the quest records: each quest done once.
fn done(world: &mut World, quests: &[&str]) {
    let records: Vec<String> = (quests.iter())
        .map(|q| format!(r#""{q}": {{"stage": "done", "completed": 1}}"#))
        .collect();
    let json = format!(r#"{{"records": {{{}}}}}"#, records.join(", "));
    world.state.quests = crate::test_support::quests(&json);
    world.state.quests.rebuild(&world.content);
}

#[test]
fn a_non_merchant_is_not_offered_the_invest_step_by_wulfrun() {
    let w = office("human,warrior", 100);
    assert_eq!(topic_ids(&w), Vec::<String>::new());
}

#[test]
fn a_non_merchant_asking_to_invest_puts_nothing_in() {
    let mut w = office("human,warrior", 100);
    act(&mut w, "ask:E:invest_100");
    assert!(w.state.fund.is_empty());
}

#[test]
fn a_merchant_is_offered_the_invest_step_by_wulfrun() {
    let w = office("human,merchant", 100);
    assert!(topic_ids(&w).contains(&"invest_100".to_string()));
}

#[test]
fn a_chat_without_a_stake_offers_to_put_gold_in_and_nothing_to_take_out() {
    let mut w = at_the_desk();
    act(&mut w, "chat:E");
    let line = spoke(&w);
    assert!(
        line.starts_with("Factor Wulfrun says: \"") && line.contains("Idle gold"),
        "{line}"
    );
    assert_eq!(topic_ids(&w), ["invest_100", "invest_1000", "invest_all"]);
}

/// 2 % kept: 980 working.
#[test]
fn gold_put_in_works_less_its_fee_and_a_chat_tells_its_worth() {
    let mut w = at_the_desk();
    act(&mut w, "ask:E:invest_1000");
    assert_eq!(gold(&w), 1000);
    assert_eq!(w.state.fund.cents, 98_000);
    assert_eq!(times_said(&w, "You hand over 1000 gold."), 1);
    assert!(
        spoke(&w).contains("1000 gold, less 20 for the paperwork"),
        "{}",
        spoke(&w)
    );
    act(&mut w, "chat:E");
    assert!(
        spoke(&w).contains("Your stake stands at 980 gold"),
        "{}",
        spoke(&w)
    );
    let ids = [
        "invest_100",
        "invest_1000",
        "invest_all",
        "withdraw_100",
        "withdraw_all",
    ];
    assert_eq!(topic_ids(&w), ids);
}

/// 2 % of 980 is 19.6, rounded up to 20.
#[test]
fn gold_taken_out_comes_less_its_fee() {
    let mut w = at_the_desk();
    act(&mut w, "ask:E:invest_1000 ask:E:withdraw_all");
    assert_eq!((gold(&w), w.state.fund.cents), (1960, 0));
    assert!(spoke(&w).contains("980 gold out, less 20"), "{}", spoke(&w));
    assert_eq!(times_said(&w, "You receive 960 gold coins."), 1);
}

#[test]
fn more_than_is_carried_or_held_is_refused_with_no_time() {
    let mut w = at_the_desk();
    let carried = gold(&w);
    let turn = w.state.turn;
    act(&mut w, &format!("ask:E:invest_{}", carried + 1));
    assert_eq!(last(&w), "You do not carry that much gold.");
    act(&mut w, "ask:E:withdraw_1");
    assert_eq!(last(&w), "Your stake is not worth that much.");
    assert_eq!((w.state.turn, gold(&w)), (turn, carried));
    // Any amount by its id.
    act(&mut w, "ask:E:invest_250");
    assert_eq!(gold(&w), carried - 250);
    assert_eq!(w.state.fund.cents, 24_500);
}

/// A stake changes by hundredths of a percent, and never below nothing.
#[test]
fn a_return_is_in_basis_points() {
    for (cents, bp, after) in [
        (10_000, 0, 10_000),
        (10_000, 100, 10_100),
        (10_000, -400, 9_600),
        (99, 100, 99),
        (10_000, -20_000, 0),
    ] {
        assert_eq!(invest::grown(cents, bp), after, "{cents} by {bp}");
    }
}

/// The same roll, whatever the bonus.
#[test]
fn a_bonus_is_added_to_the_weeks_return() {
    let rules = CONTENT.invest();
    for week in 0..4 {
        let plain = invest::week_return(rules, 7, week, 0);
        let roll = plain - rules.base;
        assert!(
            (rules.dice.min()..=rules.dice.max()).contains(&roll),
            "{roll}"
        );
        assert_eq!(invest::week_return(rules, 7, week, 9), plain + 9);
    }
}

/// A merchant with a stake of 1000, and the seconds left of the week.
fn staked() -> (World, u64) {
    let mut w = at_the_desk();
    act(&mut w, "ask:E:invest_1000");
    let left = WEEK - w.state.time.seconds() % WEEK;
    (w, left)
}

#[test]
fn a_stake_takes_its_return_as_the_week_turns_and_not_before() {
    let (mut w, left) = staked();
    let start = w.state.fund.clone();
    act(&mut w, &format!("skip:{}s", left - 1));
    assert_eq!(w.state.fund, start);
    act(&mut w, "skip:1s");
    let bp = invest::week_return(CONTENT.invest(), w.state.seed, start.week + 1, 0);
    let (cents, week) = (invest::grown(start.cents, bp), start.week + 1);
    assert_eq!(w.state.fund, Fund { cents, week });
}

#[test]
fn ten_weeks_at_once_come_to_the_same_as_one_by_one() {
    let (mut w, _) = staked();
    let start = w.state.fund.clone();
    let mut far = w.clone();
    act(&mut far, &format!("skip:{}s", 10 * WEEK));
    act(&mut w, &format!("skip:{WEEK}s*10"));
    assert_eq!(far.state.fund, w.state.fund);
    assert_eq!(far.state.fund.week, start.week + 10);
    assert_ne!(far.state.fund.cents, start.cents);
}

#[test]
fn a_rest_across_the_weeks_turn_takes_its_return() {
    let (mut w, left) = staked();
    act(&mut w, &format!("skip:{}s", left - 1800));
    let mut skipped = w.clone();
    act(&mut w, "rest:1h");
    act(&mut skipped, "skip:1h");
    assert_eq!(w.time(), skipped.time(), "the hour rested out");
    assert_eq!(w.state.fund, skipped.state.fund);
    assert_eq!(w.state.fund.week, w.state.time.seconds() / WEEK);
}

/// Quests of the town's people count, one of Holtwīc's wise-woman does not; Fire in the deep is
/// the town's (Wulfrun's) and adds her own bonus on top.
#[test]
fn quests_of_the_town_and_fire_in_the_deep_earn_a_bonus() {
    let each = CONTENT.invest().per_quest;
    let mut w = at_the_desk();
    assert_eq!(w.invest_bonus(), 0);
    done(
        &mut w,
        &["grave_goods", "barrow_rats", "taken_under_the_hill"],
    );
    assert_eq!(w.invest_bonus(), 2 * each);
    // The partner is the campaign's own: none in a run of another.
    let mut other = w.clone();
    other.state.campaign = "showcase".into();
    assert_eq!(other.invest_bonus(), 0);
    done(&mut w, &["grave_goods", "barrow_rats", "fire_deep"]);
    assert!(w.invest_bonus() > 3 * each);
}

#[test]
fn the_bonus_raises_the_stakes_return() {
    let (mut plain, _) = staked();
    let mut helped = plain.clone();
    done(&mut helped, &["fire_deep"]);
    for w in [&mut plain, &mut helped] {
        act(w, &format!("skip:{WEEK}s"));
    }
    assert!(helped.state.fund.cents > plain.state.fund.cents);
}

#[test]
fn the_stake_dies_with_the_partner() {
    let mut w = at_the_desk();
    act(&mut w, "ask:E:invest_1000");
    let id = partner(&w).expect("a partner").id;
    let when = w.state.time;
    w.dies(id, None, None, when, &mut Vec::new());
    assert!(partner(&w).is_none());
    assert_eq!(w.state.fund.cents, 0);
    assert!(texts(&w).iter().any(|m| m.contains("your stake is lost")));
}

/// A merchant beside their partner with a stake of 1000 gold, a month on.
fn a_month_staked() -> World {
    let mut w = at_the_desk();
    act(&mut w, "ask:E:invest_1000 skip:24h*30");
    assert!(w.state.fund.cents > 0);
    w
}

#[test]
fn withdrawing_all_leaves_only_the_hundredths() {
    let mut w = a_month_staked();
    act(&mut w, "ask:E:withdraw_all");
    assert!(w.state.fund.cents < 100);
}

#[test]
fn a_stake_replays_and_is_saved() {
    let actions = "ask:E:invest_100 skip:24h*30 ask:E:withdraw_50 wait";
    let (_, loaded) = replays_and_saves(at_the_desk(), actions);
    assert!(loaded.state.fund.cents > 0);
    assert_eq!(times_said(&loaded, "You receive 49 gold coins."), 1);
}

#[test]
fn a_run_that_never_invests_saves_no_stake() {
    let w = at_the_desk();
    assert!(w.state.fund.is_empty());
    assert_eq!(w.state.fund, Fund::default());
}
