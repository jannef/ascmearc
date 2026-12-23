//! Shops restocking (`restock.rs`): each level gained restocks every shop once, from its
//! own stream, the same however the levels came; the town bonuses (the drake, the letter, a
//! merchant's stake and its half share in Gimmwīc); and the townsfolk's talk of trade.

use crate::content::{InvestShare, Shops, TownRestock};
use crate::geom::Pos;
use crate::test_support::{
    builtin as content, gold, quests_done, replays_and_saves, scene, set_gold,
};
use crate::world::*;

/// What lies on a shop's floor, by cell: each stack's object, count, and magic.
type Floor = Vec<(Pos, String, u32, Option<String>)>;

fn floor(w: &World, level: &str, i: usize) -> Floor {
    let state = &w.state.levels[level];
    let shop = &state.shops[i];
    (state.objects.iter())
        .filter(|(p, _)| shop.contains(**p))
        .flat_map(|(&p, pile)| {
            pile.iter().map(move |s| {
                let magic = s.magic().map(|m| format!("{m:?}"));
                (p, w.content().object(s.object).id.clone(), s.count, magic)
            })
        })
        .collect()
}

fn courtyard() -> World {
    World::new(content(), "courtyard", None).expect("courtyard")
}

#[test]
fn a_town_adds_its_done_quests_and_its_share_of_the_stake() {
    let quests = [("drake", 200), ("letter", 10)].map(|(q, bonus)| (q.to_string(), bonus));
    let town = |after: Option<&str>| TownRestock {
        quests: quests.clone().into(),
        invest: Some(InvestShare {
            share: 50,
            after: after.map(String::from),
        }),
    };
    for (after, stake, done, bonus) in [
        (None, 0, "", 0),
        (None, 0, "drake", 200),
        (None, 0, "drake letter", 210),
        (None, 300, "", 150),
        (None, 300, "letter", 160),
        (Some("letter"), 300, "drake", 200),
        (Some("letter"), 300, "letter", 160),
    ] {
        let done = |q: &str| done.split(' ').any(|d| d == q);
        assert_eq!(town(after).bonus(stake, done), bonus, "{after:?} {stake}");
    }
    assert_eq!(TownRestock::default().bonus(300, |_| true), 0);
}

fn town() -> World {
    World::new(content(), "ceaptun", None).expect("a run in Cēaptūn")
}

fn shops(w: &World) -> &Shops {
    w.content().shops()
}

fn keeper(w: &World) -> ActorId {
    w.state.current().shops[0].keeper
}

/// What the keeper's trade fills their purse up to for a player of level `level`.
fn full_purse(w: &World, level: u8) -> u32 {
    (shops(w).get(w.state.current().shops[0].kind).purse).at(level)
}

/// Brings the player to level `level`.
pub(super) fn to_level(w: &mut World, level: u8) {
    let factor = w.experience_factor();
    let need = w.content.experience().threshold_for(level, factor);
    w.add_xp(need.saturating_sub(w.player_xp()));
    assert_eq!(w.player_level(), level);
}

#[test]
fn a_level_gained_restocks_the_shop_once() {
    let mut w = courtyard();
    let before = floor(&w, "courtyard", 0);
    to_level(&mut w, 2);
    let after = floor(&w, "courtyard", 0);
    assert_ne!(before, after, "some goods went and some came");
    assert_eq!(w.state.levels["courtyard"].shops[0].stocked, 2);
    // Each level counts once.
    w.restock_shops();
    assert_eq!(floor(&w, "courtyard", 0), after);
    // What came is what the store stocks, and nothing is in the keeper's way.
    let shop = w.state.levels["courtyard"].shops[0].clone();
    for (p, id, _, _) in &after {
        let object = w.content().object_id(id).expect("an object");
        assert!(*p != shop.post);
        let def = shops(&w).get(shop.kind);
        let stocked = shops(&w).stocks(w.content(), shop.kind, object)
            || def.always.contains(&object)
            || before.iter().any(|(_, b, _, _)| b == id);
        assert!(stocked, "{id} is the store's");
    }
}

#[test]
fn a_level_gained_fills_the_keepers_purse_and_takes_nothing_from_a_fuller_one() {
    let full = full_purse(&courtyard(), 3);
    for (held, after) in [(0, full), (full - 1, full), (full + 50, full + 50)] {
        let mut w = courtyard();
        let keeper = keeper(&w);
        set_gold(&mut w, keeper, held);
        to_level(&mut w, 3);
        assert_eq!(gold(&w, keeper), after, "from {held}");
    }
}

#[test]
fn a_keeper_is_slowed_by_no_purse() {
    let mut w = courtyard();
    let keeper = keeper(&w);
    set_gold(&mut w, keeper, 100_000);
    let load = w.actor_load(keeper).expect("the keeper");
    assert_eq!(load.penalty(), crate::burden::Burden::Unburdened);
}

#[test]
fn a_restock_brings_a_gem_dealer_gems_at_their_own_price() {
    let shop =
        "[[shop]]\nkind = \"gem_dealer\"\nkeeper = \"Hilda\"\narea = [1, 1, 4, 1]\npost = [4, 1]";
    let (stock, gems) = (
        r#"stock = ["gems", "rings", "amulets"]"#,
        r#"stock = ["gems"]"#,
    );
    let mut w = (scene("######\n#@...#\n######").level(shop))
        .edit("data/shops.toml", stock, gems)
        .world();
    to_level(&mut w, 2);
    let (content, level) = (w.content(), w.state.current());
    let kind = level.shops[0].kind;
    let came: Vec<_> = level.objects.values().flatten().collect();
    assert!(!came.is_empty(), "new goods came");
    for gem in came {
        let (material, cutting) = gem.gem(content).expect("a gem of its kind, size, and cut");
        let def = content.material(material).gem.as_ref().expect("a gem");
        assert_eq!(
            gem.worth(content),
            u64::from(content.gems().value(def, cutting))
        );
        let price = shops(&w).price(content, kind, gem, 0);
        assert!(
            price > shops(&w).offer(content, kind, gem, 0, false),
            "{price}"
        );
    }
}

#[test]
fn the_restock_does_not_depend_on_how_the_levels_came() {
    // Two levels at once, or one and then the other some turns later.
    let mut at_once = courtyard();
    to_level(&mut at_once, 3);
    let mut one_by_one = courtyard();
    to_level(&mut one_by_one, 2);
    crate::test_support::run(&mut one_by_one, "wait*20");
    to_level(&mut one_by_one, 3);
    assert_eq!(
        floor(&at_once, "courtyard", 0),
        floor(&one_by_one, "courtyard", 0)
    );
}

#[test]
fn a_shop_made_later_catches_up_once() {
    let mut w = courtyard();
    to_level(&mut w, 4);
    let caught_up = floor(&w, "courtyard", 0);
    assert_eq!(gold(&w, keeper(&w)), full_purse(&w, 4));
    // As if the level were made only now, at level 4: it catches up on levels 2 to 4.
    let mut fresh = courtyard();
    let factor = fresh.experience_factor();
    fresh.state.experience = fresh.content.experience().threshold_for(4, factor);
    fresh.restock_shops();
    assert_eq!(fresh.state.levels["courtyard"].shops[0].stocked, 4);
    assert_eq!(floor(&fresh, "courtyard", 0), caught_up);
    assert_eq!(gold(&fresh, keeper(&fresh)), full_purse(&fresh, 4));
}

#[test]
fn an_outraged_shop_restocks_nothing() {
    let mut w = courtyard();
    w.state
        .levels
        .get_mut("courtyard")
        .expect("courtyard")
        .shops[0]
        .status = ShopStatus::Outraged;
    let before = (floor(&w, "courtyard", 0), gold(&w, keeper(&w)));
    to_level(&mut w, 3);
    assert_eq!((floor(&w, "courtyard", 0), gold(&w, keeper(&w))), before);
}

#[test]
fn a_town_bonus_changes_what_its_shops_lay_out() {
    // The same draws at level 20, as Cēaptūn is, with the drake dealt with, and with a large
    // stake in its trade.
    let goods = |quests: &[&str], stake: u64| {
        let mut w = town();
        quests_done(&mut w, quests);
        w.state.fund.cents = stake;
        to_level(&mut w, 20);
        let shops = 0..w.state.levels["ceaptun"].shops.len();
        shops.map(|i| floor(&w, "ceaptun", i)).collect::<Vec<_>>()
    };
    let plain = goods(&[], 0);
    assert_ne!(goods(&["fire_deep"], 0), plain);
    assert_ne!(goods(&[], 100_000_000), plain);
}

#[test]
fn a_town_restocks_no_base_item_above_its_item_level() {
    // As loot: Cēaptūn's armourer and smiths lay out no plate for a level-8 character
    // (item level 5), whatever their goods' classes hold.
    let mut w = town();
    let shops_here = w.state.levels["ceaptun"].shops.len();
    assert!(shops_here > 0, "Cēaptūn has shops");
    let before: Vec<Floor> = (0..shops_here).map(|i| floor(&w, "ceaptun", i)).collect();
    to_level(&mut w, 8);
    let rules = w.content().restock().clone();
    let top = rules.item_level(8, 0, 0);
    assert_eq!(top, 5);
    let mut came = 0;
    for (i, was) in before.iter().enumerate() {
        for stack in floor(&w, "ceaptun", i) {
            if was.contains(&stack) {
                continue;
            }
            came += 1;
            let def = w
                .content()
                .object(w.content().object_id(&stack.1).expect("an object"));
            assert!(
                def.kind.is_none() || def.level <= top,
                "{} (item level {}) at {top}",
                def.id,
                def.level
            );
        }
    }
    assert!(came > 0, "new goods came");
}

#[test]
fn a_town_shop_sheds_what_it_has_outgrown() {
    // By character level 50 (item level 30) Cēaptūn's shops hold no potion, scroll, wand,
    // or rod they no longer lay out (below their class's floor), staples aside: what is
    // outgrown goes first at each restock.
    let mut w = town();
    to_level(&mut w, 50);
    let rules = w.content().restock().clone();
    let made_at = rules.item_level(50, 0, 0);
    assert!(made_at >= 30, "{made_at}");
    let c = w.content().clone();
    let shops = c.shops();
    let state = &w.state.levels["ceaptun"];
    let mut seen = 0;
    for shop in &state.shops {
        let goods = shops.goods(&c, shop.kind, made_at);
        for (p, pile) in &state.objects {
            if !shop.contains(*p) {
                continue;
            }
            for s in pile {
                let def = c.object(s.object);
                if def.kind.is_some() || !shops.stocks(&c, shop.kind, s.object) {
                    continue;
                }
                seen += 1;
                assert!(
                    goods.iter().any(|&(g, _)| g == s.object),
                    "{} (level {}) still in a shop at item level {made_at}",
                    def.id,
                    def.level
                );
            }
        }
    }
    assert!(
        seen > 0,
        "the town's shops sell goods that are no base item"
    );
}

#[test]
fn townsfolk_talk_of_hard_times_and_then_of_better() {
    let mut w = town();
    let villager = w.content().creature_id("villager").expect("villagers");
    let d = w.content().dialogue_of(villager, None).expect("they talk");
    let d = w.content().dialogue(d).clone();
    let economy = d.economy.clone().expect("trade talk");
    assert_eq!(w.economy_lines(&d), economy.hard.as_slice());
    quests_done(&mut w, &["fire_deep"]);
    assert_eq!(w.economy_lines(&d), economy.better.as_slice());
    // A stake alone is better times too.
    quests_done(&mut w, &[]);
    w.state.fund.cents = 1_000 * 100;
    assert_eq!(w.economy_lines(&d), economy.better.as_slice());
    // Nowhere but in a town.
    let mut away = courtyard();
    quests_done(&mut away, &["fire_deep"]);
    assert!(away.economy_lines(&d).is_empty());
}

#[test]
fn restocked_shops_replay_and_save() {
    let (w, _) = replays_and_saves(courtyard(), "xp:3000 levelup:auto wait");
    assert!(w.player_level() >= 3);
    let shop = &w.state.levels["courtyard"].shops[0];
    assert_eq!(shop.stocked, w.player_level());
}
