//! Shops in play: greeting, prices, buying and paying, putting back, selling,
//! theft, an attacked or dead keeper, saves, replays, and generated shops.

use super::shop::pushed_back;
use crate::action::{Positions, letter, parse_actions};
use crate::content::Shops;
use crate::messages::english_arg;
use crate::object::Stack;
use crate::perception::Sale;
use crate::replay::Replay;
use crate::stats::{Stat, Stats};
use crate::test_support::{
    Rolled, builtin as content, draws, last_text as last, rig_blow, rig_level, scene,
};
use crate::world::*;

/// The shop's door, the cell inside it, and where Grimbold stands.
const DOOR: Pos = Pos::new(53, 14);
const FRONT: Pos = Pos::new(54, 14);
const POST: Pos = Pos::new(54, 13);
/// The cell outside the door, on the path.
const OUTSIDE: Pos = Pos::new(52, 14);
/// Where a debtor turned back at the door lands: a step back in.
const TURNED_BACK: Pos = Pos::new(55, 14);
/// Goods on the shop floor.
const DAGGER: Pos = Pos::new(56, 13);
const SWORD: Pos = Pos::new(58, 13);
/// The angelica root on the shop floor, the strips of dried meat, and the rope.
const ROOT: Pos = Pos::new(60, 14);
const MEAT: Pos = Pos::new(62, 15);
const ROPE: Pos = Pos::new(60, 15);
/// Inside the hut's east wall, and the wall cell a test opens (as a wall dug open would).
const EAST_END: Pos = Pos::new(62, 14);
const HOLE: Pos = Pos::new(63, 14);

/// Into the shop: a purse of 60 gold (b) and a scroll of light (c) beside the lantern (a), the
/// player put inside by the door, and the door opened (as walking in would leave it).
const IN_SHOP: &str = "wish:gold_coin:60 wish:scroll_of_light goto:54,14 open:W";

/// A debtor: in the shop with no purse, the dried meat eaten where it lies (5 gold
/// owed), the lantern sold (1 gold), paying refused, and out of the door: the keeper turns them
/// back with a warning.
const BROKE_DEBTOR: &str = "goto:54,14 open:W goto:62,15 eat:floor:a goto:54,14 sell:a pay move:W";

fn courtyard() -> World {
    World::new(content(), "courtyard", None).expect("courtyard")
}

/// The courtyard with the player in Grimbold's General Store ([`IN_SHOP`]), on `FRONT`,
/// carrying their lantern (a), 60 gold (b), and a scroll of light (c).
pub(super) fn in_shop() -> World {
    let mut w = courtyard();
    apply(&mut w, IN_SHOP);
    assert_eq!(w.player_pos(), FRONT, "in the shop");
    w
}

/// [`in_shop`] with the player carrying what lay on `at` (unpaid), put back on `FRONT`.
fn holding(at: Pos) -> World {
    let mut w = in_shop();
    apply(&mut w, &format!("goto:{},{} pickup goto:54,14", at.x, at.y));
    assert!(!shop(&w).unpaid.is_empty(), "owing for it");
    w
}

/// The broke debtor turned back and warned ([`BROKE_DEBTOR`]).
fn warned_debtor() -> World {
    let mut w = courtyard();
    apply(&mut w, BROKE_DEBTOR);
    assert_eq!(w.player_pos(), TURNED_BACK, "turned back one step");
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
    w.content().shops()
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

/// The pack letter of the first stack of `id` the player carries.
fn carried_letter(w: &World, id: &str) -> char {
    let object = object(w, id).object;
    let i = (w.perception().inventory().iter())
        .position(|s| s.object == object)
        .expect("carried");
    letter(i).expect("a letter")
}

/// Puts the player inside the hut's east wall, opens the wall beside them (as a wall dug open
/// would), and steps out through it.
fn out_through_the_wall(w: &mut World) {
    apply(w, "goto:62,14");
    assert_eq!(w.player_pos(), EAST_END);
    let floor = w.content().terrain_id("plank_floor").expect("plank floor");
    w.set_terrain(HOLE, floor);
    apply(w, "move:E");
    assert_eq!(w.player_pos(), HOLE);
}

/// The player's Presence score, set as base and current.
fn set_presence(w: &mut World, score: u8) {
    let content = w.content.clone();
    let player = w.player_id();
    let me = w.state.actors.get_mut(&player).expect("the player");
    let mut scores = me.stats.scores();
    scores[Stat::Presence] = score;
    me.edit(&content).stats = Stats::new(scores, scores);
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
fn the_keeper_keeps_its_post() {
    let mut w = in_shop();
    // Next to the door the keeper does not make way (as an NPC who keeps its post).
    let out = apply(&mut w, "move:N");
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), FRONT);
    assert_eq!(last(&w), "Grimbold doesn't budge.");
}

#[test]
fn the_keeper_talks_trade_by_its_name() {
    let mut w = in_shop();
    apply(&mut w, "chat:N");
    assert!(
        last(&w).starts_with("Grimbold says: \"Look around, take your time."),
        "{}",
        last(&w)
    );
}

#[test]
fn entering_the_shop_greets_with_its_sign() {
    let mut w = courtyard();
    apply(&mut w, "goto:52,14 open:E move:E");
    assert_eq!(w.player_pos(), DOOR);
    assert!(
        !said(&w, "Welcome to Grimbold's General Store!"),
        "not in yet"
    );
    apply(&mut w, "move:E");
    assert_eq!(w.player_pos(), FRONT);
    assert_eq!(last(&w), "Welcome to Grimbold's General Store!");
}

#[test]
fn the_greeting_reads_the_same_once_loaded() {
    // The sign is kept by its key.
    let mut w = courtyard();
    apply(&mut w, "goto:52,14 open:E move:E move:E");
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert!(said(&loaded, "Welcome to Grimbold's General Store!"));
}

#[test]
fn inside_the_shop_it_is_seen_with_its_sign_and_keeper() {
    let w = in_shop();
    let view = w.perception();
    let here = view.shop_here().expect("in the shop");
    assert_eq!(
        (
            english_arg(w.content(), &here.sign(), "bare"),
            here.keeper()
        ),
        ("Grimbold's General Store".into(), "Grimbold")
    );
}

#[test]
fn goods_inside_show_their_price_and_nothing_outside_is_for_sale() {
    let w = in_shop();
    let dagger = object(&w, "dagger");
    let asked = price(&w, &dagger);
    assert!(asked > 0);
    let view = w.perception();
    assert_eq!(view.price_tag(DAGGER, &dagger), Some(asked));
    assert_eq!(view.price_tag(DOOR, &dagger), None);
}

#[test]
fn stepping_on_goods_says_their_price() {
    let mut w = in_shop();
    let asked = price(&w, &object(&w, "dagger"));
    apply(&mut w, "goto:55,14 move:NE");
    assert_eq!(w.player_pos(), DAGGER);
    assert_eq!(
        last(&w),
        format!("You see here a dagger (for sale, {asked} gold).")
    );
}

#[test]
fn picking_up_goods_puts_them_on_the_bill() {
    let mut w = in_shop();
    let asked = price(&w, &object(&w, "dagger"));
    apply(&mut w, "goto:56,13 pickup");
    assert_eq!(
        last(&w),
        format!("You pick up a dagger (unpaid, {asked} gold).")
    );
    assert_eq!(shop(&w).unpaid, [object(&w, "dagger")]);
    let item = w.perception().inventory().len() - 1;
    assert_eq!(w.perception().unpaid()[item], Some(asked));
    assert_eq!(w.perception().shop_here().map(|s| s.owed()), Some(asked));
}

#[test]
fn the_inventory_dump_says_what_is_unpaid() {
    let w = holding(DAGGER);
    let asked = price(&w, &object(&w, "dagger"));
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Inventory);
    let unpaid = format!("a dagger (+0 hit, 1d4, range 5) (unpaid, {asked} gold)");
    assert!(rows.iter().any(|r| r.contains(&unpaid)), "{rows:?}");
}

#[test]
fn the_json_dump_says_the_shop_and_what_is_unpaid() {
    let w = holding(DAGGER);
    let asked = price(&w, &object(&w, "dagger"));
    let item = w.perception().inventory().len() - 1;
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["shop"]["keeper"], "Grimbold");
    assert_eq!(json["shop"]["owed"], asked);
    assert_eq!(json["inventory"][item]["unpaid"], asked);
}

#[test]
fn paying_settles_the_bill_at_no_time() {
    let mut w = holding(DAGGER);
    let (player, keeper) = (w.player_id(), keeper(&w));
    let (purse, till) = (gold(&w, player), gold(&w, keeper));
    let asked = price(&w, &object(&w, "dagger"));
    let item = w.perception().inventory().len() - 1;
    let time = w.time();
    let paid = apply(&mut w, "pay");
    assert_eq!((paid.took_turn, w.time()), (false, time));
    assert_eq!(last(&w), format!("You pay Grimbold {asked} gold."));
    assert_eq!(gold(&w, player), purse - asked);
    assert_eq!(gold(&w, keeper), till + asked);
    assert!(shop(&w).unpaid.is_empty());
    assert_eq!(w.perception().unpaid()[item], None);
}

#[test]
fn paying_owing_nothing_says_so() {
    let mut w = in_shop();
    apply(&mut w, "pay");
    assert_eq!(last(&w), "You owe Grimbold nothing.");
    assert_eq!(gold(&w, w.player_id()), 60);
}

#[test]
fn goods_paid_for_leave_with_the_player() {
    let mut w = holding(DAGGER);
    let (player, keeper) = (w.player_id(), keeper(&w));
    apply(&mut w, "pay move:W");
    assert_eq!(w.player_pos(), DOOR);
    assert_eq!(shop(&w).status, ShopStatus::Open);
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
}

#[test]
fn paying_without_enough_gold_pays_nothing() {
    let mut w = holding(SWORD);
    let asked = price(&w, &object(&w, "short_sword"));
    assert!(asked > 60, "the sword costs more than the purse holds");
    apply(&mut w, "pay");
    assert_eq!(
        last(&w),
        format!("You owe Grimbold {asked} gold, but you have only 60.")
    );
    assert_eq!(gold(&w, w.player_id()), 60);
    assert_eq!(shop(&w).unpaid, [object(&w, "short_sword")]);
}

#[test]
fn dropping_unpaid_goods_in_the_shop_puts_them_back_for_sale() {
    let mut w = holding(SWORD);
    let sword = object(&w, "short_sword");
    let asked = price(&w, &sword);
    let drop = format!("drop:{}", carried_letter(&w, "short_sword"));
    let put = apply(&mut w, &drop);
    assert!(put.took_turn, "putting back is dropping");
    assert_eq!(last(&w), "You put back a short sword.");
    assert!(shop(&w).unpaid.is_empty());
    assert_eq!(w.perception().objects(FRONT), std::slice::from_ref(&sword));
    assert_eq!(w.perception().price_tag(FRONT, &sword), Some(asked));
}

#[test]
fn dropping_ones_own_hears_an_offer_below_the_price_and_keeps_it() {
    let mut w = in_shop();
    let scroll = object(&w, "scroll_of_light");
    // Not yet read, so known by its label.
    let named = w.lore().describe(&scroll);
    assert!(named.starts_with("a scroll labelled "), "{named}");
    let f = favour(w.content(), shops(&w), w.state.player());
    let offer = shops(&w).offer(w.content(), shop(&w).kind, &scroll, f);
    assert!(offer > 0 && offer < price(&w, &scroll));
    assert_eq!(
        w.perception().sale(&Positions::of([2])),
        Some(Sale {
            offer,
            stacks: vec![scroll.clone()]
        })
    );
    let dropped = apply(&mut w, "drop:c");
    assert!(!dropped.took_turn);
    assert_eq!(
        last(&w),
        format!("Grimbold offers {offer} gold for {named}.")
    );
    assert_eq!(w.perception().inventory().len(), 3);
}

#[test]
fn nobody_buys_the_currency() {
    let mut w = in_shop();
    assert_eq!(w.perception().sale(&Positions::of([1])), None);
    apply(&mut w, "drop:b");
    assert_eq!(last(&w), "Grimbold has no use for 60 gold coins.");
    apply(&mut w, "sell:b");
    assert_eq!(last(&w), "Grimbold has no use for 60 gold coins.");
    assert_eq!(gold(&w, w.player_id()), 60);
}

#[test]
fn selling_takes_the_item_for_the_offer_in_a_drops_time() {
    let mut w = in_shop();
    let (player, keeper) = (w.player_id(), keeper(&w));
    let (purse, till) = (gold(&w, player), gold(&w, keeper));
    let scroll = object(&w, "scroll_of_light");
    let named = w.lore().describe(&scroll);
    let f = favour(w.content(), shops(&w), w.state.player());
    let offer = shops(&w).offer(w.content(), shop(&w).kind, &scroll, f);
    let sold = apply(&mut w, "sell:c");
    assert!(sold.took_turn);
    assert_eq!(
        last(&w),
        format!("You sell {named} to Grimbold for {offer} gold.")
    );
    assert_eq!(gold(&w, player), purse + offer);
    assert_eq!(gold(&w, keeper), till - offer);
    assert_eq!(w.perception().objects(FRONT), std::slice::from_ref(&scroll));
}

#[test]
fn what_is_sold_is_for_sale_like_the_rest() {
    let mut w = in_shop();
    let scroll = object(&w, "scroll_of_light");
    apply(&mut w, "sell:c");
    assert_eq!(
        w.perception().price_tag(FRONT, &scroll),
        Some(price(&w, &scroll))
    );
}

#[test]
fn outside_a_shop_there_is_nobody_to_sell_to() {
    let mut w = in_shop();
    apply(&mut w, "goto:52,14 sell:a");
    assert_eq!(w.player_pos(), OUTSIDE);
    assert_eq!(last(&w), "There is nobody here to sell to.");
}

#[test]
fn leaving_by_the_door_owing_is_seen_before_the_step() {
    let w = holding(DAGGER);
    assert_eq!(shop(&w).exits, [DOOR], "the hut's one way out");
    let owed = price(&w, &object(&w, "dagger"));
    let view = w.perception();
    let (seen, n) = view.owed_on_leaving(DOOR).expect("leaving owes");
    assert_eq!((seen.is_exit(DOOR), n), (true, owed));
    assert!(view.owed_on_leaving(TURNED_BACK).is_none(), "still inside");
}

#[test]
fn walking_out_of_the_door_owing_is_turned_back_one_step() {
    let mut w = holding(DAGGER);
    let (player, keeper) = (w.player_id(), keeper(&w));
    // Grimbold steps into the way: a step back, the other way, in a step's time.
    let time = w.time();
    let out = apply(&mut w, "move:W");
    assert!(out.took_turn);
    assert!(w.time() > time);
    assert_eq!(w.player_pos(), TURNED_BACK);
    assert_eq!(last(&w), "Grimbold steps into your way: you haven't paid.");
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft");
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
    assert_eq!(shop(&w).unpaid, [object(&w, "dagger")], "still owed");
}

#[test]
fn a_debtor_is_pushed_the_other_way_else_to_the_nearest_free_cell_else_nowhere() {
    // A floor of three by three, the door west of its middle row.
    let corners = (Pos::new(1, 1), Pos::new(3, 3));
    let door = Pos::new(0, 2);
    let all: &[Pos] = &[];
    for (from, taken, land) in [
        (Pos::new(1, 2), all, Pos::new(2, 2)),
        // The other way is a wall, or taken: the first in row order of the nearest.
        (Pos::new(1, 3), all, Pos::new(1, 2)),
        (Pos::new(1, 2), &[Pos::new(2, 2)], Pos::new(1, 1)),
    ] {
        let free = |p: Pos| !taken.contains(&p);
        assert_eq!(pushed_back(corners, (from, door), free), land, "{from:?}");
    }
    let here = Pos::new(1, 2);
    assert_eq!(pushed_back(corners, (here, door), |_| false), here);
}

#[test]
fn paying_and_leaving_is_one_action() {
    let mut w = holding(DAGGER);
    let (player, keeper) = (w.player_id(), keeper(&w));
    let owed = price(&w, &object(&w, "dagger"));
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
    let mut w = holding(SWORD);
    let out = apply(&mut w, "pay:W");
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), FRONT, "no step without paying");
    assert!(last(&w).starts_with("You owe Grimbold"), "{}", last(&w));
}

#[test]
fn turned_back_with_nowhere_to_go_the_player_stays() {
    // A shop of two cells, the keeper on one: the player, on the other, has nowhere to go.
    let mut w = scene("####\n#@.#\n#+##\n#..#\n####")
        .level(
            "[[shop]]\nkind = \"weaponsmith\"\nkeeper = \"Orvald\"\narea = [1, 1, 2, \
1]\npost = [2, 1]",
        )
        .legend('@', "objects = [\"dagger\"]")
        .start("hp = 100")
        .world();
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
fn leaving_any_other_way_owing_is_theft() {
    let mut w = holding(DAGGER);
    let (player, keeper) = (w.player_id(), keeper(&w));
    out_through_the_wall(&mut w);
    assert!(said(
        &w,
        "You leave without paying. \"Stop, thief!\" shouts Grimbold."
    ));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    assert!(shop(&w).unpaid.is_empty(), "the dagger is stolen now");
    assert_eq!(w.stance(player, keeper), Stance::Hostile);
}

#[test]
fn a_hole_in_the_wall_is_seen_as_no_way_out() {
    let mut w = holding(DAGGER);
    let floor = w.content().terrain_id("plank_floor").expect("plank floor");
    w.set_terrain(HOLE, floor);
    let view = w.perception();
    let (seen, _) = view.owed_on_leaving(HOLE).expect("leaving owes");
    assert!(!seen.is_exit(HOLE));
}

#[test]
fn an_outraged_keeper_trades_no_more() {
    let mut w = holding(DAGGER);
    out_through_the_wall(&mut w);
    // No greeting, no prices.
    assert!(w.perception().shop_at(SWORD).is_none());
}

#[test]
fn an_outraged_keeper_comes_after_the_thief() {
    let mut w = holding(DAGGER);
    let keeper = keeper(&w);
    out_through_the_wall(&mut w);
    apply(&mut w, "wait");
    assert_ne!(w.state.actors[&keeper].pos, POST, "it went for the thief");
}

#[test]
fn unpaid_goods_are_not_thrown() {
    let mut w = holding(DAGGER);
    let thrown = apply(&mut w, "throw:d:58,14");
    assert!(!thrown.took_turn);
    assert_eq!(last(&w), "You have not paid for a dagger.");
    assert_eq!(shop(&w).unpaid, [object(&w, "dagger")]);
}

/// Working them would make them other goods than the bill's, so neither an anvil nor a knife may.
#[test]
fn unpaid_goods_are_neither_tempered_nor_whittled() {
    let mut w = in_shop();
    let content = w.content.clone();
    let anvil = content.terrain_id("anvil").expect("anvil");
    w.set_terrain(FRONT.step(Dir::E), anvil);
    let woodcraft = content.skill_id("woodcraft").expect("woodcraft");
    w.edit_player().skills.add(woodcraft, 10);
    let goods = ["dagger", "short_bow"].map(|id| object(&w, id));
    apply(&mut w, "wish:knife");
    for (stack, work) in goods.iter().zip(["temper", "whittle"]) {
        let at = w.edit_player().inventory.push(stack.clone(), &content);
        w.state.current_mut().shops[0].unpaid.push(stack.clone());
        let out = apply(
            &mut w,
            &format!("{work}:{}", crate::action::position_text(at)),
        );
        assert!(!out.took_turn, "{work}");
        let name = stack.describe(&content);
        assert_eq!(last(&w), format!("You have not paid for {name}."));
    }
}

/// The dagger, paid for, thrown at Grimbold with the throw rigged to come to `rolled`.
fn dagger_thrown_at_the_keeper(rolled: Rolled) -> World {
    let mut w = holding(DAGGER);
    apply(&mut w, "pay");
    let (player, keeper) = (w.player_id(), keeper(&w));
    rig_blow(&mut w, (player, keeper), rolled);
    apply(&mut w, "throw:d:54,13");
    w
}

#[test]
fn a_throw_that_misses_the_keeper_outrages_him() {
    let w = dagger_thrown_at_the_keeper(Rolled::Miss);
    assert!(said(&w, "\"You will pay for that!\" shouts Grimbold."));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    assert_eq!(w.stance(w.player_id(), keeper(&w)), Stance::Hostile);
}

#[test]
fn a_throw_that_hits_the_keeper_outrages_him() {
    let w = dagger_thrown_at_the_keeper(Rolled::Hit);
    assert!(said(&w, "\"You will pay for that!\" shouts Grimbold."));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
    assert_eq!(w.stance(w.player_id(), keeper(&w)), Stance::Hostile);
}

#[test]
fn unpaid_food_eaten_stays_on_the_bill() {
    let mut w = in_shop();
    let root = object(&w, "angelica_root");
    let asked = price(&w, &root);
    apply(&mut w, "goto:60,14 pickup");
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
    // Gone from the pack, still on the bill.
    assert_eq!(shop(&w).unpaid, [root]);
    assert!(w.perception().unpaid().iter().all(Option::is_none));
}

/// The angelica root picked up and eaten unpaid, the player back on `FRONT`.
fn root_eaten_unpaid() -> World {
    let mut w = in_shop();
    apply(&mut w, "goto:60,14 pickup eat:d goto:54,14");
    w
}

#[test]
fn food_eaten_unpaid_is_owed_on_leaving_and_turns_the_player_back() {
    let mut w = root_eaten_unpaid();
    let asked = price(&w, &object(&w, "angelica_root"));
    assert_eq!(
        w.perception().owed_on_leaving(DOOR).map(|(_, o)| o),
        Some(asked)
    );
    apply(&mut w, "move:W");
    assert_eq!(w.player_pos(), TURNED_BACK, "turned back one step");
    assert_eq!(last(&w), "Grimbold steps into your way: you haven't paid.");
}

#[test]
fn food_eaten_and_paid_for_lets_the_player_out() {
    let mut w = root_eaten_unpaid();
    let asked = price(&w, &object(&w, "angelica_root"));
    apply(&mut w, "pay");
    assert_eq!(last(&w), format!("You pay Grimbold {asked} gold."));
    assert!(shop(&w).unpaid.is_empty());
    apply(&mut w, "move:W");
    assert_eq!(w.player_pos(), DOOR);
    assert_eq!(shop(&w).status, ShopStatus::Open);
}

#[test]
fn food_bought_and_paid_for_is_eaten_owing_nothing() {
    let mut w = in_shop();
    let meat = Stack::new(object(&w, "dried_meat").object, 6);
    let for_meat = price(&w, &meat);
    apply(&mut w, "goto:62,15 pickup pay");
    assert_eq!(w.player_pos(), MEAT);
    assert_eq!(last(&w), format!("You pay Grimbold {for_meat} gold."));
    apply(&mut w, "eat:d");
    assert!(said(&w, "You eat the strip of dried meat."));
    assert!(!said(&w, "Grimbold says"));
    assert!(shop(&w).unpaid.is_empty());
}

#[test]
fn food_eaten_off_the_shop_floor_is_bought_with_the_rest() {
    // A rope picked up unpaid, then the angelica root eaten where it lies.
    let mut w = in_shop();
    let (root, rope) = (object(&w, "angelica_root"), object(&w, "rope"));
    let (for_root, for_rope) = (price(&w, &root), price(&w, &rope));
    apply(&mut w, "goto:60,15 pickup goto:60,14 eat:floor:a");
    assert!(said(
        &w,
        &format!(
            "Grimbold says: \"You eat it, you buy it: {for_root} gold for the angelica root.\" \
             You owe Grimbold {} gold.",
            for_rope + for_root
        )
    ));
    assert!(w.state.current().objects_at(ROOT).is_empty());
    assert!(w.state.current().objects_at(ROPE).is_empty());
    assert_eq!(shop(&w).unpaid, [rope, root]);
}

#[test]
fn walking_out_owing_for_food_eaten_off_the_floor_is_theft() {
    let mut w = in_shop();
    apply(&mut w, "goto:60,14 eat:floor:a");
    out_through_the_wall(&mut w);
    assert!(said(
        &w,
        "You leave without paying. \"Stop, thief!\" shouts Grimbold."
    ));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
}

#[test]
fn a_debtor_who_cannot_pay_is_warned_at_the_door() {
    let w = warned_debtor();
    let (player, keeper) = (w.player_id(), keeper(&w));
    assert!(said(&w, "You owe Grimbold 5 gold, but you have only 1."));
    // The eaten meat cannot be put back.
    assert_eq!(
        last(&w),
        "Grimbold steps into your way: \"Pay or put it back. Walk out again and you're a thief!\""
    );
    assert!(shop(&w).warned);
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft yet");
    assert_eq!(w.stance(player, keeper), Stance::Neutral);
    assert!(w.perception().shop_here().expect("in the shop").warned());
}

#[test]
fn a_warned_debtor_walking_out_again_is_a_thief() {
    let mut w = warned_debtor();
    let (player, keeper) = (w.player_id(), keeper(&w));
    apply(&mut w, "goto:54,14");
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
}

/// The short sword picked up, too dear for the purse, and the player turned back and warned.
fn warned_over_the_sword() -> World {
    let mut w = holding(SWORD);
    apply(&mut w, "move:W");
    assert_eq!(w.player_pos(), TURNED_BACK, "turned back");
    assert!(shop(&w).warned, "short of gold: warned");
    w
}

#[test]
fn putting_back_what_cannot_be_paid_for_clears_the_debt_and_the_warning() {
    let mut w = warned_over_the_sword();
    let drop = format!("drop:{}", carried_letter(&w, "short_sword"));
    apply(&mut w, &drop);
    assert_eq!(last(&w), "You put back a short sword.");
    assert!(shop(&w).unpaid.is_empty());
    assert!(!shop(&w).warned);
}

#[test]
fn owing_nothing_after_putting_back_the_player_walks_out() {
    let mut w = warned_over_the_sword();
    let drop = format!("drop:{}", carried_letter(&w, "short_sword"));
    apply(&mut w, &drop);
    apply(&mut w, "goto:54,14 move:W");
    assert_eq!(w.player_pos(), DOOR, "out, owing nothing");
    assert_eq!(shop(&w).status, ShopStatus::Open);
    assert!(!said(&w, "Stop, thief!"));
}

#[test]
fn a_debtor_with_the_gold_is_turned_back_every_time_and_never_warned() {
    let mut w = holding(DAGGER);
    for _ in 0..3 {
        apply(&mut w, "move:W");
        assert_eq!(w.player_pos(), TURNED_BACK, "turned back");
        assert_eq!(last(&w), "Grimbold steps into your way: you haven't paid.");
        assert!(!shop(&w).warned, "no warning: they can pay");
        apply(&mut w, "move:W");
    }
    assert_eq!(shop(&w).status, ShopStatus::Open);
}

/// Plays `actions` from the courtyard's start, recording each, and checks that the replay
/// verifies to the same state; returns the world played.
fn replayed(actions: &str) -> World {
    let mut w = courtyard();
    let mut replay = Replay::new(&w);
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let (again, divergence) = replay.play(content()).expect("plays");
    assert!(divergence.is_none(), "the replay verifies");
    assert_eq!(again.state_hash(), w.state_hash());
    w
}

#[test]
fn a_debtors_walk_out_replays_exactly() {
    let w = replayed(&format!("{BROKE_DEBTOR} move:W*2 wait*2"));
    assert_eq!(shop(&w).status, ShopStatus::Outraged);
}

#[test]
fn a_warning_survives_a_save() {
    let warned = warned_debtor();
    let bytes = crate::save::encode_state(warned.state(), warned.fingerprint());
    let mut loaded = crate::save::decode(&bytes, content()).expect("loads");
    assert_eq!(loaded.state_hash(), warned.state_hash());
    assert!(shop(&loaded).warned);
    apply(&mut loaded, "move:W*2");
    assert_eq!(shop(&loaded).status, ShopStatus::Outraged);
}

#[test]
fn a_shop_visit_replays_exactly() {
    // The dagger taken, a scroll sold, turned back at the door, then paid and out in one action.
    let w = replayed(&format!(
        "{IN_SHOP} goto:56,13 pickup goto:54,14 sell:c move:W move:W pay:W"
    ));
    assert_eq!(w.player_pos(), DOOR, "paid and out");
    assert!(said(&w, "Grimbold steps into your way: you haven't paid."));
}

#[test]
fn a_shop_survives_a_save() {
    let w = holding(DAGGER);
    let bytes = crate::save::encode_state(w.state(), w.fingerprint());
    let loaded = crate::save::decode(&bytes, content()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(loaded.state().current().shops, w.state().current().shops);
}

#[test]
fn unpaid_missiles_are_not_shot_so_none_is_used_up() {
    let mut w = in_shop();
    apply(&mut w, "goto:56,15 pickup goto:58,15 pickup");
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

/// The shop with Grimbold killed by the player.
fn keeper_killed() -> World {
    let mut w = in_shop();
    let keeper = keeper(&w);
    super::slain::slain(&mut w, keeper);
    assert!(!w.state.actors.contains_key(&keeper), "Grimbold is dead");
    w
}

#[test]
fn a_dead_keepers_shop_is_abandoned_and_sells_nothing() {
    let w = keeper_killed();
    assert_eq!(shop(&w).status, ShopStatus::Abandoned);
    assert!(w.perception().shop_at(SWORD).is_none());
}

#[test]
fn a_dead_keepers_goods_are_free_to_take() {
    let mut w = keeper_killed();
    let sword = object(&w, "short_sword");
    assert_eq!(w.perception().price_tag(SWORD, &sword), None);
    apply(&mut w, "goto:58,13 pickup");
    assert!(shop(&w).unpaid.is_empty(), "no debt");
}

/// The shop with the player trained in Negotiation alone, under training stream `training`,
/// buying the dagger and paying for it: the Negotiation marks it leaves.
fn negotiation_marks_of_a_deal(training: crate::rng::Rng) -> Option<u8> {
    let mut w = in_shop();
    let content = w.content.clone();
    let negotiation = w.content().skill_id("negotiation").expect("negotiation");
    let me = w.player_mut();
    me.edit(&content).skills = crate::skills::Skills::default();
    me.edit(&content).skills.add(negotiation, 10);
    w.state.training = training;
    apply(&mut w, "goto:56,13 pickup pay");
    assert!(shop(&w).unpaid.is_empty(), "a deal made");
    (w.state.player().skills.get(negotiation)).map(|t| t.marks)
}

/// The first training stream under which the deal of [`negotiation_marks_of_a_deal`] marks
/// Negotiation (`marking`), or leaves it unmarked.
fn deal_stream(marking: bool) -> crate::rng::Rng {
    (0..1000u64)
        .map(crate::rng::Rng::training)
        .find(|t| (negotiation_marks_of_a_deal(t.clone()) > Some(0)) == marking)
        .expect("a stream")
}

#[test]
fn a_deal_whose_training_draw_comes_up_marks_negotiation() {
    assert_eq!(negotiation_marks_of_a_deal(deal_stream(true)), Some(1));
}

#[test]
fn a_deal_whose_training_draw_fails_leaves_negotiation_unmarked() {
    assert_eq!(negotiation_marks_of_a_deal(deal_stream(false)), Some(0));
}

#[test]
fn presence_lowers_and_raises_the_price() {
    let mut w = in_shop();
    let dagger = object(&w, "dagger");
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
}

/// The shop with the player at Presence 10, Negotiation at 100 or untrained.
fn haggler(trained: bool) -> World {
    let mut w = in_shop();
    let content = w.content.clone();
    set_presence(&mut w, 10);
    let negotiation = w.content().skill_id("negotiation").expect("negotiation");
    let me = w.player_mut();
    me.edit(&content).skills = crate::skills::Skills::default();
    if trained {
        me.edit(&content).skills.add(negotiation, 100);
    }
    w
}

#[test]
fn negotiation_lowers_the_price() {
    let (plain, haggling) = (haggler(false), haggler(true));
    let dagger = object(&plain, "dagger");
    assert!(price(&haggling, &dagger) < price(&plain, &dagger));
}

#[test]
fn perception_asks_the_price_the_store_does() {
    let w = haggler(true);
    let dagger = object(&w, "dagger");
    assert_eq!(
        w.perception().price_tag(DAGGER, &dagger),
        Some(price(&w, &dagger))
    );
}

/// Prices read Presence as every rule does: a ring of the Lion worn raises it, and the
/// keeper's price follows.
#[test]
fn a_presence_ring_worn_prices_as_the_score_it_gives() {
    use crate::magic::{Affix, Magic, Rarity};
    let mut w = in_shop();
    let dagger = object(&w, "dagger");
    let content = w.content().clone();
    set_presence(&mut w, 14);
    let charming = price(&w, &dagger);
    // Back to 10, a ring of the Lion (+4 Presence) on a finger: as charming as a 14.
    set_presence(&mut w, 10);
    assert!(
        price(&w, &dagger) > charming,
        "without the ring it is dearer"
    );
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
    let me = w.player_mut();
    let slot = content.slot_id("left_ring").expect("left ring");
    let mut edit = me.edit(&content);
    let at = edit
        .inventory
        .push(Stack::with_magic(ring, 1, magic), &content);
    edit.inventory.put_on(&[slot], at, &content);
    drop(edit);
    assert_eq!(price(&w, &dagger), charming);
}

/// Stat damage lowers Presence, and the keeper's price follows.
#[test]
fn presence_damage_prices_as_the_score_it_leaves() {
    let mut w = in_shop();
    let dagger = object(&w, "dagger");
    set_presence(&mut w, 6);
    let off_putting = price(&w, &dagger);
    // At 10, 4 points of Presence damage: as off-putting as a 6.
    set_presence(&mut w, 10);
    assert!(price(&w, &dagger) < off_putting, "undamaged it is cheaper");
    assert!(!w.edit_player().rare().damage.take(Stat::Presence, 4, 10));
    assert_eq!(price(&w, &dagger), off_putting);
}

#[test]
fn level_files_mark_shops_with_known_kinds_and_posts() {
    let level = |shop: &str| (scene("#######\n#@....#\n#.....#\n#######").level(shop)).load();
    let shop = |kind: &str, area: &str, post: &str| {
        format!("[[shop]]\nkind = \"{kind}\"\nkeeper = \"Hilda\"\narea = {area}\npost = {post}\n")
    };
    let ok = level(&shop("armourer", "[2, 1, 5, 2]", "[5, 1]")).expect("valid");
    let template = ok.level("scene").expect("the level");
    assert_eq!(template.shops.len(), 1);
    assert!(template.creatures.iter().any(|c| c.pos == Pos::new(5, 1)));
    for (text, why) in [
        (
            shop("tailor", "[2, 1, 5, 2]", "[5, 1]"),
            "unknown shop `tailor`",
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
}

/// The Depths begun on a seed whose first level has a shop (rigged: the generator decides it
/// over the whole floor's draws).
fn depths_with_a_shop() -> World {
    let content = content();
    let (seed, _) = rig_level(&content, ("showcase", "depths:1"), None, |_, level| {
        !level.shops.is_empty()
    });
    let w = World::new(content, "depths", Some(seed)).expect("depths");
    assert_eq!(w.state.current_level, "depths:1");
    w
}

#[test]
fn a_generated_shop_is_kept_by_an_armed_keeper_at_its_post() {
    let w = depths_with_a_shop();
    let shop = shop(&w);
    let keeper = &w.state.actors[&shop.keeper];
    assert_eq!((keeper.pos, keeper.level.as_str()), (shop.post, "depths:1"));
    assert_eq!(w.content().creature(keeper.creature).id, "shopkeeper");
    assert!(!keeper.equipment().is_empty(), "armed and armoured");
}

#[test]
fn a_generated_shop_has_one_door_and_at_least_its_least_goods() {
    let w = depths_with_a_shop();
    let shop = shop(&w);
    let def = shops(&w).get(shop.kind);
    assert_eq!(shop.exits.len(), 1, "its one door: {:?}", shop.exits);
    let goods = (w.state.current().objects.iter()).filter(|(p, _)| shop.contains(**p));
    assert!(goods.count() >= usize::from(def.items.0));
}

/// The player owing for the dagger on `FRONT`, the best wriggler there is, Grimbold put on
/// `at` (in the door, or at his post), and the move `dir` toward him, once. A keeper is
/// immune: the refusal stands, with no time, no draw, and no mark.
fn wriggle_past_the_keeper(at: Pos, dir: &str) {
    let mut w = holding(DAGGER);
    let keeper = keeper(&w);
    w.state.actors.get_mut(&keeper).expect("keeper").pos = at;
    let id = w.content().skill_id("escape_artist").expect("skill");
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != id).collect();
    all.push((
        id,
        crate::skills::Trained {
            value: 200,
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
    let rng = (draws(&w), w.state.training.clone());
    let out = apply(&mut w, dir);
    assert!(!out.took_turn);
    assert_eq!(last(&w), "Grimbold doesn't budge.");
    assert_eq!(w.player_pos(), FRONT);
    assert_eq!((draws(&w), w.state.training.clone()), rng);
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft");
    assert_eq!(shop(&w).unpaid.len(), 1, "still owed");
    let trained = w.state.player().skills.get(id).expect("trained");
    assert_eq!(trained.marks, 0);
}

#[test]
fn a_keeper_in_the_door_is_immune_to_wriggling_past() {
    wriggle_past_the_keeper(DOOR, "move:W");
}

#[test]
fn a_keeper_at_its_post_is_immune_to_wriggling_past() {
    wriggle_past_the_keeper(POST, "move:N");
}

/// The warned debtor with the lantern picked up again (so nothing on the floor stops a run
/// before the door) and two steps further in, then `run`: a run never carries a warned debtor
/// out unasked.
fn warned_debtors_run(run: &str) -> World {
    let mut w = warned_debtor();
    apply(&mut w, "goto:54,14 pickup goto:56,14");
    apply(&mut w, run);
    w
}

#[test]
fn a_warned_debtors_run_stops_at_the_door() {
    let w = warned_debtors_run("run:W");
    assert!(shop(&w).contains(w.player_pos()), "still in the shop");
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft");
    assert!(!said(&w, "Stop, thief!"));
}

#[test]
fn a_warned_debtors_run_to_the_stairs_stops_at_the_door() {
    let w = warned_debtors_run("run:>");
    assert!(shop(&w).contains(w.player_pos()), "still in the shop");
    assert_eq!(shop(&w).status, ShopStatus::Open, "no theft");
    assert!(!said(&w, "Stop, thief!"));
}

#[test]
fn whatever_carries_a_debtor_out_makes_a_thief() {
    type Leave = fn(&mut World);
    let ways: [(&str, Leave); 3] = [
        ("a teleport", |w| {
            let me = w.state.player;
            assert!(w.teleport(&[(me, OUTSIDE)], &mut Vec::new()));
        }),
        ("a blow that drives them", |w| {
            let me = w.state.player;
            assert_eq!(w.drive_back(me, Dir::W, &mut Vec::new()), Some(FRONT));
        }),
        ("another level", |w| {
            w.travel("gimmwic", None).expect("there")
        }),
    ];
    for (way, leave) in ways {
        let mut w = holding(DAGGER);
        leave(&mut w);
        let level = &w.state.levels["courtyard"];
        assert_eq!(level.shops[0].status, ShopStatus::Outraged, "{way}");
        assert!(level.shops[0].unpaid.is_empty(), "{way}");
        assert!(said(&w, "Stop, thief!"), "{way}");
    }
}

#[test]
fn a_teleport_within_the_shop_is_no_theft_and_one_into_it_is_greeted() {
    let mut w = holding(DAGGER);
    let me = w.state.player;
    w.teleport(&[(me, ROOT)], &mut Vec::new());
    assert!(shop(&w).is_open() && !shop(&w).unpaid.is_empty());
    let mut w = courtyard();
    w.teleport(&[(me, FRONT)], &mut Vec::new());
    assert!(said(&w, "Welcome to Grimbold's General Store!"));
}

/// Whether `action` asks a debtor first ([`crate::PerceptionView::owed_if_done`]).
fn asks(w: &World, action: &str) -> bool {
    let actions = parse_actions(action).expect("an action");
    w.perception().owed_if_done(&actions[0]).is_some()
}

#[test]
fn a_debtors_own_ways_out_ask_first() {
    let mut w = holding(DAGGER);
    apply(&mut w, "wish:scroll_of_blink wish:potion_of_blinking");
    let read = format!("read:{}", carried_letter(&w, "scroll_of_blink"));
    let drink = format!("eat:{}", carried_letter(&w, "potion_of_blinking"));
    let light = format!("read:{}", carried_letter(&w, "scroll_of_light"));
    // An unknown scroll or potion is a gamble; there are no stairs here, and no spell known.
    for action in [&read, &drink, "ascend", "descend", "use:blink", "wait"] {
        assert!(!asks(&w, action), "{action}");
    }
    apply(&mut w, "identify");
    crate::world::test_casters::learn(&mut w, "blink");
    w.player_mut().mana = 40;
    for (dir, action) in [(StairsDir::Up, "ascend"), (StairsDir::Down, "descend")] {
        w.state
            .current_mut()
            .record
            .stairs
            .push(crate::content::StairsLink {
                pos: FRONT,
                dir,
                to: Some("hub".into()),
                name: None,
            });
        assert!(asks(&w, action), "{action}");
        w.state.current_mut().record.stairs.pop();
    }
    let ways = [read.as_str(), &drink, "use:blink"];
    for action in ways {
        assert!(asks(&w, action), "{action}");
    }
    assert!(!asks(&w, &light), "a light carries no one out");
    apply(&mut w, "pay");
    for action in ways {
        assert!(!asks(&w, action), "{action} owing nothing");
    }
}

/// Through a hole in the wall no keeper stands in the way: a run stops before it (its step then
/// asks), and one that begins with it, or a charge through it, asks.
#[test]
fn a_debtor_goes_through_a_hole_only_asked() {
    let mut w = holding(DAGGER);
    for (at, id) in [(HOLE, "plank_floor"), (HOLE.step(Dir::E), "stairs_down")] {
        let terrain = w.content().terrain_id(id).expect(id);
        w.set_terrain(at, terrain);
    }
    for run in ["run:E", "run:>"] {
        apply(&mut w, &format!("goto:60,14 {run}"));
        assert_eq!(w.player_pos().x, EAST_END.x, "{run}: beside the hole");
        assert_eq!(shop(&w).status, ShopStatus::Open, "{run}: no theft");
    }
    assert!(asks(&w, "run:>"));
    w.player_takes("charge", None);
    apply(&mut w, "goto:60,14 summon:kobold@64,14");
    assert!(asks(&w, "use:charge:64,14"));
    assert!(!asks(&w, "use:charge:62,14"), "within the shop");
}
