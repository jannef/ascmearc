//! The fear rule (`fear.rs`): one rule for every source. The mindless, the immune, and
//! the warded pay no heed and draw nothing; the rest check Willpower against the source's
//! difficulty; a creature's blow or gaze that carries fear is resisted so by the player as by
//! anyone; the loader refuses fear that does not name its Willpower check.

use crate::content::{Affliction, OnHit, Trait};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{Noticed, beside, draws, refused, rig_check, scene, severity};
use crate::world::classes::class_active_tests::world;
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::health::fear::{Degrees, Fear, Fright};
use crate::world::*;

fn fear(w: &World, difficulty: i32) -> Fear {
    Fear {
        source: "test",
        status: w.content().status_id("frightened").expect("frightened"),
        difficulty,
        degrees: Degrees::Fixed(2),
        mindless: false,
    }
}

/// The sea hag's gaze's fear, as its data gives it: a sure rider (no draw for its chance), a
/// Willpower check against 15.
fn hag_fear(w: &World) -> OnHit {
    let content = w.content();
    let hag = content.creature(content.creature_id("sea_hag").expect("sea hag"));
    let gaze = hag.gaze.as_ref().expect("a gaze");
    let frightened = content.status_id("frightened").expect("frightened");
    let hit = *(gaze.riders.iter())
        .find(|r| matches!(r.what, Affliction::Status { status, .. } if status == frightened))
        .expect("fear rides the gaze");
    assert_eq!(hit.chance, 100);
    hit
}

fn will(w: &mut World, id: ActorId, score: u8) {
    w.edit_actor(id).expect("there").stats =
        Stats::new(PerStat::splat(score), PerStat::splat(score));
}

/// Rigs `target`'s next Willpower check against a fear of `source` to be `made` at its edge, or
/// failed by one.
fn rig_will(w: &mut World, source: &str, target: ActorId, difficulty: i32, made: bool) {
    let actor = &w.state.actors[&target];
    let modifier = actor.check_modifier(w.content(), Stat::Willpower);
    let label = format!("fear/{source}/{}", w.state.actors.key(target));
    rig_check(w, &label, modifier, difficulty, made);
}

#[test]
fn the_mindless_pay_no_heed_and_draw_nothing() {
    let mut w = world("berserker");
    let player = w.state.player;
    let bones = beside(&mut w, "skeleton", Dir::E, 50, Noticed::ByPlayer);
    assert!(w.has_trait(bones, Trait::Mindless));
    let before = draws(&w);
    let f = fear(&w, 40);
    assert_eq!(
        w.frighten(Some(player), bones, f, &mut Vec::new()),
        Fright::NoHeed
    );
    assert_eq!(draws(&w), before, "no draw");
    assert!(severity(&w, bones, "frightened").is_none());
}

#[test]
fn the_immune_by_talent_pay_no_heed_the_player_too() {
    let mut w = world("berserker");
    let player = w.state.player;
    let kobold = beside(&mut w, "kobold", Dir::E, 50, Noticed::ByPlayer);
    w.player_takes("oath_grim", None);
    will(&mut w, player, 3);
    let before = draws(&w);
    let f = fear(&w, 40);
    assert_eq!(
        w.frighten(Some(kobold), player, f, &mut Vec::new()),
        Fright::NoHeed
    );
    assert_eq!(draws(&w), before, "no draw");
    assert!(severity(&w, player, "frightened").is_none());
}

/// The Willpower check against the fear made at its edge, or failed by one.
#[test]
fn willpower_decides_at_the_edge() {
    for (made, taken) in [(true, Fright::Stands), (false, Fright::Quails)] {
        let mut w = world("berserker");
        let player = w.state.player;
        let at = w.player_pos().step(Dir::E);
        let kobold = foe_at(&mut w, "kobold", at, 14);
        let f = fear(&w, 15);
        rig_will(&mut w, "test", kobold, 15, made);
        assert_eq!(w.frighten(Some(player), kobold, f, &mut Vec::new()), taken);
        let frightened = (w.state.actors[&kobold].effects.get(f.status)).map(|e| e.by);
        let by_the_player = (!made).then_some(Some(player));
        assert_eq!(frightened, by_the_player, "made: {made}");
    }
}

#[test]
fn a_creatures_fear_on_the_player_is_resisted_by_willpower() {
    for made in [true, false] {
        let mut w = world("berserker");
        let player = w.state.player;
        let hag = beside(&mut w, "sea_hag", Dir::E, 50, Noticed::ByPlayer);
        let hit = hag_fear(&w);
        let Affliction::Status { check, .. } = hit.what else {
            panic!("a status");
        };
        let (stat, difficulty) = check.expect("a check");
        assert_eq!(stat, Stat::Willpower);
        rig_will(&mut w, "rider", player, difficulty, made);
        w.rider(hag, player, hit, &mut Vec::new());
        assert_eq!(severity(&w, player, "frightened").is_none(), made);
    }
}

#[test]
fn a_creatures_fear_passes_the_mindless_by() {
    let mut w = world("berserker");
    let hag = beside(&mut w, "sea_hag", Dir::E, 50, Noticed::ByPlayer);
    let at = w.player_pos().step(Dir::S);
    let bones = foe_at(&mut w, "skeleton", at, 3);
    let hit = hag_fear(&w);
    let before = draws(&w);
    w.rider(hag, bones, hit, &mut Vec::new());
    assert_eq!(draws(&w), before, "no draw");
    assert!(severity(&w, bones, "frightened").is_none());
}

/// A fear rider that names no check takes its status's `rider_check`: Frightened's Willpower.
#[test]
fn a_creatures_fear_with_no_check_of_its_own_takes_its_status_check() {
    let own = ", check = \"willpower\", difficulty = 13";
    let content = scene("")
        .edit("data/creatures/barghest.toml", own, "")
        .content();
    let barghest = content.creature(content.creature_id("barghest").expect("barghest"));
    let checks: Vec<_> = (barghest.attack.iter().chain(&barghest.more_attacks))
        .flat_map(|a| &a.on_hit)
        .filter_map(|h| match h.what {
            Affliction::Status { status, check, .. } if content.status(status).flees => check,
            _ => None,
        })
        .map(|(stat, _)| stat)
        .collect();
    assert_eq!(checks, vec![Stat::Willpower]);
}

#[test]
fn the_loader_refuses_fear_checked_by_another_stat() {
    let (will, presence) = ("check = \"willpower\"", "check = \"presence\"");
    refused(&[
        ("data/creatures/barghest.toml", will, presence, "is fear"),
        // An aura's.
        ("data/creatures/deathshade.toml", will, presence, "is fear"),
    ]);
}
