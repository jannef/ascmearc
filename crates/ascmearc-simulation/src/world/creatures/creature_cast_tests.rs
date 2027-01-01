//! Creatures' spells (`creature_cast.rs`): a caster
//! casts the spells it knows through the player's spell code while it has the mana and they
//! go, else fights; low-level casters are rare and know only the weakest spells.

use crate::action::{AttackKind, Event, ReadTarget};
use crate::content::{SpellId, Trait};
use crate::skills::Trained;
use crate::test_support::{
    first_of, object, replays_and_saves, run, scene, status, times_said_part, wear,
};
use crate::time::{Duration, GameTime};
use crate::world::turn::plan::Plan;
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
fn a_buff_first_then_harm() {
    // With the gem its lightning uses up.
    let mut w = fresh(HALL, "lich", "kobold");
    let lich = first_of(&w, "lich");
    let hasted = status(&w, "hasted");
    run(&mut w, "wait");
    assert!(said(&w, "The lich casts haste."));
    assert!(w.state.actors[&lich].effects.has(hasted));
    run(&mut w, "wait");
    assert_eq!(times_said_part(&w, "The lich casts haste."), 1);
    assert!(said(&w, "at you!"), "{:?}", w.messages());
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

/// A healer that `tends` leaves its place for a friend hurt out of its reach; one that does not
/// stays and casts.
#[test]
fn a_healer_that_tends_goes_to_a_hurt_friend() {
    let map = "\
############
#..........#
#..@..f...k#
#..........#
############
";
    let mut w = world(map, "gutrune", "gunther");
    let (sister, brother) = (first_of(&w, "gutrune"), first_of(&w, "gunther"));
    let tends = |w: &World| w.tends_to(sister);
    assert_eq!(tends(&w), None, "he is whole");
    w.state.actors.get_mut(&brother).expect("there").hp = 1;
    let step = tends(&w).expect("she goes");
    let here = w.state.actors[&sister].pos;
    assert_eq!(here.step(step).x, here.x - 1, "toward him");
    // Beside him she has somebody to heal, and stays.
    w.state.actors.get_mut(&sister).expect("there").pos = Pos::new(7, 2);
    assert_eq!(tends(&w), None);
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
    let mut w = world(map, "goblin+wizard", "goblin");
    // The goblin stands in the way of a bolt's clear line; it moves first, so hold it.
    let goblin = first_of(&w, "goblin");
    w.state.actors.get_mut(&goblin).expect("there").energy = i64::MIN / 4;
    let wizard = first_of(&w, "goblin+wizard");
    w.state.actors.get_mut(&wizard).expect("there").pos = Pos::new(3, 1);
    let burning = w.content.spell_id("burning_hands").expect("a spell");
    let at = w.player_pos();
    let spark = w.content.spell_id("spark").expect("a spell");
    assert_eq!(choices(&mut w, wizard, at), [spark]);
    // Alone, it burns too.
    w.state.actors.remove(&goblin);
    let both = choices(&mut w, wizard, at);
    assert!(both.contains(&burning) && both.contains(&spark), "{both:?}");
}

/// The hall with an ogre mage (rime, a cone; frost, a burst; ray of frost, a ray) of mana enough
/// for anything; the mage.
fn mage() -> (World, ActorId) {
    let mut w = world(HALL, "ogre+mage", "kobold");
    let caster = first_of(&w, "ogre+mage");
    w.state.actors.get_mut(&caster).expect("there").mana = 1000;
    (w, caster)
}

/// The spells `caster` chooses among against the player on `at`: each it draws in a hundred, in id
/// order.
fn choices(w: &mut World, caster: ActorId, at: Pos) -> Vec<SpellId> {
    let player = w.state.player;
    let drawn: std::collections::BTreeSet<_> = (0..100)
        .filter_map(|_| w.creature_spell(caster, player, at))
        .map(|(spell, _)| spell)
        .collect();
    drawn.into_iter().collect()
}

/// `ids` as spells, in id order.
fn spells(w: &World, ids: &[&str]) -> Vec<SpellId> {
    let mut spells: Vec<_> = ids.iter().map(|id| spell(w, id)).collect();
    spells.sort();
    spells
}

#[test]
fn it_draws_among_all_that_suit() {
    let (mut w, caster) = mage();
    let at = w.player_pos();
    let all = spells(&w, &["rime", "frost", "ray_of_frost"]);
    assert_eq!(choices(&mut w, caster, at), all);
}

#[test]
fn after_an_area_spell_it_chooses_no_other_for_eighteen_seconds() {
    let (mut w, caster) = mage();
    let (at, rime) = (w.player_pos(), spell(&w, "rime"));
    let cast = |spell| Plan::Cast {
        spell,
        at: ReadTarget::Cell(at),
    };
    let ray = spell(&w, "ray_of_frost");
    w.paces_area_spells(caster, cast(ray));
    assert_eq!(choices(&mut w, caster, at).len(), 3, "a ray paces nothing");
    w.paces_area_spells(caster, cast(rime));
    assert_eq!(choices(&mut w, caster, at), [ray]);
    let then = w.state.time;
    w.state.time = then + Duration::seconds(17);
    assert_eq!(choices(&mut w, caster, at), [ray]);
    w.state.time = then + Duration::seconds(18);
    assert_eq!(choices(&mut w, caster, at).len(), 3);
}

#[test]
fn the_pace_of_its_area_spells_is_forgotten_with_the_fight() {
    let (mut w, caster) = mage();
    let (at, spell) = (w.player_pos(), spell(&w, "rime"));
    let to = ReadTarget::Cell(at);
    w.paces_area_spells(caster, Plan::Cast { spell, at: to });
    w.state
        .actors
        .get_mut(&caster)
        .expect("there")
        .forget_fight();
    assert_eq!(choices(&mut w, caster, at).len(), 3);
}

/// In play its own turns pace them: no two of its area spells within eighteen seconds.
#[test]
fn a_mages_turns_keep_its_area_spells_apart() {
    let (mut w, caster) = mage();
    w.player_mut().hp = 30_000;
    let mut until = Vec::new();
    for _ in 0..40 {
        run(&mut w, "wait");
        until.extend(w.state.actors[&caster].mind.no_area_until);
    }
    until.dedup();
    assert!(until.len() >= 3, "{until:?}");
    let apart = |two: &[GameTime]| two[1].since(two[0]) >= Duration::seconds(18);
    assert!(until.windows(2).all(apart), "{until:?}");
}

#[test]
fn a_badly_hurt_priest_heals_a_hale_one_blesses_then_harms() {
    let mut w = world(HALL, "duergar+priest", "kobold");
    let priest = first_of(&w, "duergar+priest");
    w.state.actors.get_mut(&priest).expect("there").mana = 1000;
    let at = w.player_pos();
    let hale = w.state.actors[&priest].hp;
    w.state.actors.get_mut(&priest).expect("there").hp = 1;
    let cure = spells(&w, &["cure_wounds"]);
    assert_eq!(choices(&mut w, priest, at), cure);
    w.state.actors.get_mut(&priest).expect("there").hp = hale;
    let blessing = spells(&w, &["blessing"]);
    assert_eq!(choices(&mut w, priest, at), blessing);
    let blessed = status(&w, "blessed");
    w.afflict(priest, blessed, 1, None, &mut Vec::new());
    let flay = spells(&w, &["flay"]);
    assert_eq!(choices(&mut w, priest, at), flay);
}

/// A spell for no moment of a fight (Light) it never draws.
#[test]
fn a_light_spell_suits_no_moment_of_a_fight() {
    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    let (at, light) = (w.player_pos(), spell(&w, "light"));
    let me = w.state.actors.get_mut(&shaman).expect("there");
    me.set_spell(light, Trained::at(10));
    me.mana = 1000;
    let spark = spells(&w, &["spark"]);
    assert_eq!(choices(&mut w, shaman, at), spark);
}

/// What it knows is its own, not its type's: a kobold that learned Spark casts it, and a shaman
/// that forgot it does not.
#[test]
fn a_creature_casts_what_it_knows() {
    let mut w = world(HALL, "kobold", "kobold");
    let kobold = first_of(&w, "kobold");
    let (at, spark) = (w.player_pos(), spell(&w, "spark"));
    let me = w.state.actors.get_mut(&kobold).expect("there");
    me.mana = 1000;
    assert_eq!(choices(&mut w, kobold, at), []);
    let me = w.state.actors.get_mut(&kobold).expect("there");
    me.set_spell(spark, Trained::at(10));
    assert_eq!(choices(&mut w, kobold, at), [spark]);

    let mut w = world(HALL, "kobold+shaman", "kobold");
    let shaman = first_of(&w, "kobold+shaman");
    let me = w.state.actors.get_mut(&shaman).expect("there");
    me.spells.remove(&spark);
    assert_eq!(choices(&mut w, shaman, at), []);
}

/// A lich's body is no beast's, though it is not `sapient`: it casts. As a sheep it cannot.
#[test]
fn a_lich_casts_in_its_own_body_and_not_as_a_sheep() {
    let mut w = world(HALL, "lich", "kobold");
    let lich = first_of(&w, "lich");
    let at = w.player_pos();
    assert!(!w.state.actors[&lich].is(Trait::Sapient));
    assert!(!choices(&mut w, lich, at).is_empty());
    let sheeped = status(&w, "sheeped");
    w.afflict(lich, sheeped, 5, None, &mut Vec::new());
    assert!(w.state.actors[&lich].rare().underneath.is_some());
    assert_eq!(choices(&mut w, lich, at), []);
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

/// A silenced nymph (Mesmerise a sign, Spark spoken) still mesmerises, and casts no
/// Spark; webbed, it casts neither (the spell components design §11).
#[test]
fn a_silenced_caster_casts_only_its_silent_spells() {
    let mut w = world(HALL, "nymph", "kobold");
    let nymph = first_of(&w, "nymph");
    let (player, at) = (w.state.player, w.player_pos());
    let (mesmerise, spark) = (spell(&w, "mesmerise"), spell(&w, "spark"));
    let both = spells(&w, &["mesmerise", "spark"]);
    assert_eq!(choices(&mut w, nymph, at), both);
    let mut events = Vec::new();
    w.afflict(nymph, status(&w, "silenced"), 50, None, &mut events);
    assert_eq!(choices(&mut w, nymph, at), [mesmerise]);
    // Already transfixed, the player is no hex's target: spoken, the spark stays unsaid.
    w.afflict(player, status(&w, "transfixed"), 2, None, &mut events);
    assert_eq!(w.creature_spell(nymph, player, at), None);
    let silenced = status(&w, "silenced");
    w.edit_actor(nymph).expect("nymph").effects.remove(silenced);
    assert_eq!(w.creature_spell(nymph, player, at), Some((spark, player)));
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

fn spell(w: &World, id: &str) -> SpellId {
    w.content.spell_id(id).expect("a spell")
}

#[test]
fn a_fight_with_casters_replays_and_saves() {
    replays_and_saves(fresh(HALL, "cultist+diabolist", "kobold"), "wait*6");
}

#[test]
fn a_magic_missile_flies_past_the_casters_friend_to_the_player() {
    // The kobold stands between the caster and the player: no clear line, but a seeking bolt
    // needs none.
    let map = "\
############
#..........#
#..@.f.k...#
#..........#
############
";
    let mut w = scene(map)
        .file(
            "data/creatures/odd.toml",
            "[[creature]]\nid = \"odd\"\nname = \"odd\"\nglyph = \"o\"\nfg = \"#808080\"\n\
         weight = 30000\nfaction = \"kobolds\"\ncombat = \"caster\"\nrange = 6\nmana = 100\n\
         spells = [\"magic_missile\"]\n",
        )
        .level("ambient = [200, 200, 200, 0]")
        .legend('k', "creature = \"odd\"")
        .legend('f', "creature = \"kobold\"")
        .start("hp = 400")
        .world();
    let caster = first_of(&w, "odd");
    let friend = first_of(&w, "kobold");
    w.state.actors.get_mut(&friend).expect("there").energy = i64::MIN / 4;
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
