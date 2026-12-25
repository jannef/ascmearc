//! The sneak multiplier's steps besides talents (thief design §3, §8.4; `ambush.rs`): the
//! attack's weapon skill's `sneak` at its value (never a thrown dagger's), and a creature's own.

use super::vitals_tests::{one, world};
use crate::action::AttackKind;
use crate::content::Role;
use crate::object::Stack;
use crate::test_support::{actor_at, object, scene, wear};
use crate::world::*;

/// The player's weapon skill `name` at `value`.
fn at(w: &mut World, name: &str, value: u8) -> crate::content::WeaponSkillId {
    let id = (w.content().weapon_skills().id(name)).expect(name);
    let trained = crate::skills::Trained::at(value);
    w.player_mut().weapon_skills.set(id, trained);
    id
}

#[test]
fn a_weapon_skills_step_is_its_values_and_no_other_skills() {
    let mut w = world();
    let player = w.state.player;
    let everyone = w.content.surprise().multiplier;
    for (name, steps) in [
        ("daggers", true),
        ("short_blades", true),
        ("long_blades", false),
    ] {
        for value in [0, 100] {
            let skill = at(&mut w, name, value);
            let step = u32::from(
                (w.content.weapon_skills())
                    .benefit(skill, value.into())
                    .sneak,
            );
            assert_eq!(step > 0, steps && value > 0, "{name} at {value}");
            assert_eq!(w.sneak_multiplier(player, Some(skill)), everyone + step);
        }
    }
    assert_eq!(w.sneak_multiplier(player, None), everyone, "no skill");
    // A talent's step comes on top of the skill's.
    let daggers = at(&mut w, "daggers", 100);
    let before = w.sneak_multiplier(player, Some(daggers));
    w.player_takes("ambusher", None);
    let talent = w.state.player().talent_mods(&w.content).stealth.sneak_step;
    assert!(talent > 0);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), before + talent);
}

#[test]
fn the_step_is_the_attacks_skill_a_thrown_dagger_none() {
    let mut w = world();
    let player = w.state.player;
    at(&mut w, "daggers", 100);
    let dagger = object(&w, "dagger");
    wear(&mut w, player, Stack::one(dagger));
    let multiplier = |kind, with| {
        let skill = w.skills_of(player, kind, with).skill.expect("a skill");
        let id = w.content().weapon_skills().skill(skill).id.as_str();
        (id, w.sneak_multiplier(player, Some(skill)))
    };
    let everyone = w.content.surprise().multiplier;
    let (skill, blow) = multiplier(AttackKind::Melee, None);
    assert!(skill == "daggers" && blow > everyone, "{skill} {blow}");
    let thrown = multiplier(AttackKind::Thrown, Some(dagger));
    assert_eq!(thrown, ("thrown", everyone));
}

#[test]
fn a_creatures_own_step_is_its_types() {
    let mut w = world();
    let goblin = one(&w, "goblin");
    let sluagh = w.content.creature_id("sluagh").expect("its type");
    let own = w.content.creature(sluagh).sneak;
    assert!(own > 0);
    w.edit_actor(goblin).expect("goblin").creature = sluagh;
    let everyone = w.content.surprise().multiplier;
    assert_eq!(w.sneak_multiplier(goblin, None), everyone + own);
}

/// Those with a calling fight on with their people's sword: Unarmed is what they practise, and an
/// assassin's blow on the unwary cuts deeper than a stalker's, a stalker's than a mage's.
#[test]
fn a_called_drow_practises_the_blow_it_strikes() {
    let of = |id: &str| {
        let map = scene("#####\n#@.d#\n#####\n");
        let w = map.legend('d', &format!("creature = \"{id}\"")).world();
        let drow = actor_at(&w, 3, 1);
        let unarmed = w.content().weapon_skills().of_role(Role::Unarmed);
        let skills = &w.state().actors[&drow].weapon_skills;
        let practised = skills.value(unarmed.expect("Unarmed"));
        (practised, w.sneak_multiplier(drow, None))
    };
    let (common, mage) = (of("drow"), of("drow+mage"));
    let (stalker, assassin) = (of("drow+stalker"), of("drow+assassin"));
    assert!(common.0 < stalker.0 && stalker.0 < assassin.0);
    assert!(mage.1 < stalker.1 && stalker.1 < assassin.1);
}
