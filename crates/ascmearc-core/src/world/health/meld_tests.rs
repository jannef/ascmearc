//! Melding (`world/health/form.rs`, docs/design/polymorph.md §4): in a temporary form everything
//! the player carries is stashed under it and gives nothing; it all comes back as the form ends.

use super::form_tests::{FORMS, shape, unshape};
use crate::action::{Action, Positions};
use crate::character::CharacterSpec;
use crate::content::ContentFiles;
use crate::equipment::Equipment;
use crate::object::Stack;
use crate::test_support::said_text;
use crate::world::combat::fight::Harm;
use crate::world::magic::caster_tests::kobold_at;
use crate::world::*;
use std::sync::LazyLock;

/// A human warrior in the showcase, carrying nothing (born under a sign that never rises from
/// the ashes).
fn bare() -> World {
    bare_in(FORMS.clone())
}

fn bare_in(content: Arc<Content>) -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(content.clone(), "showcase", Some(1), Some(&spec)).expect("world");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Equipment::default(), &content);
    w
}

/// Object `id` carried and put in slot `at` directly; its place in the pack.
fn hold(w: &mut World, at: &str, id: &str) -> usize {
    let content = w.content.clone();
    let object = w.content().object_id(id).expect(id);
    let slot = w.content().slot_id(at).expect(at);
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(object, 1), &content);
    let item = me.inventory.len() - 1;
    me.edit(&content).inventory.put_on(&[slot], item, &content);
    item
}

fn gift(w: &mut World, id: &str) {
    w.apply(&Action::Profane(id.into()));
    assert!(w.state.player().rare().talents.has(id), "{id} held");
}

/// Whether object `id` lies at the player's feet.
fn at_feet(w: &World, id: &str) -> bool {
    let object = w.content().object_id(id).expect(id);
    let here = w.player_pos();
    (w.state.current().objects_at(here).iter()).any(|s| s.object == object)
}

#[test]
fn form_strikes_with_claws_not_sword() {
    let mut armed = bare();
    hold(&mut armed, "main_hand", "long_sword");
    shape(&mut armed, "bear_form");
    let mut unarmed = bare();
    shape(&mut unarmed, "bear_form");
    let content = armed.content().clone();
    assert_eq!(
        armed.state.player().melee(&content),
        unarmed.state.player().melee(&content)
    );
}

#[test]
fn melded_armour_gives_nothing() {
    let mut armoured = bare();
    hold(&mut armoured, "body", "chain_mail");
    shape(&mut armoured, "bear_form");
    let mut naked = bare();
    shape(&mut naked, "bear_form");
    let player = armoured.state.player;
    assert_eq!(armoured.protection_of(player), naked.protection_of(player));
}

#[test]
fn form_refuses_pick_up() {
    let mut w = bare();
    // A kobold's body has hands: only the temporary form's own blocks refuse it.
    shape(&mut w, "kobold_form");
    w.apply(&Action::PickUp(Positions::of([0])));
    assert!(
        said_text(&w, "You cannot pick things up as a kobold."),
        "{:?}",
        w.messages()
    );
}

#[test]
fn third_hand_dormant_in_form() {
    let mut w = bare();
    gift(&mut w, "extra_arm");
    assert!(w.own_slot("third_hand").is_some(), "opened");
    shape(&mut w, "bear_form");
    assert_eq!(w.own_slot("third_hand"), None);
}

#[test]
fn third_hand_and_its_weapon_back_after_bear_shape() {
    let mut w = bare();
    gift(&mut w, "extra_arm");
    let dagger = hold(&mut w, "third_hand", "dagger");
    let third = w.content().slot_id("third_hand").expect("a third hand");
    shape(&mut w, "bear_form");
    unshape(&mut w, "bear_form");
    let me = w.state.player();
    assert_eq!(me.equipment().get(third), Some(dagger));
    assert_eq!(
        me.inventory[dagger].object,
        w.content().object_id("dagger").expect("daggers")
    );
}

#[test]
fn gift_given_in_form_sheds_nothing() {
    let mut w = bare();
    hold(&mut w, "head", "leather_cap");
    shape(&mut w, "bear_form");
    gift(&mut w, "horned");
    assert!(!at_feet(&w, "leather_cap"));
}

#[test]
fn gift_given_in_form_settles_on_the_way_back() {
    let mut w = bare();
    hold(&mut w, "head", "leather_cap");
    shape(&mut w, "bear_form");
    gift(&mut w, "horned");
    unshape(&mut w, "bear_form");
    assert!(at_feet(&w, "leather_cap"));
}

#[test]
fn stack_gained_in_form_joins_the_pack_after() {
    let mut w = bare();
    let content = w.content.clone();
    let sword = hold(&mut w, "main_hand", "long_sword");
    shape(&mut w, "bear_form");
    let bread = w.content().object_id("bread").expect("bread");
    w.edit_player()
        .inventory
        .push(Stack::new(bread, 1), &content);
    unshape(&mut w, "bear_form");
    let me = w.state.player();
    let main = w.content().slot_id("main_hand").expect("a main hand");
    assert_eq!(me.equipment().get(main), Some(sword));
    assert!(me.inventory.iter().any(|s| s.object == bread), "kept");
}

#[test]
fn venom_toothed_bite_poisons_in_form() {
    let mut w = bare();
    gift(&mut w, "venom_toothed");
    shape(&mut w, "bear_form");
    let content = w.content().clone();
    let poisoned = content.status_id("poisoned").expect("poison");
    let profile = w.state.player().melee(&content);
    assert!(
        (profile.on_hit.iter())
            .any(|h| matches!(h.what, crate::content::Affliction::Status { status, .. } if status == poisoned)),
        "{:?}",
        profile.on_hit
    );
}

#[test]
fn death_in_form_ends_the_run() {
    let mut w = bare();
    shape(&mut w, "bear_form");
    let kobold = kobold_at(&mut w, (1, 0), 10);
    let (player, big) = (w.state.player, w.state.player().hp + 5);
    w.hurt(player, big, Harm::Actor(kobold), &mut Vec::new());
    assert!(w.run_over());
}

/// A gift of the tests' own whose resistance needs a body with slots.
static NEEDY: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/status/990-bear_form.toml",
        "[[status]]\nid = \"bear_form\"\nname = \"Bear-shaped\"\nmax = 1\neases = 60\n\
         form = \"bear\"\n",
    );
    files.insert(
        "data/profane/zz_needy.toml",
        "[[gift]]\nid = \"needy\"\nname = \"Needy\"\nkind = \"boon\"\ntier = \"lesser\"\n\
         weight = 1\ndescription = \"A test's.\"\nline = \"A test's.\"\neffects = [\n\
         { kind = \"resist\", damage = \"poison\", value = 50, needs = \"slots\" },\n]\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

#[test]
fn gift_effect_needing_slots_dormant_in_form() {
    let mut w = bare_in(NEEDY.clone());
    let content = w.content().clone();
    let resist = |w: &World| (w.state.player().talent_mods(&content).defence.resist).clone();
    let before = resist(&w);
    gift(&mut w, "needy");
    assert_ne!(resist(&w), before, "held");
    shape(&mut w, "bear_form");
    assert_eq!(resist(&w), before);
}

#[test]
fn creature_dying_in_form_drops_what_it_carried() {
    let mut w = bare();
    let content = w.content.clone();
    let kobold = kobold_at(&mut w, (1, 0), 10);
    let dagger = w.content().object_id("dagger").expect("daggers");
    let at = w.state.actors[&kobold].pos;
    w.edit_actor(kobold)
        .expect("there")
        .inventory
        .set_stacks(vec![Stack::new(dagger, 1)], &content);
    let bear = w.content().status_id("bear_form").expect("a bear's form");
    w.afflict(kobold, bear, 1, None, &mut Vec::new());
    let player = w.state.player;
    w.hurt(kobold, 50, Harm::Actor(player), &mut Vec::new());
    assert!(
        (w.state.current().objects_at(at).iter()).any(|s| s.object == dagger),
        "{:?}",
        w.state.current().objects_at(at)
    );
}

#[test]
fn changed_to_a_beast_in_form_gear_falls_on_the_way_back() {
    let mut w = bare();
    hold(&mut w, "body", "chain_mail");
    shape(&mut w, "bear_form");
    let rat = w.content().creature_id("rat").expect("rats");
    w.change_species(crate::content::Species::Type(rat));
    unshape(&mut w, "bear_form");
    assert!(at_feet(&w, "chain_mail"));
}
