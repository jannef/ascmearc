//! The bands of favour (`world/faith/pray.rs`, `data/prayer.toml`'s `[[favour]]`; the design
//! `docs/design/prayer-streamlined.md` §2.3, slice T3): Pray named and judged by the standing,
//! the same for everyone; a use above the standing refused free; the curse use exactly the
//! temple's decursing and the identify use exactly its identifying, both last in the order; the
//! priest's prayer talents gone, and a talent file that still names the `prayer` effect refused.

use super::pray_tests::{devout, full_hp, hurt, pray_row, priest};
use crate::content::ContentFiles;
use crate::magic::{Affix, Magic, Rarity};
use crate::object::Stack;
use crate::test_support::{CONTENT as BUILTIN, run, said};
use crate::world::magic::caster_tests::world_with;
use crate::world::*;

/// A magic `object` with the one affix `id` (tier 1, value `value`), unidentified.
fn magic(w: &World, object: &str, id: &str, value: i32) -> Stack {
    let object = w.content().object_id(object).expect(object);
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: id.into(),
            tier: 1,
            value,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    Stack::with_magic(object, 1, magic)
}

/// Puts `stack` in the player's pack; its letter.
fn carry(w: &mut World, stack: Stack) -> String {
    let content = w.content.clone();
    let at = w.edit_player().inventory.push(stack, &content);
    crate::action::letter(at).expect("a letter").to_string()
}

/// A cursed ring and cursed boots worn, and a cursed ring in the pack.
fn bound(w: &mut World) {
    let ring = magic(w, "iron_ring", "of_hunger", 25);
    let ring = carry(w, ring);
    let boots = magic(w, "leather_boots", "plodding", 10);
    let boots = carry(w, boots);
    run(w, &format!("equip:left_ring:{ring} equip:feet:{boots}"));
    let spare = magic(w, "iron_ring", "of_hunger", 25);
    carry(w, spare);
    assert_eq!(w.cursed_worn(), 2);
}

/// What lies at the player's feet.
fn at_feet(w: &World) -> Vec<Stack> {
    w.state().current().objects_at(w.player_pos()).to_vec()
}

#[test]
fn each_standing_names_the_prayer_for_both_faces_the_same_for_every_class() {
    for (class, faith) in [
        ("priest", "mynster"),
        ("warrior", "mynster"),
        ("priest", "dark"),
    ] {
        let mut w = world_with(BUILTIN.clone(), class);
        w.player_mut().rare_mut().faith = w.content().faiths().id(faith);
        let dark = faith == "dark";
        for (piety, holy, dark_name) in [
            (-60, "Bede", "Mutter"),
            (-1, "Bede", "Mutter"),
            (0, "Bede", "Mutter"),
            (250, "Orison", "Whisper"),
            (750, "Prayer", "Invocation"),
            (1750, "Litany", "Rite"),
            (3250, "Miracle", "Miracle"),
        ] {
            devout(&mut w, piety);
            let name = if dark { dark_name } else { holy };
            assert!(
                pray_row(&w).starts_with(&format!("{name} (faith)")),
                "{class} of {faith} at {piety}: {}",
                pray_row(&w)
            );
        }
    }
}

#[test]
fn a_use_above_the_standing_is_refused_free() {
    // Webbed at Favoured: release is Blessed's.
    let mut w = priest(1);
    devout(&mut w, 749);
    run(&mut w, "afflict:webbed");
    let (turn, time) = (w.state.turn, w.state.time);
    run(&mut w, "pray");
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("You have nothing to pray for.")
    );
    assert_eq!((w.state.turn, w.state.time), (turn, time));
    assert_eq!(super::pray_tests::piety(&w), 749, "nothing taken");
    // A cursed thing worn at Favoured: the curse is Blessed's too.
    let mut w = priest(1);
    bound(&mut w);
    devout(&mut w, 500);
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(w.state.turn, turn);
    assert_eq!(w.cursed_worn(), 2);
    // Blessed, the web is released.
    let mut w = priest(1);
    devout(&mut w, 1000);
    run(&mut w, "afflict:webbed pray");
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("You are released.")
    );
}

#[test]
fn the_curse_use_drops_exactly_what_the_temple_drops_and_leaves_the_pack() {
    let mut w = priest(1);
    bound(&mut w);
    devout(&mut w, 1000);
    let mut temple = w.clone();
    run(&mut w, "pray");
    temple.decurse();
    assert_eq!(w.cursed_worn(), 0);
    assert_eq!(at_feet(&w), at_feet(&temple));
    assert_eq!(at_feet(&w).len(), 2, "the ring and the boots");
    assert_eq!(w.state.player().inventory, temple.state.player().inventory);
    let content = w.content().clone();
    let pack = &w.state.player().inventory;
    assert_eq!(
        pack.iter().filter(|s| s.is_cursed(&content)).count(),
        1,
        "the pack's ring stays"
    );
    // The prayer's line first, then each thing as the temple says it.
    let lines = said(&w);
    let from = (lines.iter())
        .position(|l| l == "You kneel and pray.")
        .expect("prayed");
    assert_eq!(
        lines[from..],
        [
            "You kneel and pray.",
            "What bound you lets go.",
            "The curse lets go of your iron ring.",
            "The curse lets go of your pair of leather boots.",
            "What it held falls at your feet.",
        ]
    );
    // Paid for like any prayer.
    assert_eq!(super::pray_tests::piety(&w), 950);
}

#[test]
fn the_identify_use_names_what_the_temples_service_names() {
    let mut w = priest(1);
    let ring = magic(&w, "iron_ring", "of_hunger", 25);
    carry(&mut w, ring);
    let sword = magic(&w, "short_sword", "plodding", 10);
    carry(&mut w, sword);
    // Blessed: nothing to pray for (identify is Exalted's).
    devout(&mut w, 1749);
    let turn = w.state.turn;
    run(&mut w, "pray");
    assert_eq!(w.state.turn, turn);
    devout(&mut w, 2000);
    let unknown = w.unidentified();
    assert!(unknown.len() >= 2, "{unknown:?}");
    let mut temple = w.clone();
    let before = said(&temple).len();
    run(&mut w, "pray");
    for item in temple.unidentified() {
        temple.identify(item);
    }
    assert!(w.unidentified().is_empty());
    assert_eq!(w.state.player().inventory, temple.state.player().inventory);
    let named = &said(&temple)[before..];
    let lines = said(&w);
    let from = (lines.iter())
        .position(|l| l == "You kneel and pray.")
        .expect("prayed");
    assert_eq!(lines[from + 1], "You see what you carry for what it is.");
    assert_eq!(lines[from + 2..], *named);
}

#[test]
fn the_curse_and_identify_uses_come_last() {
    // Exalted, hurt, bound, and carrying the unknown: two answers, the wounds and the curse.
    let mut w = priest(1);
    bound(&mut w);
    devout(&mut w, 2000);
    hurt(&mut w);
    run(&mut w, "pray");
    assert!(full_hp(&w));
    assert_eq!(w.cursed_worn(), 0);
    assert!(!w.unidentified().is_empty(), "identify is third");
    // Blessed, hurt and bound: one answer, the wounds; the blade stays in the hand.
    let mut w = priest(1);
    bound(&mut w);
    devout(&mut w, 1000);
    hurt(&mut w);
    run(&mut w, "pray");
    assert!(full_hp(&w));
    assert_eq!(w.cursed_worn(), 2);
    let order: Vec<_> = (w.content().prayer().expect("rules").uses.iter())
        .map(|u| u.id.id())
        .collect();
    assert_eq!(order[order.len() - 2..], ["curse", "identify"]);
}

#[test]
fn a_talent_that_names_the_prayer_effect_is_refused() {
    let talent = |effect: &str| {
        format!(
            "[[talent]]\nid = \"old_orison\"\nname = \"Old orison\"\ntree = \"class\"\n\
             granted = true\ndescription = \"Pray.\"\neffects = [{effect}]\n\
             systems = [\"hit_points\"]\n"
        )
    };
    let load = |effect: &str| {
        let mut files = ContentFiles::builtin();
        files.insert("data/talents/old_orison.toml", &talent(effect));
        Content::load(&files)
    };
    if let Err(e) = load("{ kind = \"pilgrim\" }") {
        panic!("the file is sound: {e}");
    }
    assert!(
        load("{ kind = \"prayer\", tier = 1, uses = [\"wounds\"] }").is_err(),
        "the prayer is no talent's"
    );
}
