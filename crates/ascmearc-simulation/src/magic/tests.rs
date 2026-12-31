//! Magic item content, rolls, and names.

use super::*;
use crate::content::{Affixes, Content, ObjectId};
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{affixed, drawing, scene};
use std::collections::BTreeSet;

/// The built-in content without the exploding item level: these tests state what a
/// find is made of at the item level they name.
fn content() -> std::sync::Arc<Content> {
    crate::test_support::UNEXPLODED.clone()
}

fn object(c: &Content, id: &str) -> ObjectId {
    c.object_id(id).unwrap_or_else(|| panic!("object {id}"))
}

/// The lines of `stack`'s description, in English.
fn described(c: &Content, stack: &Stack) -> Vec<String> {
    (describe::lines(stack, c).iter())
        .map(|l| l.english(c))
        .collect()
}

fn identified(mut stack: Stack) -> Stack {
    assert!(stack.identify(), "something to learn");
    stack
}

/// The ladders several affixes climb (the owner's, #4636) are written out in each affix's file:
/// those of one ladder roll the same values, tier by tier.
#[test]
fn affixes_of_one_ladder_agree() {
    let c = content();
    let values = |id: &str| -> Vec<(u8, i32, i32)> {
        let tiers = &c.affixes().get(id).unwrap_or_else(|| panic!("{id}")).tiers;
        tiers.iter().map(|t| (t.dice, t.min, t.max)).collect()
    };
    for ladder in [
        "of_glass of_the_adder of_the_anvil of_the_living of_the_salamander of_the_storm of_warmth",
        "corrosive flaming freezing shocking venomous withering",
        "burly of_the_mule",
        "of_the_bear of_the_lion of_the_lynx of_the_owl of_the_ox of_the_sage",
        "keen of_slaying baleful of_ease nimble of_evasion supple of_reach of_farcasting \
         of_lingering of_wands of_siphoning of_the_hunt of_the_muse of_stillness of_health",
        "brutal of_ruin",
        "accurate glinting of_precision guarding hardened reinforced sturdy shimmering of_warding \
         oaken of_the_tortoise of_the_magus hunters steady hobnailed tireless potent",
    ] {
        let mut ids = ladder.split_whitespace();
        let first = values(ids.next().expect("an affix"));
        ids.for_each(|id| assert_eq!(values(id), first, "{id}"));
    }
}

/// No affix that rolls raises a skill: those that do are the uniques' alone (the owner, #4637).
#[test]
fn no_affix_that_rolls_raises_a_skill() {
    let c = content();
    for a in c.affixes().all().iter().filter(|a| a.weight > 0) {
        assert_ne!(a.effect, Effect::Skill, "{}", a.id);
    }
}

#[test]
fn every_affix_rolls_on_some_base_and_every_base_has_a_prefix_and_a_suffix() {
    let c = content();
    let bases: Vec<_> = (c.object_defs().iter())
        .filter_map(|o| Some((o, o.kind?)))
        .collect();
    for a in c.affixes().all() {
        let rolls = bases.iter().any(|&(o, kind)| may_roll(&c, a, kind, o));
        assert!(rolls, "{} rolls on nothing", a.id);
    }
    for (o, kind) in bases {
        for k in [AffixKind::Prefix, AffixKind::Suffix] {
            let any = (c.affixes().all().iter())
                .any(|a| a.kind == k && a.tiers_at(1) > 0 && may_roll(&c, a, kind, o));
            assert!(any, "{} has no {k:?} at item level 1", o.id);
        }
    }
}

/// So no item, which never has two affixes of one category, has two of one group either.
#[test]
fn the_affixes_of_one_group_share_a_category() {
    let c = content();
    let mut of = std::collections::BTreeMap::new();
    for a in c.affixes().all() {
        let category = of.entry(a.group()).or_insert(&a.category);
        assert_eq!(*category, &a.category, "{}", a.id);
    }
}

/// What holds of every magic or rare find made at item level `level`.
fn check_made(c: &Content, stack: &Stack, level: u8) {
    let (def, magic) = (c.object(stack.object), stack.magic().expect("magic"));
    magic.check(def, c).expect("valid");
    assert_eq!(magic.level, level, "made at its item level");
    assert!(def.level <= level, "{} at {level}", def.id);
    assert!(!magic.identified);
    let rolled = magic.rolled(c);
    let per = |k: AffixKind| rolled.iter().filter(|r| r.def.kind == k).count();
    let words = (magic.name.as_deref()).map_or(0, |n| n.split(' ').count());
    let (most, named) = match magic.rarity {
        Rarity::Magic => (1, 0),
        Rarity::Rare => (usize::from(c.affixes().most_per_kind), 2),
        other => panic!("{other:?}"),
    };
    assert!(per(AffixKind::Prefix) <= most && per(AffixKind::Suffix) <= most);
    assert_eq!(words, named, "a rare item has a name of two words");
    let categories: BTreeSet<_> = rolled.iter().map(|r| &r.def.category).collect();
    assert_eq!(
        categories.len(),
        rolled.len(),
        "a category twice: {magic:?}"
    );
    for r in rolled {
        let n = r.tier.expect("rolled");
        let tier = r.def.tier(n).expect("a tier");
        assert!(tier.level <= level, "{} tier {}", r.def.id, n);
        assert!(n <= c.affixes().rolled_tiers, "{} tier {}", r.def.id, n);
        assert!((tier.min..=tier.max).contains(&r.value), "{}", r.def.id);
        assert!(may_roll(c, r.def, def.kind.expect("a kind"), def));
    }
}

/// Finds of both grades from the first item level to past the last tier (60).
#[test]
fn every_magic_find_keeps_the_rules_of_its_making() {
    let c = content();
    let mut rng = Rng::stream(7, "magic-test");
    for level in [1, 3, 8, 24, 40, 60] {
        for (rarity, grade) in [
            (Rarity::Magic, LootGrade::Magic),
            (Rarity::Rare, LootGrade::Rare),
        ] {
            let spec = loot::Spec::new(loot::Origin::Floor, level).grade(grade);
            let mut seen = 0;
            while seen < 20 {
                let base = loot::base(&c, &spec, &mut rng).expect("a base");
                let none = &loot::Finder::NONE;
                let stack = loot::make(&c, &spec, base, 1, none, &mut rng);
                check_made(&c, &stack, level);
                seen += usize::from(stack.rarity() == rarity);
            }
        }
    }
}

/// `object` made as floor loot of item level `level`, at least of `grade`, from
/// `rng`.
fn made(c: &Content, object: &str, (level, grade): (u8, LootGrade), rng: &mut Rng) -> Stack {
    let spec = loot::Spec::new(loot::Origin::Floor, level).grade(grade);
    let base = self::object(c, object);
    loot::make(c, &spec, base, 1, &loot::Finder::NONE, rng)
}

/// A magic long sword's shape (a prefix, a suffix, or one of each) is drawn by the
/// `magic_affixes` weights: each shape on the first and the last draw of its band, after the
/// rarity's draw comes to magic. How often each comes is a balance probe (`cargo xtask balance
/// --only loot_magic_two`).
#[test]
fn a_magic_items_shape_is_drawn_by_the_magic_affixes_weights() {
    let c = content();
    let affixes = c.affixes();
    let rarities = affixes.rarity_weight(Rarity::Magic) + affixes.rarity_weight(Rarity::Rare);
    let [prefix, suffix, both] = affixes.magic_affixes;
    let total = prefix + suffix + both;
    let shapes = [
        (0, prefix, (1, 0)),
        (prefix, suffix, (0, 1)),
        (prefix + suffix, both, (1, 1)),
    ];
    for (from, weight, (prefixes, suffixes)) in shapes {
        for draw in [from, from + weight - 1] {
            let mut rng = drawing("shape", &[(rarities, 0), (total, draw)]);
            let stack = made(&c, "long_sword", (40, LootGrade::Magic), &mut rng);
            let rolled = stack.magic().expect("magic").rolled(&c);
            let per = |k: AffixKind| rolled.iter().filter(|r| r.def.kind == k).count();
            let shape = (per(AffixKind::Prefix), per(AffixKind::Suffix));
            assert_eq!(shape, (prefixes, suffixes), "draw {draw} of {total}");
        }
    }
}

/// A rare long sword's count of affixes is drawn by the `rare_counts` weights: each count on the
/// first and the last draw of its band (at item level 40, where enough may roll). How often each
/// comes is a balance probe (`cargo xtask balance --only loot_rare_rolled`).
#[test]
fn a_rare_items_count_is_drawn_by_the_rare_counts_weights() {
    let c = content();
    let affixes = c.affixes();
    let rare = affixes.rarity_weight(Rarity::Rare);
    let total: u32 = affixes.rare_counts.iter().map(|(_, w)| w).sum();
    let mut from = 0;
    for &(count, weight) in &affixes.rare_counts {
        for draw in [from, from + weight - 1] {
            let mut rng = drawing("count", &[(rare, 0), (total, draw)]);
            let stack = made(&c, "long_sword", (40, LootGrade::Rare), &mut rng);
            let rolled = stack.magic().expect("rare").affixes.len();
            assert_eq!(rolled, usize::from(count), "draw {draw} of {total}");
        }
        from += weight;
    }
}

/// A ring found as floor loot is normal, magic, or rare by the rarity weights: each on the
/// first and the last draw of its band. How often each comes is a balance probe (`cargo xtask
/// balance --only loot_rarity`).
#[test]
fn a_finds_rarity_is_drawn_by_the_rarity_weights() {
    let c = content();
    let weights = Rarity::ROLLED.map(|r| (r, c.affixes().rarity_weight(r)));
    let total: u32 = weights.iter().map(|(_, w)| w).sum();
    let ring = (c.object_defs().iter())
        .find(|o| o.is_jewellery() && o.kind.is_some())
        .map(|o| o.id.clone())
        .expect("a ring");
    let mut from = 0;
    for (rarity, weight) in weights {
        for draw in [from, from + weight - 1] {
            let mut rng = drawing("rarity", &[(total, draw)]);
            let stack = made(&c, &ring, (4, LootGrade::Any), &mut rng);
            assert_eq!(stack.rarity(), rarity, "draw {draw} of {total}");
        }
        from += weight;
    }
}

/// What an item of each rarity is called, unidentified and then identified, in a list and as a
/// label.
#[test]
fn an_identified_item_is_called_by_its_affixes_or_its_name() {
    let c = content();
    let called = |mut stack: Stack, unknown: &str, known: &str, label: &str| {
        assert_eq!(stack.describe(&c), unknown);
        assert!(stack.known_magic().is_none() && !stack.is_identified());
        assert!(stack.identify() && !stack.identify(), "once is enough");
        assert!(stack.known_magic().is_some());
        assert_eq!(
            [
                stack.describe(&c),
                stack.describe_truth(&c),
                stack.title(&c)
            ],
            [known, known, label]
        );
    };
    let sword = affixed(&c, "long_sword", &[("sharp", 2), ("of_the_bear", 1)]);
    let label = "Sharp long sword of the Bear";
    called(sword, "a long sword (magic)", &format!("a {label}"), label);
    let ring = affixed(&c, "iron_ring", &[("accurate", 1)]);
    let label = "Accurate iron ring";
    called(ring, "an iron ring (magic)", &format!("an {label}"), label);
    let mut arrows = affixed(&c, "arrow", &[("sharp", 1), ("of_durability", 25)]);
    arrows.count = 12;
    let known = "12 Sharp arrows of Durability";
    called(
        arrows,
        "12 arrows (magic)",
        known,
        "Sharp arrow of Durability",
    );
    let rare = [("hale", 3), ("of_the_owl", 1), ("radiant", 0)];
    let helm = affixed(&c, "iron_helm", &rare);
    called(
        helm,
        "an iron helm (rare)",
        "Grim Bite, an iron helm",
        "Grim Bite",
    );
    let unknown = affixed(&c, "arrow", &[("sharp", 1)]);
    assert_eq!(unknown.describe_truth(&c), "a Sharp arrow (unidentified)");
}

/// A rare item takes "the" where a sentence needs an article, a unique what its data writes, and
/// neither one in a list.
#[test]
fn a_named_item_takes_its_article_in_a_sentence_alone() {
    use crate::lang::Msg;
    use crate::msg;
    use crate::test_support::english_of;
    let c = content();
    let unique = |id: &str| identified(c.unique(id).expect(id).stack.clone());
    let helm = &[("hale", 3), ("of_the_owl", 1), ("radiant", 0)];
    for (stack, title, says) in [
        (
            identified(affixed(&c, "iron_helm", helm)),
            "Grim Bite",
            "You put on the Grim Bite.",
        ),
        (
            unique("brosinga_mene"),
            "Brosinga Mene",
            "You put on the Brosinga Mene.",
        ),
        (
            unique("sigerics_star"),
            "Sigeric's Star",
            "You put on Sigeric's Star.",
        ),
    ] {
        assert_eq!(stack.title(&c), title);
        let msg = Msg::new(msg::items::PUT_ON).role("what", stack.title_phrase(&c));
        assert_eq!(english_of(&c, &msg), says);
    }
    let helm = identified(affixed(&c, "iron_helm", helm));
    let msg = Msg::new(msg::items::PICK_UP).role("what", helm.phrase(&c));
    assert_eq!(
        english_of(&c, &msg),
        "You pick up the Grim Bite, an iron helm."
    );
    let falls = Msg::new(msg::turn::FALLS_BELOW).role("what", helm.title_phrase(&c));
    assert_eq!(
        english_of(&c, &falls),
        "The Grim Bite falls away to the ground far below."
    );
}

/// Unidentified, an item shows its base's numbers and names no affix; identified, its affixes
/// count and are said. Its item level is never shown.
#[test]
fn a_description_tells_the_affixes_only_once_identified() {
    let c = content();
    let sword = affixed(&c, "long_sword", &[("sharp", 2), ("of_proof", 1)]);
    let plain = described(&c, &Stack::one(object(&c, "long_sword")));
    let (unknown, numbers) = (described(&c, &sword), plain.last().expect("its numbers"));
    assert!(unknown.contains(numbers), "{unknown:?}");
    assert!((unknown.last()).is_some_and(|l| l.starts_with("Unidentified")));
    let known = described(&c, &identified(sword));
    assert!(known.contains(&format!("{numbers}+2")), "{known:?}");
    for (line, wants) in [
        ("Sharp I: +2 damage", true),
        ("Proof I: nothing can damage it", true),
        ("Item level", false),
    ] {
        assert!(!unknown.iter().any(|l| l.contains(line)), "{unknown:?}");
        assert_eq!(
            known.iter().any(|l| l.contains(line)),
            wants,
            "{line}: {known:?}"
        );
    }
}

/// An affix is named with its tier's numeral, a suffix without its "of", in Finnish in the
/// nominative; a unique's affixes, which have no tier, with none.
#[test]
fn a_description_names_each_affix_with_its_tier() {
    // The one content that holds the Finnish too.
    let c = crate::test_support::builtin();
    let said = |stack: &Stack, id: &str, language: &str| {
        let magic = stack.known_magic().expect("known");
        let rolled = magic.rolled(&c).into_iter().find(|r| r.def.id == id);
        let entry = crate::lang::Entry::new(0, describe::affix_name(&rolled.expect(id)));
        let (shown, key) = (c.shown_chain(language), &crate::lang::written_key);
        crate::lang::render_entry(&shown.chain(), &entry, c.lexicon(), key)
    };
    let mut boots = identified(affixed(
        &c,
        "leather_boots",
        &[("nimble", 1), ("of_evasion", 1)],
    ));
    boots.magic_mut().expect("magic").affixes[0].tier = 2;
    let unique = identified(c.unique("silverstrike").expect("a unique").stack.clone());
    for (stack, id, english, finnish) in [
        (&boots, "nimble", "Nimble II", "Notkea II"),
        (&boots, "of_evasion", "Evasion I", "Väistely I"),
        (&unique, "keen", "Keen", "Viiltävä"),
    ] {
        assert_eq!(said(stack, id, "en"), english);
        assert_eq!(said(stack, id, "fi"), finnish);
    }
    for (n, numeral) in [(1, "I"), (4, "IV"), (9, "IX"), (10, "X"), (14, "XIV")] {
        assert_eq!(describe::numeral(n), numeral);
    }
}

/// What a worn piece gives its wearer says so, and speed is told in words, never in percent.
#[test]
fn a_worn_pieces_affixes_say_what_they_give_the_wearer() {
    let c = content();
    let affixes = &[("vicious", 1), ("of_celerity", 14)];
    let words = described(&c, &identified(affixed(&c, "leather_gloves", affixes)));
    for line in [
        "Vicious I: +1 damage with every attack",
        "Celerity I: all your attacks are much faster",
    ] {
        assert!(words.iter().any(|w| w == line), "{line}: {words:?}");
    }
    for (object, affix, line) in [
        ("iron_ring", ("tireless", 3), "+3 to maximum stamina"),
        ("iron_ring", ("of_fury", 4), "+4 to maximum rage"),
        ("leather_boots", ("of_shadows", 30), "+30 to Stealth"),
        (
            "chain_mail",
            ("mage_wrought", 7),
            "hinders casting 7 points less",
        ),
    ] {
        let words = described(&c, &identified(affixed(&c, object, &[affix])));
        assert!(words.iter().any(|w| w.contains(line)), "{line}: {words:?}");
    }
}

/// How an item is used is said of what is used so, and of nothing else.
#[test]
fn a_description_says_how_the_item_is_used() {
    let c = content();
    let mithril = c.material_id("mithril").expect("mithril");
    let mithril = crate::item_parts::ItemPart::material(&c, None, mithril);
    let light = Stack::one(object(&c, "great_sword")).with_parts(vec![mithril]);
    let one = |id: &str| Stack::one(object(&c, id));
    let slows = "Slows the blows and throws beside it";
    for (stack, line, says) in [
        (one("long_sword"), "Long blade, for the main hand", true),
        (one("great_sword"), "Great blade, for both hands", true),
        (one("great_sword"), "Slow to strike", true),
        (one("long_sword"), "Slow to strike", false),
        (one("war_hammer"), "Pierces armour", true),
        (one("long_sword"), "Pierces armour", false),
        (
            one("long_bow"),
            "Bow, readied as a missile weapon; shoots arrows",
            true,
        ),
        (one("arrow"), "Ammunition, quivered; shot from bows", true),
        (one("chain_mail"), "Worn: body", true),
        (one("tower_shield"), slows, true),
        (one("buckler"), slows, false),
        (light, "Light in the hand", true),
        (one("great_sword"), "Light in the hand", false),
    ] {
        let words = described(&c, &stack);
        assert_eq!(words.iter().any(|w| w == line), says, "{line}: {words:?}");
        // A fact, never a number.
        assert!(!words.iter().any(|w| w.contains("enetrat")), "{words:?}");
    }
}

/// The numbers of a weapon, a bow, and a piece of armour, each in its own line's words.
#[test]
fn a_description_tells_the_base_items_numbers() {
    let object = |id: &str, fields: &str| {
        format!(
            "[[object]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"?\"\nfg = \"#ffffff\"\n\
             materials = [\"iron\"]\nweight = 1500\nvalue = 1\n{fields}\n"
        )
    };
    let text = [
        object(
            "test sword",
            "class = \"melee_weapons\"\nkind = \"weapon\"\nslot = \"main_hand\"\ncategory = \"long_blades\"\n\
             tier = \"standard\"\nattack_cost = 1000\ndamage = \"1d9\"\nthreat = 20\n\
             damage_type = [\"slashing\", \"piercing\"]",
        ),
        object(
            "test bow",
            "class = \"missile_weapons\"\nkind = \"launcher\"\nslot = \"missile_weapon\"\nlaunches = \"arrow\"\n\
             category = \"bows\"\ntier = \"standard\"\nattack_cost = 1000\ndamage = \"1d8+2\"\n\
             crit = 3\nstrength = 14\nrange = 15\ndamage_type = \"piercing\"",
        ),
        object(
            "test mail",
            "class = \"body_armour\"\narmour_skill = \"heavy_armour\"\nslot = \"body\"\n\
             armour = 2\nprotection = 3\nprotects = { slashing = 1, piercing = -1 }\nmax_dex = 4",
        ),
    ]
    .concat()
    .replace("id = \"test ", "id = \"test_");
    let c = scene("").file("data/objects/test.toml", &text).content();
    let rows: [(&str, &[&str]); 3] = [
        (
            "test_sword",
            &[
                "Test sword · iron · 1.5 kg",
                "Damage 1d9; criticals on 20–24, ×2 damage",
                "Slashing or piercing damage",
                "To hit +0, damage 1d9",
            ],
        ),
        (
            "test_bow",
            &[
                "Damage 1d8+2 a shot; criticals on 22–24, ×3 damage",
                "Piercing damage",
                "Needs Strength 14 to draw",
                "Shoots up to 15 cells",
                "To hit +0, damage 1d8+2, range 15",
            ],
        ),
        (
            "test_mail",
            &[
                "Armour +2",
                "Protection 3 (+1 against slashing, −1 against piercing)",
                "Dexterity adds at most +4 to Defence while worn",
                "Dv +2, Pv 3",
            ],
        ),
    ];
    for (id, lines) in rows {
        let words = described(&c, &Stack::one(self::object(&c, id)));
        for line in lines {
            assert!(words.iter().any(|w| w == line), "{line}: {words:#?}");
        }
    }
}

#[test]
fn bad_items_are_refused() {
    let c = content();
    let sword = c.object(object(&c, "long_sword"));
    let magic = |affixes: &[(&str, u8, i32)], name: Option<&str>| Magic {
        rarity: if name.is_some() {
            Rarity::Rare
        } else {
            Rarity::Magic
        },
        level: 5,
        affixes: (affixes.iter())
            .map(|(id, tier, value)| Affix {
                id: (*id).into(),
                tier: *tier,
                value: *value,
            })
            .collect(),
        name: name.map(Into::into),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let bad = [
        (magic(&[], None), "an affix"),
        (magic(&[("nonsense", 1, 1)], None), "unknown affix"),
        (magic(&[("hale", 1, 3)], None), "does not roll"),
        (magic(&[("sharp", 9, 1)], None), "no tier"),
        (magic(&[("sharp", 1, 3)], None), "rolls 1 to 1"),
        (
            magic(&[("sharp", 1, 1), ("glinting", 1, 1)], None),
            "at most 1 prefixes",
        ),
        (
            magic(
                &[("sharp", 1, 1), ("glinting", 1, 1), ("of_precision", 1, 1)],
                Some("X"),
            ),
            "two affixes of category `accuracy`",
        ),
        (
            magic(&[("heavy", 1, 2), ("of_wounding", 1, 2)], Some("X")),
            "two affixes of category `extra_damage`",
        ),
    ];
    for (m, needle) in bad {
        let e = m.check(sword, &c).expect_err(needle);
        assert!(e.contains(needle), "{e}");
    }
    let mut rare = magic(&[("sharp", 1, 1)], None);
    rare.rarity = Rarity::Rare;
    assert!(rare.check(sword, &c).is_err(), "a rare item has a name");
    let rock = c.object(object(&c, "rock"));
    assert!(
        magic(&[("sharp", 1, 1)], None).check(rock, &c).is_err(),
        "no kind"
    );
}

#[test]
fn magic_stacks_join_only_the_same_magic() {
    let c = content();
    let sharp = affixed(&c, "arrow", &[("sharp", 1)]);
    let plain = Stack::new(object(&c, "arrow"), 5);
    let mut pile = vec![plain.clone()];
    crate::object::add_to_pile(&mut pile, &[sharp.clone(), sharp.clone()], &c);
    assert_eq!(
        pile.len(),
        2,
        "the sharp arrows join each other, not the plain ones"
    );
    assert_eq!((pile[0].count, pile[1].count), (2, 5));
}

/// Whatever the player knows of either: the stack joined keeps the more known of the two.
#[test]
fn stacks_of_one_roll_join_and_keep_the_greater_knowledge() {
    let c = content();
    let unknown = affixed(&c, "arrow", &[("sharp", 1)]);
    let with = |know: fn(&mut Magic)| {
        let mut stack = unknown.clone();
        know(stack.magic_mut().expect("magic"));
        stack
    };
    let knowing: [fn(&mut Magic); 3] = [
        |m| m.identified = true,
        |m| m.curse_known = true,
        |m| m.carried = 60,
    ];
    for known in knowing.map(with) {
        for (held, found) in [(&known, &unknown), (&unknown, &known)] {
            let mut pack = vec![held.clone()];
            crate::object::add_to_inventory(&mut pack, found.clone(), &c);
            let mut both = known.clone();
            both.count = 2;
            assert_eq!(pack, [both]);
        }
    }
}

/// A spell scroll is among loot's bases from its own item level on, and not below it: the deep
/// spells come only deep. Which spell each scroll teaches and how common it is are data.
#[test]
fn a_spell_scroll_is_found_from_its_own_item_level_and_not_below() {
    let c = content();
    let among = |id: ObjectId, level: u8| {
        let spec = loot::Spec::new(loot::Origin::Floor, level);
        loot::bases(&c, &spec).iter().any(|&(o, _)| o == id)
    };
    let scrolls = (c.object_defs().iter().enumerate())
        .filter(|(_, o)| o.frequency > 0 && o.read.as_ref().is_some_and(|r| r.spell().is_some()));
    for (i, def) in scrolls {
        let id = ObjectId(i as u16);
        assert!(among(id, def.level.max(1)), "{} at {}", def.id, def.level);
        if def.level > 1 {
            assert!(!among(id, def.level - 1), "{} below {}", def.id, def.level);
        }
    }
}

/// Global effects add up over what is worn, but for Deflection, whose best counts; a pooled one
/// counts for its own pool alone.
#[test]
fn what_worn_things_give_sums_by_each_effects_rule() {
    let c = content();
    let of = |slot: &'static str, object, affixes| (slot, affixed(&c, object, affixes));
    let inventory = [
        of(
            "left_ring",
            "iron_ring",
            &[("shimmering", 5), ("of_fury", 7)],
        ),
        of(
            "right_ring",
            "iron_ring",
            &[("tireless", 2), ("of_thrift", 6)],
        ),
        of("feet", "leather_boots", &[("nimble", 1), ("of_warding", 3)]),
        of(
            "hands",
            "leather_gloves",
            &[("nimble", 3), ("of_precision", 8)],
        ),
        of("neck", "gold_amulet", &[("tireless", 1)]),
        of("body", "chain_mail", &[("mage_wrought", 9)]),
    ];
    let mut worn = crate::equipment::Equipment::default();
    for (i, (slot, _)) in inventory.iter().enumerate() {
        worn.put(&[c.slot_id(slot).expect(slot)], i);
    }
    let mods = Mods::worn(&inventory.map(|(_, stack)| stack), &worn, &c);
    for (effect, want) in [
        (Effect::Deflection, 5),
        (Effect::Dodge, 4),
        (Effect::ToHit, 8),
        (Effect::ManaCost, 6),
        (Effect::SpellEase, 0),
        (Effect::ResourceMax, 0),
    ] {
        assert_eq!(mods.get(effect), want, "{effect:?}");
    }
    let max = |id: &str| mods.resource(Effect::ResourceMax, c.resource_id(id).expect(id));
    assert_eq!([max("stamina"), max("rage"), max("inspiration")], [3, 7, 0]);
}

/// A weapon's attack effects and a piece's ease of casting are the item's own; a stat is its
/// wearer's.
#[test]
fn an_items_own_effects_are_apart_from_its_wearers() {
    let c = content();
    let sword = affixed(&c, "long_sword", &[("sharp", 2), ("of_the_bear", 3)]);
    let own = Mods::local(&sword, &c);
    let strength = own.stat(crate::stats::Stat::Strength);
    assert_eq!((own.get(Effect::Damage), strength), (2, 0));
    let mail = affixed(&c, "chain_mail", &[("mage_wrought", 9)]);
    assert_eq!(Mods::local(&mail, &c).get(Effect::SpellEase), 9);
}

#[test]
fn a_faster_action_takes_at_least_half_its_time_and_no_less_than_the_cheapest() {
    for (cost, percent, faster) in [(1000, 10, 900), (1000, 90, 500), (120, 50, 100)] {
        assert_eq!(mods::faster(cost, percent), faster, "{cost} by {percent} %");
    }
}

/// A curse's percent, below 0, adds as much, at most as much again.
#[test]
fn a_curse_at_most_doubles_a_cost_or_a_weight() {
    for (percent, more) in [(-10, 1100), (-100, 2000), (-300, 2000)] {
        assert_eq!(mods::faster(1000, percent), more, "{percent}");
        assert_eq!(mods::less(1000, percent), u64::from(more), "{percent}");
    }
}

/// Mage-wrought eases only a piece that hinders casting: clothing (a robe) and a pipe weigh
/// something but are of no armour class (`[somatic] classes`), so it never rolls on them.
#[test]
fn mage_wrought_never_rolls_on_clothing_or_a_pipe() {
    let c = content();
    let a = c.affixes().get("mage_wrought").expect("mage_wrought");
    let def = |id: &str| c.object(object(&c, id));
    assert!(may_roll(&c, a, ItemKind::Body, def("chain_mail")));
    assert!(!may_roll(&c, a, ItemKind::Body, def("robe")), "a robe");
    let weightless = crate::content::ObjectDef {
        weight: 0,
        ..def("chain_mail").clone()
    };
    assert!(!may_roll(&c, a, ItemKind::Body, &weightless), "no weight");
    assert!(!may_roll(&c, a, ItemKind::Pipe, def("pipe")), "a pipe");
}

/// The flat roll: evenly among every tier the item level reaches, tier 1 to the highest, and
/// none above the cap.
#[test]
fn tiers_roll_flat_over_every_tier_the_item_level_reaches() {
    use crate::content::Tier;
    let ladder = |levels: &[u8]| AffixDef {
        id: "x".into(),
        name: "X".into(),
        kind: AffixKind::Prefix,
        effect: Effect::Damage,
        category: "x".into(),
        skill: None,
        damage_type: None,
        resource: None,
        tag: None,
        bases: vec![ItemKind::Weapon],
        weight: 100,
        cursed: false,
        tiers: (levels.iter())
            .map(|&level| Tier {
                level,
                dice: 1,
                min: 1,
                max: 1,
                light: None,
            })
            .collect(),
    };
    let a = ladder(&[1, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40]);
    let mut affixes = Affixes::default();
    affixes.rolled_tiers = 4;
    let rolled = |a: &AffixDef, level| loot::tiers_rolled(&affixes, a, level);
    assert_eq!(rolled(&a, 1), 0..1, "level 1: tier 1");
    assert_eq!(rolled(&a, 7), 0..2, "level 7: tiers 1 and 2");
    assert_eq!(rolled(&a, 12), 0..4, "level 12: tiers 1 to 4");
    assert_eq!(rolled(&a, 40), 0..4, "level 40: no tier above the cap");
    let gap = ladder(&[3, 12]);
    assert_eq!(rolled(&gap, 2), 0..0, "none found");
    assert_eq!(rolled(&gap, 9), 0..1, "a gap: the first");
}

/// An affix's tier is one even draw among those the item level reaches: the first on the
/// lowest draw, the top one on the highest (a long sword's first prefix of more than one tier at
/// item level 40, picked on the first draw of its band).
#[test]
fn loot_rolls_an_affixes_tier_evenly_from_the_first_to_the_top() {
    let c = crate::test_support::builtin();
    let sword = c.object(object(&c, "long_sword"));
    let mut open: Vec<&AffixDef> = (c.affixes().all().iter())
        .filter(|a| a.kind == AffixKind::Prefix && a.weight > 0 && a.tiers_at(40) > 0)
        .filter(|a| may_roll(&c, a, sword.kind.expect("a weapon"), sword))
        .collect();
    open.sort_by(|a, b| a.id.cmp(&b.id));
    let total: u32 = open.iter().map(|a| a.weight).sum();
    let (mut from, mut chosen) = (0, None);
    for a in &open {
        if loot::tiers_rolled(c.affixes(), a, 40).len() > 1 {
            chosen = Some(*a);
            break;
        }
        from += a.weight;
    }
    let a = chosen.expect("a prefix of several tiers");
    let tiers = u32::try_from(loot::tiers_rolled(c.affixes(), a, 40).len()).expect("few");
    for (draw, tier) in [(0, 1), (tiers - 1, tiers)] {
        let rng = &mut crate::test_support::drawing("tier", &[(total, from), (tiers, draw)]);
        let got =
            loot::roll_affix(&c, rng, sword, (40, true), AffixKind::Prefix, &[]).expect("an affix");
        assert_eq!(
            (got.id.as_str(), u32::from(got.tier)),
            (a.id.as_str(), tier)
        );
    }
}

/// Every element (a damage type that is not physical) has a typed resistance suffix, and every
/// one but force an elemental weapon prefix: force stays the spells' kind.
#[test]
fn every_element_has_a_resistance_and_all_but_force_a_weapon_prefix() {
    let c = content();
    let of = |effect: Effect, kind: crate::content::DamageTypeId| {
        (c.affixes().all().iter())
            .filter(|a| a.effect == effect && a.damage_type == Some(kind))
            .count()
    };
    for (i, t) in c.damage_types().iter().enumerate() {
        let kind = crate::content::DamageTypeId(i as u8);
        if t.physical {
            assert_eq!(
                of(Effect::Elemental, kind) + of(Effect::Resistance, kind),
                0
            );
            continue;
        }
        assert_eq!(of(Effect::Resistance, kind), 1, "a suffix resists {}", t.id);
        let prefixes = if t.id == "force" { 0 } else { 1 };
        assert_eq!(of(Effect::Elemental, kind), prefixes, "{}'s prefixes", t.id);
    }
}

/// Whether of Proof may roll on a long sword at item level `level` (one of the suffixes a pick
/// draws among there).
fn proof_may_roll(c: &Content, level: u8) -> bool {
    let sword = c.object(object(c, "long_sword"));
    let proof = c.affixes().get("of_proof").expect("of Proof");
    proof.weight > 0
        && proof.tiers_at(level) > 0
        && may_roll(c, proof, sword.kind.expect("a weapon"), sword)
}

/// Of Proof rolls in loot from its first tier's item level, and never below it.
#[test]
fn of_proof_may_roll_from_its_first_tiers_level_and_not_below() {
    let c = content();
    let first = c.affixes().get("of_proof").expect("of Proof").tiers[0].level;
    assert!(proof_may_roll(&c, first));
    assert!(!proof_may_roll(&c, first - 1));
}

/// A tier's `dice` are the affix's: a top tier of several dice adds them all, as extra damage or
/// as an element's, and the description says so.
#[test]
fn a_tier_of_two_dice_adds_two_dice() {
    use crate::combat::Profile;
    use crate::dice::Dice;
    let c = content();
    let topped = |id: &str, sides: i32| {
        let tiers = &c.affixes().get(id).expect(id).tiers;
        let mut sword = affixed(&c, "long_sword", &[(id, sides)]);
        sword.magic_mut().expect("magic").affixes[0].tier = u8::try_from(tiers.len()).expect("few");
        let mut p = Profile::bare(&sword.attack(&c).expect("a weapon"));
        Mods::local(&sword, &c).sharpen(&mut p);
        let dice = Dice::of(u32::from(tiers.last().expect("tiers").dice), sides as u32);
        assert!(
            tiers.last().expect("tiers").dice > 1,
            "{id}'s top tier is of several dice"
        );
        (sword, p, dice)
    };
    let (sword, heavy, dice) = topped("heavy", 10);
    assert_eq!(heavy.extra, Some(dice));
    let says = described(&c, &identified(sword));
    assert!(
        says.iter()
            .any(|l| l.contains(&format!("adds {dice} damage"))),
        "{says:?}"
    );
    let (_, flaming, dice) = topped("flaming", 8);
    assert_eq!(flaming.riders.last().map(|r| r.dice), Some(dice));
}

/// Dice of one kind from two pieces: as many as the most, their sides as great as all of them at
/// best.
#[test]
fn summed_dice_come_to_as_much_at_best() {
    use crate::dice::Dice;
    for (most, count, dice) in [
        (20 + 12, 2, Some(Dice::of(2, 16))),
        (8 + 6, 1, Some(Dice::of(1, 14))),
        (1, 1, None),
    ] {
        assert_eq!(
            mods::summed_dice(most, count),
            dice,
            "{count} dice, {most} at best"
        );
    }
}

/// Ammunition is found in stacks of `ammo`'s range, its least and its most each on a draw.
#[test]
fn ammunition_is_found_in_stacks_of_the_ammo_range() {
    let c = content();
    let missiles = [c.item_class_id("missiles").expect("missiles")];
    let spec = loot::Spec::new(loot::Origin::Floor, 4).classes(&missiles);
    let bases = loot::bases(&c, &spec);
    let total = bases.iter().map(|(_, w)| w).sum();
    let ammo = |&(o, _): &(ObjectId, u32)| c.object(o).kind == Some(ItemKind::Ammo);
    let first = bases.iter().position(ammo).expect("ammunition");
    let from = bases[..first].iter().map(|(_, w)| w).sum();
    let [least, most] = c.loot_sources().ammo.map(|n| n as u32);
    let span = most - least + 1;
    for draw in [0, span - 1] {
        let mut rng = drawing("ammo", &[(total, from), (span, draw)]);
        let none = &loot::Finder::NONE;
        let found = loot::find(c.view(""), &spec, none, &mut BTreeSet::new(), &mut rng);
        let found = found.expect("a find");
        assert_eq!((found.object, found.count), (bases[first].0, least + draw));
    }
}
