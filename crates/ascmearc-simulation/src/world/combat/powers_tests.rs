//! When each kind of power works, and the order they act in (`powers.rs`). Each power's own rule is
//! tested beside it.

use std::collections::BTreeSet;

use super::blow::Made;
use super::powers::{Listed, Moments, Situation};
use crate::action::AttackKind;
use crate::combat::Blow;
use crate::content::Trigger;
use crate::object::Stack;
use crate::test_support::{
    CONTENT, Noticed, Rolled, actor_at, at_the_edge, beside, rig_blow, scene, weapon_values,
};
use crate::world::classes::class_active_tests::{reach, world};
use crate::world::*;

/// The name of its type.
fn name(power: &dyn Listed) -> String {
    let all = format!("{power:?}");
    let end = all.find(|c: char| !c.is_alphanumeric());
    all[..end.unwrap_or(all.len())].to_owned()
}

/// Every moment, those of one blow in its order.
fn moments() -> impl Iterator<Item = Moments> {
    let own = [
        Moments::AVERT,
        Moments::LANDED,
        Moments::BEFORE_HARM,
        Moments::WOUND_TAKEN,
        Moments::WOUND_DEALT,
        Moments::HARM_DONE,
        Moments::HARM_TAKEN,
    ];
    (Trigger::ALL.into_iter().map(Moments::on))
        .filter(move |m| !own.contains(m))
        .chain(own)
}

/// The player, asked for their powers at `moment` of an attack of `kind` made with what they hold.
fn asked(w: &World, moment: Moments, kind: AttackKind) -> Vec<Box<dyn Listed>> {
    let (me, content) = (w.state.player(), w.content());
    let held = me.weapon_item(content).map(|i| &me.inventory[i]);
    let on = Situation {
        power: held.and_then(|s| s.power(content)),
        ..situation(w, moment, kind)
    };
    me.powers(content, &on)
}

fn situation(w: &World, moment: Moments, kind: AttackKind) -> Situation<'static> {
    let me = w.state.player;
    Situation {
        owner: me,
        moment,
        other: me,
        made: Made::handless(kind, w.held_skills(me)),
        power: None,
        blow: None,
    }
}

/// A level-40 ascetic, with Diamond soul's catch.
fn ascetic() -> World {
    let mut w = world("ascetic");
    reach(&mut w, 40);
    w
}

/// `w`'s player carries these uniques in this order, each worn or wielded in its slot.
fn wears(w: &mut World, uniques: &[(&str, &str)]) {
    let content = &w.content().clone();
    let mut me = w.edit_player();
    let stacks = (uniques.iter()).map(|(_, id)| content.unique(id).expect(id).stack.clone());
    (me.inventory).set_equipment(Default::default(), content);
    (me.inventory).set_stacks(stacks.collect::<Vec<Stack>>(), content);
    for (item, (slot, _)) in uniques.iter().enumerate() {
        let slot = content.slot_id(slot).expect(slot);
        me.inventory.put_on(&[slot], item, content);
    }
}

const GEAR: [(&str, &str); 5] = [
    ("main_hand", "snaffle"),
    ("hands", "fambles"),
    ("body", "scarhide"),
    ("cloak", "haersceorp"),
    ("head", "kettle_hat"),
];

#[test]
fn every_kind_of_power_works_at_its_moments_and_in_its_kinds_of_attack() {
    // Every power the content's talents, weapon skills, uniques, creatures, and statuses give. One
    // of the data states its own.
    let kinds = [
        AttackKind::Melee,
        AttackKind::Ranged,
        AttackKind::Thrown,
        AttackKind::Spell,
    ];
    let mut found = BTreeSet::new();
    let mut note = |w: &World| {
        for (moment, kind) in moments().flat_map(|m| kinds.map(|k| (m, k))) {
            let listed = asked(w, moment, kind);
            let of_code = listed.iter().map(|p| name(&**p)).filter(|n| n != "Written");
            found.extend(of_code.map(|n| (n, format!("{moment:?} {kind:?}"))));
        }
    };
    let mut w = world("ascetic");
    // Every talent but the bargain to which a unique's power is dead (`world/magic/hole.rs`).
    let talents = CONTENT.talents().iter().map(|(_, t)| &t.id);
    for id in talents.filter(|id| *id != "hole_in_the_world") {
        w.player_mut().take_talent(&CONTENT, id, None);
    }
    for (skill, _) in CONTENT.weapon_skills().ids() {
        w.player_mut().weapon_skills.raise_to(skill, 100);
    }
    for unique in CONTENT.uniques() {
        wears(&mut w, &[("main_hand", &unique.id)]);
        note(&w);
    }
    for def in CONTENT.creature_defs() {
        w.edit_player().creature = CONTENT.creature_id(&def.id).expect("its id");
        note(&w);
    }
    for (status, def) in CONTENT.status_ids() {
        (w.edit_player().effects).add(status, def, 1, None);
    }
    note(&w);
    let (any, missile, melee) = (&kinds[..], &kinds[1..3], &kinds[..1]);
    let stated = [
        ("Negate", Moments::AVERT, any),
        ("Catch", Moments::AVERT, missile),
        ("Ring", Moments::LANDED, any),
        ("Scars", Moments::LANDED, any),
        ("Roar", Moments::on(Trigger::Kill), melee),
        ("Pickpocket", Moments::BEFORE_HARM, melee),
        ("Retaliation", Moments::WOUND_TAKEN, melee),
        ("Barbs", Moments::WOUND_TAKEN, melee),
        ("Halves", Moments::WOUND_TAKEN, any),
        ("Snatch", Moments::WOUND_DEALT, melee),
        ("Corrode", Moments::HARM_DONE, melee),
        ("Corrode", Moments::HARM_TAKEN, melee),
    ];
    let stated = stated.into_iter().flat_map(|(name, when, how)| {
        (how.iter()).map(move |kind| (name.to_owned(), format!("{when:?} {kind:?}")))
    });
    assert_eq!(found, stated.collect::<BTreeSet<_>>());
}

#[test]
fn powers_act_by_kind_then_slot_however_the_gear_was_put_on() {
    let listed = |gear: &[(&str, &str)]| -> Vec<String> {
        let mut w = ascetic();
        wears(&mut w, gear);
        w.edit_player().creature = CONTENT.creature_id("black_pudding").expect("a pudding");
        // A shot's too, for the catch. Of the thieves, the weapon's own names no skill.
        let shot = asked(&w, Moments::AVERT, AttackKind::Ranged);
        let struck = moments().flat_map(|m| asked(&w, m, AttackKind::Melee));
        (shot.into_iter().chain(struck))
            .filter(|p| name(&**p) != "Written")
            .map(
                |p| match (name(&*p), format!("{p:?}").contains("skill: None")) {
                    (thief, true) if thief == "Pickpocket" => "snaffle".to_owned(),
                    (thief, false) if thief == "Pickpocket" => "fambles".to_owned(),
                    (other, _) => other,
                },
            )
            .collect()
    };
    // The pudding corrodes after its own hit and after one on it.
    let order = "Catch Ring Scars snaffle fambles Halves Corrode Corrode";
    let mut gear = GEAR;
    for _ in 0..gear.len() {
        gear.rotate_left(1);
        assert_eq!(listed(&gear).join(" "), order);
    }
}

#[test]
fn the_same_gear_put_on_in_another_order_gives_the_same_fight() {
    let fight = |gear: &[(&str, &str)]| {
        let mut w = ascetic();
        wears(&mut w, gear);
        w.player_mut().hp = 10_000;
        let foe = beside(
            &mut w,
            "goblin+war_chief",
            Dir::E,
            10_000,
            Noticed::ByPlayer,
        );
        let loot = ["gold_coin", "apple", "short_sword", "dagger", "bread"];
        let loot = loot.map(|id| Stack::new(CONTENT.object_id(id).expect(id), 1));
        let foe = w.state.actors.get_mut(&foe).expect("the goblin");
        (foe.edit(&CONTENT).inventory).set_stacks(loot.to_vec(), &CONTENT);
        let mut told = Vec::new();
        for _ in 0..20 {
            let out = w.apply(&Action::Move(Dir::E));
            let hp: Vec<i32> = w.state.actors.values().map(|a| a.hp).collect();
            told.push(format!("{:?} {hp:?} {:?}", out.events, w.state.messages));
        }
        told
    };
    let mut other = GEAR;
    other.reverse();
    assert_eq!(fight(&GEAR), fight(&other));
}

/// The player of a yard where a value of 10 in bare hands teaches powers at a hit, each `(file, id,
/// power)`.
fn taught(powers: &[(&str, &str, &str)]) -> World {
    let mut yard = scene("####\n#@.#\n####\n");
    for (file, id, power) in powers {
        let text = format!(
            "[[weapon_ability]]\nid = \"{id}\"\nname = \"X\"\ndescription = \"x\"\n\
             skills = [\"unarmed\"]\nvalue = 10\nkind = \"triggered\"\ntags = [\"melee\"]\n\
             [weapon_ability.power]\nwhen = \"hit\"\n{power}\n"
        );
        yard = yard.file(&format!("data/weapon_abilities/{file}.toml"), &text);
    }
    let mut w = World::new(yard.content(), "scene", None).expect("world");
    let me = w.player_id();
    weapon_values(&mut w, me, &[("unarmed", 10)]);
    w
}

const STAGGER: &str = "effect = { kind = \"status\", status = \"staggered\" }";

#[test]
fn powers_of_the_data_act_by_what_they_do_then_by_name_whatever_their_files() {
    let harm = "effect = { kind = \"extra_damage\", dice = \"1d6\" }";
    let powers = [("x_b", STAGGER), ("x_c", STAGGER), ("x_a", harm)];
    let mut files = ["zz_1", "zz_2", "zz_3"];
    for _ in 0..files.len() {
        files.rotate_left(1);
        let named = |i: usize| (files[i], powers[i].0, powers[i].1);
        let w = taught(&[named(0), named(1), named(2)]);
        let listed = asked(&w, Moments::on(Trigger::Hit), AttackKind::Melee);
        let listed: Vec<String> = listed.iter().map(|p| format!("{p:?}")).collect();
        assert_eq!(listed.len(), powers.len());
        for (said, (id, _)) in listed.iter().zip(powers) {
            assert!(said.contains(id), "{files:?}: {said}");
        }
    }
}

#[test]
fn a_power_of_the_data_acts_by_its_chance_from_a_stream_of_its_name() {
    let w = taught(&[("zz_1", "x_a", &format!("chance = 30\n{STAGGER}"))]);
    let staggers = |w: &mut World| {
        let on = situation(w, Moments::on(Trigger::Hit), AttackKind::Melee);
        w.trigger(on, &mut Vec::new());
        let staggered = w.content().status_id("staggered").expect("staggered");
        w.state.player().effects.has(staggered)
    };
    at_the_edge(&w, "power/x_a/player", 30, staggers, (true, false));
}

#[test]
fn powers_of_the_data_act_by_their_source_however_the_gear_was_put_on() {
    let power = |id: &str| format!("powers = [{{ when = \"hit\", id = \"{id}\", {STAGGER} }}]\n");
    let unique = |id: &str, object: &str| {
        let head = format!("id = \"{id}\"\nname = \"X\"\nobject = \"{object}\"\naffixes = []\n");
        format!("[[unique]]\n{head}phrase = \"x\"\n{}", power("x"))
    };
    let talent = "[[talent]]\nid = \"d\"\nname = \"X\"\ntree = \"class\"\ngranted = true\n\
                  description = \"x\"\n";
    let yard = scene("####\n#@.#\n####\n")
        .file("data/talents/zz.toml", &format!("{talent}{}", power("x")))
        .file("data/uniques/zz_a.toml", &unique("a", "dagger"))
        .file("data/uniques/zz_b.toml", &unique("b", "banded_mail"))
        .file("data/uniques/zz_c.toml", &unique("c", "leather_cap"))
        .edit("data/creatures/kobold.toml", "id = \"kobold\"\n", &{
            format!("id = \"kobold\"\n{}", power("x"))
        });
    let content = yard.content();
    let mut gear = [("main_hand", "a"), ("body", "b"), ("head", "c")];
    for _ in 0..gear.len() {
        gear.rotate_left(1);
        let mut w = World::new(content.clone(), "scene", None).expect("world");
        w.player_mut().take_talent(&content, "d", None);
        w.edit_player().creature = content.creature_id("kobold").expect("a kobold");
        wears(&mut w, &gear);
        let listed = asked(&w, Moments::on(Trigger::Hit), AttackKind::Melee);
        let listed: Vec<String> = listed.iter().map(|p| format!("{p:?}")).collect();
        let of = |id: &str| {
            listed
                .iter()
                .position(|p| p.contains(&format!("\"{id}.x\"")))
        };
        let order = ["kobold", "d", "c", "b", "a"].map(|id| of(id).expect(id));
        assert_eq!(order, [0, 1, 2, 3, 4], "{listed:#?}");
        // To a hole in the world what it wears is dead, and its own is not.
        w.player_mut()
            .take_talent(&content, "hole_in_the_world", None);
        let left = format!(
            "{:?}",
            asked(&w, Moments::on(Trigger::Hit), AttackKind::Melee)
        );
        let left = ["kobold", "d", "c", "b", "a"].map(|id| left.contains(&format!("\"{id}.x\"")));
        assert_eq!(left, [true, true, false, false, false]);
    }
}

#[test]
fn a_power_builds_a_resource_by_its_kind_of_attack_up_to_the_most() {
    let stamina = CONTENT.resource_id("stamina").expect("stamina");
    let mut w = world("ascetic");
    w.player_takes("battle_rhythm", None);
    let max = w.resource_max(w.state.player, stamina);
    let (wounds, kill) = (Trigger::Wounds, Trigger::Kill);
    for (held, moment, kind, after) in [
        (0, wounds, AttackKind::Melee, 1),
        (0, kill, AttackKind::Melee, 2),
        (0, kill, AttackKind::Ranged, 0),
        (max - 1, kill, AttackKind::Melee, max),
    ] {
        let set = |w: &mut World| w.player_mut().rare_mut().resources.set(stamina, held);
        set(&mut w);
        let on = situation(&w, Moments::on(moment), kind);
        w.trigger(on, &mut Vec::new());
        let pool = w.state.player().rare().resources.get(stamina);
        assert_eq!(pool.map(|p| p.value), Some(after), "{moment:?} {kind:?}");
    }
}

#[test]
fn a_power_set_off_by_another_sets_off_no_more() {
    let mut w = taught(&[("zz_1", "x_a", STAGGER)]);
    let staggered = w.content().status_id("staggered").expect("staggered");
    // As many powers deep: a blow's, one it set off, and one that set off.
    for (deep, acts) in [(0, true), (1, true), (2, false)] {
        w.edit_player().effects.remove(staggered);
        w.blow.chain = deep;
        let on = situation(&w, Moments::on(Trigger::Hit), AttackKind::Melee);
        w.trigger(on, &mut Vec::new());
        assert_eq!(w.state.player().effects.has(staggered), acts, "{deep}");
        assert_eq!(w.blow.chain, deep);
    }
}

#[test]
fn a_miss_and_an_ambush_are_moments_of_their_own() {
    let power = |when: &str, on: &str| {
        format!(
            "powers = [{{ when = \"{when}\", effect = {{ kind = \"status\", status = \"staggered\", \
             on = \"{on}\" }} }}]\n"
        )
    };
    let yard = |powers: &str| {
        let of = format!("id = \"kobold\"\n{powers}");
        let yard = scene("#####\n#@k.#\n#####\n").legend('k', "creature = \"kobold\"");
        yard.edit("data/creatures/kobold.toml", "id = \"kobold\"\n", &of)
            .world()
    };
    let staggered = |w: &World, id: ActorId| {
        let status = w.content().status_id("staggered").expect("staggered");
        w.state.actors[&id].effects.has(status)
    };
    // The kobold misses, and staggers itself; a hit is no miss.
    for (rolled, falters) in [(Rolled::Miss, true), (Rolled::Hit, false)] {
        let mut w = yard(&power("miss", "self"));
        let (foe, player) = (actor_at(&w, 2, 1), w.state.player);
        w.player_mut().hp = 1000;
        rig_blow(&mut w, (foe, player), rolled);
        let bite = w.state.actors[&foe].melee(w.content());
        w.attack_with(foe, player, AttackKind::Melee, bite, &mut Vec::new());
        assert_eq!(staggered(&w, foe), falters, "{rolled:?}");
    }
    // It is struck unaware, and the one who struck it staggers.
    for (unseen, falters) in [(true, true), (false, false)] {
        let mut w = yard(&power("ambushed", "target"));
        let (foe, player) = (actor_at(&w, 2, 1), w.state.player);
        let hit = Blow::plain(1, None);
        let made = Made::handless(AttackKind::Melee, w.held_skills(player));
        w.sneak_trigger((player, foe), (made, None), (unseen, hit), &mut Vec::new());
        assert_eq!(staggered(&w, player), falters);
    }
}

#[test]
fn a_thorn_ring_staggers_and_a_targe_gives_breath() {
    let works = |id: &str, slot: &str, moment: Trigger, hole: bool| {
        let mut w = world("ascetic");
        if hole {
            w.player_mut()
                .take_talent(&CONTENT, "hole_in_the_world", None);
        }
        let object = CONTENT.object_id(id).expect(id);
        let slot = CONTENT.slot_id(slot).expect(slot);
        {
            let mut me = w.edit_player();
            (me.inventory).set_equipment(Default::default(), &CONTENT);
            (me.inventory).set_stacks(vec![Stack::one(object)], &CONTENT);
            me.inventory.put_on(&[slot], 0, &CONTENT);
        }
        let ids = |kind| -> Vec<String> {
            let listed = asked(&w, Moments::on(moment), kind);
            listed.iter().map(|p| format!("{p:?}")).collect()
        };
        let named = |all: Vec<String>| all.iter().filter(|p| p.contains(id)).count();
        (
            named(ids(AttackKind::Melee)),
            named(ids(AttackKind::Ranged)),
        )
    };
    let (wounded, blocked) = (Trigger::Wounded, Trigger::Blocked);
    assert_eq!(works("thorn_ring", "left_ring", wounded, false), (1, 0));
    assert_eq!(works("targe", "off_hand", blocked, false).0, 1);
    assert_eq!(works("targe", "off_hand", Trigger::Parried, false).0, 0);
    // To a hole in the world they are dead.
    assert_eq!(works("thorn_ring", "left_ring", wounded, true), (0, 0));
    assert_eq!(works("targe", "off_hand", blocked, true).0, 0);
}
