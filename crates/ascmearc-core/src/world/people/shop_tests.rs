//! Shops in play: greeting, prices, buying and paying, putting back, selling,
//! theft, an attacked or dead keeper, saves, replays, and generated shops.

use crate::action::{Positions, letter, parse_actions};
use crate::content::{ContentFiles, Shops};
use crate::geom::Dir;
use crate::messages::english_arg;
use crate::object::Stack;
use crate::perception::Sale;
use crate::replay::Replay;
use crate::stats::{Stat, Stats};
use crate::test_support::draws;
use crate::test_support::{builtin as content, last_text as last};
use crate::world::*;

/// From the courtyard's start: east along the path, the purse in the gazebo (a), the scroll of
/// light beside it (b), then along the flagstones to the hut, opening its door, and in.
const INTO_SHOP: &str = "move:E*36 move:S pickup move:NE move:NE pickup:b move:SE move:E*5 \
                         move:S*5 move:E*5";
/// The shop's door, the cell inside it, and where Grimbold stands.
const DOOR: Pos = Pos::new(53, 14);
const FRONT: Pos = Pos::new(54, 14);
const POST: Pos = Pos::new(54, 13);
/// Goods on the shop floor.
const DAGGER: Pos = Pos::new(56, 13);
const SWORD: Pos = Pos::new(58, 13);

fn courtyard() -> World {
    World::new(content(), "courtyard", None).expect("courtyard")
}

/// The courtyard with the player in Grimbold's General Store, carrying their lantern (a), 60
/// gold (b), and a scroll of light (c).
fn in_shop() -> World {
    let mut w = courtyard();
    apply(&mut w, INTO_SHOP);
    assert_eq!(w.player_pos(), FRONT, "in the shop");
    w
}

fn apply(w: &mut World, actions: &str) -> Outcome {
    let mut last = Outcome::default();
    for action in parse_actions(actions).expect("actions") {
        last = w.apply(&action);
    }
    last
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.text.contains(text))
}

fn shops(w: &World) -> &Shops {
    w.content().shops().expect("shops")
}

fn shop(w: &World) -> &Shop {
    &w.state.current().shops[0]
}

fn gold(w: &World, id: ActorId) -> u32 {
    count_of(&w.state.actors[&id].inventory, shops(w).currency)
}

fn keeper(w: &World) -> ActorId {
    shop(w).keeper
}

/// What the store asks the player for `stack` now.
fn price(w: &World, stack: &Stack) -> u32 {
    let f = favour(w.content(), shops(w), w.state.player());
    shops(w).price(w.content(), shop(w).kind, stack, f)
}

fn object(w: &World, id: &str) -> Stack {
    Stack::one(w.content().object_id(id).expect(id))
}

#[test]
fn the_courtyard_has_a_general_store_kept_by_grimbold() {
    let w = courtyard();
    let shop = shop(&w);
    let sign = english_arg(w.content(), &shop.sign(w.content()), "bare");
    assert_eq!(sign, "Grimbold's General Store");
    assert_eq!((shop.post, shop.status), (POST, ShopStatus::Open));
    let keeper = &w.state.actors[&shop.keeper];
    assert_eq!(keeper.pos, POST);
    assert_eq!(w.content().creature(keeper.creature).id, "shopkeeper");
    // A merchant fights no one: the showcase stays safe.
    assert_eq!(w.stance(w.player_id(), shop.keeper), Stance::Neutral);
    assert!(gold(&w, shop.keeper) > 0, "a purse to buy with");
}

#[test]
fn the_keeper_keeps_its_post_and_talks_trade_by_its_name() {
    let mut w = in_shop();
    // Next to the door the keeper does not make way (as an NPC who keeps its post).
    let out = apply(&mut w, "move:N");
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), FRONT);
    assert_eq!(last(&w), "Grimbold doesn't budge.");
    apply(&mut w, "chat:N");
    assert!(
        last(&w).starts_with("Grimbold says: \"Look around, take your time."),
        "{}",
        last(&w)
    );
}

#[test]
fn entering_greets_and_goods_show_their_prices() {
    let mut w = in_shop();
    assert!(said(&w, "Welcome to Grimbold's General Store!"));
    // The sign is kept by its key: the saved line reads the same once loaded.
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert!(said(&loaded, "Welcome to Grimbold's General Store!"));
    let dagger = object(&w, "dagger");
    let asked = price(&w, &dagger);
    assert!(asked > 0);
    let view = w.perception();
    let here = view.shop_here().expect("in the shop");
    assert_eq!(
        (
            english_arg(w.content(), &here.sign(), "bare"),
            here.keeper()
        ),
        ("Grimbold's General Store".into(), "Grimbold")
    );
    assert_eq!(view.price_tag(DAGGER, &dagger), Some(asked));
    assert_eq!(
        view.price_tag(DOOR, &dagger),
        None,
        "outside the shop nothing is for sale"
    );
    apply(&mut w, "move:E move:NE");
    assert_eq!(
        last(&w),
        format!("You see here a dagger (for sale, {asked} gold).")
    );
}

#[test]
fn picking_up_adds_to_the_debt_and_paying_settles_it_at_no_time() {
    let mut w = in_shop();
    let (player, keeper) = (w.player_id(), keeper(&w));
    let (purse, till) = (gold(&w, player), gold(&w, keeper));
    let asked = price(&w, &object(&w, "dagger"));
    apply(&mut w, "move:E move:NE pickup");
    assert_eq!(
        last(&w),
        format!("You pick up a dagger (unpaid, {asked} gold).")
    );
    assert_eq!(shop(&w).unpaid, [object(&w, "dagger")]);
    let item = w.perception().inventory().len() - 1;
    assert_eq!(w.perception().unpaid()[item], Some(asked));
    assert_eq!(w.perception().shop_here().map(|s| s.owed()), Some(asked));
    // Dumps say it too.
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Inventory);
    let unpaid = format!("a dagger (+0 hit, 1d4, range 5) (unpaid, {asked} gold)");
    assert!(rows.iter().any(|r| r.contains(&unpaid)), "{rows:?}");
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["shop"]["keeper"], "Grimbold");
    assert_eq!(json["shop"]["owed"], asked);
    assert_eq!(json["inventory"][item]["unpaid"], asked);
    let time = w.time();
    let paid = apply(&mut w, "pay");
    assert_eq!(
        (paid.took_turn, w.time()),
        (false, time),
        "paying takes no time"
    );
    assert_eq!(last(&w), format!("You pay Grimbold {asked} gold."));
    assert_eq!(gold(&w, player), purse - asked);
    assert_eq!(gold(&w, keeper), till + asked);
    assert!(shop(&w).unpaid.is_empty());
    assert_eq!(w.perception().unpaid()[item], None);
    apply(&mut w, "pay");
    assert_eq!(last(&w), "You owe Grimbold nothing.");
    // Paid for, the dagger leaves with the player: no theft.
    apply(&mut w, "move:SW move:W move:W");
    assert_eq!(w.player_pos(), DOOR);
    assert_eq!(shop(&w).status, ShopStatus::Open);
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
}

#[test]
fn without_enough_gold_the_player_puts_it_back() {
    let mut w = in_shop();
    let asked = price(&w, &object(&w, "short_sword"));
    assert!(asked > 60, "the sword costs more than the purse holds");
    apply(&mut w, "move:E move:NE move:E move:E pickup pay");
    assert_eq!(
        last(&w),
        format!("You owe Grimbold {asked} gold, but you have only 60.")
    );
    assert_eq!(gold(&w, w.player_id()), 60, "nothing was paid");
    let sword = (w.perception().inventory().iter())
        .position(|s| s.object == object(&w, "short_sword").object)
        .expect("carried");
    let put = apply(
        &mut w,
        &format!("drop:{}", letter(sword).expect("a letter")),
    );
    assert!(put.took_turn, "putting back is dropping");
    assert_eq!(last(&w), "You put back a short sword.");
    assert!(shop(&w).unpaid.is_empty());
    assert_eq!(w.perception().objects(SWORD), [object(&w, "short_sword")]);
    assert_eq!(
        w.perception().price_tag(SWORD, &object(&w, "short_sword")),
        Some(asked)
    );
}

#[test]
fn dropping_ones_own_gets_an_offer_and_selling_takes_it() {
    let mut w = in_shop();
    let (player, keeper) = (w.player_id(), keeper(&w));
    let (purse, till) = (gold(&w, player), gold(&w, keeper));
    let scroll = object(&w, "scroll_of_light");
    // Not yet read, so known by its label.
    let named = w.lore().describe(&scroll);
    assert!(named.starts_with("a scroll labelled "), "{named}");
    let f = favour(w.content(), shops(&w), w.state.player());
    let offer = shops(&w).offer(w.content(), shop(&w).kind, &scroll, f);
    assert!(
        offer > 0 && offer < price(&w, &scroll),
        "it pays less than it asks"
    );
    assert_eq!(
        w.perception().sale(&Positions::of([2])),
        Some(Sale {
            offer,
            stacks: vec![scroll.clone()]
        })
    );
    // A drop only hears the offer: the scroll stays, and no time passes.
    let dropped = apply(&mut w, "drop:c");
    assert!(!dropped.took_turn);
    assert_eq!(
        last(&w),
        format!("Grimbold offers {offer} gold for {named}.")
    );
    assert_eq!(w.perception().inventory().len(), 3);
    // Nobody buys the currency.
    apply(&mut w, "drop:b");
    assert_eq!(last(&w), "Grimbold has no use for 60 gold coins.");
    assert_eq!(w.perception().sale(&Positions::of([1])), None);
    let sold = apply(&mut w, "sell:c");
    assert!(sold.took_turn, "selling takes a drop's time");
    assert_eq!(
        last(&w),
        format!("You sell {named} to Grimbold for {offer} gold.")
    );
    assert_eq!(gold(&w, player), purse + offer);
    assert_eq!(gold(&w, keeper), till - offer);
    assert_eq!(w.perception().objects(FRONT), std::slice::from_ref(&scroll));
    // Now it is the shop's, for sale like the rest.
    assert_eq!(
        w.perception().price_tag(FRONT, &scroll),
        Some(price(&w, &scroll))
    );
    let coins = gold(&w, player);
    apply(&mut w, "sell:b");
    assert_eq!(
        last(&w),
        format!("Grimbold has no use for {coins} gold coins.")
    );
    // Outside a shop there is nobody to sell to.
    apply(&mut w, "move:W");
    apply(&mut w, "sell:a");
    assert_eq!(last(&w), "There is nobody here to sell to.");
}

#[test]
fn walking_out_of_the_door_owing_is_turned_back_one_step() {
    let mut w = in_shop();
    let (player, keeper) = (w.player_id(), keeper(&w));
    assert_eq!(shop(&w).exits, [DOOR], "the hut's one way out");
    apply(&mut w, "move:E move:NE pickup move:SW move:W");
    assert_eq!(w.player_pos(), FRONT);
    let owed = price(&w, &object(&w, "dagger"));
    let view = w.perception();
    let (seen, n) = view.owed_on_leaving(DOOR).expect("leaving owes");
    assert_eq!((seen.is_exit(DOOR), n), (true, owed));
    assert!(
        w.perception().owed_on_leaving(Pos::new(55, 14)).is_none(),
        "still inside"
    );
    // Grimbold steps into the way: a step back, the other way, in a step's time.
    let time = w.time();
    let out = apply(&mut w, "move:W");
    assert!(out.took_turn);
    assert!(w.time() > time);
    assert_eq!(w.player_pos(), Pos::new(55, 14));
    assert_eq!(last(&w), "Grimbold steps into your way: you haven't paid.");
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft");
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
    assert_eq!(shop(&w).unpaid, [object(&w, "dagger")], "still owed");
    // Diagonally out of the door from the south corner: the way back is the wall, so onto the
    // nearest free cell (the first in row order), beside the door.
    apply(&mut w, "move:SW");
    assert_eq!(w.player_pos(), Pos::new(54, 15));
    apply(&mut w, "move:NW");
    assert_eq!(w.player_pos(), FRONT);
    // Paying and leaving is one action: paid, the step goes out.
    let gold_before = gold(&w, player);
    let out = apply(&mut w, "pay:W");
    assert!(out.took_turn, "the step's time");
    assert_eq!(w.player_pos(), DOOR);
    assert_eq!(gold(&w, player), gold_before - owed);
    assert!(said(&w, &format!("You pay Grimbold {owed} gold.")));
    assert_eq!(shop(&w).status, ShopStatus::Open);
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
}

#[test]
fn without_the_gold_paying_and_leaving_goes_nowhere() {
    let mut w = in_shop();
    apply(
        &mut w,
        "move:E move:NE move:E move:E pickup move:W*3 move:SW",
    );
    assert_eq!(w.player_pos(), FRONT);
    let out = apply(&mut w, "pay:W");
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), FRONT, "no step without paying");
    assert!(last(&w).starts_with("You owe Grimbold"), "{}", last(&w));
}

#[test]
fn turned_back_with_nowhere_to_go_the_player_stays() {
    // A shop of two cells, the keeper on one: the player, on the other, has nowhere to go.
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/booth.toml",
        "name = \"Booth\"\nambient = [255, 255, 255, 0]\nmap = '''\n####\n#@.#\n#+##\n#..#\n####\n'''\n\
         [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\", objects = [\"dagger\"] }\n\
         [[shop]]\nkind = \"weaponsmith\"\nkeeper = \"Orvald\"\narea = [1, 1, 2, 1]\npost = [2, 1]\n",
    );
    files.insert(
        "scenarios/booth.toml",
        "name = \"Booth\"\nstart_level = \"booth\"\nhp = 100\n",
    );
    let content = Arc::new(Content::load(&files).expect("valid"));
    let mut w = World::new(content, "booth", None).expect("booth");
    let here = Pos::new(1, 1);
    assert_eq!(shop(&w).exits, [Pos::new(1, 2)], "the door, shut");
    apply(&mut w, "pickup move:S");
    assert!(!shop(&w).unpaid.is_empty());
    let time = w.time();
    let out = apply(&mut w, "move:S");
    assert!(out.took_turn, "a step's time, spent at the door");
    assert!(w.time() > time);
    assert_eq!(w.player_pos(), here);
    // With no gold, the keeper warns.
    assert!(
        last(&w).starts_with("Orvald steps into your way: \"Pay or"),
        "{}",
        last(&w)
    );
    assert_eq!(shop(&w).status, ShopStatus::Open);
}

#[test]
fn leaving_any_other_way_owing_is_theft_and_the_keeper_comes_after_the_thief() {
    let mut w = in_shop();
    let (player, keeper) = (w.player_id(), keeper(&w));
    apply(&mut w, "move:E move:NE pickup move:SW move:E*7");
    assert_eq!(w.player_pos(), Pos::new(62, 14));
    // The hut's east wall gives way (as a wall dug open would): not a way out of the shop.
    let hole = Pos::new(63, 14);
    let floor = w.content().terrain_id("plank_floor").expect("plank floor");
    w.set_terrain(hole, floor);
    let (seen, _) = w.perception().owed_on_leaving(hole).expect("leaving owes");
    assert!(!seen.is_exit(hole));
    apply(&mut w, "move:E");
    assert_eq!(w.player_pos(), hole);
    assert!(said(
        &w,
        "You leave without paying. \"Stop, thief!\" shouts Grimbold."
    ));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    assert!(shop(&w).unpaid.is_empty(), "the dagger is stolen now");
    assert_eq!(w.stance(player, keeper), Stance::Hostile);
    // An outraged keeper trades no more: no greeting, no prices.
    assert!(w.perception().shop_at(SWORD).is_none());
    // It comes after the thief.
    apply(&mut w, "wait");
    assert_ne!(w.state.actors[&keeper].pos, POST, "it went for the thief");
}

#[test]
fn unpaid_goods_are_not_thrown_and_an_attacked_keeper_is_outraged() {
    let mut w = in_shop();
    apply(&mut w, "move:E move:NE pickup");
    let dagger = w.perception().inventory().len() - 1;
    let c = letter(dagger).expect("a letter");
    let thrown = apply(&mut w, &format!("throw:{c}:58,14"));
    assert!(!thrown.took_turn);
    assert_eq!(last(&w), "You have not paid for a dagger.");
    // Paid for, it flies; at the keeper, it outrages him, hit or miss.
    apply(&mut w, "pay");
    apply(&mut w, &format!("throw:{c}:54,13"));
    assert!(said(&w, "\"You will pay for that!\" shouts Grimbold."));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    assert_eq!(w.stance(w.player_id(), keeper(&w)), Stance::Hostile);
}

/// The angelica root on the shop floor, and the strips of dried meat.
const ROOT: Pos = Pos::new(60, 14);
const MEAT: Pos = Pos::new(62, 15);

#[test]
fn unpaid_food_eaten_stays_owed_and_the_keeper_turns_the_player_back() {
    let mut w = in_shop();
    let root = object(&w, "angelica_root");
    let asked = price(&w, &root);
    apply(&mut w, "move:E*6 pickup");
    assert_eq!(w.player_pos(), ROOT);
    assert_eq!(
        last(&w),
        format!("You pick up an angelica root (unpaid, {asked} gold).")
    );
    apply(&mut w, "eat:d");
    assert!(said(&w, "You eat the angelica root."));
    assert!(said(
        &w,
        &format!("Grimbold says: \"Eaten or not, the angelica root is still {asked} gold.\"")
    ));
    // Gone from the pack, still on the bill: leaving asks first, and the door turns them back.
    assert_eq!(shop(&w).unpaid, [root]);
    assert!(w.perception().unpaid().iter().all(Option::is_none));
    apply(&mut w, "move:W*6");
    assert_eq!(
        w.perception().owed_on_leaving(DOOR).map(|(_, o)| o),
        Some(asked)
    );
    apply(&mut w, "move:W");
    assert_eq!(w.player_pos(), Pos::new(55, 14), "turned back one step");
    assert_eq!(last(&w), "Grimbold steps into your way: you haven't paid.");
    apply(&mut w, "pay");
    assert_eq!(last(&w), format!("You pay Grimbold {asked} gold."));
    assert!(shop(&w).unpaid.is_empty());
    apply(&mut w, "move:W*2");
    assert_eq!(w.player_pos(), DOOR);
    assert_eq!(shop(&w).status, ShopStatus::Open);
}

#[test]
fn food_eaten_off_the_shop_floor_is_owed_for_and_walking_out_unpaid_is_theft() {
    let mut w = in_shop();
    let (root, rope) = (object(&w, "angelica_root"), object(&w, "rope"));
    let meat = Stack::new(object(&w, "dried_meat").object, 6);
    let (for_root, for_rope, for_meat) = (price(&w, &root), price(&w, &rope), price(&w, &meat));
    // Food bought and paid for is the player's own: eating it owes nothing.
    apply(&mut w, "move:SE move:E*7 pickup pay");
    assert_eq!(w.player_pos(), MEAT);
    assert_eq!(last(&w), format!("You pay Grimbold {for_meat} gold."));
    apply(&mut w, "eat:d");
    assert!(said(&w, "You eat the strip of dried meat."));
    assert!(!said(&w, "Grimbold says"));
    assert!(shop(&w).unpaid.is_empty());
    // With a rope unpaid, the store's root eaten where it lies is bought too.
    apply(&mut w, "move:W*2 pickup move:N");
    assert_eq!(w.player_pos(), ROOT);
    apply(&mut w, "eat:floor:a");
    assert!(said(
        &w,
        &format!(
            "Grimbold says: \"You eat it, you buy it: {for_root} gold for the angelica root.\" \
             You owe Grimbold {} gold.",
            for_rope + for_root
        )
    ));
    assert!(w.state.current().objects_at(ROOT).is_empty());
    assert_eq!(shop(&w).unpaid, [rope, root]);
    // Out through a wall dug open owing for it, the player is a thief.
    apply(&mut w, "move:E*2");
    let hole = Pos::new(63, 14);
    let floor = w.content().terrain_id("plank_floor").expect("plank floor");
    w.set_terrain(hole, floor);
    apply(&mut w, "move:E");
    assert_eq!(w.player_pos(), hole);
    assert!(said(
        &w,
        "You leave without paying. \"Stop, thief!\" shouts Grimbold."
    ));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
}

/// Issue #2669's way in: straight to the shop with no purse (1 gold), the root eaten where it
/// lies, the lantern sold, and out of the door: the keeper turns them back.
const BROKE_DEBTOR: &str = "move:E*44 move:SE move:SE move:S move:S move:S open:E move:E move:E \
                            move:E*7 move:SE eat:floor:a move:NW move:W*7 sell:a pay move:W";

#[test]
fn a_debtor_who_cannot_pay_is_warned_once_then_walks_out_a_thief() {
    let mut w = courtyard();
    let (player, keeper) = (w.player_id(), keeper(&w));
    apply(&mut w, BROKE_DEBTOR);
    assert!(said(&w, "You owe Grimbold 5 gold, but you have only 1."));
    // Turned back, and warned: the eaten root cannot be put back.
    assert_eq!(w.player_pos(), Pos::new(55, 14), "turned back one step");
    assert_eq!(
        last(&w),
        "Grimbold steps into your way: \"Pay or put it back. Walk out again and you're a thief!\""
    );
    assert!(shop(&w).warned);
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft yet");
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
    assert!(w.perception().shop_here().expect("in the shop").warned());
    // Out of the door anyway: theft, and the way out is open. Hit points enough to outlast the
    // keeper's stabs on the way (a human druid's 16 since #2807 does not).
    let me = w.player_mut();
    me.hp_base += 20;
    me.hp += 20;
    apply(&mut w, "move:W");
    let out = apply(&mut w, "move:W");
    assert!(out.took_turn);
    assert_eq!(w.player_pos(), DOOR, "out of the door");
    assert!(said(
        &w,
        "You leave without paying. \"Stop, thief!\" shouts Grimbold."
    ));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    assert!(shop(&w).unpaid.is_empty() && !shop(&w).warned);
    assert_eq!(w.stance(player, keeper), Stance::Hostile);
    // Away from the shop: nothing holds them now.
    apply(&mut w, "move:W*3");
    assert_eq!(w.player_pos(), Pos::new(50, 14));
}

#[test]
fn putting_back_what_cannot_be_paid_for_clears_the_debt_and_the_warning() {
    let mut w = in_shop();
    let sword = object(&w, "short_sword");
    assert!(price(&w, &sword) > 60, "more than the purse holds");
    apply(
        &mut w,
        "move:E move:NE move:E move:E pickup move:W*3 move:SW move:W",
    );
    assert_eq!(w.player_pos(), Pos::new(55, 14), "turned back");
    assert!(shop(&w).warned, "short of gold: warned");
    // Dropped back on the floor, the sword is off the bill and the warning with it.
    apply(&mut w, "move:W");
    let carried = (w.perception().inventory().iter())
        .position(|s| s.object == sword.object)
        .expect("carried");
    apply(
        &mut w,
        &format!("drop:{}", letter(carried).expect("a letter")),
    );
    assert_eq!(last(&w), "You put back a short sword.");
    assert!(shop(&w).unpaid.is_empty());
    assert!(!shop(&w).warned);
    apply(&mut w, "move:W");
    assert_eq!(w.player_pos(), DOOR, "out, owing nothing");
    assert_eq!(shop(&w).status, ShopStatus::Open);
    assert!(!said(&w, "Stop, thief!"));
}

#[test]
fn a_debtor_with_the_gold_is_turned_back_every_time_and_pays() {
    let mut w = in_shop();
    apply(&mut w, "move:E move:NE pickup move:SW move:W");
    for _ in 0..3 {
        apply(&mut w, "move:W");
        assert_eq!(w.player_pos(), Pos::new(55, 14), "turned back");
        assert_eq!(last(&w), "Grimbold steps into your way: you haven't paid.");
        assert!(!shop(&w).warned, "no warning: they can pay");
        apply(&mut w, "move:W");
    }
    apply(&mut w, "pay:W");
    assert_eq!(w.player_pos(), DOOR);
    assert_eq!(shop(&w).status, ShopStatus::Open);
}

#[test]
fn a_debtors_walk_out_saves_replays_and_hashes() {
    let actions = format!("{BROKE_DEBTOR} move:W*2 move:W*3 wait*2");
    let mut w = courtyard();
    let mut replay = Replay::new(&w);
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    let (again, divergence) = replay.play(content()).expect("plays");
    assert!(divergence.is_none(), "the replay verifies");
    assert_eq!(again.state_hash(), w.state_hash());
    // Warned, saved, and loaded: the warning holds.
    let mut warned = courtyard();
    apply(&mut warned, BROKE_DEBTOR);
    let bytes = crate::save::encode_state(warned.state(), warned.fingerprint());
    let mut loaded = crate::save::decode(&bytes, content()).expect("loads");
    assert_eq!(loaded.state_hash(), warned.state_hash());
    assert!(shop(&loaded).warned);
    apply(&mut loaded, "move:W*2");
    assert_eq!(shop(&loaded).status, ShopStatus::Outraged);
}

#[test]
fn unpaid_missiles_are_not_shot_so_none_is_used_up() {
    let mut w = in_shop();
    apply(&mut w, "move:SE move:E pickup move:E*2 pickup");
    let (arrows, bow) = (object(&w, "arrow"), object(&w, "short_bow"));
    let owed = shop(&w).unpaid.clone();
    assert_eq!(owed, [Stack::new(arrows.object, 20), bow]);
    apply(&mut w, "equip:missile_weapon:e equip:missiles:d");
    let shot = apply(&mut w, "fire:58,13");
    assert!(!shot.took_turn);
    assert_eq!(last(&w), "You have not paid for 20 arrows.");
    assert_eq!(w.perception().inventory()[3].count, 20);
    assert_eq!(shop(&w).unpaid, owed);
}

#[test]
fn a_dead_keepers_goods_are_free_to_take() {
    let mut w = in_shop();
    let keeper = keeper(&w);
    apply(&mut w, "move:E move:NE pickup pay");
    apply(&mut w, "throw:d:54,13");
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    // A frail keeper and a sturdy player, so the fight ends quickly the right way.
    w.state.actors.get_mut(&keeper).expect("alive").hp = 1;
    let player = w.player_id();
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.hp_base = 10_000;
    me.hp = 10_000;
    for _ in 0..200 {
        let Some(k) = w.state.actors.get(&keeper).map(|a| a.pos) else {
            break;
        };
        let dir = Dir::toward(w.player_pos(), k).expect("apart");
        w.apply(&Action::Move(dir));
    }
    assert!(!w.state.actors.contains_key(&keeper), "Grimbold is dead");
    assert_eq!(shop(&w).status, ShopStatus::Abandoned);
    assert!(
        w.perception().shop_at(SWORD).is_none(),
        "nothing is for sale"
    );
    // What lies there is free: no debt, no theft.
    let sword = object(&w, "short_sword");
    assert_eq!(w.perception().price_tag(SWORD, &sword), None);
}

#[test]
fn deals_train_negotiation() {
    let mut w = in_shop();
    let negotiation = w.content().skill_id("negotiation").expect("negotiation");
    let player = w.player_id();
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.skills = crate::skills::Skills::default();
    me.skills.add(negotiation, 10);
    // A purse for every dagger bought below.
    let coins = Stack::new(shops(&w).currency, 1000);
    let content = w.content.clone();
    let me = w.state.actors.get_mut(&player).expect("the player");
    crate::object::add_to_inventory(&mut me.inventory, coins, &content);
    let marks = |w: &World| (w.state.player().skills.get(negotiation)).map(|t| t.marks);
    // Paying for a dagger, then selling it back, again and again: a mark now and then.
    apply(&mut w, "move:E move:NE");
    for _ in 0..12 {
        apply(&mut w, "pickup pay");
        let item = w.state.player().inventory.len() - 1;
        apply(&mut w, &format!("sell:{item}"));
    }
    assert!(marks(&w) > Some(0), "{}", last(&w));
}

#[test]
fn prices_follow_presence_and_negotiation() {
    let mut w = in_shop();
    let dagger = object(&w, "dagger");
    let player = w.player_id();
    let set_presence = |w: &mut World, score: u8| {
        let me = w.state.actors.get_mut(&player).expect("the player");
        let mut scores = me.stats.scores();
        scores[Stat::Presence] = score;
        me.stats = Stats::new(scores, scores);
    };
    set_presence(&mut w, 10);
    let plain = price(&w, &dagger);
    set_presence(&mut w, 18);
    let charming = price(&w, &dagger);
    set_presence(&mut w, 4);
    let off_putting = price(&w, &dagger);
    assert!(
        charming < plain && plain < off_putting,
        "{charming} {plain} {off_putting}"
    );
    set_presence(&mut w, 10);
    let presence_free = price(&w, &dagger);
    let negotiation = w.content().skill_id("negotiation").expect("negotiation");
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.skills = crate::skills::Skills::default();
    me.skills.add(negotiation, 100);
    let haggling = price(&w, &dagger);
    assert!(haggling < presence_free, "{haggling} {presence_free}");
    // Perception asks the same.
    assert_eq!(w.perception().price_tag(DAGGER, &dagger), Some(haggling));
}

/// Prices read Presence as every rule does (#2583): a ring of the Lion worn raises it, stat
/// damage lowers it, and the keeper's price follows both.
#[test]
fn prices_follow_presence_from_items_and_damage() {
    use crate::magic::{Affix, Magic, Rarity};
    let mut w = in_shop();
    let dagger = object(&w, "dagger");
    let player = w.player_id();
    let content = w.content().clone();
    let set_presence = |w: &mut World, score: u8| {
        let me = w.state.actors.get_mut(&player).expect("the player");
        let mut scores = me.stats.scores();
        scores[Stat::Presence] = score;
        me.stats = Stats::new(scores, scores);
    };
    set_presence(&mut w, 10);
    let plain = price(&w, &dagger);
    set_presence(&mut w, 14);
    let charming = price(&w, &dagger);
    assert!(charming < plain, "{charming} {plain}");
    // Back to 10, a ring of the Lion (+4 Presence) on a finger: as charming as a 14.
    set_presence(&mut w, 10);
    let ring = content.object_id("iron_ring").expect("iron ring");
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 30,
        affixes: vec![Affix {
            id: "of_the_lion".into(),
            tier: 6,
            value: 4,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    (magic.check(content.object(ring), &content)).expect("a valid ring");
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.inventory.push(Stack::with_magic(ring, 1, magic));
    let slot = content.slot_id("left_ring").expect("left ring");
    me.equipment.put(&[slot], me.inventory.len() - 1);
    assert_eq!(price(&w, &dagger), charming);
    // The ring off, 4 points of Presence damage: as off-putting as a 6.
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.equipment = Default::default();
    assert!(!me.damage.take(Stat::Presence, 4, 10));
    let drained = price(&w, &dagger);
    set_presence(&mut w, 6);
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.damage = Default::default();
    assert_eq!(drained, price(&w, &dagger));
    assert!(plain < drained, "{plain} {drained}");
}

#[test]
fn shops_save_replay_and_hash() {
    // Into the shop for the dagger, a scroll sold; out of the door unpaid, turned back; then
    // paid and out in one action.
    let actions =
        format!("{INTO_SHOP} move:E move:NE pickup move:SW sell:c move:W move:W move:W pay:W");
    let mut w = courtyard();
    let mut replay = Replay::new(&w);
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(w.player_pos(), DOOR, "paid and out");
    assert!(shop(&w).unpaid.is_empty());
    assert!(said(&w, "Grimbold steps into your way: you haven't paid."));
    let (again, divergence) = replay.play(content()).expect("plays");
    assert!(divergence.is_none(), "the replay verifies");
    assert_eq!(again.state_hash(), w.state_hash());
    let bytes = crate::save::encode_state(w.state(), w.fingerprint());
    let loaded = crate::save::decode(&bytes, content()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(loaded.state().current().shops, w.state().current().shops);
    // Being turned back lands the same every time.
    let mut a = courtyard();
    let mut b = courtyard();
    let theft = format!("{INTO_SHOP} move:E move:NE pickup move:SW move:W move:W wait*3");
    apply(&mut a, &theft);
    apply(&mut b, &theft);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn level_files_mark_shops_with_known_kinds_and_posts() {
    let level = |shop: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(
            "levels/test_shop.toml",
            &format!(
                "name = \"T\"\nmap = '''\n#######\n#@....#\n#.....#\n#######\n'''\n\
                 [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n{shop}"
            ),
        );
        Content::load(&files)
    };
    let shop = |kind: &str, area: &str, post: &str| {
        format!("[[shop]]\nkind = \"{kind}\"\nkeeper = \"Hilda\"\narea = {area}\npost = {post}\n")
    };
    let ok = level(&shop("armourer", "[2, 1, 5, 2]", "[5, 1]")).expect("valid");
    let template = ok.level("test_shop").expect("the level");
    assert_eq!(template.shops.len(), 1);
    assert!(template.creatures.iter().any(|c| c.pos == Pos::new(5, 1)));
    for (text, why) in [
        (
            shop("tailor", "[2, 1, 5, 2]", "[5, 1]"),
            "unknown kind `tailor`",
        ),
        (shop("armourer", "[2, 1, 9, 2]", "[5, 1]"), "inside the map"),
        (shop("armourer", "[2, 1, 5, 2]", "[1, 2]"), "`post`"),
        (shop("armourer", "[1, 1, 5, 2]", "[1, 1]"), "`post`"),
        (
            format!(
                "{}{}",
                shop("armourer", "[2, 1, 3, 2]", "[3, 1]"),
                shop("fletcher", "[3, 1, 5, 2]", "[5, 1]")
            ),
            "overlaps",
        ),
    ] {
        let err = level(&text).expect_err(&text);
        assert!(err.message.contains(why), "{why}: {}", err.message);
    }
    let mut files = ContentFiles::builtin();
    files.remove("data/shops.toml");
    let err = Content::load(&files).expect_err("the courtyard has a shop");
    assert!(err.message.contains("data/shops.toml"), "{}", err.message);
}

#[test]
fn generated_shops_are_kept_by_their_keepers() {
    // The first Depths with an alchemist's on their first level (searched for: a change to the
    // generators moves which seed has one).
    let w = (0..100)
        .map(|seed| World::new(content(), "depths", Some(seed)).expect("depths"))
        .find(|w| {
            (w.state.current().shops.first())
                .is_some_and(|s| shops(w).get(s.kind).id == "alchemist")
        })
        .expect("an alchemist's within a hundred seeds");
    let shop = shop(&w);
    let def = shops(&w).get(shop.kind);
    assert_eq!(def.id, "alchemist");
    let keeper = &w.state.actors[&shop.keeper];
    assert_eq!((keeper.pos, keeper.level.as_str()), (shop.post, "depths:1"));
    assert_eq!(w.content().creature(keeper.creature).id, "shopkeeper");
    assert!(!keeper.equipment.is_empty(), "armed and armoured");
    assert_eq!(shop.exits.len(), 1, "its one door: {:?}", shop.exits);
    let goods = (w.state.current().objects.iter()).filter(|(p, _)| shop.contains(**p));
    assert!(goods.count() >= usize::from(def.items.0));
}

#[test]
fn a_shops_keeper_is_immune_to_wriggling_past() {
    let mut w = in_shop();
    let keeper = keeper(&w);
    apply(&mut w, "move:E move:NE pickup move:SW move:W");
    assert_eq!(w.player_pos(), FRONT);
    // Grimbold stands in the door, and the player is the best wriggler there is.
    w.state.actors.get_mut(&keeper).expect("keeper").pos = DOOR;
    let id = w.content().skill_id("escape_artist").expect("skill");
    let skills = &mut w.player_mut().skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != id).collect();
    all.push((
        id,
        crate::skills::Trained {
            value: 200,
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    // A keeper is immune: the refusal stands, with no time, no draw, and no mark.
    for dir in ["move:W", "move:N"] {
        w.state.actors.get_mut(&keeper).expect("keeper").pos =
            if dir == "move:W" { DOOR } else { POST };
        for _ in 0..30 {
            let rng = (draws(&w), w.state.training.clone());
            let out = apply(&mut w, dir);
            assert!(!out.took_turn, "{dir}");
            assert_eq!(last(&w), "Grimbold doesn't budge.");
            assert_eq!(w.player_pos(), FRONT);
            assert_eq!((draws(&w), w.state.training.clone()), rng);
            assert_eq!(shop(&w).status, ShopStatus::Open, "no theft");
            assert_eq!(shop(&w).unpaid.len(), 1, "still owed");
        }
    }
    let trained = w.state.player().skills.get(id).expect("trained");
    assert_eq!(trained.marks, 0);
}

#[test]
fn a_warned_debtors_run_stops_at_the_door() {
    // A run, or one to the stairs, never carries a warned debtor out unasked (#2669).
    for run in ["run:W", "run:>"] {
        let mut w = courtyard();
        apply(&mut w, BROKE_DEBTOR);
        // The lantern picked up again, so nothing on the floor stops the run before the door.
        apply(&mut w, "move:W pickup move:E move:E");
        apply(&mut w, run);
        assert!(
            shop(&w).contains(w.player_pos()),
            "{run}: still in the shop"
        );
        assert_eq!(shop(&w).status, ShopStatus::Open, "{run}: no theft");
        assert!(!said(&w, "Stop, thief!"), "{run}");
        // A step of their own still walks out.
        apply(&mut w, &"move:W ".repeat(3));
        assert_eq!(shop(&w).status, ShopStatus::Outraged, "{run}: then theft");
    }
}
