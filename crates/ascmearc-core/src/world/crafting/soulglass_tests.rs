//! Soulglass (docs/design/enchanting.md §6; `world/crafting/crystal.rs`): a kill leaves its colour's
//! crystals and no corpse or crafting stock, the yield by level, a dragon's heart-crystal, the
//! rare material's chance from level 15, a creature of no colour dying as ever, another spell's
//! kill leaving its corpse, and the witch's grant at 16.

use crate::action::parse_actions;
use crate::content::CreatureId;
use crate::world::classes::class_active_tests::beside;
use crate::world::*;

/// A lit hall: the player at the west end, a kobold far to the east (the template `beside`
/// copies).
const HALL: &str = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
################
#@............k#
#..............#
################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold" }
"##;

static CONTENT: std::sync::LazyLock<Arc<Content>> = std::sync::LazyLock::new(|| {
    let mut files = crate::world::magic::caster_tests::files();
    files.insert("levels/hall.toml", HALL);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\nhp = 1000\n",
    );
    Arc::new(Content::load(&files).expect("valid content"))
});

fn content() -> Arc<Content> {
    CONTENT.clone()
}

/// The witch in the hall, `seed` her fate, knowing Soulglass and Leech.
fn world(seed: u64) -> World {
    let spec = "human,female,witch".parse().expect("a character");
    let mut w = World::with_character(content(), "hall", Some(seed), Some(&spec)).expect("world");
    for id in ["soulglass", "leech"] {
        let spell = w.content().spell_id(id).expect("the spell");
        w.player_mut()
            .spells
            .insert(spell, crate::skills::Trained::at(10));
    }
    // No familiar in the way.
    w.state.actors.retain(|_, a| a.rare().ally.is_none());
    w
}

/// Casts `spell` at a fresh `creature` of one hit point beside the player, its fate rigged so
/// that the cast kills it; the pile left on its cell, as object ids.
fn kill(w: &mut World, creature: &str, spell: &str) -> Vec<String> {
    kill_with(w, creature, &|_, at| {
        format!("use:{spell}:{},{}", at.x, at.y)
    })
}

/// [`kill`] by the action `action` makes for the creature's cell.
fn kill_with(
    w: &mut World,
    creature: &str,
    action: &dyn Fn(&mut World, Pos) -> String,
) -> Vec<String> {
    let content = w.content.clone();
    let id = beside(w, creature, 1);
    let at = w.state.actors[&id].pos;
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let me = w.player_mut();
    {
        let mut edit = me.edit(&content);
        (edit.mana_base, edit.hp_base) = (400, 1000);
    }
    (me.mana, me.hp) = (400, 1000);
    let act = |w: &mut World| {
        let text = action(w, at);
        for a in &parse_actions(&text).expect("an action") {
            w.apply(a);
        }
    };
    crate::test_support::rig_trial(w, act, |w, ()| !w.state.actors.contains_key(&id));
    act(w);
    assert!(!w.state.actors.contains_key(&id), "the {creature} dies");
    pile_at(w, at)
}

/// The pile on `at`, as object ids.
fn pile_at(w: &World, at: Pos) -> Vec<String> {
    let pile = w.state.current().objects_at(at);
    (pile.iter())
        .flat_map(|s| {
            let name = w.content().object(s.object).id.clone();
            std::iter::repeat_n(name, s.count as usize)
        })
        .collect()
}

fn count(pile: &[String], id: &str) -> usize {
    pile.iter().filter(|o| *o == id).count()
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.display().starts_with(text))
}

/// The first creature type `pick` takes: one that leaves a corpse and is no animated thing.
fn a_creature(content: &Content, pick: impl Fn(CreatureId) -> bool) -> String {
    (0..content.creature_defs().len())
        .map(|i| CreatureId(u16::try_from(i).expect("few")))
        .filter(|&c| content.corpse_of(c).is_some())
        .filter(|&c| content.creature(c).animated.is_none() && !content.creature(c).unique)
        .find(|&c| pick(c))
        .map(|c| content.creature(c).id.clone())
        .expect("such a creature")
}

#[test]
fn a_kobold_leaves_a_green_crystal_and_no_corpse() {
    let mut w = world(1);
    let pile = kill(&mut w, "kobold", "soulglass");
    assert_eq!(pile, ["crystal_green"], "one crystal, nothing else");
    assert!(said(
        &w,
        "Its body turns to glass: where it fell lies a green crystal."
    ));
}

#[test]
fn a_scroll_of_it_does_the_same() {
    let mut w = world(1);
    let content = w.content.clone();
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    let scroll = w
        .content()
        .object_id("scroll_of_soulglass")
        .expect("the scroll");
    let pile = kill_with(&mut w, "kobold", &|w, at| {
        let stack = crate::object::Stack::new(scroll, 1);
        w.edit_player()
            .inventory
            .edit_stacks(&content, |v| v.insert(0, stack));
        format!("read:a:{},{}", at.x, at.y)
    });
    assert_eq!(pile, ["crystal_green"]);
}

#[test]
fn leech_leaves_the_corpse() {
    let mut w = world(1);
    let pile = kill(&mut w, "kobold", "leech");
    assert_eq!(count(&pile, "kobold_corpse"), 1);
    assert_eq!(count(&pile, "crystal_green"), 0);
}

#[test]
fn the_yield_grows_by_level_and_a_dragon_leaves_a_heart_crystal() {
    let content = content();
    let crystals = content.crystals().expect("crystals");
    assert_eq!(
        [1, 9, 10, 19, 20, 40].map(|l| crystals.yield_at(l)),
        [1, 1, 2, 2, 3, 3]
    );
    // The gorgon: a dragon, level 28, red.
    let mut w = world(1);
    let pile = kill(&mut w, "gorgon", "soulglass");
    assert_eq!(count(&pile, "crystal_red"), 3);
    assert_eq!(count(&pile, "heart_crystal"), 1);
    assert_eq!(count(&pile, "gorgon_corpse"), 0);
    assert!(said(&w, "Its body turns to glass: where it fell lie 3 red"));
}

#[test]
fn a_creature_of_no_colour_dies_as_ever() {
    let content = content();
    let crystals = content.crystals().expect("crystals");
    let plain = a_creature(&content, |c| crystals.colour_of(&content, c).is_none());
    let mut w = world(1);
    let pile = kill(&mut w, &plain, "soulglass");
    assert_eq!(count(&pile, &format!("{plain}_corpse")), 1, "{plain}");
    assert!(!pile.iter().any(|o| o.starts_with("crystal_")));
}

#[test]
fn a_keeper_of_grundleas_leaves_its_corpse_never_glass() {
    let content = content();
    let crystals = content.crystals().expect("crystals");
    // The keepers with a colour, which glass would otherwise take; at least one.
    let keepers: Vec<String> = (0..content.creature_defs().len())
        .map(|i| CreatureId(u16::try_from(i).expect("few")))
        .filter(|&c| content.creature(c).everlasting)
        .filter(|&c| crystals.colour_of(&content, c).is_some())
        .map(|c| content.creature(c).id.clone())
        .collect();
    assert!(!keepers.is_empty(), "a keeper with a colour");
    for keeper in keepers.iter().take(2) {
        let mut w = world(1);
        let pile = kill(&mut w, keeper, "soulglass");
        assert_eq!(
            count(&pile, &format!("{keeper}_corpse")),
            1,
            "{keeper}: {pile:?}"
        );
        assert!(!pile.iter().any(|o| o.starts_with("crystal_")), "{keeper}");
        assert!(!said(&w, "Its body turns to glass"), "{keeper}");
    }
}

/// What a fresh `creature` beside the player, struck by Soulglass, leaves as it dies, its rare
/// material's chance draw rigged to come up (`comes`) or not and its pick to name the first.
fn glassed(creature: &str, comes: bool) -> Vec<String> {
    let mut w = world(1);
    let id = beside(&mut w, creature, 1);
    let rare = w.content().crystals().expect("crystals").rare.clone();
    let label = "crystal/rare_unbind/player";
    crate::test_support::rig_all(&mut w, [label, label], |[mut c, mut pick]| {
        c.chance(u32::from(rare.chance)) == comes && pick.index(rare.materials.len()) == 0
    });
    w.glassing = Some(id);
    let actor = w.state.actors[&id].clone();
    let (left, _) = w.crystallise(&actor).expect("glass");
    (left.iter())
        .map(|s| w.content().object(s.object).id.clone())
        .collect()
}

/// A coloured creature, no dragon, of `rare.level` or more, or below 10.
fn coloured(strong: bool) -> String {
    let content = content();
    let crystals = content.crystals().expect("crystals");
    let rare = &crystals.rare;
    let dragon = |c: CreatureId| content.creature(c).tags.iter().any(|t| t == "dragon");
    let coloured = |c| crystals.colour_of(&content, c).is_some() && !dragon(c);
    match strong {
        true => a_creature(&content, |c| {
            let def = content.creature(c);
            coloured(c) && def.level >= rare.level && def.natural.is_none()
        }),
        false => a_creature(&content, |c| coloured(c) && content.creature(c).level < 10),
    }
}

/// The rare materials among `pile`.
fn rares(pile: &[String]) -> usize {
    count(pile, "heart_crystal") + count(pile, "soul_fetter")
}

#[test]
fn the_powerful_leave_a_rare_material_when_its_chance_comes_up() {
    let content = content();
    let rare = &content.crystals().expect("crystals").rare;
    let first = &content.object(rare.materials[0]).id;
    let pile = glassed(&coloured(true), true);
    assert_eq!((count(&pile, first), rares(&pile)), (1, 1), "{pile:?}");
}

#[test]
fn the_powerful_leave_no_rare_material_when_its_chance_fails() {
    let pile = glassed(&coloured(true), false);
    assert_eq!(rares(&pile), 0, "{pile:?}");
}

#[test]
fn the_weak_never_leave_a_rare_material() {
    let pile = glassed(&coloured(false), true);
    assert_eq!(rares(&pile), 0, "{pile:?}");
}

#[test]
fn the_witch_is_given_it_at_sixteen() {
    let content = content();
    let witch = content.class("witch").expect("the witch");
    let at = (witch.abilities.iter())
        .find(|(_, talent)| talent == "soulglass")
        .map(|(level, _)| *level);
    assert_eq!(at, Some(16));
}
