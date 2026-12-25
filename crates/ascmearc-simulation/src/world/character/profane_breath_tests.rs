//! The profane gifts' breaths: one breath per damage type (Frost breath,
//! Bile spit, Rot breath, Thunder breath beside the Wyvern's Fire breath), each its own ability of
//! its own type, all sharing Drained; and the new gifts' relations.

use crate::ability::{Ability, Source, Unavailable};
use crate::action::Action;
use crate::character::CharacterSpec;
use crate::content::SignActive;
use crate::geom::Pos;
use crate::test_support::{CONTENT as BUILTIN, last, times_said, times_said_part};
use crate::world::test_actors::{Noticed, spawn_at};
use crate::world::*;

/// A human warrior in the showcase (seed 7), every hit point there.
fn world() -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

/// Gives gift `id` as a draw would (the dev action, no time).
fn give(w: &mut World, id: &str) {
    w.apply(&Action::Profane(id.into()));
    assert!(w.state.player().rare().talents.has(id), "{id}: {}", last(w));
}

/// A kobold (hostile) with `hp` hit points at `at`; its id.
fn foe_at(w: &mut World, at: Pos, hp: i32) -> ActorId {
    spawn_at(w, "kobold", at, hp, Noticed::ByPlayer)
}

/// The player's row for `active` in the abilities menu: its name, where it comes from, and why
/// it cannot be used now.
fn row(w: &World, active: SignActive) -> Option<(String, Source, Option<Unavailable>)> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Sign(active))
        .map(|a| {
            let name = Ability::Sign(active).name(w.content()).into_owned();
            (name, a.source, a.unavailable)
        })
}

#[test]
fn each_breath_gift_breathes_its_own_type_along_its_line() {
    for (gift, active, line, verb) in [
        (
            "frost_breathed",
            SignActive::FrostBreath,
            "Rime and bitter cold pour from your throat!",
            "chills",
        ),
        (
            "bile_spitting",
            SignActive::BileSpit,
            "You hawk up a gobbet of bile and spit it!",
            "corrodes",
        ),
        (
            "rot_breathed",
            SignActive::RotBreath,
            "The barrow's breath rolls out of your throat!",
            "withers",
        ),
        (
            "thunder_throated",
            SignActive::ThunderBreath,
            "Thunder cracks out of your throat!",
            "shocks",
        ),
    ] {
        let mut w = world();
        assert_eq!(row(&w, active), None, "{gift}: nobody else has it");
        give(&mut w, gift);
        let breaths = &w.state.player().talent_mods(&w.content).sign.breaths;
        assert!(breaths.keys().eq([&active]), "{gift}: only its own breath");
        let bolt = &breaths[&active].bolt;
        let length = bolt.length;
        let me = w.player_pos();
        let near = foe_at(&mut w, Pos::new(me.x + 1, me.y), 500);
        let past = foe_at(&mut w, Pos::new(me.x + length + 1, me.y), 500);
        w.perceive(&mut Vec::new());
        let name = Ability::Sign(active).name(w.content()).into_owned();
        assert_eq!(row(&w, active), Some((name, Source::Profane, None)));
        let out = w.apply(&Action::Gift(active, Some(Pos::new(me.x + 1, me.y))));
        assert!(out.took_turn, "{gift}: {}", last(&w));
        assert!(times_said(&w, line) > 0, "{gift}");
        assert!(times_said_part(&w, verb) > 0, "{gift}: its own type");
        assert!(w.state.actors[&near].hp < 500, "{gift}: on the line, hurt");
        assert_eq!(w.state.actors[&past].hp, 500, "{gift}: past its length");
        let drained = crate::test_support::status(&w, "drained");
        let now = row(&w, active).and_then(|r| r.2);
        assert_eq!(now, Some(Unavailable::While(drained)), "{gift}");
    }
}

/// What a spell or a dragon's breath of its type leaves on those it harms, a gift's leaves too.
#[test]
fn a_breath_leaves_what_its_type_leaves() {
    for (gift, active, status) in [
        ("frost_breathed", SignActive::FrostBreath, "sluggish"),
        ("bile_spitting", SignActive::BileSpit, "corroded"),
    ] {
        let mut w = world();
        give(&mut w, gift);
        let me = w.player_pos();
        let at = Pos::new(me.x + 1, me.y);
        let foe = foe_at(&mut w, at, 500);
        w.perceive(&mut Vec::new());
        assert!(w.apply(&Action::Gift(active, Some(at))).took_turn);
        let status = crate::test_support::status(&w, status);
        assert!(w.state.actors[&foe].effects.has(status), "{gift}");
    }
}

#[test]
fn bile_spit_reaches_only_a_short_way() {
    let mut w = world();
    give(&mut w, "bile_spitting");
    assert_eq!(
        Ability::Sign(SignActive::BileSpit).reach(w.content()),
        Some(4)
    );
    let me = w.player_pos();
    let out = w.apply(&Action::Gift(
        SignActive::BileSpit,
        Some(Pos::new(me.x + 6, me.y)),
    ));
    assert!(!out.took_turn);
    assert_eq!(last(&w), "That is out of range.");
    w.apply(&Action::Gift(SignActive::BileSpit, Some(me)));
    assert_eq!(last(&w), "You cannot spit at yourself.");
}

#[test]
fn two_breaths_of_two_types_are_two_abilities_that_share_drained() {
    let mut w = world();
    w.player_takes("fire_breath", None);
    give(&mut w, "frost_breathed");
    w.perceive(&mut Vec::new());
    let fire = row(&w, SignActive::FireBreath).expect("the sign's");
    assert_eq!((fire.0.as_str(), fire.1), ("Fire breath", Source::Sign));
    let frost = row(&w, SignActive::FrostBreath).expect("the gift's");
    assert_eq!(
        (frost.0.as_str(), frost.1),
        ("Frost breath", Source::Profane)
    );
    let me = w.player_pos();
    let at = Pos::new(me.x + 1, me.y);
    assert!(
        w.apply(&Action::Gift(SignActive::FrostBreath, Some(at)))
            .took_turn
    );
    // Drained: no breath of either type until it passes.
    let out = w.apply(&Action::Gift(SignActive::FireBreath, Some(at)));
    assert!(!out.took_turn);
    assert_eq!(last(&w), "You are still drained.");
}

#[test]
fn the_new_gifts_keep_their_relations() {
    for (held, barred) in [
        ("ember_veined", "frost_breathed"),
        ("quick_knit", "rot_breathed"),
        ("dim_eyed", "many_eyed"),
        ("soft_footed", "lead_footed"),
    ] {
        for (first, second) in [(held, barred), (barred, held)] {
            let mut w = world();
            give(&mut w, first);
            let id = w.content.talents().id(second).expect(second);
            let def = w.content.profane().gift(id).expect("a gift").clone();
            assert!(!w.may_take_gift(&def), "{second} never with {first}");
        }
    }
}

#[test]
fn no_one_makes_way_for_the_many_eyed() {
    let mut w = crate::test_support::scene("#####\n#@g.#\n#####")
        .legend('g', "creature = \"gardener\"")
        .character("human,warrior")
        .world();
    let gardener = crate::test_support::actor_at(&w, 2, 1);
    assert_eq!(w.refusal(gardener), None);
    give(&mut w, "many_eyed");
    assert_eq!(
        w.refusal(gardener),
        Some(crate::world::people::talk::Refusal::Budge)
    );
}

#[test]
fn a_lead_footed_step_is_louder_and_a_soft_footed_one_quieter() {
    let [soft, plain, lead] = [Some("soft_footed"), None, Some("lead_footed")].map(|gift| {
        let mut w = world();
        if let Some(gift) = gift {
            give(&mut w, gift);
        }
        let (level, me) = (w.state.current(), w.state.player());
        let act = crate::noise::Act::Step(me.pos);
        let burden = crate::burden::Burden::Unburdened;
        let step = crate::noise::noise(w.content(), level, me, burden, act);
        step.map_or(0, |n| n.loudness)
    });
    assert!(soft < plain && plain < lead, "{soft} {plain} {lead}");
}
