//! Shops in play: greeting, what is for sale and its price, an attacked or dead keeper, and
//! generated shops (dealing with a keeper: `barter_tests.rs`).

use crate::combat::Strike;
use crate::content::Shops;
use crate::messages::english_arg;
use crate::object::Stack;
use crate::stats::{Stat, Stats};
use crate::test_support::{
    Rolled, Scene, act as apply, affixed, attacks, builtin as content, gives, last_text as last,
    rig_blow, rig_level, scene, trained, wear,
};
use crate::world::*;

/// The shop's door, and the cell inside it.
const DOOR: Pos = Pos::new(3, 2);
const FRONT: Pos = Pos::new(4, 2);
/// Goods on the shop floor.
const DAGGER: Pos = Pos::new(6, 1);
const SWORD: Pos = Pos::new(8, 1);

/// Into the shop: the player put inside by the door, and the door opened (as walking in would
/// leave it).
const IN_SHOP: &str = "goto:4,2 open:W";

/// Grimbold's General Store: a lit hut with one door, the player outside it.
fn hut() -> Scene {
    let goods = [
        ('d', "dagger"),
        ('s', "short_sword"),
        ('j', "leather_jerkin"),
        ('p', "potion_of_healing"),
        ('r', "angelica_root"),
        ('a', "arrow*20"),
        ('b', "short_bow"),
        ('o', "rope"),
        ('m', "dried_meat*6"),
    ];
    let map = "
################
#>.#..d.s.j..#.#
#.@+..p...r..#.#
#..#..a.b.o.m#.#
################";
    let shop = "[[shop]]\nkind = \"general_store\"\nkeeper = \"Grimbold\"\n\
                area = [4, 1, 12, 3]\npost = [4, 1]";
    let hut = (scene(map).level(shop))
        .legend('+', "terrain = \"door_closed\"")
        .legend('>', "terrain = \"stairs_down\", to = \"hub\"");
    goods.iter().fold(hut, |hut, (glyph, id)| {
        hut.legend(*glyph, &format!("objects = [\"{id}\"]"))
    })
}

/// The player outside the store with a purse of 60 gold (b) and a scroll of light (c) beside
/// their lantern (a).
pub(super) fn customer() -> World {
    let pack = "carry = [\"lantern\", \"gold_coin*60\", \"scroll_of_light\"]";
    hut().start(pack).world()
}

/// The player in the store ([`IN_SHOP`]), on `FRONT`, carrying their lantern (a), 60 gold (b),
/// and a scroll of light (c).
pub(super) fn in_shop() -> World {
    let mut w = customer();
    apply(&mut w, IN_SHOP);
    assert_eq!(w.player_pos(), FRONT, "in the shop");
    w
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

fn keeper(w: &World) -> ActorId {
    shop(w).keeper
}

/// What the store asks the player for `stack` now.
fn price(w: &World, stack: &Stack) -> u32 {
    let f = favour(w.content(), shops(w), w.state.player());
    shops(w).price(w.content(), shop(w).kind, stack, f)
}

/// What lies on `at`, alone.
fn lies(w: &World, at: Pos) -> Stack {
    let [stack] = w.state.current().objects_at(at) else {
        panic!("one stack on {at:?}")
    };
    stack.clone()
}

fn object(w: &World, id: &str) -> Stack {
    Stack::one(w.content().object_id(id).expect(id))
}

/// The player's Presence score, set as base and current.
fn set_presence(w: &mut World, score: u8) {
    let mut scores = w.state.player().stats.scores();
    scores[Stat::Presence] = score;
    w.edit_player().stats = Stats::new(scores, scores);
}

#[test]
fn the_keeper_talks_trade_by_its_name() {
    let mut w = in_shop();
    apply(&mut w, "chat:N");
    assert!(said(&w, "Grimbold says: \"Look around, take your time."));
}

#[test]
fn entering_the_shop_greets_with_its_sign() {
    let mut w = customer();
    let greeting = "Welcome to Grimbold's General Store!";
    apply(&mut w, "goto:2,2 open:E move:E");
    assert_eq!(w.player_pos(), DOOR);
    assert!(!said(&w, greeting), "not in yet");
    apply(&mut w, "move:E");
    assert_eq!(w.player_pos(), FRONT);
    assert_eq!(last(&w), greeting);
    // The sign is kept by its key: it reads the same once loaded.
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert!(said(&loaded, greeting));
}

#[test]
fn inside_the_shop_it_is_seen_with_its_sign_and_keeper() {
    let w = in_shop();
    let view = w.perception();
    let here = view.barter().expect("in the shop").shop;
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
    let dagger = lies(&w, DAGGER);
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
    apply(&mut w, "goto:5,2 move:NE");
    assert_eq!(w.player_pos(), DAGGER);
    assert_eq!(
        last(&w),
        format!("You see here a dagger (for sale, {asked} gold).")
    );
}

#[test]
fn an_outraged_keeper_trades_no_more() {
    let mut w = in_shop();
    w.provoke(keeper(&w));
    assert!(w.perception().shop_at(SWORD).is_none());
    assert!(w.perception().barter().is_none());
}

#[test]
fn a_throw_at_the_keeper_hit_or_miss_outrages_him() {
    for rolled in [Rolled::Hit, Rolled::Miss] {
        let mut w = in_shop();
        gives(&mut w, "dagger", 1);
        let (player, keeper) = (w.player_id(), keeper(&w));
        assert_eq!(w.stance(player, keeper), Stance::Neutral);
        rig_blow(&mut w, (player, keeper), rolled);
        let thrown = apply(&mut w, "throw:d:4,1");
        let struck = attacks(&thrown.events, player, keeper);
        let missed = matches!(struck[..], [(_, Some(Strike::Missed { .. }))]);
        let premise = (struck.len(), missed);
        assert_eq!(premise, (1, rolled == Rolled::Miss), "{struck:?}");
        assert!(said(&w, "\"You will pay for that!\" shouts Grimbold."));
        assert_eq!(shop(&w).status, ShopStatus::Outraged);
        assert_eq!(w.stance(player, keeper), Stance::Hostile);
    }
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
    // The kill may have gained a level, and so restocked: any of the goods.
    let goods = w.state.current().objects.iter();
    let mut goods = goods.filter(|(_, pile)| pile[0].is_for_sale());
    let (&at, pile) = goods.next().expect("goods");
    let mut good = pile[0].clone();
    assert_eq!(w.perception().price_tag(at, &good), None);
    apply(
        &mut w,
        &format!("levelup:auto goto:{},{} pickup", at.x, at.y),
    );
    // As any other: it is no one's goods.
    good.set_for_sale(false);
    let pack = &w.state.player().inventory;
    assert!(pack.contains(&good), "{}", last(&w));
}

/// The Follower (`creatures/pursuer.rs`) kills the keeper: the shop is as any dead keeper's, and
/// nobody holds it against the player, whatever of its they carry.
#[test]
fn a_keeper_the_follower_kills_is_no_crime_of_the_players() {
    let mut w = in_shop();
    let keeper = keeper(&w);
    let mut stolen = object(&w, "dagger");
    stolen.set_stolen(Some(crate::object::Stolen {
        keeper: w.state.actors[&keeper].key,
        name: "Grimbold".to_string(),
    }));
    let content = w.content.clone();
    w.edit_player().inventory.push(stolen, &content);
    let stood = w.state.player().rare().alignment;
    let by = crate::test_support::creature_at(&mut w, "follower", Pos::new(5, 2), Vec::new());
    let now = w.state.time;
    w.dies(keeper, Some(by), None, now, &mut Vec::new());
    assert_eq!(shop(&w).status, ShopStatus::Abandoned);
    assert_eq!(w.state.player().rare().alignment, stood);
    apply(&mut w, "goto:3,2 move:W");
    assert_eq!(shop(&w).status, ShopStatus::Abandoned, "{}", last(&w));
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
fn haggler(skilled: bool) -> World {
    let mut w = in_shop();
    set_presence(&mut w, 10);
    trained(&mut w, "negotiation", skilled.then_some(100));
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
    let dagger = lies(&w, DAGGER);
    assert_eq!(
        w.perception().price_tag(DAGGER, &dagger),
        Some(price(&w, &dagger))
    );
}

#[test]
fn a_presence_ring_worn_prices_as_the_score_it_gives() {
    let mut w = in_shop();
    let dagger = object(&w, "dagger");
    set_presence(&mut w, 14);
    let charming = price(&w, &dagger);
    // Back to 10, a ring of the Lion (+4 Presence) on a finger: as charming as a 14.
    set_presence(&mut w, 10);
    assert!(
        price(&w, &dagger) > charming,
        "without the ring it is dearer"
    );
    let ring = affixed(w.content(), "iron_ring", &[("of_the_lion", 4)]);
    let player = w.player_id();
    wear(&mut w, player, ring);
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
fn a_generated_shop_has_at_least_its_least_goods() {
    let w = depths_with_a_shop();
    let shop = shop(&w);
    let def = shops(&w).get(shop.kind);
    let pack = w.state.actors[&shop.keeper].inventory.stacks();
    let goods = shop.goods(w.state.current(), pack);
    assert!(goods.count() >= usize::from(def.items.0));
}
