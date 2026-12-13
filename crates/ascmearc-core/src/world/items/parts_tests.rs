//! Objects made of parts (#199): every built-in object's parts
//! are valid, the main part is what a single material was, names show the gems and precious
//! metals, descriptions every part, before identification too, and value follows the parts'
//! materials by their shares. Items carry their base item's parts, with their own gems in place
//! (#191, `gem_tests.rs`), so loot, creature kits, and saves keep them.

use crate::content::{ContentFiles, LevelTemplate, ObjectId, Part};
use crate::magic::describe::lines;
use crate::magic::{Magic, Rarity};
use crate::test_support::builtin as content;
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
/// gem, an ornament, another material, #193) is its base item's parts with its own in their
/// place, each material from its part's construction list.
fn check_stack(content: &Content, stack: &Stack) {
    let def = content.object(stack.object);
    if let Some(own) = stack.own_parts() {
        crate::item_parts::check(def, own, content).expect("valid parts");
        let parts = stack.parts(content);
        assert_eq!(*parts, crate::item_parts::resolve(&def.parts, own, content));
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
    assert_eq!(*parts, *def.parts.as_slice(), "{}", def.id);
    assert!(!parts.is_empty() && parts.len() <= crate::content::MAX_OBJECT_PARTS);
    assert_eq!(parts.iter().map(|p| u32::from(p.share)).sum::<u32>(), 100);
    assert!(parts.iter().all(|p| p.share >= 1), "{}", def.id);
    assert!(parts[1..].iter().all(|p| p.part.is_some()), "{}", def.id);
    assert_eq!(def.material(), parts[0].material);
    // A creature's gear may be damaged or improved (#1193): its worth follows its grade.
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
    let gold = content.material_id("gold").expect("gold");
    let amulet = content.object(object(&content, "gold_amulet"));
    assert_eq!(amulet.material(), gold, "the chain is the main part");
    assert_eq!(
        (amulet.parts[0].share, amulet.parts[1].share),
        (90, 10),
        "the main part takes what the others leave"
    );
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
    let name = |id: &str| {
        let s = Stack::one(object(&content, id));
        (
            s.describe(&content),
            lines(&s, &content)[0].english(&content),
        )
    };
    assert_eq!(
        name("gold_amulet"),
        (
            "a gold and ruby amulet".into(),
            "Gold and ruby amulet · gold chain, ruby setting · 90 g".into()
        )
    );
    // The leather is plain: only the description shows it.
    assert_eq!(
        name("amber_amulet"),
        (
            "an amber amulet".into(),
            "Amber amulet · amber pendant, leather cord · 60 g".into()
        )
    );
    assert_eq!(
        name("long_sword"),
        (
            "a long sword".into(),
            "Long sword · steel blade, leather grip · 1.8 kg".into()
        )
    );
    // A material the name says already is not said again.
    assert_eq!(name("gold_ring").0, "a gold ring");
    let amulets = Stack::new(object(&content, "gold_amulet"), 2);
    assert_eq!(amulets.describe(&content), "2 gold and ruby amulets");
}

#[test]
fn materials_show_before_the_item_is_identified() {
    let content = content();
    let mut w = World::new(content.clone(), "showcase", None).expect("world");
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 4,
        affixes: vec![crate::magic::Affix {
            id: "of_the_bear".into(),
            tier: 1,
            value: 1,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let amulet = Stack::with_magic(object(&content, "gold_amulet"), 1, magic);
    let player = w.state.player;
    (w.edit_actor(player).expect("player").inventory).push(amulet, &content);
    w.apply(&Action::Wait);
    let seen = (w.perception().inventory().iter())
        .find(|s| s.object == object(&content, "gold_amulet"))
        .expect("carried")
        .clone();
    assert_eq!(seen.describe(&content), "a gold and ruby amulet (magic)");
    let text: Vec<String> = lines(&seen, &content)
        .into_iter()
        .map(|l| l.english(&content))
        .collect();
    assert_eq!(
        text[0],
        "Magic gold and ruby amulet · gold chain, ruby setting · 90 g"
    );
    assert!(
        text.iter().any(|t| t.starts_with("Unidentified")),
        "{text:#?}"
    );
}

#[test]
fn value_follows_the_parts_materials_by_their_shares() {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/materials/gold.toml",
        "[[material]]\nid = \"gold\"\nname = \"gold\"\nprecious = true\ngroup = \"metal\"\n\
         value = 2000\n",
    );
    files.insert(
        "data/materials/silver.toml",
        "[[material]]\nid = \"silver\"\nname = \"silver\"\nprecious = true\ngroup = \"metal\"\n\
         value = 1500\n",
    );
    files.insert(
        "data/materials/ruby.toml",
        "[[material]]\nid = \"ruby\"\nname = \"ruby\"\nprecious = true\nvalue = 5000\n\
         gem = { color = \"#d3213b\", value = 300, rarity = 5 }\n",
    );
    let content = Content::load(&files).expect("content");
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
    // Shops price a stack by its value: its base item's parts, its value.
    let stack = Stack::new(object(&content, "gold_amulet"), 3);
    assert_eq!(stack.value(&content), 600);
    let shops = content.shops().expect("shops");
    let store = shops.id("general_store").expect("store");
    let dagger = Stack::one(object(&content, "dagger"));
    assert_eq!(
        shops.price(&content, store, &dagger, 0),
        content.object(dagger.object).value * 150 / 100
    );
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

#[test]
fn objects_of_several_parts_survive_saves_and_replays() {
    let content = content();
    let mut w = World::new(content.clone(), "showcase", None).expect("world");
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    edit.inventory
        .push(Stack::one(object(&content, "gold_amulet")), &content);
    edit.inventory
        .push(Stack::one(object(&content, "long_sword")), &content);
    drop(edit);
    let state = w.state().clone();
    for action in crate::action::parse_actions("wait drop:0 pickup").expect("actions") {
        w.apply(&action);
    }
    let names = |w: &World| -> Vec<String> {
        (w.perception().inventory().iter())
            .map(|s| s.describe(&content))
            .collect()
    };
    let before = names(&w);
    assert!(
        before.contains(&"a gold and ruby amulet".to_string()),
        "{before:?}"
    );
    let bytes = crate::save::encode(&w);
    let back = crate::save::decode(&bytes, content.clone()).expect("loads");
    assert_eq!(back.state(), w.state());
    assert_eq!(back.state_hash(), w.state_hash());
    assert_eq!(names(&back), before);
    let mut again = World::from_state(content.clone(), state).expect("world");
    for action in crate::action::parse_actions("wait drop:0 pickup").expect("actions") {
        again.apply(&action);
    }
    assert_eq!(again.state_hash(), w.state_hash());
}
