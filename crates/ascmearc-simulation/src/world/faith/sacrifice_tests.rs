//! Sacrifice (`world/faith/sacrifice.rs`): the order (an offering beats an ailment and worship),
//! each row key and a
//! faith's row over its side's, the worth of gold, copper, and a stack, piety stopped at the
//! play range and the strain at 0, unwanted, unique, and quest things left, nothing taken at
//! the other side's or an old altar, the Big Ones at both sides' altars, what Pray says.

use super::test_chapel::{
    ALTAR, believer, believer_in, chapel, healed, hurt, own, piety, place_text, pray, side,
    strained,
};
use crate::object::Stack;
use crate::test_support::{CONTENT as BUILTIN, object, replays_and_saves, times_said};
use crate::world::*;

/// A warrior of `faith` at `altar`, with nothing to pray for.
pub(super) fn at(altar: &str, faith: &str, piety: i32) -> World {
    believer(altar, "warrior", faith, piety)
}

pub(super) fn stack(w: &World, id: &str, count: u32) -> Stack {
    Stack::new(w.content.object_id(id).expect(id), count)
}

/// Lays `stacks` on the altar, in place of what lay there.
pub(super) fn lay_stacks(w: &mut World, stacks: Vec<Stack>) {
    w.state.current_mut().set_pile(ALTAR, stacks);
}

/// Lays stacks of the objects `what` (id, count) on the altar.
pub(super) fn lay(w: &mut World, what: &[(&str, u32)]) {
    let stacks = (what.iter()).map(|&(id, n)| stack(w, id, n)).collect();
    lay_stacks(w, stacks);
}

/// The objects lying on the altar, by id.
pub(super) fn on_altar(w: &World) -> Vec<String> {
    (w.state.current().objects_at(ALTAR).iter())
        .map(|s| w.content.object(s.object).id.clone())
        .collect()
}

pub(super) fn rules(w: &World) -> crate::content::SacrificeRules {
    w.content.piety().sacrifice.clone().expect("[sacrifice]")
}

/// The piety `gold` coins buy.
fn bought(gold: u32) -> i32 {
    (gold
        / BUILTIN
            .piety()
            .sacrifice
            .as_ref()
            .expect("[sacrifice]")
            .gold) as i32
}

#[test]
fn coin_on_your_altar_is_taken_and_buys_piety_at_face_value() {
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("gold_coin", 500)]);
    assert!(bought(500) >= rules(&w).great);
    assert!(pray(&mut w) > 0, "a prayer's time");
    assert!(on_altar(&w).is_empty(), "consumed");
    assert_eq!(piety(&w), bought(500));
    assert!(
        times_said(&w, "Your offering is taken, gladly.") > 0,
        "a great one"
    );
    assert!(
        times_said(&w, "You worship.") == 0,
        "the offering, not the worship"
    );
    assert_eq!(w.state.progress.worship, None);
    assert_eq!(w.state.progress.prayer, None, "no strain added");
    // A smaller one, in the dark's words.
    let mut w = at(&own("howl"), "howl", 0);
    lay(&mut w, &[("gold_coin", 49)]);
    pray(&mut w);
    assert!(times_said(&w, "The dark takes what you brought.") > 0);
    assert!(times_said(&w, "The dark takes it, and wants more.") == 0);
    assert_eq!(piety(&w), bought(49));
    assert_eq!(bought(49), bought(41), "rounded down");
}

#[test]
fn copper_counts_at_its_rate_not_its_shop_value() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let copper = object(&w, "copper_coin");
    assert_eq!(
        Stack::one(copper).value(&w.content),
        0,
        "worth nothing to a shop"
    );
    let (gold, per) = (rules(&w).gold, rules(&w).coins[&copper]);
    lay_stacks(&mut w, vec![Stack::new(copper, per * gold)]);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
    assert_eq!(piety(&w), 1);
    // Copper too little for a point adds to the rest of the pile.
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("copper_coin", per), ("gold_coin", gold - 1)]);
    pray(&mut w);
    assert_eq!(piety(&w), 1);
}

#[test]
fn an_offering_comes_before_the_prayer_and_the_worship() {
    let mut w = at(&own("mynster"), "mynster", 0);
    hurt(&mut w);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(!healed(&w), "the offering, not the prayer");
    assert!(times_said(&w, "You kneel and pray.") == 0);
    assert_eq!(piety(&w), bought(100));
    // Pray again to ask.
    pray(&mut w);
    assert!(healed(&w));
}

#[test]
fn a_thing_counts_at_its_value_by_the_percent_of_its_class() {
    for (faith, id, count) in [
        ("spark", "long_sword", 1),
        ("hearth", "apple", 50),
        ("reckoner", "gold_coin", 100),
    ] {
        let mut w = at(&own(faith), faith, 0);
        let thing = stack(&w, id, count);
        let own = w.state.player().rare().faith.expect("a faith");
        let table = BUILTIN.piety().table(own).expect("a table");
        let percent = table.offerings.classes[&BUILTIN.object(thing.object).class];
        let worth = thing.value(&w.content) as u32 * u32::from(percent) / 100;
        assert!(worth > 0, "{faith}");
        lay_stacks(&mut w, vec![thing]);
        pray(&mut w);
        assert!(on_altar(&w).is_empty(), "{faith}");
        assert_eq!(piety(&w), bought(worth), "{faith}");
    }
    // The Reckoner's row of coin is its own, over its side's: the Howl's is the side's.
    let coins = |faith: &str| {
        let table = (BUILTIN.piety()).table(BUILTIN.faiths().id(faith).expect(faith));
        let class = BUILTIN.item_class_id("coins").expect("coins");
        table.expect("a table").offerings.classes[&class]
    };
    assert!(coins("reckoner") > coins("howl"));
}

#[test]
fn what_your_god_does_not_want_stays_where_it_lies() {
    // Gold and a sword at the Mynster's: the gold taken, the sword left, with a line.
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("long_sword", 1), ("gold_coin", 100)]);
    pray(&mut w);
    assert_eq!(on_altar(&w), ["long_sword"]);
    assert!(times_said(&w, "Some of it lies untouched.") > 0);
    assert_eq!(piety(&w), bought(100));
    // Only the sword: no offering, the worship goes ahead, the sword untouched.
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("long_sword", 1)]);
    pray(&mut w);
    assert_eq!(on_altar(&w), ["long_sword"]);
    assert!(times_said(&w, "You worship.") > 0);
    assert!(times_said(&w, "Your offering is taken.") == 0);
}

#[test]
fn a_unique_and_a_quests_thing_are_never_taken() {
    // A unique sword at the Spark's, beside gold.
    let mut w = at(&own("spark"), "spark", 0);
    let unique = w
        .content
        .unique("widowmaker")
        .expect("widowmaker")
        .stack
        .clone();
    let gold = stack(&w, "gold_coin", 100);
    lay_stacks(&mut w, vec![unique, gold]);
    pray(&mut w);
    assert_eq!(on_altar(&w).len(), 1, "the unique left");
    assert!(w.state.current().objects_at(ALTAR)[0].is_unique());
    assert_eq!(piety(&w), bought(100), "the gold alone");
    // A thing a quest asks for, at a god that takes its kind of thing.
    let probe = at(&own("mynster"), "mynster", 0);
    let quest = *probe
        .quest_objects()
        .iter()
        .next()
        .expect("a quest's object");
    let id = probe.content.object(quest).id.clone();
    let taken = chapel(&own("mynster")).edit(
        "faiths",
        "offerings = [{ class = \"potions\" }, { class = \"light_sources\" }]",
        &format!("offerings = [{{ object = \"{id}\" }}]"),
    );
    let mut w = believer_in(taken, "warrior", "mynster", 0);
    assert!(w.quest_objects().contains(&quest));
    lay_stacks(&mut w, vec![Stack::new(quest, 1)]);
    pray(&mut w);
    assert_eq!(on_altar(&w), [id], "left");
    assert!(times_said(&w, "You worship.") > 0);
}

#[test]
fn an_offering_eases_the_strain_and_stops_at_the_ends() {
    let (rules, most) = (BUILTIN.piety().sacrifice.clone(), BUILTIN.piety().most);
    let gain = bought(1000);
    let eased = rules.expect("[sacrifice]").eased(gain);
    assert!(eased > 1 && gain > 1);
    for (piety_before, strain, piety_after, strain_after) in [
        (0, eased + 50, gain, 50),
        (0, eased - 1, gain, 0),
        (most - 1, 0, most, 0),
    ] {
        let mut w = at(&own("mynster"), "mynster", piety_before);
        strained(&mut w, strain);
        lay(&mut w, &[("gold_coin", 1000)]);
        pray(&mut w);
        let after = (piety(&w), w.strain_now());
        assert_eq!(
            after,
            (piety_after, strain_after),
            "{piety_before}, {strain}"
        );
    }
}

#[test]
fn a_god_that_does_not_hear_you_still_takes_your_offering() {
    let mut w = at(&own("mynster"), "mynster", -150);
    lay(&mut w, &[("gold_coin", 200)]);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
    assert_eq!(piety(&w), -150 + bought(200));
    assert!(times_said(&w, "Your offering is taken.") > 0);
}

#[test]
fn nothing_is_taken_at_the_other_sides_altar_or_an_old_one() {
    let mut w = at(&own("dark"), "mynster", 400);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(
        times_said(&w, "Your god sees where you kneel.") > 0,
        "heresy"
    );
    assert_eq!(on_altar(&w), ["gold_coin"]);
    let mut w = at(&side("unaligned"), "mynster", 0);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(times_said(&w, "Your offering is taken.") == 0);
    assert_eq!(on_altar(&w), ["gold_coin"]);
}

#[test]
fn the_big_ones_take_coin_and_food_only_at_their_own_altar() {
    // Their own crude altar answers in its kind's face, the alien one (data/altars.toml;
    // it was the dark's before).
    let mut w = at(&own("big_ones"), "big_ones", 0);
    lay(&mut w, &[("gold_coin", 100), ("long_sword", 1)]);
    pray(&mut w);
    assert!(times_said(&w, "Your offering is gone. The air tastes of tin.") > 0);
    assert_eq!(piety(&w), bought(100));
    assert_eq!(on_altar(&w), ["long_sword"], "no base, no steel");
    // Any other faith's altar is not theirs: nothing taken.
    let mut w = at(&own("mynster"), "big_ones", 0);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(times_said(&w, "This is not your god's altar.") > 0);
    assert_eq!(piety(&w), 0);
    assert_eq!(on_altar(&w), ["gold_coin"]);
}

#[test]
fn pray_says_offerings_lie_on_the_altar() {
    let mut w = at(&own("mynster"), "mynster", -15);
    lay(&mut w, &[("gold_coin", 5)]);
    assert_eq!(
        place_text(&w).as_deref(),
        Some("Offerings lie on the altar.")
    );
    // Only what it does not take: the clause as before.
    lay(&mut w, &[("long_sword", 1)]);
    assert_eq!(place_text(&w).as_deref(), Some("You may worship here."));
}

#[test]
fn an_offering_replays_and_saves() {
    let laid = "objects = [\"gold_coin*100\", \"long_sword\"]";
    let chapel = chapel(&format!("{}, {laid}", own("mynster")));
    let (_, w) = replays_and_saves(chapel.world(), "profess:mynster pray");
    assert_eq!(on_altar(&w), ["long_sword"]);
    assert_eq!(piety(&w), bought(100));
}
