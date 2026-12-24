//! Bartering with a keeper (`barter.rs`): what makes a deal even, what may change hands and for
//! how much, the one roll of the keeper's mood, the ways to open it, and that the player's own
//! things in a shop stay theirs.

use super::barter::{Counted, Terms, settle};
use super::restock_tests::to_level;
use super::shop_tests::{customer, in_shop};
use crate::geom::Pos;
use crate::magic::Affix;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{
    act, affixed, builtin, carried, draws, gives, gold, last_text, profess, refuses,
    replays_and_saves, rig_check, run, set_gold, skill_marks, texts, times_said, trained, wear,
};
use crate::world::*;

/// Where the player stands, where Grimbold does, and the dagger, the angelica root, and the
/// sword for sale.
const FRONT: Pos = Pos::new(4, 2);
const POST: Pos = Pos::new(4, 1);
const DAGGER: Pos = Pos::new(6, 1);

#[test]
fn gold_makes_a_deal_even_as_far_as_each_side_has_it() {
    // What is given, what is taken, the player's gold, the keeper's.
    for (deal, terms) in [
        ((40, 40, 0, 0), Terms::Pays(0)),
        ((0, 45, 60, 300), Terms::Pays(45)),
        ((20, 45, 25, 0), Terms::Pays(25)),
        ((20, 45, 24, 300), Terms::Short(1)),
        ((45, 20, 0, 300), Terms::Gets { gold: 25, lost: 0 }),
        (
            (730, 0, 0, 300),
            Terms::Gets {
                gold: 300,
                lost: 430,
            },
        ),
        ((50, 45, 0, 0), Terms::Gets { gold: 0, lost: 5 }),
    ] {
        let (give, take, own, purse) = deal;
        assert_eq!(settle(give, take, own, purse), terms, "{deal:?}");
    }
}

/// The letter in a deal of the goods lying at `at`.
fn good(w: &World, at: Pos) -> String {
    let goods = w.perception().barter().expect("a keeper").goods;
    let i = goods
        .iter()
        .position(|&place| place == Place::Lies(at, 0))
        .expect("for sale");
    crate::action::position_text(i)
}

pub(super) fn keeper(w: &World) -> ActorId {
    w.state.current().shops[0].keeper
}

/// What Grimbold gives for `stack`, and asks for what lies on `at`.
fn offer(w: &World, stack: &Stack) -> u32 {
    let barter = w.perception().barter().expect("a keeper");
    barter.shop.offer(stack).unwrap_or(0)
}

fn asked(w: &World, at: Pos) -> u32 {
    let stack = &w.state.current().objects_at(at)[0];
    w.perception().price_tag(at, stack).expect("for sale")
}

#[test]
fn a_deal_moves_everything_at_once() {
    let mut w = in_shop();
    let (me, keeper) = (w.player_id(), keeper(&w));
    let scroll = w.state.player().inventory[2].clone();
    let pays = asked(&w, DAGGER) - offer(&w, &scroll);
    let (own, purse) = (gold(&w, me), gold(&w, keeper));
    let dagger = good(&w, DAGGER);
    assert!(act(&mut w, &format!("deal:c:{dagger}")).took_turn);
    assert_eq!((gold(&w, me), gold(&w, keeper)), (own - pays, purse + pays));
    assert_eq!(
        (carried(&w, "scroll_of_light"), carried(&w, "dagger")),
        (0, 1)
    );
    assert!(w.state.current().objects_at(DAGGER).is_empty());
    let named = w.lore().describe(&scroll);
    let line = format!("You give Grimbold {named} and {pays} gold for a dagger.");
    assert_eq!(last_text(&w), line);
    // What the player gave is for sale now, and what they got is not.
    let sold = &w.state.current().objects_at(POST)[0];
    assert!(sold.is_for_sale() && w.perception().price_tag(POST, sold).is_some());
    assert!((w.state.player().inventory.iter()).all(|s| !s.is_for_sale()));
}

#[test]
fn part_of_a_stack_may_change_hands() {
    let mut w = in_shop();
    let arrows = gives(&mut w, "arrow", 12);
    let mut five = w.state.player().inventory.last().expect("arrows").clone();
    five.count = 5;
    let (me, gets) = (w.player_id(), offer(&w, &five));
    let own = gold(&w, me);
    act(&mut w, &format!("deal:{arrows}=5:"));
    assert_eq!((carried(&w, "arrow"), gold(&w, me)), (7, own + gets));
    assert_eq!(w.state.current().objects_at(POST)[0].count, 5);
}

#[test]
fn a_keeper_short_of_gold_is_given_the_rest() {
    let mut w = in_shop();
    let (me, keeper) = (w.player_id(), keeper(&w));
    w.hand_over(keeper, me, gold(&w, keeper) - 1);
    let own = gold(&w, me);
    let sword = gives(&mut w, "long_sword", 1);
    act(&mut w, &format!("deal:{sword}:"));
    assert_eq!((gold(&w, me), gold(&w, keeper)), (own + 1, 0));
    let sword = gives(&mut w, "long_sword", 1);
    let marks = {
        trained(&mut w, "negotiation", Some(10));
        skill_marks(&w, "negotiation")
    };
    act(&mut w, &format!("deal:{sword}:"));
    assert_eq!(last_text(&w), "You give Grimbold a long sword.");
    assert_eq!(
        skill_marks(&w, "negotiation"),
        marks,
        "a gift is no bargain"
    );
}

#[test]
fn a_deal_marks_negotiation() {
    let mut w = in_shop();
    trained(&mut w, "negotiation", Some(10));
    // Worth less than a full deal.
    act(&mut w, "deal:c:");
    assert_eq!(skill_marks(&w, "negotiation"), Some(0));
    let armour = gives(&mut w, "plate_armour", 1);
    act(&mut w, &format!("deal:{armour}:"));
    assert!(skill_marks(&w, "negotiation") > Some(0));
}

#[test]
fn a_sale_adds_nothing_to_the_next_purchase() {
    let mut w = in_shop();
    act(&mut w, "deal:c:");
    let shop = &w.state.current().shops[0];
    assert!(shop.dealt > 0);
    assert_eq!(shop.bought, 0);
}

#[test]
fn small_deals_count_as_one() {
    let full = std::num::NonZeroU32::new(100).expect("100");
    // The deals' gold, what a full deal is worth, what they come to, and what is kept.
    for (deals, worth, points, kept) in [
        (&[100][..], 10, 10, 0),
        (&[700], 10, 10, 0),
        (&[50], 5, 2, 50),
        (&[50, 50], 5, 5, 0),
        (&[2; 20], 10, 4, 40),
        (&[2; 20], 1, 0, 40),
        (&[1; 250], 10, 25, 50),
        (&[1; 250], -3, -7, 50),
    ] {
        let (mut sum, mut left) = (0, 0);
        for &gold in deals {
            let counted = Counted::new(left, gold, full);
            sum += counted.share(worth);
            left = counted.left().1;
        }
        assert_eq!((sum, left), (points, kept), "{deals:?} at {worth}");
    }
}

/// #4234: a bundle bought an arrow at a time was as many purchases.
#[test]
fn arrows_bought_one_by_one_count_for_the_gold_they_cost() {
    let bought = |deals: u32| {
        let mut w = in_shop();
        profess(&mut w, "reckoner");
        trained(&mut w, "negotiation", Some(10));
        let me = w.player_id();
        let arrows = gives(&mut w, "arrow", 10);
        act(&mut w, &format!("deal:{arrows}=10:"));
        w.state.current_mut().shops[0].dealt = 0;
        set_gold(&mut w, me, 90);
        let faith = w.state.player().rare().faith.expect("a god");
        for _ in 0..deals {
            let good = good(&w, POST);
            act(&mut w, &format!("deal::{good}={}", 10 / deals));
        }
        assert_eq!(carried(&w, "arrow"), 10, "{}", last_text(&w));
        let paid = 90 - gold(&w, me) as i32;
        assert_eq!(w.piety_score(faith), 10 * paid / 100, "{paid} gold");
        assert_eq!(skill_marks(&w, "negotiation"), Some(0));
    };
    bought(1);
    bought(10);
}

#[test]
fn a_deal_that_cannot_be_made_changes_nothing() {
    let mut w = in_shop();
    let (rotten, candle) = (gives(&mut w, "dried_meat", 1), gives(&mut w, "candle", 1));
    let old = crate::time::GameTime::from_seconds(0);
    let at = w.state.player().inventory.len() - 2;
    let content = w.content.clone();
    w.state.time = crate::time::GameTime::from_seconds(90 * 24 * 3600);
    (w.edit_player().inventory).change(at, &content, |s| s.set_died(Some(old)));
    w.perceive(&mut Vec::new());
    let no_deal = "You cannot trade that.";
    // Nothing at all, no such stack, more than there is, none of it, the currency, rotten food.
    for deal in [
        "deal::",
        "deal:z:",
        "deal::z",
        "deal:c=2:",
        "deal:c=0:",
        "deal:b:",
    ] {
        refuses(&mut w, deal, no_deal);
    }
    refuses(&mut w, format!("deal:{candle},{rotten}:"), no_deal);
    // The sword is dearer than the purse.
    let (sword, short) = (Pos::new(8, 1), asked(&w, Pos::new(8, 1)) - 60);
    let sword = good(&w, sword);
    refuses(
        &mut w,
        format!("deal::{sword}"),
        &format!("You are {short} gold short."),
    );
    act(&mut w, "goto:2,2");
    refuses(&mut w, "deal:c:", "There is nobody here to trade with.");
}

#[test]
fn a_cursed_thing_worn_is_not_offered() {
    let mut w = in_shop();
    let me = w.player_id();
    let ring = affixed(w.content(), "iron_ring", &[("of_hunger", 25)]);
    wear(&mut w, me, ring);
    let at = w.state.player().inventory.len() - 1;
    w.perceive(&mut Vec::new());
    assert!(!w.perception().barter().expect("a keeper").own.contains(&at));
}

#[test]
fn goods_outside_the_trade_fetch_less_and_a_dealing_keeper_takes_less_off() {
    let mut w = in_shop();
    let outside = w.content().shops().outside;
    let affix = |id: &str| Affix {
        id: id.into(),
        tier: 1,
        value: 1,
    };
    let ring = crate::test_support::enchanted(
        w.content(),
        "gold_ring",
        (crate::content::Rarity::Rare, 1),
        vec![affix("sharp")],
    );
    let kind = w.state.current().shops[0].kind;
    let shops = w.content().shops();
    assert!(
        !shops.buys(w.content(), kind, &ring),
        "a general store deals in no rings"
    );
    let full = ring.worth(w.content()) * u64::from(shops.get(kind).pays) / 100;
    let less = |percent: u8| u32::try_from(full * u64::from(100 - percent) / 100).expect("gold");
    let mut scores = w.state.player().stats.scores();
    scores[Stat::Presence] = 10;
    w.edit_player().stats = crate::stats::Stats::new(scores, scores);
    for (dealing, percent) in [
        (None, outside.less),
        (Some(false), outside.less),
        (Some(true), outside.dealing),
    ] {
        w.state.current_mut().shops[0].dealing = dealing;
        assert_eq!(offer(&w, &ring), less(percent), "{dealing:?}");
    }
}

/// The keeper's mood: a Negotiation check at its edge, rolled as the barter first opens and never
/// again until the shop restocks.
#[test]
fn the_keepers_mood_is_rolled_once_until_the_shop_restocks() {
    for (made, line) in [
        (true, "Grimbold is in a mood to deal."),
        (false, "Grimbold drives a hard bargain today."),
    ] {
        let mut w = in_shop();
        trained(&mut w, "negotiation", Some(100));
        let me = w.state.player();
        let modifier = me.check_modifier(w.content(), Stat::Presence)
            + me.skill_effect(w.content(), crate::skills::Effect::Bargain);
        let label = format!("barter/{}", w.state.actors.key(keeper(&w)));
        let difficulty = w.content().shops().outside.difficulty;
        rig_check(&mut w, &label, modifier, difficulty, made);
        act(&mut w, "move:N");
        assert_eq!(w.state.current().shops[0].dealing, Some(made));
        let drawn = draws(&w);
        run(&mut w, "move:N chat:N deal:c: move:N");
        assert_eq!(times_said(&w, line), 1, "{:?}", texts(&w));
        assert_eq!(draws(&w), drawn, "one roll");
        to_level(&mut w, 2);
        assert_eq!(w.state.current().shops[0].dealing, None);
    }
}

/// Whether `action` opened the barter, with the goods underfoot marked or not.
fn opens(w: &mut World, action: &str) -> Option<bool> {
    let events = act(w, action).events;
    events.iter().find_map(|e| match e {
        Event::Barter { marked } => Some(marked.is_some()),
        _ => None,
    })
}

#[test]
fn every_way_to_the_keeper_opens_the_barter() {
    let mut w = in_shop();
    let turn = w.state.turn;
    assert_eq!(opens(&mut w, "move:N"), Some(false), "walking into him");
    assert_eq!((w.state.turn, w.player_pos()), (turn, FRONT), "no time");
    assert_eq!(opens(&mut w, "chat:N"), Some(false), "chatting");
    act(&mut w, "goto:6,1");
    let pack = w.state.player().inventory.len();
    assert_eq!(
        opens(&mut w, "pickup"),
        Some(true),
        "going to pick up goods"
    );
    assert_eq!(w.state.player().inventory.len(), pack, "not picked up");
    // In the door, beside his post, too.
    act(&mut w, "goto:3,2");
    assert_eq!(opens(&mut w, "chat:NE"), Some(false), "from the door");
}

#[test]
fn a_keeper_with_more_to_talk_about_lists_barter_first() {
    let mut w = World::new(builtin(), "ceaptun", None).expect("a run");
    let shops = &w.state.current().shops;
    let eadric = shops
        .iter()
        .find(|s| s.name == "Eadric")
        .expect("a smith")
        .clone();
    let beside = eadric.post.step(
        crate::geom::Dir::ALL
            .into_iter()
            .find(|&d| {
                let p = eadric.post.step(d);
                eadric.contains(p) && w.state.actor_at("ceaptun", p).is_none()
            })
            .expect("room beside him"),
    );
    act(&mut w, &format!("goto:{},{}", beside.x, beside.y));
    let dir = crate::geom::Dir::toward(beside, eadric.post).expect("beside him");
    assert_eq!(
        opens(&mut w, &format!("chat:{dir}")),
        None,
        "his topics open instead"
    );
    assert_eq!(w.topics(eadric.keeper)[0].name, TopicName::Barter);
    assert_eq!(opens(&mut w, &format!("ask:{dir}:barter")), Some(false));
}

#[test]
fn what_the_player_drops_in_a_shop_stays_theirs() {
    let mut w = in_shop();
    // Beside the shop's own arrows, on one cell: they do not mix.
    let arrows = gives(&mut w, "arrow", 7);
    act(&mut w, &format!("goto:6,3 drop:{arrows}"));
    let pile = w.state.current().objects_at(Pos::new(6, 3)).to_vec();
    let kinds: Vec<_> = pile.iter().map(|s| (s.count, s.is_for_sale())).collect();
    assert_eq!(kinds, [(7, false), (20, true)]);
    assert_eq!(opens(&mut w, "pickup"), None, "their own are picked up");
    assert_eq!(carried(&w, "arrow"), 7);
}

#[test]
fn goods_are_neither_eaten_nor_drunk_where_they_lie() {
    let mut w = in_shop();
    for (at, line) in [
        ("10,2", "You have not bought the angelica root."),
        ("6,2", "You have not bought "),
    ] {
        act(&mut w, &format!("goto:{at}"));
        let lies = w.state.current().objects_at(w.player_pos()).to_vec();
        assert!(!act(&mut w, "eat:floor:a").took_turn);
        assert!(last_text(&w).starts_with(line), "{}", last_text(&w));
        assert_eq!(w.state.current().objects_at(w.player_pos()), lies);
        assert!(
            w.perception()
                .floor_choices(crate::item_list::ItemList::Eat)
                .is_empty()
        );
    }
}

#[test]
fn the_json_dump_says_what_may_change_hands() {
    let w = in_shop();
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["shop"]["keeper"], "Grimbold");
    assert_eq!(json["shop"]["offers"][1]["letter"], "c");
    let goods = json["shop"]["goods"].as_array().expect("goods");
    let dagger = goods
        .iter()
        .find(|g| g["name"] == "a dagger")
        .expect("for sale");
    assert_eq!(dagger["gold"], asked(&w, DAGGER));
}

#[test]
fn a_barter_replays_and_saves() {
    let dagger = good(&in_shop(), DAGGER);
    let visit = format!("goto:4,2 open:W move:N deal:c:{dagger} goto:10,2 pickup drop:a");
    let (w, _) = replays_and_saves(customer(), &visit);
    assert_eq!(carried(&w, "dagger"), 1);
}
