//! The scrolls that work on an item: what each makes of it, the pick of a result, the refusals that
//! keep the scroll, and an unknown one's first reading.

use super::rework::Offered;
use crate::chunk::Chunk;
use crate::content::{AffixKind, Rarity};
use crate::item_list::ItemList;
use crate::magic::Affix;
use crate::magic::rework::kinds_of;
use crate::magic::worked::Quality;
use crate::object::Stack;
use crate::test_support::walk::middle;
use crate::test_support::{
    act, affixed, chunked_world_of, enchanted, gives, gives_stack, last, object, put_in, refuses,
    replays_and_saves, scene, times_said,
};
use crate::world::*;

/// A reader of four scrolls of `kind` (a), known, with `stack` (b).
fn reader(kind: &str, stack: impl FnOnce(&Content) -> Stack) -> World {
    known_to(unknown(kind, stack), kind)
}

/// `w`, whose reader knows the scroll of `kind`.
fn known_to(mut w: World, kind: &str) -> World {
    let scroll = object(&w, &format!("scroll_of_{kind}"));
    w.learn_scroll(scroll);
    w
}

/// [`reader`], the scrolls still under their label.
fn unknown(kind: &str, stack: impl FnOnce(&Content) -> Stack) -> World {
    let w = (scene("####\n#@.#\n####\n").without_decipher().at_peace()).world();
    carrying(w, kind, stack)
}

/// `w`, its player carrying four scrolls of `kind` (a) and `stack` (b).
fn carrying(mut w: World, kind: &str, stack: impl FnOnce(&Content) -> Stack) -> World {
    gives(&mut w, &format!("scroll_of_{kind}"), 4);
    let stack = stack(&w.content);
    gives_stack(&mut w, stack);
    assert_eq!(w.state.player().inventory.len(), 2, "the premise");
    w
}

/// One `base`, plain.
fn one(content: &Content, base: &str) -> Stack {
    Stack::one(content.object_id(base).expect("a base"))
}

fn plain(content: &Content) -> Stack {
    one(content, "long_sword")
}

/// A long sword with `affixes`, known.
fn known(content: &Content, affixes: &[(&str, i32)]) -> Stack {
    let mut sword = affixed(content, "long_sword", affixes);
    sword.identify();
    sword
}

fn stack(w: &World, at: usize) -> &Stack {
    &w.state.player().inventory[at]
}

fn offered(w: &World) -> &Offered {
    w.state.offered.as_ref().expect("results")
}

/// How many affixes `stack` has, prefixes and suffixes.
fn shape(w: &World, stack: &Stack) -> [usize; 2] {
    let kinds = kinds_of(&w.content, &stack.magic().expect("magic").affixes);
    [AffixKind::Prefix, AffixKind::Suffix].map(|k| kinds.iter().filter(|&&x| x == k).count())
}

/// Tempering makes one improvement, on wood as on metal, and with three an item takes no more.
#[test]
fn tempering_improves_an_item_to_masterwork_and_no_further() {
    for base in ["long_sword", "short_bow", "leather_jerkin"] {
        let mut w = reader("tempering", |c| one(c, base));
        for n in 1..=3 {
            assert!(act(&mut w, "read:a:b").took_turn, "{base}");
            assert_eq!(stack(&w, 1).worked().map(|x| x.improvements()), Some(n));
        }
        refuses(
            &mut w,
            "read:a",
            "You carry nothing this scroll would change.",
        );
    }
}

/// Read on a damaged item it mends the damage, and improves nothing.
#[test]
fn tempering_mends_a_damaged_item() {
    let mut w = reader("tempering", |c| {
        let mut sword = plain(c);
        let mut worked = Quality::Fine.worked(c.object(sword.object)).expect("arms");
        worked.damage(crate::content::ItemHarm::Wear);
        sword.set_worked(worked);
        sword
    });
    act(&mut w, "read:a:b");
    let worked = stack(&w, 1).worked().cloned().unwrap_or_default();
    assert!(!worked.damaged && worked.improvements() == 0, "{worked:?}");
}

/// Kindling, recasting, quickening, and ennobling show results that all differ, spend the scroll
/// as they do, and put the one kept in the item's place, its magic known.
#[test]
fn a_scroll_that_rolls_magic_offers_results_and_the_one_kept_replaces_the_item() {
    let one: &[(&str, i32)] = &[("sharp", 1)];
    let two: &[(&str, i32)] = &[("sharp", 1), ("of_the_bear", 1)];
    for (kind, had, rarity) in [
        ("kindling", &[][..], Rarity::Magic),
        ("recasting", two, Rarity::Magic),
        ("quickening", one, Rarity::Magic),
        ("ennobling", one, Rarity::Rare),
        ("ennobling", two, Rarity::Rare),
    ] {
        let mut w = reader(kind, |c| match had {
            [] => plain(c),
            had => known(c, had),
        });
        let time = w.state.time;
        assert!(!act(&mut w, "read:a:b").took_turn, "{kind}: not yet");
        assert_eq!(stack(&w, 0).count, 3, "{kind}: spent");
        let made = offered(&w).made.clone();
        assert_eq!(made.len(), 3, "{kind}");
        for (i, a) in made.iter().enumerate() {
            assert!(!made[..i].contains(a), "{kind}: two alike");
            assert_eq!(a.rarity(), rarity, "{kind}");
            let [prefixes, suffixes] = shape(&w, a);
            let count = prefixes + suffixes;
            match kind {
                "kindling" => assert_eq!(count, 1),
                "ennobling" => assert!((3..=4).contains(&count) && prefixes.max(suffixes) == 2),
                _ => assert_eq!([prefixes, suffixes], [1, 1], "{kind}"),
            }
            // What it had stays, but for a recasting.
            let affixes = &a.magic().expect("magic").affixes;
            for (id, value) in had.iter().filter(|_| kind != "recasting") {
                assert!(affixes.iter().any(|x| &*x.id == *id && x.value == *value));
            }
        }
        assert!(act(&mut w, "keep:2").took_turn, "{kind}");
        assert!(w.state.time > time, "{kind}: the reading's time");
        assert_eq!(stack(&w, 1), &made[1], "{kind}");
        assert!(stack(&w, 1).is_identified());
        assert_eq!(w.state.offered, None);
    }
}

/// A rare of three affixes takes a fourth, of the kind it has room for; one of four takes none.
#[test]
fn quickening_fills_a_rare_to_four() {
    let rare = |c: &Content, ids: &[&str]| {
        let affix = |id: &&str| Affix {
            id: (*id).into(),
            tier: 1,
            value: 1,
        };
        let affixes = ids.iter().map(affix).collect();
        let mut sword = enchanted(c, "long_sword", (Rarity::Rare, 1), affixes);
        sword.identify();
        sword
    };
    let mut w = reader("quickening", |c| rare(c, &["sharp", "keen", "of_the_bear"]));
    act(&mut w, "read:a:b");
    act(&mut w, "keep:1");
    assert_eq!(shape(&w, stack(&w, 1)), [2, 2]);
    refuses(
        &mut w,
        "read:a",
        "You carry nothing this scroll would change.",
    );
}

/// Heightening raises one affix a tier, past what a roll may give and whatever the item's level,
/// and says which it is now.
#[test]
fn heightening_raises_one_affix_past_the_tiers_a_roll_gives() {
    let mut w = reader("heightening", |c| {
        let rolled = c.affixes().rolled_tiers;
        let def = c.affixes().get("sharp").expect("sharp");
        let sharp = Affix {
            id: "sharp".into(),
            tier: rolled,
            value: def.tier(rolled).expect("a tier").max,
        };
        let mut sword = enchanted(c, "long_sword", (Rarity::Magic, 1), vec![sharp]);
        sword.identify();
        sword
    });
    let before = stack(&w, 1).magic().expect("magic").affixes[0].clone();
    assert!(act(&mut w, "read:a:b").took_turn, "nothing to pick");
    let after = &stack(&w, 1).magic().expect("magic").affixes[0];
    assert_eq!(after.tier, before.tier + 1);
    let tier = w
        .content
        .affixes()
        .get("sharp")
        .and_then(|d| d.tier(after.tier));
    assert!(after.value >= before.value && tier.is_some_and(|t| t.holds(after.value)));
    let numeral = crate::magic::describe::numeral(after.tier);
    assert!(
        last(&w).contains(&format!("Sharp {numeral}")),
        "{}",
        last(&w)
    );
}

/// An affix at its last tier, or a curse, is never drawn: with no other the item is refused.
#[test]
fn heightening_leaves_curses_and_last_tiers_be() {
    let mut w = reader("heightening", |c| {
        let last = |id: &str| {
            let tiers = &c.affixes().get(id).expect(id).tiers;
            Affix {
                id: id.into(),
                tier: tiers.len() as u8,
                value: tiers.last().expect("tiers").max,
            }
        };
        let affixes = vec![last("sharp"), last("of_the_bear")];
        let mut sword = enchanted(c, "long_sword", (Rarity::Magic, 40), affixes);
        sword.identify();
        sword
    });
    let cursed = {
        let mut ring = affixed(&w.content, "iron_ring", &[("of_hunger", 20)]);
        ring.identify();
        ring
    };
    gives_stack(&mut w, cursed);
    refuses(
        &mut w,
        "read:a",
        "You carry nothing this scroll would change.",
    );
}

/// A known scroll read on what it would not change, or on nothing named, is kept.
#[test]
fn a_known_scroll_is_refused_on_what_it_would_not_change() {
    let mut w = reader("kindling", plain);
    let magic = known(&w.content, &[("sharp", 1)]);
    gives_stack(&mut w, magic);
    refuses(
        &mut w,
        "read:a",
        "Read it on what? Name a stack you carry: `read:a:b`.",
    );
    assert!(!act(&mut w, "read:a:c").took_turn);
    assert!(
        last(&w).starts_with("The scroll would not change"),
        "{}",
        last(&w)
    );
    assert_eq!(stack(&w, 0).count, 4);
    assert_eq!(w.state.offered, None);
}

/// On a chunked level the magic is rolled at the item level of the place the reader stands in, not
/// at the level's own.
#[test]
fn results_are_rolled_at_the_item_level_of_the_place_in_a_chunk() {
    let floor = "grundleas:7";
    let chunk = Chunk::new(3, 3);
    let mut level = chunked_world_of(&[(chunk, floor)]);
    level.anchor = Some(chunk);
    let mut w = put_in(reader("kindling", plain), level, middle(chunk));
    w.look_again();
    let place = w.content.item_level(floor, 0);
    assert!(place > w.content.item_level(&w.state.current_level, 0));
    act(&mut w, "read:a:b");
    for made in &offered(&w).made {
        assert_eq!(made.magic().expect("magic").level, place);
    }
}

/// The weapon one is wed to is worked in the hand that holds it: it need not come off.
#[test]
fn a_weapon_wed_to_its_wielder_is_worked() {
    let mut w = reader("tempering", plain);
    act(&mut w, "equip:main_hand:b");
    act(&mut w, "gift:wed_to_the_blade");
    assert!(w.wed_to(1), "the premise");
    assert!(act(&mut w, "read:a:b").took_turn, "{}", last(&w));
    assert_eq!(stack(&w, 1).worked().map(|x| x.improvements()), Some(1));
}

/// None of the six works on a unique, or on what a quest asks for, though it be of a kind they
/// work on.
#[test]
fn uniques_and_a_quests_objects_are_refused() {
    let quests = scene("####\n#@.#\n####\n")
        .without_decipher()
        .at_peace()
        .in_campaign("showcase")
        .edit("quests", "target = \"apple\"", "target = \"long_sword\"")
        .world();
    let magic: &[(&str, i32)] = &[("sharp", 1)];
    for (kind, had) in [
        ("tempering", &[][..]),
        ("kindling", &[]),
        ("recasting", magic),
        ("ennobling", magic),
        ("quickening", magic),
        ("heightening", magic),
    ] {
        let sword = |c: &Content| match had {
            [] => plain(c),
            had => known(c, had),
        };
        let mut w = known_to(carrying(quests.clone(), kind, sword), kind);
        assert!(w.untakeable(stack(&w, 1)), "the premise");
        let nothing = "You carry nothing this scroll would change.";
        refuses(&mut w, "read:a:b", nothing);
        // With something it would change beside it, the refusal says why.
        let other = |c: &Content| match had {
            [] => one(c, "dagger"),
            had => {
                let mut dagger = affixed(c, "dagger", had);
                dagger.identify();
                dagger
            }
        };
        let dagger = other(&w.content);
        gives_stack(&mut w, dagger);
        let choices = |w: &World| {
            let read = w.content.object(stack(w, 0).object).read.as_ref();
            let work = read.and_then(|r| r.rework()).expect("a work");
            w.perception().item_choices(ItemList::Rework(work))
        };
        assert_eq!(choices(&w), [2], "{kind}");
        act(&mut w, "read:a:b");
        assert!(last(&w).ends_with("for a quest."), "{kind}: {}", last(&w));
        assert_eq!(stack(&w, 0).count, 4, "{kind}: kept");

        let mut w = reader(kind, |c| {
            let mut unique = c.unique("widowmaker").expect("a unique").stack.clone();
            unique.identify();
            unique
        });
        refuses(&mut w, "read:a:b", nothing);
    }
}

/// An unknown one makes itself known, takes its time, and is kept; what it fits is asked for next,
/// and with nothing it fits the player is told so.
#[test]
fn an_unknown_scroll_makes_itself_known_and_is_kept() {
    let mut w = unknown("kindling", plain);
    let out = act(&mut w, "read:a:b");
    assert!(out.took_turn);
    assert!(out.events.contains(&Event::AsksItem { item: 0 }));
    assert_eq!(stack(&w, 0).count, 4);
    assert_eq!(times_said(&w, "It is a scroll of kindling."), 1);
    assert_eq!(stack(&w, 1).magic(), None);
    let mut w = unknown("recasting", plain);
    let out = act(&mut w, "read:a");
    assert!(!out.events.contains(&Event::AsksItem { item: 0 }));
    assert_eq!(last(&w), "You carry nothing this scroll would change.");
}

/// Nothing that takes time is done while results wait, nothing rolls them again, and there is
/// nothing to keep without them.
#[test]
fn a_result_must_be_kept_first() {
    let mut w = reader("kindling", plain);
    refuses(&mut w, "keep:1", "There is no result to keep.");
    act(&mut w, "read:a:b");
    let made = offered(&w).clone();
    for action in ["wait", "read:a:b", "drop:b"] {
        refuses(&mut w, action, "You must keep one of the results first.");
    }
    for action in ["keep:0", "keep:4"] {
        refuses(&mut w, action, "There is no such result.");
    }
    assert_eq!(offered(&w), &made);
}

/// The results are the run's: a save between the reading and the pick holds them.
#[test]
fn the_pick_replays_and_saves() {
    let w = (scene("####\n#@.#\n####\n").without_decipher())
        .legend('@', "objects = [\"scroll_of_kindling\", \"long_sword\"]")
        .world();
    let (w, _) = replays_and_saves(w, "pickup:ab read:a read:a:b keep:3 wait");
    let made = w.state.player().inventory.stacks();
    assert!(made.iter().any(|s| s.rarity() == Rarity::Magic), "{made:?}");
}
