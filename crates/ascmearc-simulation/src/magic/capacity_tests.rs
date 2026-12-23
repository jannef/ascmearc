//! Affix capacity and the trim (docs/dev/items.md).

use super::*;
use crate::content::{Cutting, ItemHarm, TalentEffect};
use crate::item_parts::ItemPart;
use crate::magic::{Affix, LootGrade, Quality, Rarity, loot};
use crate::talent::FortuneEffect;
use crate::test_support::builtin as content;
use std::collections::BTreeSet;

fn object(c: &Content, id: &str) -> crate::content::ObjectId {
    c.object_id(id)
        .unwrap_or_else(|| panic!("no object `{id}`"))
}

/// One of `id`, made of `main` if given, of `quality` if given, with a gem of `cut` in its
/// ornament part if given.
fn item(
    c: &Content,
    id: &str,
    main: Option<&str>,
    quality: Option<Quality>,
    gem: Option<(&str, &str)>,
) -> Stack {
    let o = object(c, id);
    let def = c.object(o);
    let mut own = Vec::new();
    if let Some(m) = main {
        own.push(ItemPart::material(
            c,
            None,
            c.material_id(m).expect("material"),
        ));
    }
    if let Some((g, cut)) = gem {
        let gems = c.gems();
        let cutting = Cutting {
            size: gems.plain().size,
            cut: gems.cut_id(cut).expect("cut"),
        };
        let part = crate::gem::ornament_part(c, def);
        own.push(ItemPart::gem(
            c,
            part,
            c.material_id(g).expect("gem"),
            cutting,
        ));
    }
    let mut stack = Stack::one(o);
    if !own.is_empty() {
        stack = stack.with_parts(own);
    }
    if let Some(q) = quality {
        stack.set_worked(q.worked(def).expect("arms or armour"));
    }
    stack
}

/// The base's two, one more for jewellery and one less for ammunition, and what its quality, its
/// main part's `binding`, its gem, and its maker's mark add: at least 1, at most [`most`].
#[test]
fn an_item_holds_what_its_kind_make_material_and_gem_come_to() {
    use Quality::{Fine, Marvellous, Masterwork};
    let c = content();
    let sword = "long_sword";
    let (ruby, finest) = (Some(("ruby", "fair")), Some(("ruby", "flawless")));
    let rows = [
        (sword, "steel", None, None, 0),
        (sword, "steel", Some(Fine), None, 0),
        (sword, "steel", Some(Marvellous), None, 1),
        (sword, "steel", Some(Masterwork), None, 2),
        (sword, "steel", None, ruby, 1),
        (sword, "steel", None, finest, 2),
        (sword, "mithril", None, None, 0),
        (sword, "silver", None, None, 0),
        (sword, "mithril", Some(Masterwork), finest, 4),
        ("gold_ring", "iron", None, None, 1),
        ("gold_ring", "mithril", None, ruby, 2),
        ("arrow", "iron", None, None, -1),
        ("arrow", "iron", Some(Masterwork), None, 1),
    ];
    let mut bindings = BTreeSet::new();
    for (id, material, quality, gem, adds) in rows {
        let stack = item(&c, id, Some(material), quality, gem);
        let binding = i32::from(c.material(c.material_id(material).expect(material)).binding);
        bindings.insert(binding.signum());
        let want = (BASE + adds + binding).clamp(1, i32::from(most(&c)));
        let holds = i32::from(capacity(&stack, &c));
        assert_eq!(holds, want, "{material} {id}, {quality:?}, {gem:?}");
    }
    assert_eq!(
        bindings,
        BTreeSet::from([-1, 0, 1]),
        "materials of every sign"
    );
}

/// Damaged, a piece holds what a plain one does, and repaired no more.
#[test]
fn a_damaged_masterwork_counts_as_plain() {
    let c = content();
    let mut sword = item(&c, "long_sword", None, Some(Quality::Masterwork), None);
    let plain = capacity(&item(&c, "long_sword", None, None, None), &c);
    assert!(capacity(&sword, &c) > plain);
    let mut worked = sword.worked().cloned().expect("worked");
    worked.damage(ItemHarm::Rust);
    sword.set_worked(worked.clone());
    assert_eq!(capacity(&sword, &c), plain);
    worked.repair();
    sword.set_worked(worked);
    assert_eq!(
        capacity(&sword, &c),
        plain,
        "repair does not raise it again"
    );
}

/// `p` prefixes then `s` suffixes that may roll on a long sword, of distinct categories.
fn affixes(c: &Content, p: usize, s: usize) -> Vec<Affix> {
    let def = c.object(object(c, "long_sword"));
    let kind = def.kind.expect("a weapon");
    let mut out = Vec::new();
    for (want, n) in [(AffixKind::Prefix, p), (AffixKind::Suffix, s)] {
        let mut taken: Vec<&str> = Vec::new();
        for a in c.affixes().all() {
            if out
                .iter()
                .filter(|x: &&Affix| c.affixes().get(&x.id).is_some_and(|d| d.kind == want))
                .count()
                == n
            {
                break;
            }
            if a.kind == want
                && super::super::may_roll(c, a, kind, def)
                && !taken.contains(&a.category.as_str())
            {
                taken.push(&a.category);
                out.push(Affix {
                    id: a.id.as_str().into(),
                    tier: 1,
                    value: a.tiers[0].max,
                });
            }
        }
    }
    out
}

fn rare(affixes: Vec<Affix>) -> Magic {
    Magic {
        rarity: Rarity::Rare,
        level: 12,
        affixes,
        name: Some("Grim Bite".into()),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    }
}

fn kinds(c: &Content, m: &Magic) -> (usize, usize) {
    let p = (m.affixes.iter())
        .filter(|a| {
            c.affixes()
                .get(&a.id)
                .is_some_and(|d| d.kind == AffixKind::Prefix)
        })
        .count();
    (p, m.affixes.len() - p)
}

#[test]
fn the_trim_takes_from_the_kind_with_more_and_a_suffix_on_a_tie() {
    let c = content();
    // (prefixes, suffixes, capacity) → what is left.
    let cases = [
        ((2, 2), 1, (1, 0)),
        ((2, 2), 2, (1, 1)),
        ((2, 2), 3, (2, 1)),
        ((3, 3), 1, (1, 0)),
        ((3, 3), 2, (1, 1)),
        ((3, 3), 3, (2, 1)),
        ((3, 3), 4, (2, 2)),
        ((3, 3), 5, (3, 2)),
        ((3, 1), 1, (1, 0)),
        ((3, 1), 2, (1, 1)),
        ((3, 1), 3, (2, 1)),
        ((3, 1), 4, (3, 1)),
        ((1, 3), 2, (1, 1)),
        ((1, 3), 1, (1, 0)),
    ];
    for ((p, s), room, want) in cases {
        let mut m = rare(affixes(&c, p, s));
        assert_eq!(kinds(&c, &m), (p, s));
        trim(&mut m, room, &mut Rng::stream(1, "trim"), &c);
        assert_eq!(kinds(&c, &m), want, "{p}+{s} at {room}");
        // A trimmed rare stays rare, with its name.
        assert_eq!(m.rarity, Rarity::Rare);
        assert_eq!(m.name.as_deref(), Some("Grim Bite"));
    }
}

#[test]
fn the_trim_draws_only_when_it_trims() {
    let c = content();
    let mut rng = Rng::stream(3, "trim");
    let before = rng.clone().below(1_000_000);
    let mut m = rare(affixes(&c, 1, 1));
    trim(&mut m, 2, &mut rng, &c);
    assert_eq!(m.affixes.len(), 2);
    assert_eq!(
        rng.clone().below(1_000_000),
        before,
        "no draw for an item that fits"
    );
    trim(&mut m, 1, &mut rng, &c);
    assert_eq!(m.affixes.len(), 1);
    assert_ne!(rng.below(1_000_000), before, "one draw for the trim");
}

/// Every path that makes an item trims it: a rare item, which rolls three affixes or more, that
/// holds two.
#[test]
fn every_loot_path_holds_its_items_to_their_capacity() {
    let c = content();
    assert!(c.affixes().rare_counts.iter().all(|&(n, _)| n > 2));
    let sword = object(&c, "long_sword");
    let spec = |origin| loot::Spec::new(origin, 12).grade(LootGrade::Rare);
    let none = &loot::Finder::NONE;
    type Path<'a> = (&'a str, &'a dyn Fn(&mut Rng) -> Stack);
    let paths: [Path; 4] = [
        ("make", &|r| {
            loot::make(&c, &spec(loot::Origin::Kit), sword, 1, none, r)
        }),
        ("heirloom", &|r| loot::heirloom(&c, r, sword, 6, (12, None))),
        ("find", &|r| {
            let found = &mut crate::test_support::pool_found(&c);
            loot::find(c.view(""), &spec(loot::Origin::Floor), none, found, r).expect("a find")
        }),
        ("a creature's gear", &|r| {
            let gear = spec(loot::Origin::Gear);
            let made = loot::make_unfinished(&c, &gear, sword, 1, none, r);
            let mut pack = crate::kit::Pack {
                items: vec![made],
                ..Default::default()
            };
            crate::gear::finish(&c, r, &mut pack);
            pack.items.remove(0)
        }),
    ];
    for (path, make) in paths {
        let of_two = |s: &Stack| s.rarity() == Rarity::Rare && capacity(s, &c) == 2;
        let mut rng = crate::test_support::rigged_stream(path, |r| of_two(&make(r)));
        let affixes = make(&mut rng).magic().expect("rare").affixes.len();
        assert_eq!(affixes, 2, "{path}");
    }
}

/// Nothing trims what a level or a vault writes, or an heirloom of the most affixes: none is
/// written with more than it holds. (A unique holds what its table sets.)
#[test]
fn no_written_item_exceeds_its_capacity() {
    let c = content();
    let levels = c.levels().chain(c.vaults().iter().map(|v| &v.template));
    let written: Vec<&Stack> = (levels.flat_map(|l| l.objects.values().flatten()))
        .filter(|s| s.magic().is_some() && !s.is_unique())
        .collect();
    assert!(!written.is_empty(), "magic items in the levels");
    for stack in written {
        let held = stack.magic().map_or(0, |m| m.affixes.len());
        assert!(
            held <= usize::from(capacity(stack, &c)),
            "{}",
            stack.describe_truth(&c)
        );
    }
    let mut heirlooms = 0;
    for effect in c.talents().iter().flat_map(|(_, def)| &def.effects) {
        let TalentEffect::Fortune(FortuneEffect::Heirloom {
            weapons,
            fallback,
            max,
            quality,
            ..
        }) = effect
        else {
            continue;
        };
        for weapon in weapons.values().chain([fallback]) {
            let room = capacity(&item(&c, weapon, None, *quality, None), &c);
            assert!(
                *max <= room,
                "heirloom `{weapon}`: {max} affixes, capacity {room}"
            );
            heirlooms += 1;
        }
    }
    assert!(heirlooms > 0, "an heirloom's weapons");
}
