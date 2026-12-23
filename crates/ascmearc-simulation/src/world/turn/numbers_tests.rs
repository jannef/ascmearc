//! What items give in numbers (`magic::numbers`): a
//! weapon's to-hit and damage, a launcher's range, what ammunition adds, armour's and a shield's
//! Dv and Pv; an unidentified item's affixes count for nothing in them until it is identified.

use crate::action::Positions;
use crate::magic::{Numbers, describe};
use crate::test_support::{affixed, english_of, scene, wear};
use crate::world::*;

/// Things with numbers of their own, a slot each.
const OBJECTS: &str = r##"
[[object]]
id = "num_sword"
kind = "weapon"
name = "test sword"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["iron"]
weight = 1000
value = 1
slot = "main_hand"
damage = "1d9"
category = "long_blades"
damage_type = "slashing"
tier = "standard"
attack_cost = 1000

[[object]]
id = "num_mail"
kind = "body"
name = "test mail"
glyph = "["
fg = "#c0c0c0"
class = "body_armour"
armour_skill = "light_armour"
materials = ["iron"]
weight = 1000
value = 1
slot = "body"
armour = 2
protection = 3

[[object]]
id = "num_shield"
kind = "shield"
name = "test shield"
glyph = "["
fg = "#c0c0c0"
class = "shields"
armour_skill = "light_armour"
materials = ["wood"]
weight = 1000
value = 1
slot = "off_hand"
shield = 1
bulk = 5

[[object]]
id = "num_helm"
kind = "helmet"
name = "test helm"
glyph = "["
fg = "#c0c0c0"
class = "helmets"
armour_skill = "light_armour"
materials = ["iron"]
weight = 1000
value = 1
slot = "head"
protection = 1

[[object]]
id = "num_ring"
kind = "ring"
name = "test ring"
glyph = "="
fg = "#c0c0c0"
class = "rings"
materials = ["iron"]
weight = 10
value = 1
slot = "ring"

[[object]]
id = "num_bow"
kind = "launcher"
name = "test bow"
glyph = "}"
fg = "#c0c0c0"
class = "missile_weapons"
materials = ["wood"]
weight = 700
value = 1
slot = "missile_weapon"
launches = "arrow"
damage = "1d6"
category = "bows"
damage_type = "piercing"
range = 10
tier = "standard"
attack_cost = 1000

[[object]]
id = "num_arrow"
name = "test arrow"
glyph = "/"
fg = "#c0c0c0"
class = "missiles"
materials = ["wood"]
weight = 30
value = 1
stackable = true
slot = "missiles"
ammo = "arrow"

[[object]]
id = "num_fire_arrow"
name = "test fire arrow"
glyph = "/"
fg = "#c0c0c0"
class = "missiles"
materials = ["wood"]
weight = 30
value = 1
stackable = true
slot = "missiles"
ammo = "arrow"
added = { damage_type = "fire", damage = "1d4" }
"##;

fn world() -> World {
    scene("###\n#@#\n###")
        .file("data/objects/zz-numbers.toml", OBJECTS)
        .world()
}

/// One `object` with the affixes `(id, value)` (none: a plain one), identified.
fn made(w: &World, object: &str, affixes: &[(&str, i32)]) -> Stack {
    let content = w.content();
    if affixes.is_empty() {
        return Stack::one(content.object_id(object).expect(object));
    }
    let unknown = affixed(content, object, affixes);
    let mut magic = unknown.magic().expect("magic").clone();
    magic.identified = true;
    Stack::with_magic(unknown.object, 1, magic)
}

/// The numbers of `stack` in words.
fn text(w: &World, stack: &Stack) -> Option<String> {
    let words = Numbers::of(stack, w.content()).words(w.content())?;
    Some(crate::messages::english_arg(w.content(), &words, "bare"))
}

/// Whether the lines about `stack` say `line`.
fn described(w: &World, stack: &Stack, line: &str) -> bool {
    let lines = describe::lines(stack, w.content());
    lines.iter().any(|l| l.english(w.content()) == line)
}

#[test]
fn a_thing_shows_its_numbers_with_its_known_affixes() {
    let w = world();
    for (object, affixes, words) in [
        ("num_sword", &[][..], Some("+0 hit, 1d9")),
        (
            "num_sword",
            &[("accurate", 1), ("sharp", 1)],
            Some("+1 hit, 1d9+1"),
        ),
        // An elemental affix rides on the damage.
        (
            "num_sword",
            &[("flaming", 4)],
            Some("+0 hit, 1d9 +1d4 fire"),
        ),
        ("num_mail", &[], Some("Dv +2, Pv 3")),
        // A shield shows its Defence only.
        ("num_shield", &[], Some("Dv +1")),
        ("num_shield", &[("sturdy", 2)], Some("Dv +3")),
        // A launcher its range, and ammunition what it adds, if anything.
        ("num_bow", &[], Some("+0 hit, 1d6, range 10")),
        ("num_bow", &[("of_reach", 2)], Some("+0 hit, 1d6, range 12")),
        ("num_arrow", &[], None),
        ("num_fire_arrow", &[], Some("+1d4 fire")),
        // What is worn, what it adds to the wearer.
        ("num_ring", &[], None),
        ("num_ring", &[("of_evasion", 2)], Some("Dv +2")),
        ("num_helm", &[("accurate", 1)], Some("+1 hit, Dv +0, Pv 1")),
    ] {
        let stack = made(&w, object, affixes);
        let shown = text(&w, &stack);
        assert_eq!(shown.as_deref(), words, "{object}: {affixes:?}");
    }
}

#[test]
fn the_lines_about_a_thing_and_its_listed_name_say_its_numbers() {
    let w = world();
    let sword = made(&w, "num_sword", &[("accurate", 1), ("sharp", 1)]);
    let listed = english_of(w.content(), &w.perception().lore().listed(&sword));
    assert!(listed.ends_with("test sword (+1 hit, 1d9+1)"), "{listed}");
    assert!(described(&w, &sword, "To hit +1, damage 1d9+1"));
    for (object, affixes, line) in [
        ("num_mail", &[][..], "Dv +2, Pv 3"),
        ("num_shield", &[("sturdy", 2)], "Dv +3"),
        (
            "num_bow",
            &[("of_reach", 2)],
            "To hit +0, damage 1d6, range 12",
        ),
        ("num_fire_arrow", &[], "Adds to a shot: +1d4 fire"),
        (
            "num_helm",
            &[("accurate", 1)],
            "Adds to every attack: +1 to hit",
        ),
    ] {
        assert!(described(&w, &made(&w, object, affixes), line), "{line}");
    }
}

#[test]
fn an_unidentified_item_shows_its_base_numbers_until_identified() {
    let mut w = world();
    let mail = affixed(
        w.content(),
        "num_mail",
        &[("hardened", 2), ("reinforced", 1)],
    );
    assert_eq!(text(&w, &mail).as_deref(), Some("Dv +2, Pv 3"));
    let ring = affixed(w.content(), "num_ring", &[("of_evasion", 2)]);
    assert_eq!(text(&w, &ring), None);
    let pv = w.perception().own_protection();
    let me = w.player_id();
    wear(&mut w, me, mail);
    // Worn, it still shows its base numbers only; its affixes work all the same, so the player's
    // total, the rules' own, has them.
    let shown = |w: &World| text(w, w.perception().inventory().last().expect("mail"));
    assert_eq!(shown(&w).as_deref(), Some("Dv +2, Pv 3"));
    let totals = |w: &World| {
        let view = w.perception();
        (view.own_defence(), view.own_protection())
    };
    let worn = totals(&w);
    assert_eq!(worn.1, pv + 5);
    w.apply(&Action::Identify(Positions::default()));
    // Identified, its affixes count in its numbers; the totals stay as they were.
    assert_eq!(shown(&w).as_deref(), Some("Dv +3, Pv 5"));
    assert_eq!(totals(&w), worn);
}
