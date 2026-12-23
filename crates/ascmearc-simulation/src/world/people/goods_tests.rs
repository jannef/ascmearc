//! Where a shop's goods lie (`goods.rs`): the dearer the safer, all of them for sale, and what
//! breaking a case comes to.

use super::barter_tests::keeper;
use crate::content::{Places, Shelf};
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{CONTENT, act, carried, gives, last_text, scene, set_gold, times_said};
use crate::world::magic::spell::Caster;
use crate::world::*;

const CASE: Pos = Pos::new(7, 1);

/// A store of ten goods with one glass case, east of its front, where the player stands.
fn store() -> World {
    let goods = [
        ('a', "apple"),
        ('b', "bread"),
        ('c', "candle"),
        ('d', "dagger"),
        ('e', "dried_meat"),
        ('f', "plate_armour"),
        ('g', "chain_mail"),
        ('h', "long_sword"),
        ('i', "rope"),
        ('j', "lantern"),
    ];
    let map = "\n#########\n#.....@¤#\n#abcdefg#\n#...hij.#\n#########\n";
    let shop = "[[shop]]\nkind = \"general_store\"\nkeeper = \"Grimbold\"\n\
                area = [1, 1, 7, 3]\npost = [1, 1]";
    let level = (scene(map).level(shop)).legend('¤', "terrain = \"glass_case\"");
    (goods.iter())
        .fold(level, |level, (glyph, id)| {
            level.legend(*glyph, &format!("objects = [\"{id}\"]"))
        })
        .world()
}

/// The goods of the store, by where they lie.
fn goods(w: &World) -> Vec<(Place, Stack)> {
    let id = w.state.current().id().to_string();
    let goods = w.goods_of(&id, 0).into_iter();
    goods.map(|(place, s)| (place, s.clone())).collect()
}

fn is(w: &World, stack: &Stack, id: &str) -> bool {
    w.content().object(stack.object).id == id
}

#[test]
fn the_dearest_go_to_the_keeper_and_the_next_into_cases() {
    let places = Places {
        keeper: 10,
        cases: 25,
        room: 1.try_into().expect("1"),
    };
    // How many are dearer, of how many goods.
    for (dearer, goods, laid) in [
        (0, 1, Shelf::Floor),
        (0, 5, Shelf::Case),
        (0, 6, Shelf::Keeper),
        (0, 10, Shelf::Keeper),
        (1, 10, Shelf::Case),
        (2, 10, Shelf::Case),
        (3, 10, Shelf::Floor),
        (1, 16, Shelf::Keeper),
    ] {
        assert_eq!(places.of(dearer, goods), laid, "{dearer} of {goods}");
    }
}

#[test]
fn a_shop_is_laid_out_as_it_is_first_stocked() {
    let w = store();
    let goods = goods(&w);
    assert_eq!(goods.len(), 10, "nothing is lost: {goods:?}");
    for (place, stack) in &goods {
        match place {
            Place::Kept(_) => assert!(is(&w, stack, "plate_armour"), "{stack:?}"),
            // One case, so the next dearest stays on the floor.
            Place::Lies(p, _) => assert_eq!(*p == CASE, is(&w, stack, "chain_mail"), "{stack:?}"),
        }
    }
    // The player sees what the case holds, and its price; not what the keeper has.
    let view = w.perception();
    let shown = &view.objects(CASE)[0];
    assert!(view.price_tag(CASE, shown).is_some());
}

#[test]
fn every_good_can_be_bought_wherever_it_lies() {
    let mut w = store();
    let me = w.player_id();
    set_gold(&mut w, me, 100_000);
    act(&mut w, "deal::a,b,c,d,e,f,g,h,i,j");
    assert_eq!(goods(&w), [], "{}", last_text(&w));
    for id in ["plate_armour", "chain_mail", "apple"] {
        assert_eq!(carried(&w, id), 1, "{id}");
    }
    assert!((w.state.player().inventory.iter()).all(|s| !s.is_for_sale()));
}

#[test]
fn what_is_new_to_the_shop_is_laid_by_its_worth() {
    let mut w = store();
    let me = w.player_id();
    set_gold(&mut w, me, 100_000);
    // The dearest and the case's are bought, and sold again.
    for id in ["plate_armour", "chain_mail"] {
        let good = goods(&w).iter().position(|(_, s)| is(&w, s, id));
        let good = crate::action::position_text(good.expect(id));
        act(&mut w, &format!("deal::{good}"));
    }
    for (id, at) in [
        ("plate_armour", None),
        ("chain_mail", Some(CASE)),
        ("rope", Some(Pos::new(1, 1))),
    ] {
        let mine = crate::action::position_text(gives(&mut w, id, 1));
        act(&mut w, &format!("deal:{mine}:"));
        let there = goods(&w).into_iter().filter(|(_, s)| is(&w, s, id));
        let there: Vec<_> = there.map(|(place, _)| place).collect();
        let laid = |place: &Place| match place {
            Place::Kept(_) => at.is_none(),
            Place::Lies(p, _) => Some(*p) == at,
        };
        assert!(there.iter().any(laid), "{id}: {there:?}, {}", last_text(&w));
    }
}

#[test]
fn walking_into_a_case_asks_for_what_it_holds() {
    let mut w = store();
    let marked = |w: &mut World| {
        let out = act(w, "move:E");
        assert!(!out.took_turn);
        out.events.iter().find_map(|e| match e {
            crate::Event::Barter { marked } => Some(*marked),
            _ => None,
        })
    };
    assert_eq!(marked(&mut w), Some(Some(CASE)));
    w.state.current_mut().objects.remove(&CASE);
    assert_eq!(marked(&mut w), None);
    assert_eq!(last_text(&w), "The glass case blocks your way.");
}

#[test]
fn breaking_a_case_robs_the_shop() {
    let mut w = store();
    assert!(act(&mut w, "kick:E").took_turn);
    for line in [
        "The glass case shatters under your foot.",
        "\"You will pay for that!\" shouts Grimbold.",
    ] {
        assert_eq!(times_said(&w, line), 1, "{line}");
    }
    let shop = &w.state.current().shops[0];
    assert_eq!(shop.status, ShopStatus::Outraged);
    // What it held is free to take.
    act(&mut w, "move:E pickup");
    assert_eq!(carried(&w, "chain_mail"), 1);
}

#[test]
fn only_a_case_the_player_breaks_robs_the_shop() {
    let burst = crate::content::Burst {
        spell: String::new(),
        radius: 1,
        damage: crate::dice::Roll::fixed(0),
        reroll: 0,
        kind: None,
        blast: u16::MAX,
        ice: None,
    };
    let status = |w: &World| w.state.current().shops[0].status;
    let wall = CONTENT.terrain_id("wall").expect("a wall");
    for (stands, player, after) in [
        (None, true, ShopStatus::Outraged),
        (None, false, ShopStatus::Open),
        (Some(wall), true, ShopStatus::Open),
    ] {
        let mut w = store();
        if let Some(terrain) = stands {
            w.set_terrain(CASE, terrain);
        }
        let caster = if player {
            Caster::Actor(w.player_id())
        } else {
            Caster::Place
        };
        let mut events = Vec::new();
        w.cast_burst(caster, (CASE, CASE), &burst, &mut events);
        let broken =
            |e: &crate::Event| matches!(e, crate::Event::WallBroken { pos, .. } if *pos == CASE);
        assert!(events.iter().any(broken), "{stands:?}");
        assert_eq!(status(&w), after, "{stands:?} by the player: {player}");
    }
}

#[test]
fn a_dead_keeper_drops_the_goods_they_kept() {
    let mut w = store();
    let keeper = keeper(&w);
    // The kill's level restocks nothing here.
    w.state.current_mut().shops[0].stocked = u8::MAX;
    super::slain::slain(&mut w, keeper);
    let mut lying = w.state.current().objects.values().flatten();
    // No other shop sells them, wherever they fall.
    assert!(lying.any(|s| is(&w, s, "plate_armour") && !s.is_for_sale()));
}
