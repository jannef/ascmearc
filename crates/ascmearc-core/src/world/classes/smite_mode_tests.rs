//! The modes of smiting (`world/classes/smite.rs`; the paladin design P2,
//! #911): Branding smite and Wrathful smite, their riders, their cost, and their refusals.

use super::class_active_tests::{at_normal_speed, beside, reach, world};
use crate::ability::Ability;
use crate::action::{Action, parse_actions};
use crate::content::{ClassActive, ResourceId};
use crate::replay::Replay;
use crate::rng::Rng;
use crate::talent::SmiteRider;
use crate::test_support::{Rolled, builtin, last, peek, rig_blow, rig_check, run};
use crate::world::*;

/// A blow that hit, as a rider asks for one.
const A_HIT: crate::combat::Blow = crate::combat::Blow {
    strike: crate::combat::Strike::Hit { critical: false },
    damage: 1,
    kind: None,
};

fn zeal(w: &World) -> ResourceId {
    w.content().resource_id("stamina").expect("stamina")
}

fn held(w: &World) -> Option<u16> {
    w.state.player().resources.get(zeal(w)).map(|p| p.value)
}

fn set(w: &mut World, value: u16) {
    let id = zeal(w);
    w.player_mut().resources.set(id, value);
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect("a status")
}

fn rider(w: &World, active: ClassActive) -> SmiteRider {
    let mods = w.state.player().talent_mods(w.content());
    mods.faith.smite_mode(active).expect("the mode")
}

fn said_since(w: &World, from: usize) -> Vec<String> {
    (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect()
}

#[test]
fn the_paladin_gains_branding_at_12_and_wrathful_at_32() {
    let mut w = world("paladin");
    let has = |w: &World, a| (w.state.player().talent_mods(w.content())).has_active(a);
    reach(&mut w, 11);
    assert!(!has(&w, ClassActive::BrandingSmite));
    reach(&mut w, 12);
    assert!(has(&w, ClassActive::BrandingSmite));
    assert!(!has(&w, ClassActive::WrathfulSmite));
    let rows: Vec<_> = (w.perception().abilities().into_iter())
        .map(|a| a.ability)
        .collect();
    assert!(
        rows.contains(&Ability::Class(ClassActive::BrandingSmite)),
        "a menu row"
    );
    reach(&mut w, 32);
    assert!(has(&w, ClassActive::WrathfulSmite));
    // Action text names each by its id.
    for (text, active) in [
        ("use:branding_smite:E", ClassActive::BrandingSmite),
        ("use:wrathful_smite:SW", ClassActive::WrathfulSmite),
    ] {
        let action = &parse_actions(text).expect("parses")[0];
        assert!(
            matches!(action, Action::Use(a, Some(_)) if *a == active),
            "{text}"
        );
        assert_eq!(action.to_string(), text);
    }
}

/// A level-12 paladin with three zeal beside a kobold of 500 hit points, a Branding smite at it
/// whose blow is rigged to come to `rolled`: the world after, the kobold, and what was said.
fn branding(rolled: Rolled) -> (World, ActorId, Vec<String>) {
    let mut w = world("paladin");
    reach(&mut w, 12);
    at_normal_speed(&mut w);
    let kobold = beside(&mut w, "kobold", 500);
    set(&mut w, 3);
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), rolled);
    let from = w.messages().len();
    run(&mut w, "use:branding_smite:E");
    let said = said_since(&w, from);
    assert_eq!(said.first().map(String::as_str), Some("You smite!"));
    (w, kobold, said)
}

#[test]
fn a_branding_smite_that_lands_brands_the_foe() {
    let (w, kobold, _) = branding(Rolled::Hit);
    assert!(w.state.actors[&kobold].effects.has(status(&w, "branded")));
}

#[test]
fn a_brand_taking_hold_is_told() {
    let (_, _, said) = branding(Rolled::Hit);
    assert!(
        said.iter().any(|l| l == "Holy light clings to the kobold."),
        "{said:?}"
    );
}

#[test]
fn a_branded_foe_sheds_its_brands_light_where_it_stands() {
    let (w, kobold, _) = branding(Rolled::Hit);
    let light = (w.content().status(status(&w, "branded")).light).expect("the brand's light");
    let at = w.state.actors[&kobold].pos;
    let lights: Vec<_> = (w.perception().light_sources().iter())
        .filter(|s| s.pos() == Some(at))
        .filter_map(|s| s.preset())
        .collect();
    assert!(lights.contains(&light), "{lights:?}");
}

#[test]
fn a_branding_smite_that_misses_brands_nothing() {
    let (w, kobold, said) = branding(Rolled::Miss);
    assert!(!w.state.actors[&kobold].effects.has(status(&w, "branded")));
    assert!(
        !said.iter().any(|l| l.starts_with("Holy light")),
        "{said:?}"
    );
}

/// A level-12 paladin beside a kobold at peace with them, just branded by a smite's rider: the
/// world, the kobold, and the second of the clock it was branded at.
fn branded() -> (World, ActorId, u64) {
    let mut w = world("paladin");
    reach(&mut w, 12);
    at_normal_speed(&mut w);
    let kobold = beside(&mut w, "kobold", 500);
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    (w.state.actors.get_mut(&kobold).expect("kobold")).faction_override = Some(peaceful);
    let brand = rider(&w, ClassActive::BrandingSmite);
    w.smite_rider(kobold, brand, A_HIT, &mut Vec::new());
    assert!(w.state.actors[&kobold].effects.has(status(&w, "branded")));
    let at = w.state.time.seconds();
    (w, kobold, at)
}

/// How long the brand lasts: its status's one degree, eased away after `eases` seconds.
fn brand_seconds(w: &World) -> u64 {
    let def = w.content().status(status(w, "branded"));
    assert_eq!(def.max, 1, "one degree");
    u64::from(def.eases.expect("it eases"))
}

#[test]
fn the_brand_still_shines_short_of_its_time() {
    let (mut w, kobold, at) = branded();
    let last = brand_seconds(&w);
    loop {
        let mut next = w.clone();
        run(&mut next, "wait");
        if next.state.time.seconds() - at >= last {
            break;
        }
        w = next;
    }
    assert!(w.state.actors[&kobold].effects.has(status(&w, "branded")));
}

#[test]
fn the_brand_fades_once_its_time_is_out() {
    let (mut w, kobold, at) = branded();
    let last = brand_seconds(&w);
    while w.state.time.seconds() - at < last {
        run(&mut w, "wait");
    }
    assert!(!w.state.actors[&kobold].effects.has(status(&w, "branded")));
}

/// A level-32 paladin beside a kobold of 500 hit points in their sight, a Wrathful smite's
/// rider laid on it after a hit, the kobold's Willpower check against the rider
/// (`fear/smite/<kobold>`) rigged to be `held` at its edge or failed by one: the world after,
/// the kobold, and the stream the check drew from.
fn wrathful(held: bool) -> (World, ActorId, Rng) {
    let mut w = world("paladin");
    reach(&mut w, 32);
    let kobold = beside(&mut w, "kobold", 500);
    let fear = rider(&w, ClassActive::WrathfulSmite);
    // The kobold in sight, so the player is told how it took it.
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let SmiteRider::Fear { difficulty, .. } = fear else {
        panic!("a fear rider");
    };
    // The smite's `aim` stat's modifier makes it harder (`smite.rs::smite_rider`).
    let content = w.content().clone();
    let me = w.state.player();
    let aim = (me.talent_mods(&content).faith.smite)
        .and_then(|s| s.aim)
        .map_or(0, |stat| me.effective_stats(&content).modifier(stat));
    let will = w.state.actors[&kobold].check_modifier(&content, crate::stats::Stat::Willpower);
    let label = format!("fear/smite/{}", w.state.actors.key(kobold));
    rig_check(&mut w, &label, will, difficulty + aim, held);
    let stream = peek(&w, &label);
    w.smite_rider(kobold, fear, A_HIT, &mut Vec::new());
    (w, kobold, stream)
}

#[test]
fn a_wrathful_smite_frightens_a_foe_whose_will_fails() {
    let (w, kobold, _) = wrathful(false);
    assert!(
        w.state.actors[&kobold]
            .effects
            .has(status(&w, "frightened"))
    );
}

#[test]
fn a_foe_frightened_by_a_wrathful_smite_flees_the_paladin() {
    let (w, kobold, _) = wrathful(false);
    let fear = (w.state.actors[&kobold]
        .effects
        .get(status(&w, "frightened")))
    .expect("afraid");
    assert_eq!(fear.by, Some(w.state.player));
}

#[test]
fn a_wrathful_smites_fright_lasts_its_roll_after_the_check() {
    let (w, kobold, mut stream) = wrathful(false);
    let frightened = status(&w, "frightened");
    let SmiteRider::Fear { turns, .. } = rider(&w, ClassActive::WrathfulSmite) else {
        panic!("a fear rider");
    };
    crate::combat::roll_natural(&mut stream);
    let max = i32::from(w.content().status(frightened).max).max(1);
    let degrees = u16::try_from(turns.roll(&mut stream).clamp(1, max)).expect("degrees");
    let fear = (w.state.actors[&kobold].effects.get(frightened)).expect("afraid");
    assert_eq!(fear.severity, degrees);
}

#[test]
fn a_foe_that_quails_is_told() {
    let (w, _, _) = wrathful(false);
    let said = last(&w);
    assert!(said.starts_with("The kobold quails!"), "{said}");
}

#[test]
fn a_foe_whose_will_holds_is_not_frightened() {
    let (w, kobold, _) = wrathful(true);
    assert!(
        !w.state.actors[&kobold]
            .effects
            .has(status(&w, "frightened"))
    );
}

#[test]
fn a_foe_whose_will_holds_is_told() {
    let (w, _, _) = wrathful(true);
    let said = last(&w);
    assert!(said.starts_with("The kobold's will holds."), "{said}");
}

#[test]
fn a_wrathful_smite_passes_the_mindless_by_in_silence() {
    // The fear rule (`world/health/fear.rs`): a skeleton has no mind to fear with.
    let mut w = world("paladin");
    reach(&mut w, 32);
    let bones = beside(&mut w, "skeleton", 500);
    let fear = rider(&w, ClassActive::WrathfulSmite);
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let (before, from) = (crate::test_support::draws(&w), w.messages().len());
    w.smite_rider(bones, fear, A_HIT, &mut Vec::new());
    assert_eq!(crate::test_support::draws(&w), before, "no draw");
    assert_eq!(said_since(&w, from), Vec::<String>::new(), "nothing said");
    let frightened = status(&w, "frightened");
    assert!(!w.state.actors[&bones].effects.has(frightened));
}

#[test]
fn the_modes_spend_their_zeal_only_when_used() {
    let mut w = world("paladin");
    reach(&mut w, 32);
    at_normal_speed(&mut w);
    // Nobody there: refused, free.
    set(&mut w, 4);
    let turn = w.state.turn;
    run(&mut w, "use:wrathful_smite:E");
    assert_eq!(last(&w), "There is nobody there to strike.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(4)));
    beside(&mut w, "kobold", 500);
    // Short of zeal: refused, free.
    set(&mut w, 3);
    run(&mut w, "use:wrathful_smite:E");
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(3)));
    // Exactly 0: not held, refused free.
    w.player_mut().alignment = Some(crate::alignment::Score::new(0));
    set(&mut w, 4);
    run(&mut w, "use:wrathful_smite:E");
    assert_eq!(last(&w), "You have no such ability.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(4)));
    // Good again: four spent (a blow given or taken and a minute's trickle may each build one
    // back, never all four).
    w.player_mut().alignment = Some(crate::alignment::Score::new(550));
    set(&mut w, 4);
    run(&mut w, "use:wrathful_smite:E");
    assert!(held(&w) <= Some(3), "{:?}", held(&w));
}

#[test]
fn a_replay_of_the_modes_verifies() {
    let content = builtin();
    let spec: crate::character::CharacterSpec = "human,male,paladin".parse().expect("spec");
    let mut w = World::start_run(content.clone(), "arena", Some(7), Some(&spec), None, true)
        .expect("world");
    let mut replay = Replay::new(&w);
    let actions =
        "profess:mynster xp:3000000 levelup:auto use:branding_smite:E use:wrathful_smite:E wait*3";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.state.player().talents.has("wrathful_smite"));
    Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
}
