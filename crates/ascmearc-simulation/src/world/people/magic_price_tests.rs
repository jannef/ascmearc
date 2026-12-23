//! Magic raises an item's shop price (`data/rules/magic_worth.toml`):
//! the worth by rarity and identified affixes, a price that tells nothing unidentified, the bill
//! keeping an item as it was taken, and selling.

use crate::action::letter;
use crate::content::{Content, Rarity, Shops};
use crate::geom::Pos;
use crate::magic::Affix;
use crate::object::Stack;
use crate::test_support::{builtin as content, enchanted, run as apply, scene};
use crate::world::*;

/// The dagger on the shop floor.
const DAGGER: Pos = Pos::new(6, 1);

/// A magic (or rare) dagger with Sharp's first tier (item level 1), identified or not.
fn magic_dagger(content: &Content, rarity: Rarity, identified: bool) -> Stack {
    let sharp = Affix {
        id: "sharp".into(),
        tier: 1,
        value: 1,
    };
    let mut dagger = enchanted(content, "dagger", (rarity, 1), vec![sharp]);
    dagger.magic_mut().expect("magic").identified = identified;
    dagger
}

fn shops(w: &World) -> &Shops {
    w.content().shops()
}

fn shop(w: &World) -> &Shop {
    &w.state.current().shops[0]
}

fn price(w: &World, stack: &Stack) -> u32 {
    let f = favour(w.content(), shops(w), w.state.player());
    shops(w).price(w.content(), shop(w).kind, stack, f)
}

#[test]
fn magic_adds_its_rarity_and_known_affixes_to_the_worth() {
    let c = content();
    let plain = Stack::one(c.object_id("dagger").expect("dagger"));
    assert_eq!(plain.worth(&c), 30, "a plain item is worth its value");
    // Unidentified, only the rarity is known: half again, twice.
    assert_eq!(magic_dagger(&c, Rarity::Magic, false).worth(&c), 45);
    assert_eq!(magic_dagger(&c, Rarity::Rare, false).worth(&c), 60);
    // Identified, each affix adds 50 + 10 × its tier's item level (1).
    assert_eq!(magic_dagger(&c, Rarity::Magic, true).worth(&c), 45 + 60);
    assert_eq!(magic_dagger(&c, Rarity::Rare, true).worth(&c), 60 + 60);
    // A stack counts each one.
    let mut two = magic_dagger(&c, Rarity::Magic, true);
    two.count = 2;
    assert_eq!(two.worth(&c), 210);
    // Value stays the make alone.
    assert_eq!(two.value(&c), 60);
}

#[test]
fn a_unique_is_priced_by_its_own_item_level_not_its_tiers() {
    // Of item level 12, with the dagger's affix (item level 1) of the test above.
    let table = "[[unique]]\nid = \"test_set\"\nname = \"Test Set\"\nobject = \"dagger\"\n\
                 affixes = [\"sharp=1\"]\nlevel = 12\n";
    let c = (scene("").file("data/uniques/test_set.toml", table)).content();
    let mut stack = c.unique("test_set").expect("loaded").stack.clone();
    assert_eq!(stack.worth(&c), 60, "unidentified, as a rare one");
    assert!(stack.identify());
    assert_eq!(stack.worth(&c), 60 + 50 + 10 * 12);
    // The same dagger as a rare that is no unique is priced by its affix's tier.
    stack.magic_mut().expect("magic").unique = None;
    assert_eq!(stack.worth(&c), 60 + 50 + 10);
}

#[test]
fn the_bill_keeps_a_magic_item_as_it_was_taken() {
    let mut w = super::shop_tests::in_shop();
    let content = w.content.clone();
    let unknown = magic_dagger(w.content(), Rarity::Magic, false);
    let known = magic_dagger(w.content(), Rarity::Magic, true);
    *w.state
        .current_mut()
        .objects
        .get_mut(&DAGGER)
        .expect("the dagger") = vec![unknown.clone()];
    // The tag tells the rarity, which shows anyway, and never the affixes.
    let asked = price(&w, &unknown);
    let plain = price(&w, &Stack::one(unknown.object));
    assert!(asked > plain, "{asked} over {plain}");
    assert_eq!(w.perception().price_tag(DAGGER, &unknown), Some(asked));
    assert!(price(&w, &known) > asked, "identified, its affixes count");

    apply(&mut w, "goto:6,1 pickup");
    assert_eq!(
        shop(&w).unpaid,
        std::slice::from_ref(&unknown),
        "the bill keeps its magic"
    );
    let (width, height) = (w.state.current().width(), w.state.current().height());
    assert!(shop(&w).is_valid_for(w.content(), width, height));
    let item = w.state.player().inventory.len() - 1;
    // Identified since, it is still the unpaid dagger, owed at the price it was taken at.
    assert!(
        w.edit_player()
            .inventory
            .change(item, &content, |s| s.identify())
    );
    let view = w.perception();
    assert_eq!(view.unpaid()[item], Some(asked));
    assert_eq!(view.shop_here().map(|s| s.owed()), Some(asked));
    // Put back, the bill is clear.
    apply(&mut w, &format!("drop:{}", letter(item).expect("a letter")));
    assert!(shop(&w).unpaid.is_empty());
}

#[test]
fn an_identified_magic_item_sells_for_more() {
    let mut w = super::shop_tests::in_shop();
    let content = w.content.clone();
    let f = favour(w.content(), shops(&w), w.state.player());
    let offer = |w: &World, s: &Stack| shops(w).offer(w.content(), shop(w).kind, s, f);
    let plain = offer(
        &w,
        &Stack::one(w.content().object_id("dagger").expect("dagger")),
    );
    let unknown = offer(&w, &magic_dagger(w.content(), Rarity::Rare, false));
    let known = offer(&w, &magic_dagger(w.content(), Rarity::Rare, true));
    assert!(
        plain < unknown && unknown < known,
        "{plain} {unknown} {known}"
    );
    let item = w.state.player().inventory.len();
    let rare = magic_dagger(w.content(), Rarity::Rare, true);
    w.edit_player().inventory.push(rare, &content);
    apply(&mut w, &format!("sell:{}", letter(item).expect("a letter")));
    let sold = crate::test_support::last_text(&w);
    assert!(sold.contains(&format!("for {known} gold")), "{sold}");
}
