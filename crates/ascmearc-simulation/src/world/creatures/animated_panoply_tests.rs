//! Hollow armour and panoplies, the composites: what they are made of (slot lines tried from
//! their level, a line tried twice for the rings, the shield passed over beside a two-handed
//! weapon, ranks in the weapon's skill and in Sword and board), and the powers of what they wear
//! and wield, which work for them as for anyone.

use crate::action::AttackKind;
use crate::damage::Damage;
use crate::magic::Rarity;
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{
    Rolled, Scene, actor_at, builtin, first_of, hp_lost, magic_item, object, outfit,
    replays_and_saves, rig_blow, scene,
};
use crate::world::*;

/// A lit hall: the player between hollow armour of level 12 (west) and a panoply of level 40
/// (east), a panoply of level 70 further on.
fn place() -> Scene {
    scene("#########\n#.......#\n#.a@b.c.#\n#.......#\n#########")
        .legend('a', "creature = \"animated_armour_12\"")
        .legend('b', "creature = \"animated_panoply_40\"")
        .legend('c', "creature = \"animated_panoply_70\"")
}

fn hall() -> World {
    place().world()
}

/// The families' content with every slot line sure to give its piece.
fn sure() -> Arc<Content> {
    let mut place = place();
    for chance in [30, 50, 60, 75] {
        let line = format!("chance = {chance}");
        place = place.edit("animated", &line, "chance = 100");
    }
    place.content()
}

/// What a creature of type `creature` composed from stream `draws` wears and wields.
fn composed(content: &Content, creature: &str, draws: &str) -> crate::kit::Pack {
    let creature = content.creature_id(creature).expect(creature);
    crate::animated::compose_slots(content, &mut Rng::stream(7, draws), creature)
}

#[test]
fn slot_lines_are_tried_from_their_level_and_as_often_as_they_say() {
    let content = sure();
    let id = content.creature_id("animated_panoply_70").expect("a type");
    let tier = content.creature(id).animated.expect("animated").tier;
    let least = content.creature(content.family(id)).level;
    let mut late = 0;
    for line in &content.animated().lines[tier] {
        let pieces = |level: u8| {
            let pack = composed(&content, &format!("animated_panoply_{level}"), "lines");
            assert!((0..pack.items.len()).all(|i| pack.equipment.holds(i)));
            let classes = pack.items.iter().map(|s| content.object(s.object).class);
            classes.filter(|c| line.classes.contains(c)).count()
        };
        // The shield's line is passed over beside a two-handed weapon (below).
        if content.slot(line.slot).id != "off_hand" {
            assert_eq!(pieces(line.from.max(least)), usize::from(line.count));
        }
        if line.from > least {
            late += 1;
            assert_eq!(pieces(line.from - 1), 0, "{}", content.slot(line.slot).id);
        }
    }
    assert!(late > 0, "a line that starts later");
}

#[test]
fn no_shield_beside_a_two_handed_weapon() {
    let content = sure();
    let [main, off] = ["main_hand", "off_hand"].map(|s| content.slot_id(s).expect(s));
    for two_handed in [false, true] {
        let pack = (0..100)
            .map(|i| composed(&content, "animated_panoply_40", &i.to_string()))
            .find(|pack| {
                let weapon = pack.equipment.get(main).expect("it wields");
                content.object(pack.items[weapon].object).two_handed == two_handed
            })
            .expect("such a weapon");
        let held = pack.equipment.get(off).expect("both hands are full");
        assert_eq!(pack.equipment.get(main) == Some(held), two_handed);
        let shields = (pack.items.iter()).filter(|s| content.object(s.object).shield > 0);
        assert_eq!(shields.count(), usize::from(!two_handed));
    }
}

#[test]
fn ranks_in_the_weapons_skill_and_in_sword_and_board_beside_a_shield() {
    let content = builtin();
    let object = |id: &str| content.object_id(id).expect(id);
    let blades = (content.object(object("long_sword")).skill).expect("a skill");
    let board = (content.weapon_skills().id("sword_and_board")).expect("style");
    let ranks = |creature: &str, kit: &[(&str, &str)]| {
        let mut worn = crate::equipment::Equipment::default();
        for (i, (_, slot)) in kit.iter().enumerate() {
            worn.put(&[content.slot_id(slot).expect(slot)], i);
        }
        let carry: Vec<Stack> = kit.iter().map(|(id, _)| Stack::one(object(id))).collect();
        let creature = content.creature_id(creature).expect(creature);
        crate::animated::weapon_skills(&content, creature, &carry, &worn)
            .map(|s| (s.value(blades) > 0, s.value(board) > 0))
    };
    let (sword, shield) = (("long_sword", "main_hand"), ("buckler", "off_hand"));
    for (creature, kit, held) in [
        ("animated_panoply_40", &[sword][..], Some((true, false))),
        ("animated_panoply_40", &[sword, shield], Some((true, true))),
        ("animated_panoply_40", &[shield], None),
        // A blade has no shield's rank; hollow armour none at all.
        ("animated_blade_20", &[sword, shield], Some((true, false))),
        ("animated_armour_30", &[shield], None),
    ] {
        assert_eq!(ranks(creature, kit), held, "{creature} {kit:?}");
    }
}

#[test]
fn a_composite_is_shown_as_a_in_its_armours_colour() {
    let w = place().without_noticing().world();
    let content = w.content();
    let body = content.slot_id("body").expect("slot");
    for p in [2, 4, 6] {
        let actor = &w.state.actors[&actor_at(&w, p, 2)];
        let armour = &actor.inventory[actor.equipment().get(body).expect("worn")];
        let view = w.perception();
        let seen = view.actor_at(Pos::new(p, 2)).expect("seen");
        assert_eq!(seen.glyph(content), 'A');
        assert_eq!(seen.fg(content), armour.fg(content));
    }
}

#[test]
fn a_panoply_is_composed_from_the_actors_own_stream() {
    let (a, b) = (hall(), hall());
    let panoply = actor_at(&a, 6, 2);
    let actor = &a.state.actors[&panoply];
    assert_eq!(actor.inventory, b.state.actors[&panoply].inventory);
    let content = a.content();
    let mut rng = crate::animated::stream(a.state.seed, &actor.key.to_string());
    let pack = crate::animated::compose_slots(content, &mut rng, actor.creature);
    assert_eq!(
        (pack.items, pack.equipment),
        (actor.inventory.to_vec(), actor.equipment().clone())
    );
}

/// The panoply of level 40 in `kit` alone, each object with its affixes (id, tier).
fn dressed(kit: &[(&str, &[(&str, u8)])]) -> (World, ActorId) {
    let mut w = hall();
    let panoply = first_of(&w, "animated_panoply_40");
    let kit: Vec<Stack> = (kit.iter())
        .map(|&(id, affixes)| match affixes {
            [] => Stack::one(object(&w, id)),
            _ => magic_item(&w, id, (Rarity::Magic, 40), affixes, false),
        })
        .collect();
    outfit(&mut w, panoply, kit);
    (w, panoply)
}

#[test]
fn what_a_panoply_wears_and_wields_works_for_it() {
    let fights = |kit: &[(&str, &[(&str, u8)])]| {
        let (w, id) = dressed(kit);
        let me = &w.state.actors[&id];
        (me.melee(w.content()), me.max_hp())
    };
    // The same hit, its draws the same, by a sword of `affixes`: what it cost the player.
    let hurt = |affixes: &[(&str, u8)]| {
        let (mut w, id) = dressed(&[("long_sword", affixes)]);
        let player = w.player_id();
        let profile = w.state.actors[&id].melee(w.content());
        rig_blow(&mut w, (id, player), Rolled::Hit);
        w.attack_with(id, player, AttackKind::Melee, profile, &mut Vec::new());
        hp_lost(&w, player)
    };
    let cut = hurt(&[]);
    assert!(cut > 0 && hurt(&[("flaming", 9)]) > cut);
    let sword = ("long_sword", &[][..]);
    let (plain, life) = fights(&[sword]);
    let fire = builtin().damage_type_id("fire").expect("fire");
    let (strong, _) = fights(&[sword, ("iron_ring", &[("of_the_bear", 6)])]);
    assert!(strong.bonus > plain.bonus, "{strong:?} {plain:?}");
    let (_, more) = fights(&[sword, ("gold_amulet", &[("of_the_ox", 6)])]);
    assert!(more > life);
    let burnt = |affixes: &[(&str, u8)]| {
        let (w, id) = dressed(&[("chain_mail", affixes)]);
        w.resistances_of(id).meets(Damage::new(20, Some(fire))).harm
    };
    assert_eq!(burnt(&[]), 20);
    assert!(burnt(&[("of_the_salamander", 9)]) < 20);
}

#[test]
fn a_glowing_ring_lights_a_panoply() {
    let glow: &[(&str, u8)] = &[("of_light", 1)];
    for (affixes, lit) in [(&[][..], false), (glow, true)] {
        let (mut w, id) = dressed(&[("iron_ring", affixes)]);
        w.perceive(&mut Vec::new());
        let at = w.state.actors[&id].pos;
        let mut lights = w.perception().light_sources().iter();
        assert_eq!(lights.any(|s| s.pos() == Some(at)), lit);
    }
}

#[test]
fn a_fight_with_a_panoply_replays_and_saves() {
    replays_and_saves(hall(), "wait*4 move:W wait*4");
}
