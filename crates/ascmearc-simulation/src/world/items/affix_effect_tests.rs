//! Every shipped affix does something for whoever wears it: what the rules read of the wearer
//! ([`read`]) is not the same with the affix and without. How much each does is its hook's own
//! tests' (`affix_spell_tests.rs`, `affix_stamina_tests.rs`, `magic/tests.rs`, ...).

use crate::action::AttackKind;
use crate::burden::Burden;
use crate::content::{ActionKind, AffixDef, Content, ObjectId};
use crate::damage::Damage;
use crate::magic::{may_roll, worked::protected};
use crate::noise::{Act, noise};
use crate::stats::Stat;
use crate::test_support::{
    act, actor_at, affixed, builtin, held, outfit, run, scene, spell_id, wear,
};
use crate::world::combat::shoot::break_chance;
use crate::world::*;

const POOLS: [&str; 3] = ["stamina", "rage", "inspiration"];

/// The player in `item` alone, with a bow, an arrow, and a pick-axe where it leaves room, in a
/// dark cellar beside a kobold and packed earth to dig; they hold every pool, half full, and are
/// deft enough for a cap on Dexterity to show and too weak for the bow's pull.
fn wearing(item: &Stack) -> World {
    let mut w = scene("#####\n#k@E#\n#####")
        .level("ambient = [0, 0, 0, 0]")
        .legend('k', "creature = \"kobold\"")
        .legend('E', "terrain = \"packed_earth\"")
        .start("stats = { strength = 8, dexterity = 30, toughness = 20, intelligence = 20 }")
        .at_peace()
        .world();
    w.learn_mining();
    for pool in POOLS {
        run(&mut w, &format!("resource:{pool}"));
    }
    let me = w.player_id();
    outfit(&mut w, me, [item.clone()]);
    for id in ["long_bow", "arrow", "pick_axe"] {
        let stack = Stack::one(w.content.object_id(id).expect(id));
        let worn = w.state.player().equipment();
        if crate::equipment::free_slot(&w.content, worn, stack.object).is_some() {
            wear(&mut w, me, stack);
        }
    }
    w.perceive(&mut Vec::new());
    w
}

/// All the rules read of the player wearing `item`, a thing a line: an affix that changes none of
/// it does nothing, or its effect's reader belongs here.
fn read(item: &Stack) -> Vec<String> {
    let w = wearing(item);
    let (c, id, me) = (&w.content, w.player_id(), w.state.player());
    let (bolt, lunge) = (
        c.spell(spell_id("arcane_bolt")),
        c.weapon_ability_id("lunge"),
    );
    let melee = w.skills_of(id, AttackKind::Melee, None);
    let hand = me.equipment().get(c.hand_slots().next().expect("a hand"));
    let pools = POOLS.map(|p| c.resource_id(p).expect(p));
    let level = w.player_level();
    let step = Act::Step(w.player_pos());
    let benefits = c.skills().iter().flat_map(|s| &s.benefits);
    let skills: Vec<i32> = benefits.map(|b| me.skill_effect(c, b.effect)).collect();
    let mut read = vec![
        format!("{:?} {:?}", me.melee(c), me.ranged(c)),
        format!("{:?} {:?}", me.launcher_range(c), me.throw_range(0, c)),
        format!("{:?} {:?}", w.defence_of(id), w.protection_of(id)),
        format!("{:?} {:?}", w.resistances_of(id), me.effective_stats()),
        format!("{} {} {:?}", me.max_hp(), me.max_mana(), w.load_of(id)),
        format!("{} {}", w.healing_rate_at(id, w.time()), w.mana_rate(id)),
        format!(
            "{} {:?}",
            w.hunger_percent(),
            w.perception().light(w.player_pos())
        ),
        format!(
            "{} {}",
            protected(c, &Default::default(), item),
            break_chance(item, c)
        ),
        format!("{}", w.price_of(id, ActionKind::Step)),
        format!(
            "{}",
            w.attack_speed_pool(id, ActionKind::Melee, hand, melee)
        ),
        format!(
            "{:?}",
            noise(c, w.state.current(), me, Burden::Unburdened, step)
        ),
        format!("{} {:?}", me.mana_cost(c, 1000), me.spell_mods(c, bolt)),
        format!("{} {}", me.spell_to_hit(c, bolt), me.spell_threat(c, bolt)),
        format!("{} {}", me.worn_spell_cost(c), me.potion_kept(c)),
        format!(
            "{} {}",
            w.kick_force(),
            me.weapon_stamina(c, lunge.expect("lunge"))
        ),
        format!("{}", w.disease_modifier(me, Stat::Toughness)),
        format!(
            "{:?}",
            pools.map(|p| (me.resource_max(c, p, level), w.resource_rate(id, p)))
        ),
        format!("{skills:?}"),
    ];
    // What is read only in the doing: a trap's harm, a kill, a dig.
    let mut twin = w.clone();
    let harm = Damage::new(20, c.damage_type_id("piercing"));
    let trap = c.trap_id("arrow").expect("a trap");
    twin.trap_hurts(trap, id, (w.player_pos(), false), harm, &mut Vec::new());
    let foe = actor_at(&w, 1, 1);
    let mut kills = w.clone();
    kills.player_mut().mana = 0;
    for id in pools {
        kills.player_mut().rare_mut().resources.set(id, 1);
    }
    kills.siphon(id, (foe, Pos::new(1, 1)));
    read.push(format!(
        "{} {}",
        twin.state.player().hp,
        kills.state.player().mana
    ));
    read.push(format!("{:?}", POOLS.map(|p| held(&kills, p))));
    read.push(format!("{:?}", act(&mut w.clone(), "dig:E").elapsed));
    read
}

/// The first base item `affix` may roll on.
fn base(c: &Content, affix: &AffixDef) -> ObjectId {
    let mut bases = c.object_defs().iter();
    let base = bases.position(|o| o.kind.is_some_and(|k| may_roll(c, affix, k, o)));
    ObjectId(base.unwrap_or_else(|| panic!("{} rolls on nothing", affix.id)) as u16)
}

#[test]
fn every_shipped_affix_does_something_for_its_wearer() {
    let c = builtin();
    let mut idle = Vec::new();
    for affix in c.affixes().all() {
        let base = base(&c, affix);
        let most = affix.tiers.last().expect("a tier").max;
        let with = affixed(&c, &c.object(base).id, &[(&affix.id, most)]);
        if read(&with) == read(&Stack::one(base)) {
            idle.push(&affix.id);
        }
    }
    assert_eq!(idle, [""; 0]);
}
