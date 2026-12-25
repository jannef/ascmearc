//! Materials (the spell components design §9): a spell with a `material` asks its caster's
//! own cast for a loose gem worth enough (the least valuable that is) or for herbs (the biggest
//! stack first); without them it is refused, taking no time and no mana; the material is used up
//! only when the spell goes off, so a fizzle keeps it. The abilities menu counts the casts the pack
//! holds, of gems only when the player knows their worth. A creature asks its own pack the same way, and
//! its type carries what its spells use up for certain.

use super::fizzle_tests::fizzle_content;
use crate::ability::{Ability, Unavailable};
use crate::action::ReadTarget;
use crate::content::SpellMaterial;
use crate::equipment::Equipment;
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::{
    Scene, first_of, kobold_at, last, no_miscasts, refused, refused_files, run, scene,
    showcase_caster, spell_id, times_said,
};
use crate::world::*;

/// A human wizard of `content` who knows `spell`, with an empty pack, free hands, and mana enough
/// for anything.
fn caster_of(content: Arc<Content>, spell: &str) -> World {
    let mut w = showcase_caster(content.clone(), "wizard");
    w.player_mut()
        .spells
        .insert(spell_id(spell), crate::skills::Trained::at(10));
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    // The kit goes, its hands with it: a gem carried first must not read as held (the free hand).
    w.edit_player()
        .inventory
        .set_equipment(Equipment::default(), &content);
    w.edit_player().mana_base = 1_000;
    w.player_mut().mana = 1_000;
    w
}

fn caster(spell: &str) -> World {
    caster_of(no_miscasts(), spell)
}

/// What `spell` uses up, as its data says.
fn material(w: &World, spell: &str) -> SpellMaterial {
    (w.content.spell(spell_id(spell)).material).expect("a spell with a material")
}

/// The gem worth asked by `spell`.
fn gem_asked(w: &World, spell: &str) -> u64 {
    match material(w, spell) {
        SpellMaterial::Gem(worth) => u64::from(worth),
        SpellMaterial::Herbs(_) => panic!("{spell} asks for herbs"),
    }
}

/// A loose `gem` of `size` and `cut`.
fn gem(w: &World, gem: &str, size: &str, cut: &str) -> Stack {
    let gems = w.content.gems();
    let cutting = crate::content::Cutting {
        size: gems.size_id(size).expect(size),
        cut: gems.cut_id(cut).expect(cut),
    };
    let material = w.content.material_id(gem).expect(gem);
    Stack::one(gems.object).with_parts(vec![ItemPart::gem(&w.content, None, material, cutting)])
}

/// Puts `stack` in the pack, last.
fn carry(w: &mut World, stack: Stack) {
    let content = w.content.clone();
    w.edit_player().inventory.push(stack, &content);
}

/// `count` of herb `id` (an object of `herbs.toml`).
fn herbs(w: &World, id: &str, count: u32) -> Stack {
    let object = w.content.object_id(id).expect(id);
    let rules = w.content.herbs();
    assert!(
        rules.herbs.iter().any(|h| h.object == object),
        "{id} is a herb"
    );
    Stack::new(object, count)
}

/// How many of the stack like `stack` the pack holds.
fn held(w: &World, stack: &Stack) -> u32 {
    (w.state.player().inventory.iter())
        .filter(|s| s.single() == stack.single())
        .map(|s| s.count)
        .sum()
}

/// Casts Sunfire five cells east; whether it took time.
fn sunfire(w: &mut World) -> bool {
    let at = w.player_pos();
    run(w, &format!("use:sunfire:{},{}", at.x + 5, at.y))
        .remove(0)
        .took_turn
}

/// Why the abilities menu greys out `spell`, if it does.
fn greyed(w: &World, spell: &str) -> Option<Unavailable> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(spell_id(spell)))
        .expect("listed")
        .unavailable
}

#[test]
fn sunfire_without_a_gem_is_refused() {
    let mut w = caster("sunfire");
    let asked = gem_asked(&w, "sunfire");
    let garnet = gem(&w, "garnet", "small", "fair");
    assert!(garnet.value(&w.content) < asked, "too cheap");
    carry(&mut w, garnet);
    let why = Unavailable::NoMaterial(material(&w, "sunfire"));
    assert_eq!(greyed(&w, "sunfire"), Some(why));
    let (mana, time) = (w.state.player().mana, w.state.time);
    assert!(!sunfire(&mut w), "no turn");
    assert_eq!((w.state.player().mana, w.state.time), (mana, time));
    assert_eq!(last(&w), "You cannot: no gem fine enough.");
}

#[test]
fn the_cheaper_of_two_qualifying_gems_is_used_up() {
    let mut w = caster("sunfire");
    let asked = gem_asked(&w, "sunfire");
    let (cheap, dear, poor) = (
        gem(&w, "garnet", "large", "fair"),
        gem(&w, "ruby", "medium", "fair"),
        gem(&w, "garnet", "small", "fair"),
    );
    let worth = |s: &Stack| s.value(&w.content);
    assert!(asked <= worth(&cheap) && worth(&cheap) < worth(&dear));
    assert!(worth(&poor) < asked);
    for stack in [&dear, &cheap, &poor] {
        carry(&mut w, stack.clone());
    }
    assert!(sunfire(&mut w));
    assert_eq!(
        (held(&w, &cheap), held(&w, &dear), held(&w, &poor)),
        (0, 1, 1)
    );
}

#[test]
fn a_spent_gem_is_said_to_crumble() {
    let mut w = caster("sunfire");
    let ruby = gem(&w, "ruby", "medium", "fair");
    carry(&mut w, ruby);
    assert!(sunfire(&mut w));
    assert!(
        times_said(&w, "The medium ruby crumbles to dust.") > 0,
        "{:?}",
        crate::test_support::said(&w)
    );
}

#[test]
fn a_fizzled_sunfire_keeps_its_gem() {
    let mut w = caster_of(fizzle_content(), "sunfire");
    let ruby = gem(&w, "ruby", "medium", "fair");
    carry(&mut w, ruby.clone());
    let mana = w.state.player().mana;
    assert!(sunfire(&mut w));
    assert!(w.state.player().mana < mana, "cast and fizzled");
    assert_eq!(held(&w, &ruby), 1);
}

#[test]
fn herbs_come_from_the_biggest_stack_first() {
    let mut w = caster("call_of_the_forest");
    let SpellMaterial::Herbs(asked) = material(&w, "call_of_the_forest") else {
        panic!("herbs");
    };
    let asked = u32::from(asked);
    let (few, many) = (
        herbs(&w, "glowcap", asked),
        herbs(&w, "moonwort", asked + 2),
    );
    carry(&mut w, few.clone());
    carry(&mut w, many.clone());
    assert!(run(&mut w, "use:call_of_the_forest").remove(0).took_turn);
    assert_eq!((held(&w, &few), held(&w, &many)), (asked, 2));
}

#[test]
fn the_count_of_casts_is_unknown_for_gems_of_unknown_worth() {
    let mut w = caster("sunfire");
    let ruby = gem(&w, "ruby", "medium", "fair");
    for _ in 0..2 {
        carry(&mut w, ruby.clone());
    }
    let need = material(&w, "sunfire");
    let count = |w: &World| w.perception().own_spell_material(spell_id("sunfire"));
    assert_eq!(count(&w), Some((need, None)), "worth unknown");
    w.player_takes("gem_lore", None);
    assert_eq!(count(&w), Some((need, Some(2))), "with Gem lore");
}

#[test]
fn the_count_of_casts_counts_whole_casts_of_herbs() {
    let mut w = caster("cloudburst");
    let need = material(&w, "cloudburst");
    let SpellMaterial::Herbs(asked) = need else {
        panic!("herbs");
    };
    let asked = u32::from(asked);
    let (few, many) = (
        herbs(&w, "glowcap", asked),
        herbs(&w, "moonwort", asked + 1),
    );
    carry(&mut w, few);
    carry(&mut w, many);
    let count = w.perception().own_spell_material(spell_id("cloudburst"));
    assert_eq!(count, Some((need, Some((2 * asked + 1) / asked))));
}

/// A caster of a costly spell, then a free one, with `gear`.
fn mage(gear: &str) -> String {
    format!(
        "[[creature]]\nid = \"zz_mage\"\nname = \"mage\"\nglyph = \"m\"\nfg = \"#808080\"\n\
         weight = 30000\nlevel = 30\ncombat = \"caster\"\nrange = 8\nmana = 1000\n\
         spells = [\"chain_lightning\", \"spark\"]\n{gear}"
    )
}

/// A gear line: `chance` percent of one of `one_of`.
fn line(chance: u8, one_of: &str) -> String {
    format!("[[creature.gear]]\nchance = {chance}\none_of = [{one_of}]\n")
}

/// The player four cells from a mage who spawned with one topaz.
fn hall() -> Scene {
    scene("############\n#..@...m...#\n############\n")
        .file(
            "data/creatures/zz_mage.toml",
            &mage(&line(100, "\"gem:topaz\"")),
        )
        .legend('m', "creature = \"zz_mage\"")
        .start("hp = 4000")
}

/// The gems `id` carries.
fn gems_of(w: &World, id: ActorId) -> u32 {
    let gems = w.content.gems().object;
    let pack = w.state.actors[&id].inventory.iter();
    pack.filter(|s| s.object == gems).map(|s| s.count).sum()
}

/// The mage casts Chain lightning at the player.
fn chain_lightning(w: &mut World) -> ActorId {
    let mage = first_of(w, "zz_mage");
    let at = ReadTarget::Cell(w.player_pos());
    w.cast_at(mage, (spell_id("chain_lightning"), at), &mut Vec::new());
    mage
}

#[test]
fn a_creature_out_of_gems_chooses_another_spell() {
    let mut w = hall().without_miscasts().world();
    let (mage, player, at) = (first_of(&w, "zz_mage"), w.state.player, w.player_pos());
    let choice = |w: &World| w.creature_spell(mage, player, at).map(|(s, _)| s);
    assert_eq!(gems_of(&w, mage), 1);
    assert_eq!(choice(&w), Some(spell_id("chain_lightning")));
    chain_lightning(&mut w);
    assert_eq!(gems_of(&w, mage), 0);
    // Nothing but the gem keeps it from the next.
    w.edit_actor(mage).expect("there").effects = Default::default();
    assert_eq!(choice(&w), Some(spell_id("spark")));
}

#[test]
fn a_creatures_gem_is_said_to_crumble_only_if_it_is_seen() {
    for (light, told) in [(255, 1), (0, 0)] {
        let ambient = format!("ambient = [{light}, {light}, {light}, 0]");
        let mut w = hall().without_miscasts().level(&ambient).world();
        chain_lightning(&mut w);
        let line = "A topaz crumbles to dust before the mage.";
        assert_eq!(times_said(&w, line), told, "light {light}");
    }
}

#[test]
fn a_creatures_fizzle_keeps_its_gem() {
    let fizzles = fizzle_content();
    let mut w = showcase_caster(fizzles.clone(), "wizard");
    let caster = kobold_at(&mut w, (2, 0), 1000);
    let topaz = gem(&w, "topaz", "small", "fair");
    (w.edit_actor(caster).expect("there").inventory).push(topaz, &fizzles);
    w.state.actors.get_mut(&caster).expect("there").mana = 1000;
    let at = ReadTarget::Cell(w.player_pos());
    w.cast_at(caster, (spell_id("chain_lightning"), at), &mut Vec::new());
    assert!(w.state.actors[&caster].mana < 1000, "cast and fizzled");
    assert_eq!(gems_of(&w, caster), 1);
}

/// As its type is composed: a template's spell asks as its own does.
#[test]
fn a_type_that_may_lack_its_spells_gem_is_refused() {
    let path = "data/creatures/zz_mage.toml";
    let why = "creature `zz_mage`: `chain_lightning` uses up a gem worth 100 or more";
    refused_files(&[
        (path, mage(""), why),
        (path, mage(&line(99, "\"gem:topaz\"")), why),
        (path, mage(&line(100, "\"gem:garnet\"")), why),
        (path, mage(&line(100, "\"gem:topaz\", \"gold_coin\"")), why),
    ]);
    refused(&[(
        "templates",
        "spells = [\"evil_eye\"",
        "spells = [\"chain_lightning\", \"evil_eye\"",
        "+warcaster`: `chain_lightning` uses up a gem worth 100 or more",
    )]);
}
