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
    // An orc, of a race; a wolf, of its own type.
    for kind in ["orc_shaman", "wolf"] {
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
    let (mut w, id) = beside("wolf");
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
        let (mut w, id) = beside("orc_warrior");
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
fn the_weapon_skill_known_best_is_practised_first() {
    let (mut w, id) = beside("orc_warrior");
    let content = w.content().clone();
    weapon_values(&mut w, id, &[("axes", 40), ("bows", 99), ("spears", 150)]);
    let me = w.state.actors.get_mut(&id).expect("it");
    me.grow_to(&content, me.own_level + 2);
    let value = |skill| weapon(&content, me, skill);
    assert_eq!((value("bows"), value("spears")), (100, 150));
    assert!(value("axes") > 40);
}

#[test]
fn a_level_lost_takes_back_what_it_gave_and_regained_teaches_nothing_twice() {
    let (mut w, id) = beside("orc_warrior");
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
