//! Equipment: slots, wearing and wielding, swaps, two hands, rings on either hand,
//! the time it takes, dropping what is worn, weight, saves and replays, and what creatures wear
//! and wield.

use super::equip::displaced;
use crate::content::{ActionKind, SlotId};
use crate::equipment::{self, Equipment};
use crate::magic::Rarity;
use crate::test_support::{
    Scene, act, gives, last_text as last_message, magic_item, refuses, replays_and_saves, scene,
    texts, wear,
};
use crate::world::*;

// Inventory letters once everything is picked up.
const PICK_ALL: &str = "pickup";

/// The player stands on a pile of arms and armor in a fully lit room; a kobold with a short sword
/// stands in sight, and one with a spear and a jerkin behind a closed door.
fn armory() -> Scene {
    scene("###########\n#@....#...#\n#.....+.k.#\n#...v.#...#\n###########")
        .legend(
            '@',
            "objects = [\"quarterstaff\", \"small_shield\", \"short_sword\", \
\"leather_jerkin\", \"chain_mail\", \"silver_ring*2\", \"short_bow\", \
\"arrow*12\", \"iron_helm\"]",
        )
        .legend(
            'v',
            "creature = \"kobold\", carry = [\"copper_coin*3\", \"short_sword\"], \
wield = \"short_sword\"",
        )
        .legend(
            'k',
            "creature = \"kobold\", carry = [\"spear\", \"leather_jerkin\"], wield = \
[\"spear\"], wear = \"leather_jerkin\"",
        )
        // Strong enough to carry the whole armory (22.7 kg) unburdened: up to 25 kg.
        .start("stats = { strength = 18, toughness = 14 }")
        // The kobolds stand by.
        .at_peace()
}

/// The armory with everything picked up: a quarterstaff, b small shield, c short sword,
/// d leather jerkin, e chain mail, f and g silver rings, h short bow, i 12 arrows, j iron helm.
/// Nothing is worn: the arrows, quivered as they were picked up (`quiver.rs`), are put away.
fn world() -> World {
    let mut w = armory().world();
    act(&mut w, PICK_ALL);
    assert_eq!(last_message(&w), "You ready 12 arrows in your quiver.");
    act(&mut w, "remove:missiles");
    assert_eq!(w.perception().inventory().len(), 10);
    w
}

/// Seconds the action took.
fn took(w: &mut World, action: &str) -> u64 {
    act(w, action).elapsed.as_seconds()
}

/// What is in each slot that holds something: slot id and object id.
fn worn(w: &World) -> Vec<(String, String)> {
    let view = w.perception();
    let content = view.content();
    (view.equipment().iter())
        .map(|(slot, item)| {
            let object = view.inventory()[item].object;
            (
                content.slot(slot).id.clone(),
                content.object(object).id.clone(),
            )
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// What the inventory says of where the player's stack `item` is worn.
fn marked(w: &World, item: usize) -> Option<String> {
    let mark = equipment::mark(w.content(), w.perception().equipment(), item)?;
    Some(w.content().english_word(mark, "bare"))
}

#[test]
fn objects_go_only_where_they_fit_and_refusals_take_no_time() {
    let mut w = world();
    for (action, says) in [
        ("equip:head:d", "A leather jerkin does not go there."),
        ("equip:missile_weapon:i", "12 arrows do not go there."),
        ("equip:main_hand:h", "A short bow does not go there."),
        ("equip:tail:a", "There is no slot `tail`."),
        ("equip:body:z", "You carry no such thing."),
        ("remove:body", "You have nothing there (body)."),
    ] {
        refuses(&mut w, action, says);
    }
    assert!(worn(&w).is_empty());
    act(&mut w, "equip:body:d");
    refuses(
        &mut w,
        "equip:body:d",
        "You already have a leather jerkin there.",
    );
}

/// The seconds of the player's action `kind`: at normal speed 1000 energy a second.
fn costs(w: &World, kind: ActionKind) -> u64 {
    let price = w.price_of(w.player_id(), kind);
    u64::try_from(price).expect("a price") / 1000
}

#[test]
fn putting_on_and_taking_off_take_the_slots_action_and_say_so() {
    let mut w = world();
    for (action, kind, says) in [
        (
            "equip:body:d",
            ActionKind::BodyArmor,
            "You put on a leather jerkin.",
        ),
        ("equip:head:j", ActionKind::Wear, "You put on an iron helm."),
        (
            "equip:main_hand:c",
            ActionKind::Wield,
            "You wield a short sword.",
        ),
        (
            "equip:missiles:i",
            ActionKind::Ready,
            "You ready 12 arrows.",
        ),
        (
            "equip:missile_weapon:h",
            ActionKind::Ready,
            "You ready a short bow.",
        ),
        (
            "remove:body",
            ActionKind::BodyArmor,
            "You take off a leather jerkin.",
        ),
        (
            "remove:head",
            ActionKind::Wear,
            "You take off an iron helm.",
        ),
        (
            "remove:main_hand",
            ActionKind::Wield,
            "You put away a short sword.",
        ),
        (
            "remove:missile_weapon",
            ActionKind::Ready,
            "You put away a short bow.",
        ),
    ] {
        let price = costs(&w, kind);
        assert_eq!(took(&mut w, action), price, "{action}");
        assert_eq!(last_message(&w), says, "{action}");
    }
}

#[test]
fn a_swap_pays_for_what_comes_off_and_what_goes_on() {
    let mut w = world();
    act(&mut w, "equip:body:d");
    let price = costs(&w, ActionKind::BodyArmor);
    assert_eq!(took(&mut w, "equip:body:e"), 2 * price);
    let said = texts(&w);
    assert_eq!(
        said[said.len() - 2..],
        [
            "You take off a leather jerkin.",
            "You put on a chain mail shirt."
        ]
    );
    assert_eq!(worn(&w), pairs(&[("body", "chain_mail")]));
}

#[test]
fn what_comes_off_is_the_thing_itself_then_each_in_the_slots_it_takes_once() {
    let [main, off, ring, other] = [0, 1, 2, 3].map(SlotId);
    let mut worn = Equipment::default();
    worn.put(&[main, off], 0);
    worn.put(&[ring], 5);
    for (item, taken, comes_off) in [
        (9, &[other][..], vec![]),
        (9, &[main, off], vec![0]), // One thing in both hands.
        (9, &[ring, off], vec![5, 0]),
        (5, &[other], vec![5]), // Moved to another slot.
        (5, &[main], vec![5, 0]),
        (0, &[main], vec![0]),
    ] {
        assert_eq!(displaced(&worn, item, taken), comes_off, "{item} {taken:?}");
    }
}

#[test]
fn rings_fit_either_hand() {
    let mut w = world();
    act(&mut w, "equip:left_ring:f equip:right_ring:g");
    let rings = |w: &World| {
        let view = w.perception();
        let slot = |id| view.content().slot_id(id).expect("slot");
        let eq = view.equipment();
        (eq.get(slot("left_ring")), eq.get(slot("right_ring")))
    };
    assert_eq!(rings(&w), (Some(5), Some(6)));
    // Moving the left ring to the right hand takes it off, takes off the ring there, and puts
    // it on: three actions' time. The left hand is bare.
    assert_eq!(took(&mut w, "equip:right_ring:f"), 18);
    assert_eq!(rings(&w), (None, Some(5)));
    assert_eq!(last_message(&w), "You put on a silver ring.");
    assert_eq!(marked(&w, 5).as_deref(), Some("on right hand"));
}

/// The armory as a human of `class`, everything picked up.
fn world_as(class: &str) -> World {
    let mut w = armory().character(&format!("human,{class}")).world();
    // The arrows quivered as they are picked up are put away, as in `world`.
    act(&mut w, &format!("{PICK_ALL} remove:missiles"));
    w
}

/// The names of the slots the player has.
fn own_slots(w: &World) -> Vec<String> {
    let view = w.perception();
    view.own_slots()
        .iter()
        .map(|(_, s)| s.name.clone())
        .collect()
}

#[test]
fn nobody_but_an_aristocrat_has_an_extra_ring_slot() {
    let mut w = world_as("warrior");
    let none = "There is no slot `extra_ring_1`.";
    refuses(&mut w, "equip:extra_ring_1:f", none);
    refuses(&mut w, "remove:extra_ring_1", none);
    assert!(own_slots(&w).iter().all(|n| !n.starts_with("Extra")));
}

/// An aristocrat with a silver ring in their first extra slot; its position.
fn extra_ring() -> (World, usize) {
    let mut w = world_as("aristocrat");
    let ring = gives(&mut w, "silver_ring", 1);
    assert!(took(&mut w, &format!("equip:extra_ring_1:{ring}")) > 0);
    (w, ring)
}

#[test]
fn an_aristocrats_three_extra_ring_slots_come_after_the_hands_rings() {
    let (w, ring) = extra_ring();
    let slots = own_slots(&w);
    let left = slots.iter().position(|n| n == "Left ring").expect("rings");
    assert_eq!(
        slots[left..left + 5],
        [
            "Left ring",
            "Right ring",
            "Extra ring 1",
            "Extra ring 2",
            "Extra ring 3"
        ]
    );
    assert_eq!(worn(&w), pairs(&[("extra_ring_1", "silver_ring")]));
    assert_eq!(marked(&w, ring).as_deref(), Some("on a finger"));
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Equipment);
    let row = |r: &String| r.contains("Extra ring 1: a silver ring");
    assert!(rows.iter().any(row), "{rows:?}");
}

#[test]
fn a_save_keeps_the_ring_in_an_extra_slot() {
    let (w, _) = extra_ring();
    let back = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(worn(&back), worn(&w));
}

#[test]
fn a_ring_nobody_names_a_slot_for_never_goes_in_an_extra_one() {
    let w = world();
    let mut hands = Equipment::default();
    for slot in ["left_ring", "right_ring"] {
        hands.put(&[w.content().slot_id(slot).expect(slot)], 0);
    }
    let ring = w.content().object_id("silver_ring").expect("a ring");
    assert_eq!(equipment::free_slot(w.content(), &hands, ring), None);
}

#[test]
fn a_two_handed_weapon_takes_both_hands() {
    let mut w = world();
    act(&mut w, "equip:main_hand:c equip:off_hand:b");
    assert_eq!(
        worn(&w),
        pairs(&[("main_hand", "short_sword"), ("off_hand", "small_shield")])
    );
    // The staff puts away the sword and the shield: three things move, three actions' time.
    assert_eq!(took(&mut w, "equip:main_hand:a"), 18);
    assert_eq!(
        worn(&w),
        pairs(&[("main_hand", "quarterstaff"), ("off_hand", "quarterstaff")])
    );
    assert_eq!(last_message(&w), "You wield a quarterstaff in both hands.");
    assert_eq!(marked(&w, 0).as_deref(), Some("wielded in both hands"));
    // A shield in the off hand puts the staff away from both hands.
    assert_eq!(took(&mut w, "equip:off_hand:b"), 12);
    assert_eq!(worn(&w), pairs(&[("off_hand", "small_shield")]));
    // Taking the staff out of either hand frees both.
    act(&mut w, "equip:main_hand:a");
    assert_eq!(took(&mut w, "remove:off_hand"), 6);
    assert!(worn(&w).is_empty());
    assert_eq!(last_message(&w), "You put away a quarterstaff.");
}

#[test]
fn launchers_and_missiles_pair_by_kind_and_ready_apart() {
    let mut w = world();
    let content = w.content().clone();
    let id = |name| content.object_id(name).expect("object");
    assert!(content.fires(id("short_bow"), id("arrow")));
    assert!(!content.fires(id("short_bow"), id("rock")));
    // The bow and its arrows go in their own slots.
    act(&mut w, "equip:missile_weapon:h equip:missiles:i");
    assert_eq!(
        worn(&w),
        pairs(&[("missile_weapon", "short_bow"), ("missiles", "arrow")])
    );
    let view = w.perception();
    let (bow, arrows) = (view.inventory()[7].object, view.inventory()[8].object);
    assert!(content.fires(bow, arrows));
}

#[test]
fn dropping_takes_off_first_and_the_letters_follow() {
    let mut w = world();
    act(&mut w, "equip:body:d equip:head:j");
    // The jerkin comes off (18 s) and is dropped (6 s); the helm moves up a letter, still worn.
    assert_eq!(took(&mut w, "drop:d"), 24);
    let log = w.messages();
    let said: Vec<&str> = (log.iter().rev().take(2).map(|m| m.text.as_str())).collect();
    assert_eq!(
        said,
        [
            "You drop a leather jerkin.",
            "You take off a leather jerkin."
        ]
    );
    assert_eq!(worn(&w), pairs(&[("head", "iron_helm")]));
    let view = w.perception();
    let helm = view.equipment().iter().next().map(|(_, i)| i);
    assert_eq!(helm, Some(8));
    // Dropping something not worn costs only the drop.
    assert_eq!(took(&mut w, "drop:a"), 6);
    assert_eq!(worn(&w), pairs(&[("head", "iron_helm")]));
}

#[test]
fn equipping_changes_no_weight() {
    let mut w = world();
    let before = w.perception().own_weight();
    act(
        &mut w,
        "equip:body:e equip:main_hand:a equip:missiles:i equip:left_ring:f",
    );
    assert_eq!(worn(&w).len(), 5, "the staff is in both hands");
    assert_eq!(w.perception().own_weight(), before);
    assert_eq!(w.actor_weight(w.player_id()), Some(before));
}

/// What the save and replay tests equip and take off.
const DRESSING: &str =
    "equip:body:e equip:main_hand:a equip:missiles:i remove:missiles equip:right_ring:g";

#[test]
fn equipment_replays_and_saves() {
    let actions = format!("{PICK_ALL} {DRESSING} drop:e");
    let (w, loaded) = replays_and_saves(armory().world(), &actions);
    assert_eq!(worn(&loaded), worn(&w));
    assert_eq!(worn(&w).len(), 3, "the staff and a ring: {:?}", worn(&w));
}

#[test]
fn a_save_whose_equipment_does_not_fit_its_inventory_is_refused() {
    let mut w = world();
    let content = w.content.clone();
    act(&mut w, DRESSING);
    let mut state = w.state().clone();
    let player = state.player;
    let head = w.content().slot_id("head").expect("slot");
    if let Some(p) = state.actors.get_mut(&player) {
        p.edit(&content).inventory.put_on(&[head], 4, &content); // chain mail on the head
    }
    assert!(matches!(
        World::from_state(w.content().clone(), state),
        Err(WorldError::InconsistentState(_))
    ));
}

#[test]
fn creatures_wear_and_wield_what_they_carry_and_are_seen_doing_it() {
    let w = world();
    let view = w.perception();
    let content = view.content();
    let kobold_in_sight = view
        .actors()
        .iter()
        .find(|a| a.kind == ActorKind::Creature)
        .expect("a kobold in sight");
    let gear: Vec<(String, String)> = view
        .gear(kobold_in_sight.id)
        .map(|g| {
            (
                content.slot(g.slot).id.clone(),
                content.object(g.stack.object).id.clone(),
            )
        })
        .collect();
    assert_eq!(gear, pairs(&[("main_hand", "short_sword")]));
    // Its coins stay unseen; so does everything of the kobold behind the door.
    assert_eq!(view.actors().len(), 2);
    let (_, actors) = w.ground_truth();
    let behind = actors
        .filter(|a| a.kind == ActorKind::Creature && a.id != kobold_in_sight.id)
        .collect::<Vec<_>>();
    assert_eq!(behind.len(), 1);
    assert_eq!(
        behind[0].equipment().items().count(),
        2,
        "a spear and a jerkin"
    );
    assert_eq!(view.gear(behind[0].id).count(), 0);
    // The dev dump shows what every creature wears and wields.
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Actors).join("\n");
    assert!(
        rows.contains("equipped body a leather jerkin, main_hand a spear;"),
        "{rows}"
    );
}

#[test]
fn spawn_equipment_is_checked() {
    let carried = r#"carry = ["copper_coin*3", "short_sword"], wield = "short_sword""#;
    let entry = format!("creature = \"kobold\", {carried}");
    for (kobold, message) in [
        (
            r#"creature = "kobold", wield = "spear""#,
            "wields `spear`, which it does not carry",
        ),
        (
            r#"creature = "kobold", carry = ["spear", "club"], wield = ["spear", "club"]"#,
            "cannot wield `club`: no free slot fits it",
        ),
        (
            r#"creature = "kobold", carry = ["apple"], wield = "apple""#,
            "cannot wield `apple`",
        ),
        (r#"wear = "spear""#, "but no creature"),
    ] {
        let err = armory().edit("levels/scene.toml", &entry, kobold).refusal();
        assert!(err.contains(message), "{kobold}: {err}");
    }
    // Two rings go on both hands.
    let rings = r#"carry = ["silver_ring*2"], wear = ["silver_ring", "silver_ring"]"#;
    let content = armory().edit("levels/scene.toml", carried, rings).content();
    let level = content.level("scene").expect("level");
    let ring = content.object_id("silver_ring").expect("ring");
    let ringed = (level.creatures.iter()).find(|c| c.carry.iter().any(|s| s.object == ring));
    let ringed = ringed.expect("a kobold with two rings");
    let slots: Vec<&str> = (ringed.equipment.iter())
        .map(|(s, _)| content.slot(s).id.as_str())
        .collect();
    assert_eq!(slots, ["left_ring", "right_ring"]);
}

/// A save holds no sum of what is worn: a loaded world sums what each actor wears, and
/// reads it as it was.
#[test]
fn a_loaded_world_sums_what_is_worn() {
    let mut w = armory().world();
    let boots = magic_item(
        &w,
        "leather_boots",
        (Rarity::Magic, 1),
        &[("nimble", 3)],
        false,
    );
    let me = w.player_id();
    wear(&mut w, me, boots);
    let sums = w.state.player().mods().clone();
    assert_ne!(sums, crate::magic::Mods::NONE, "the boots do something");
    let back = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(*back.state.player().mods(), sums);
}
