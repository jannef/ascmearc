//! Creatures' spells (`creature_cast.rs`): a caster
//! casts the spells of its list through the player's spell code while it has the mana and they
//! go, else fights; low-level casters are rare and know only the weakest spells.

use crate::action::{AttackKind, Event};
use crate::test_support::{
    first_of, object, replays_and_saves, run, scene, status, times_said_part, wear,
};
use crate::world::*;

/// The built-in content with `map`: the player at `@`, a caster of type `caster` at `k`, a
/// creature of type `friend` at `f` (of the caster's faction), each hostile by its type.
fn world(map: &str, caster: &str, friend: &str) -> World {
    let mut w = fresh(map, caster, friend);
    let content = w.content.clone();
    // Gear rolled with it (an amulet of mana, say) would change its pool.
    for a in w
        .state
        .actors
        .values_mut()
        .filter(|a| a.id != w.state.player)
    {
        a.edit(&content).inventory.set_stacks(Vec::new(), &content);
        a.edit(&content)
            .inventory
            .set_equipment(Default::default(), &content);
    }
    w
}

/// [`world`] as it starts, gear and all.
fn fresh(map: &str, caster: &str, friend: &str) -> World {
    scene(map)
        .level("ambient = [200, 200, 200, 0]")
        .legend('k', &format!("creature = \"{caster}\""))
        .legend('f', &format!("creature = \"{friend}\""))
        .start("hp = 400")
        .world()
}

/// A hall, the player four cells from the caster.
const HALL: &str = "\
############
#..........#
#..@...k...#
#..........#
############
";

fn said(w: &World, text: &str) -> bool {
    times_said_part(w, text) > 0
}

/// The attacks in `outs` by `by`: their kind.
fn attacks_by(outs: &[Outcome], by: ActorId) -> Vec<AttackKind> {
    (outs.iter().flat_map(|o| &o.events))
        .filter_map(|e| match *e {
            Event::Attacked { attacker, kind, .. } if attacker == by => Some(kind),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shaman_casts_spark_through_the_spell_code_and_pays_mana() {
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    let mana = w.state.actors[&shaman].mana;
    let hp = w.state.player().hp;
    let outs = run(&mut w, "wait");
    assert_eq!(attacks_by(&outs, shaman), [AttackKind::Spell]);
    assert!(said(&w, "The kobold shaman casts spark at you!"));
    // Its blow is said as a spell's, and hurts: spark never misses.
    assert!(said(&w, "The spark"), "{:?}", w.messages());
    assert!(w.state.player().hp < hp);
    let spark = w.content.spell_id("spark").expect("spark");
    let cost = w.state.actors[&shaman].spell_cost(&w.content, w.content.spell(spark));
    assert_eq!(w.state.actors[&shaman].mana, mana - cost);
    // It stood where it was: in reach, it casts rather than steps.
    assert_eq!(w.state.actors[&shaman].pos, Pos::new(7, 2));
}

/// The casts of the perceived spell effects in `outs`.
fn casts(outs: &[Outcome]) -> Vec<Option<crate::action::SpellCast>> {
    (outs.iter().flat_map(|o| &o.events))
        .filter_map(|e| match e {
            Event::Spell { cast, .. } => Some(*cast),
            _ => None,
        })
        .collect()
}

#[test]
fn a_seen_casters_spark_is_told_as_its_cast_in_its_school() {
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    let outs = run(&mut w, "wait");
    let spark = w.content.spell(w.content.spell_id("spark").expect("spark"));
    let by = crate::action::SpellCast {
        by: shaman,
        school: spark.school,
    };
    assert_eq!(casts(&outs), [Some(by)]);
}

#[test]
fn an_unseen_casters_spark_is_seen_but_not_who_cast_it() {
    // An invisible shaman's spark is light itself and seen, but not the shaman casting it.
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    w.afflict(shaman, status(&w, "invisible"), 1, None, &mut Vec::new());
    let mana = w.state.actors[&shaman].mana;
    let outs = run(&mut w, "wait");
    assert!(!w.perception.shows(shaman), "unseen");
    assert!(w.state.actors[&shaman].mana < mana, "it cast");
    assert_eq!(casts(&outs), [None]);
    // Nor is it named when it casts from where it went since the player looked.
    let content = w.content.clone();
    let spark = content.spell(content.spell_id("spark").expect("spark"));
    let corner = Pos::new(1, 1);
    w.move_actor(shaman, corner);
    assert!(w.perception.sees_actors_at(corner));
    let lines = w.messages().len();
    w.say_cast(shaman, spark, None);
    assert_eq!(w.messages().len(), lines);
}

#[test]
fn out_of_mana_a_caster_closes_in_and_fights_never_idle() {
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    w.state.actors.get_mut(&shaman).expect("there").mana = 0;
    let outs = run(&mut w, "wait*8");
    let pos = w.state.actors[&shaman].pos;
    assert_eq!(pos.chebyshev(w.player_pos()), 1, "it closed in: {pos:?}");
    let kinds = attacks_by(&outs, shaman);
    assert!(kinds.contains(&AttackKind::Melee), "{kinds:?}");
    assert!(kinds.iter().all(|&k| k == AttackKind::Melee), "{kinds:?}");
}

#[test]
fn a_hex_falls_once_then_the_harm_follows() {
    let mut w = world(HALL, "barrow_wight", "kobold");
    let wight = first_of(&w, "barrow_wight");
    let weakened = status(&w, "weakened");
    run(&mut w, "wait");
    assert!(said(&w, "The barrow wight casts hex of weakness at you!"));
    assert!(w.state.player().effects.has(weakened));
    // Hexed already, it closes in for its grave breath (a cone of 3) instead.
    let outs = run(&mut w, "wait*3");
    assert!(said(&w, "casts grave breath at you!"), "{:?}", w.messages());
    assert!(attacks_by(&outs, wight).contains(&AttackKind::Spell));
}

#[test]
fn a_buff_first_then_the_heaviest_spell_that_goes() {
    // With the gem its lightning uses up.
    let mut w = fresh(HALL, "lich", "kobold");
    let lich = first_of(&w, "lich");
    let hasted = status(&w, "hasted");
    run(&mut w, "wait");
    assert!(said(&w, "The lich casts haste."));
    assert!(w.state.actors[&lich].effects.has(hasted));
    run(&mut w, "wait");
    assert!(said(&w, "The lich casts chain lightning at you!"));
}

#[test]
fn a_healer_mends_a_hurt_friend_beside_it() {
    let map = "\
############
#..........#
#..@...fk..#
#..........#
############
";
    let mut w = world(map, "kobold+shaman", "kobold");
    let kobold = first_of(&w, "kobold");
    let max = w.state.actors[&kobold].max_hp();
    let k = w.state.actors.get_mut(&kobold).expect("there");
    k.hp = 1;
    // It stays beside the shaman.
    k.energy = i64::MIN / 4;
    run(&mut w, "wait");
    assert!(said(&w, "The kobold shaman casts mend on the kobold."));
    let hp = w.state.actors[&kobold].hp;
    assert!(hp > 1 && hp <= max, "{hp}");
}

#[test]
fn an_area_spell_spares_the_casters_friends() {
    // The goblin wizard's burning hands would catch the goblin beside the player: it sparks.
    let map = "\
##########
#........#
#.@fk....#
#........#
##########
";
    let mut w = world(map, "goblin_wizard", "goblin");
    // The goblin stands in the way of a bolt's clear line; it moves first, so hold it.
    let goblin = first_of(&w, "goblin");
    w.state.actors.get_mut(&goblin).expect("there").energy = i64::MIN / 4;
    let wizard = first_of(&w, "goblin_wizard");
    w.state.actors.get_mut(&wizard).expect("there").pos = Pos::new(3, 1);
    let burning = w.content.spell_id("burning_hands").expect("a spell");
    let at = w.player_pos();
    let cast = w.creature_spell(wizard, w.state.player, at);
    assert!(cast.is_some_and(|(s, _)| s != burning), "{cast:?}");
    // Alone, it burns.
    w.state.actors.remove(&goblin);
    let cast = w.creature_spell(wizard, w.state.player, at);
    assert_eq!(cast.map(|(s, _)| s), Some(burning));
}

/// The hall with an ogre mage (rime, a cone; frost, a burst; ray of frost, a ray) of mana enough
/// for anything; the mage.
fn mage() -> (World, ActorId) {
    let mut w = world(HALL, "ogre+mage", "kobold");
    let caster = first_of(&w, "ogre+mage");
    w.state.actors.get_mut(&caster).expect("there").mana = 1000;
    (w, caster)
}

/// The spell the mage would cast at the player now.
fn its_choice(w: &mut World, caster: ActorId) -> Option<crate::content::SpellId> {
    let at = w.player_pos();
    w.creature_spell(caster, w.state.player, at).map(|(s, _)| s)
}

#[test]
fn its_area_spell_cooldown_off_the_mage_chooses_rime() {
    let (mut w, caster) = mage();
    assert_eq!(its_choice(&mut w, caster), Some(spell(&w, "rime")));
}

#[test]
fn an_area_spell_cast_takes_its_cooldown() {
    let (mut w, caster) = mage();
    run(&mut w, "wait");
    assert!(said(&w, "casts rime at you!"), "{:?}", w.messages());
    assert!(
        w.state.actors[&caster]
            .effects
            .has(status(&w, "area_spell"))
    );
}

#[test]
fn cooling_it_casts_the_first_on_its_list_that_harms_no_area() {
    let (mut w, caster) = mage();
    let cooling = status(&w, "area_spell");
    w.afflict(caster, cooling, 1, None, &mut Vec::new());
    assert_eq!(its_choice(&mut w, caster), Some(spell(&w, "ray_of_frost")));
}

#[test]
fn every_caster_has_an_area_cooldown_and_only_a_caster() {
    let content = crate::test_support::builtin();
    for def in content.creature_defs() {
        assert_eq!(
            def.area_cooldown.is_some(),
            !def.spells.is_empty(),
            "{}",
            def.id
        );
    }
    let err = scene("")
        .file(
            "data/creatures/odd.toml",
            "[[creature]]\nid = \"odd\"\nname = \"odd\"\nglyph = \"o\"\nfg = \"#808080\"\n\
         weight = 30000\narea_cooldown = 30\n",
        )
        .refusal();
    assert!(err.contains("`area_cooldown` needs `spells`"), "{err}");
}

#[test]
fn silenced_it_casts_nothing() {
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    let silenced = status(&w, "silenced");
    let mut events = Vec::new();
    w.afflict(shaman, silenced, 50, None, &mut events);
    let at = w.player_pos();
    assert_eq!(w.creature_spell(shaman, w.state.player, at), None);
    assert_eq!(w.spell_reach_at(shaman, w.state.player), None);
    let outs = run(&mut w, "wait");
    assert!(!attacks_by(&outs, shaman).contains(&AttackKind::Spell));
}

/// A silenced nymph (Mesmerise a sign, Magic missile spoken) still mesmerises, and casts no
/// Magic missile; webbed, it casts neither (the spell components design §11).
#[test]
fn a_silenced_caster_casts_only_its_silent_spells() {
    let mut w = world(HALL, "nymph", "kobold");
    let nymph = first_of(&w, "nymph");
    let (player, at) = (w.state.player, w.player_pos());
    let (mesmerise, missile) = (spell(&w, "mesmerise"), spell(&w, "magic_missile"));
    assert_eq!(
        w.creature_spell(nymph, player, at),
        Some((mesmerise, player))
    );
    let mut events = Vec::new();
    w.afflict(nymph, status(&w, "silenced"), 50, None, &mut events);
    assert_eq!(
        w.creature_spell(nymph, player, at),
        Some((mesmerise, player))
    );
    // Already transfixed, the player is no hex's target: spoken, the missile stays unsaid.
    w.afflict(player, status(&w, "transfixed"), 2, None, &mut events);
    assert_eq!(w.creature_spell(nymph, player, at), None);
    let silenced = status(&w, "silenced");
    w.edit_actor(nymph).expect("nymph").effects.remove(silenced);
    assert_eq!(w.creature_spell(nymph, player, at), Some((missile, player)));
    // Webbed, its arms are bound: neither goes, and it closes on no spell's reach.
    w.afflict(nymph, status(&w, "webbed"), 6, None, &mut events);
    let transfixed = status(&w, "transfixed");
    w.edit_player().effects.remove(transfixed);
    assert_eq!(w.creature_spell(nymph, player, at), None);
    assert_eq!(w.spell_reach_at(nymph, player), None);
}

/// A shaman with a sword and a shield in hand has no hand to sign Spark with: it casts nothing
/// (the spell components design §11).
#[test]
fn hands_full_a_caster_casts_no_gestured_spell() {
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    let (player, at) = (w.state.player, w.player_pos());
    for id in ["long_sword", "small_shield"] {
        let held = crate::object::Stack::one(object(&w, id));
        wear(&mut w, shaman, held);
    }
    assert_eq!(w.creature_spell(shaman, player, at), None);
}

/// A caster's people may arm it so that no hand is free to sign with (an ogre's maul): it would
/// carry its spells and never cast one.
#[test]
fn no_casters_weapon_keeps_it_from_casting() {
    let content = crate::test_support::builtin();
    let signed = |&spell: &crate::content::SpellId| {
        (content.spell(spell).components).contains(&crate::content::Component::Somatic)
    };
    for def in (content.every_creature()).filter(|def| def.spells.iter().any(signed)) {
        if let Some(weapon) = def.gear.racial_weapon.map(|w| content.object(w)) {
            assert!(
                weapon.spell_hand || !weapon.two_handed,
                "{}: {}",
                def.id,
                weapon.id
            );
        }
    }
}

fn spell(w: &World, id: &str) -> crate::content::SpellId {
    w.content.spell_id(id).expect("a spell")
}

#[test]
fn a_fight_with_casters_replays_and_saves() {
    replays_and_saves(fresh(HALL, "cultist+diabolist", "kobold"), "wait*6");
}

#[test]
fn a_magic_missile_flies_past_the_casters_friend_to_the_player() {
    // The kobold stands between the nymph and the player: no clear line, but a seeking bolt
    // needs none.
    let map = "\
############
#..........#
#..@.f.k...#
#..........#
############
";
    let mut w = world(map, "nymph", "kobold");
    let caster = first_of(&w, "nymph");
    let friend = first_of(&w, "kobold");
    w.state.actors.get_mut(&friend).expect("there").energy = i64::MIN / 4;
    w.state.actors.get_mut(&caster).expect("there").mana = 1000;
    // The player transfixed already: the magic missile is what is left.
    let (player, transfixed) = (w.state.player, status(&w, "transfixed"));
    w.afflict(player, transfixed, 2, None, &mut Vec::new());
    let missile = w.content.spell_id("magic_missile").expect("a spell");
    let at = w.player_pos();
    let cast = w.creature_spell(caster, w.state.player, at);
    assert_eq!(cast.map(|(s, _)| s), Some(missile));
    let (hp, kobold) = (w.state.player().hp, w.state.actors[&friend].hp);
    let outs = run(&mut w, "wait");
    assert!(
        said(&w, "casts magic missile at you!"),
        "{:?}",
        w.messages()
    );
    let struck: Vec<ActorId> = (outs.iter().flat_map(|o| &o.events))
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker, target, ..
            } if attacker == caster => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(struck, [w.state.player]);
    assert!(w.state.player().hp < hp);
    assert_eq!(w.state.actors[&friend].hp, kobold, "the friend untouched");
}
