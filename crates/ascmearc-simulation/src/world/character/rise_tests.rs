//! How anyone rises and sinks (`rise.rs`): creatures by their people as the player by theirs, and
//! where the rolls go that nobody chooses.

use crate::content::Content;
use crate::stats::Stat;
use crate::test_support::scene;
use crate::world::test_actors::{first_of, weapon_values};
use crate::world::*;

/// A lit room, the player in it with creature `kind`.
fn beside(kind: &str) -> (World, ActorId) {
    let w = scene("#####\n#@.C#\n#####")
        .legend('C', &format!("creature = \"{kind}\""))
        .world();
    let id = first_of(&w, kind);
    (w, id)
}

fn weapon(content: &Content, me: &Actor, id: &str) -> u16 {
    me.weapon_skills
        .value(content.weapon_skills().id(id).expect(id))
}

#[test]
fn a_creature_gains_its_peoples_hit_points_and_mana_for_the_levels_that_come() {
    // A drow, of a race; a sheep, of its own type.
    for kind in ["drow_blademaster", "sheep"] {
        let (mut w, id) = beside(kind);
        let content = w.content().clone();
        let me = w.state.actors.get_mut(&id).expect("it");
        let people = content.people(me.people);
        let (own, born) = (me.own_level, (me.max_hp(), me.max_mana()));
        let toughness = me.stats.modifier(Stat::Toughness);
        let mind = crate::mana::level_modifier(&me.stats);
        assert!(me.grow_to(&content, own + 7));
        let hp = 7 * (people.hp / 2 + toughness).max(1);
        let mana = 7 * (people.mana / 2 + mind).max(0);
        assert_eq!((me.max_hp(), me.max_mana()), (born.0 + hp, born.1 + mana));
        assert_eq!(me.hp, me.max_hp(), "unhurt, it still is");
        assert!(
            !me.grow_to(&content, own + 7),
            "nothing more for the same level"
        );
        assert!(
            me.rare().talents.is_empty(),
            "nor any talent, of its kin's or another"
        );
    }
}

#[test]
fn no_level_past_the_last_that_gives_hit_points_gives_any() {
    let (mut w, id) = beside("sheep");
    let content = w.content().clone();
    let last = content.experience().hp_level();
    let me = w.state.actors.get_mut(&id).expect("it");
    me.grow_to(&content, last);
    let most = me.max_hp();
    assert!(me.grow_to(&content, last + 10));
    assert_eq!(me.max_hp(), most);
}

#[test]
fn rising_by_steps_comes_to_the_same_as_rising_at_once() {
    let risen = |steps: &[u8]| {
        let (mut w, id) = beside("orc");
        let content = w.content().clone();
        for &level in steps {
            w.state
                .actors
                .get_mut(&id)
                .expect("it")
                .grow_to(&content, level);
        }
        w.state.actors[&id].clone()
    };
    assert_eq!(risen(&[9, 10, 23]), risen(&[23]));
}

#[test]
fn a_risen_creature_practises_its_natural_attack_then_what_it_knows() {
    let (mut w, id) = beside("wolf");
    let content = w.content().clone();
    let most = u16::from(content.skill_rolls().creature.most);
    let me = w.state.actors.get_mut(&id).expect("it");
    let skills = me.skills.clone();
    me.grow_to(&content, me.own_level + 3);
    let bite = weapon(&content, me, "unarmed");
    assert!(bite > 0 && bite < most, "{bite}");
    assert_eq!(me.skills, skills, "one at a time");
    me.grow_to(&content, 200);
    assert_eq!(weapon(&content, me, "unarmed"), most);
    assert!((me.skills.iter()).all(|(_, t)| u16::from(t.value) == most));
}

#[test]
fn its_own_weapon_mastered_the_skill_known_best_is_practised() {
    let (mut w, id) = beside("orc");
    let content = w.content().clone();
    // A scimitar is its people's weapon.
    weapon_values(
        &mut w,
        id,
        &[("axes", 40), ("bows", 99), ("short_blades", 150)],
    );
    let me = w.state.actors.get_mut(&id).expect("it");
    me.grow_to(&content, me.own_level + 2);
    let value = |skill| weapon(&content, me, skill);
    assert_eq!((value("bows"), value("short_blades")), (100, 150));
    assert!(value("axes") > 40);
}

#[test]
fn a_level_lost_takes_back_what_it_gave_and_regained_teaches_nothing_twice() {
    let (mut w, id) = beside("orc");
    let content = w.content().clone();
    let me = w.state.actors.get_mut(&id).expect("it");
    let own = me.own_level;
    me.grow_to(&content, own + 4);
    let before = me.max_hp();
    me.grow_to(&content, own + 5);
    let after = (me.max_hp(), me.max_mana(), me.weapon_skills.clone());
    assert!(me.lose_level(&content));
    assert_eq!((me.own_level, me.max_hp()), (own + 4, before));
    assert_eq!(me.hp, before);
    assert!(me.grow_to(&content, own + 5));
    assert_eq!(
        (me.max_hp(), me.max_mana(), me.weapon_skills.clone()),
        after
    );
}

/// What it attacks with is practised, though it knows only how to wear its mail (#4345).
#[test]
fn a_weapon_it_never_learnt_is_practised_before_what_it_knows() {
    let guard = "[[creature]]\nid = \"guard\"\nname = \"guard\"\nglyph = \"G\"\nfg = \"#7ab05a\"\n\
         weight = 70000\nfaction = \"goblins\"\ntraits = [\"sapient\"]\nsight = 8\nbase_hp = 10\n\
         racial_weapon = \"spear\"\nweapon_skills = { light_armour = 40 }\n";
    let w = scene("#####\n#@.C#\n#####")
        .legend('C', "creature = \"guard\"")
        .file("data/creatures/zz_guard.toml", guard)
        .world();
    let content = w.content().clone();
    let mut me = w.state.actors[&first_of(&w, "guard")].clone();
    me.grow_to(&content, me.own_level + 2);
    let value = |skill| weapon(&content, &me, skill);
    assert!(value("spears") > 0);
    assert_eq!(value("light_armour"), 40);
}

fn holds(me: &Actor, talent: &str) -> bool {
    me.rare().talents.holds(talent, None)
}

#[test]
fn a_creature_of_a_calling_rises_from_its_peoples_level_by_its_order_and_talents() {
    let (w, plain) = beside("hobgoblin");
    let plain = &w.state.actors[&plain];
    let (w, id) = beside("hobgoblin+sergeant");
    let content = w.content().clone();
    let mut me = w.state.actors[&id].clone();
    assert_eq!(me.own_level, content.creature(me.creature).level);
    assert!(me.own_level > plain.own_level && me.max_hp() > plain.max_hp());
    assert_eq!(me.hp, me.max_hp());
    let blades = |me: &Actor| weapon(&content, me, "long_blades");
    assert!(blades(&me) > blades(plain));
    assert!(holds(&me, "iron_will") && !holds(&me, "cleaving_strike"));
    // The officer's order: the blade to mastery, and only then the shield.
    let shield = weapon(&content, &me, "sword_and_board");
    let most = u16::from(content.skill_rolls().creature.most);
    me.grow_to(&content, me.own_level + 1);
    assert_eq!(weapon(&content, &me, "sword_and_board"), shield);
    me.grow_to(&content, 60);
    assert_eq!(blades(&me), most);
    assert!(weapon(&content, &me, "sword_and_board") > shield);
    assert!(holds(&me, "cleaving_strike"));
}

/// The rolls of a caster go to its spells once its calling's skills are mastered, and its spells do
/// more for it.
#[test]
fn a_risen_shaman_practises_its_calling_and_then_its_spells() {
    let (w, id) = beside("kobold+shaman");
    let content = w.content().clone();
    let mut me = w.state.actors[&id].clone();
    let spark = content.spell_id("spark").expect("a spell");
    let value = |me: &Actor| me.spell_value(&content, spark).expect("known").value;
    let mastered = |me: &Actor| {
        let most = content.skill_rolls().creature.most;
        (["concentration", "spellcraft"].iter())
            .map(|s| content.skill_id(s).expect("a skill"))
            .all(|s| me.skills.get(s).is_some_and(|t| t.value == most))
    };
    assert_eq!(value(&me), 10);
    while !mastered(&me) {
        assert_eq!(value(&me), 10, "level {}", me.own_level);
        me.grow_to(&content, me.own_level + 1);
    }
    me.grow_to(&content, 200);
    assert_eq!(value(&me), content.skill_rolls().creature.most);
    let cast = content.spell(spark);
    assert_ne!(me.value_mods(&content, cast), Default::default());
}

/// A spell a talent gives as a level comes (a calling's `abilities`) is known, and practised, like
/// one it started with.
#[test]
fn a_spell_a_talent_gives_is_practised_as_its_own() {
    let (w, id) = beside("kobold");
    let content = w.content().clone();
    let mut me = w.state.actors[&id].clone();
    let burning = content.spell_id("burning_hands").expect("a spell");
    assert_eq!(me.spell_value(&content, burning), None);
    me.take_talent(&content, "burning_hands", None);
    assert_eq!(me.spells_known(&content).collect::<Vec<_>>(), [burning]);
    me.grow_to(&content, 200);
    let most = content.skill_rolls().creature.most;
    assert_eq!(
        me.spell_value(&content, burning).map(|t| t.value),
        Some(most)
    );
    assert_eq!(me.spells_known(&content).collect::<Vec<_>>(), [burning]);
}

/// Undeath is laid over the calling: a wight keeps all of it, bones only the levels' hit points.
#[test]
fn undeath_over_a_calling_keeps_it_with_the_mind_and_loses_it_without() {
    let made = |kind: &str| {
        let (w, id) = beside(kind);
        (w.content().clone(), w.state.actors[&id].clone())
    };
    let (content, captain) = made("hobgoblin+captain");
    let (_, wight) = made("hobgoblin+captain+wight");
    let (_, bones) = made("hobgoblin+captain+skeleton");
    let (_, plain) = made("hobgoblin+skeleton");
    let known = |me: &Actor| me.weapon_skills.trained().count();
    assert_eq!(wight.weapon_skills, captain.weapon_skills);
    assert!(holds(&wight, "cleaving_strike") && holds(&wight, "wight"));
    assert_eq!(bones.own_level, captain.own_level);
    assert_eq!(known(&bones), 0);
    assert!(!holds(&bones, "cleaving_strike") && holds(&bones, "skeleton"));
    assert!(bones.max_hp() > plain.max_hp());
    assert_eq!(bones.max_mana(), plain.max_mana());
    assert_eq!(weapon(&content, &bones, "long_blades"), 0);
}
