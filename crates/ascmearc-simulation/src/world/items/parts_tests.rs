//! Objects made of parts: every built-in object's parts
//! are valid, the main part is what a single material was, names show the gems and precious
//! metals, descriptions every part, before identification too, and value follows the parts'
//! materials by their shares. Items carry their base item's parts, with their own gems in place
//! (`gem_tests.rs`), so loot, creature kits, and saves keep them.

use crate::content::{LevelTemplate, ObjectId, Part};
use crate::magic::describe::lines;
use crate::test_support::{affixed, builtin as content, scene};
use crate::world::*;

fn object(content: &Content, id: &str) -> ObjectId {
    content
        .object_id(id)
        .unwrap_or_else(|| panic!("object {id}"))
}

fn part(content: &Content, part: &str, material: &str, share: u8) -> Part {
    Part {
        part: Some(content.part_id(part).expect("part")),
        material: content.material_id(material).expect("material"),
        share,
        gem: None,
    }
}

/// Every part of `stack` checks out against its base item: the same parts, valid shares, the
/// main part first, and a name and value made of them. A stack with parts of its own (a loose
/// gem, an ornament, another material) is its base item's parts with its own in their
/// place, each material from its part's construction list.
fn check_stack(content: &Content, stack: &Stack) {
    let def = content.object(stack.object);
    if let Some(own) = stack.own_parts() {
        crate::item_parts::check(def, own, content).expect("valid parts");
        let parts = stack.parts(content);
        assert_eq!(parts.iter().map(|p| u32::from(p.share)).sum::<u32>(), 100);
        let varied = (def.parts.iter().zip(parts.iter())).any(|(b, p)| b.material != p.material);
        assert!(
            parts.iter().any(|p| p.gem.is_some()) || varied,
            "{}",
            def.id
        );
        for (i, part) in parts.iter().enumerate().take(def.parts.len()) {
            if part.gem.is_none() {
                assert!(def.made_of(i).contains(&part.material), "{}", def.id);
            }
        }
        assert!(stack.value(content) > 0 || def.value == 0, "{}", def.id);
        return;
    }
    let parts = stack.parts(content);
    assert!(!parts.is_empty() && parts.len() <= crate::content::MAX_OBJECT_PARTS);
    assert_eq!(parts.iter().map(|p| u32::from(p.share)).sum::<u32>(), 100);
    assert!(parts.iter().all(|p| p.share >= 1), "{}", def.id);
    assert!(parts[1..].iter().all(|p| p.part.is_some()), "{}", def.id);
    assert_eq!(def.material(), parts[0].material);
    // A creature's gear may be damaged or improved: its worth follows its grade.
    let worth = u64::from(def.value) * u64::from(stack.count);
    let worth = stack.worked().map_or(worth, |w| w.value(worth, 0));
    assert_eq!(stack.value(content), worth);
    let name = if stack.count == 1 {
        &def.name
    } else {
        &def.plural
    };
    // A piece is named by its group's form word ("a steel ingot", data/stock.toml).
    let named = stack.describe(content).contains(name) || def.id == crate::piece::ID;
    assert!(named, "{}", def.id);
}

#[test]
fn every_object_is_made_of_valid_parts_the_main_one_first() {
    let content = content();
    for (i, def) in content.object_defs().iter().enumerate() {
        check_stack(&content, &Stack::one(ObjectId(i as u16)));
        assert_eq!(def.value_with(&def.parts, &content), def.value);
    }
    // Corpses are of one part, the corpses' material.
    let corpse = content.object(object(&content, "kobold_corpse"));
    assert_eq!(
        corpse.parts,
        [Part::whole(content.material_id("flesh").unwrap())]
    );
}

#[test]
fn names_show_gems_and_precious_metals_descriptions_every_part() {
    let content = content();
    for (id, count, name, parts) in [
        (
            "gold_amulet",
            1,
            "a gold and ruby amulet",
            "gold chain, ruby setting",
        ),
        (
            "gold_amulet",
            2,
            "2 gold and ruby amulets",
            "gold chain, ruby setting",
        ),
        // The leather is plain: only the description shows it.
        (
            "amber_amulet",
            1,
            "an amber amulet",
            "amber pendant, leather cord",
        ),
        ("long_sword", 1, "a long sword", "steel blade, leather grip"),
        // A material the name says already is not said again.
        ("gold_ring", 1, "a gold ring", "gold"),
    ] {
        let stack = Stack::new(object(&content, id), count);
        assert_eq!(stack.describe(&content), name);
        let first = lines(&stack, &content)[0].english(&content);
        assert!(first.contains(&format!(" · {parts} · ")), "{first}");
    }
}

#[test]
fn materials_show_before_the_item_is_identified() {
    let content = content();
    let amulet = affixed(&content, "gold_amulet", &[("of_the_bear", 1)]);
    assert_eq!(amulet.describe(&content), "a gold and ruby amulet (magic)");
    let text = lines(&amulet, &content);
    let text: Vec<String> = text.iter().map(|l| l.english(&content)).collect();
    assert!(text[0].contains("gold chain, ruby setting"), "{text:#?}");
    assert!(
        text.iter().any(|t| t.starts_with("Unidentified")),
        "{text:#?}"
    );
}

#[test]
fn value_follows_the_parts_materials_by_their_shares() {
    let content = scene("")
        .file(
            "data/materials/gold.toml",
            "[[material]]\nid = \"gold\"\nname = \"gold\"\nprecious = true\ngroup = \"metal\"\n\
         value = 2000\n",
        )
        .file(
            "data/materials/silver.toml",
            "[[material]]\nid = \"silver\"\nname = \"silver\"\nprecious = true\ngroup = \"metal\"\n\
         value = 1500\n",
        )
        .file(
            "data/materials/ruby.toml",
            "[[material]]\nid = \"ruby\"\nname = \"ruby\"\nprecious = true\nvalue = 5000\n\
         gem = { color = \"#d3213b\", value = 300, rarity = 5 }\n",
        )
        .load()
        .expect("content");
    let amulet = content.object(object(&content, "gold_amulet"));
    assert_eq!(amulet.value, 200);
    // Made of its own parts it is worth its value, whatever its materials are worth.
    assert_eq!(amulet.value_with(&amulet.parts, &content), 200);
    // A silver chain: 200 × (90 × 1500 + 10 × 5000) / (90 × 2000 + 10 × 5000) = 160.9.
    let silver = [
        part(&content, "chain", "silver", 90),
        part(&content, "setting", "ruby", 10),
    ];
    assert_eq!(amulet.value_with(&silver, &content), 161);
    // A steel chain (100) is worth far less; a larger ruby more.
    let steel = [
        part(&content, "chain", "steel", 90),
        part(&content, "setting", "ruby", 10),
    ];
    assert_eq!(amulet.value_with(&steel, &content), 51);
    let ruby = [
        part(&content, "chain", "gold", 70),
        part(&content, "setting", "ruby", 30),
    ];
    assert_eq!(amulet.value_with(&ruby, &content), 252);
    let stack = Stack::new(object(&content, "gold_amulet"), 3);
    assert_eq!(stack.value(&content), 600);
}

/// The Depths' first floor of the showcase's run, on the first seed whose floor has loot and a
/// creature that carries something.
fn depths_floor(content: &Content) -> LevelTemplate {
    let (_, level) =
        crate::test_support::rig_level(content, ("showcase", "depths:1"), None, |_, l| {
            l.objects.values().any(|o| !o.is_empty())
                && l.creatures.iter().any(|c| !c.carry.is_empty())
        });
    level
}

#[test]
fn floor_loot_is_made_of_its_base_items_parts() {
    let content = content();
    for stack in depths_floor(&content).objects.values().flatten() {
        check_stack(&content, stack);
    }
}

#[test]
fn creature_kits_are_made_of_their_base_items_parts() {
    let content = content();
    let level = depths_floor(&content);
    for stack in level.creatures.iter().flat_map(|c| c.carry.iter()) {
        check_stack(&content, stack);
    }
}

#[test]
fn what_a_creature_carries_and_drops_is_made_of_its_base_items_parts() {
    // The arena's creatures, each with the run seed rigged so that its death drops loot.
    let content = content();
    let mut w = World::new(content.clone(), "arena", None).expect("world");
    let actors: Vec<Actor> = w.state.actors.values().cloned().collect();
    assert!(actors.iter().any(|a| content.creature(a.creature).loot > 0));
    for actor in actors {
        actor
            .inventory
            .iter()
            .for_each(|s| check_stack(&content, s));
        if content.creature(actor.creature).loot == 0 {
            continue;
        }
        crate::test_support::rig_trial(&mut w, |w| w.loot_of(&actor), |_, l| !l.is_empty());
        w.loot_of(&actor)
            .iter()
            .for_each(|s| check_stack(&content, s));
    }
}
