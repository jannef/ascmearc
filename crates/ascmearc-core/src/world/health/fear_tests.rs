//! The fear rule (`fear.rs`): one rule for every source. The mindless, the immune, and
//! the warded pay no heed and draw nothing; the rest check Willpower against the source's
//! difficulty; a creature's blow or gaze that carries fear is resisted so by the player as by
//! anyone; the loader refuses fear that does not name its Willpower check.

use crate::content::{Affliction, ContentFiles, OnHit, Trait};
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, Noticed, beside, draws, severity};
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
    assert!(!severity(&w, bones, "frightened").is_some());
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
    assert!(!severity(&w, player, "frightened").is_some());
}

#[test]
fn willpower_decides_with_no_sure_ends() {
    let mut w = world("berserker");
    let player = w.state.player;
    let at = w.player_pos().step(Dir::E);
    let steady = foe_at(&mut w, "kobold", at, 40);
    let faint = foe_at(&mut w, "kobold", at.step(Dir::S), 3);
    for _ in 0..30 {
        // Willpower 40 (+13) always reaches 13 (2d12 is 2 at least); Willpower 3 never reaches
        // 30 (24 at most, less 4).
        let f = fear(&w, 13);
        assert_eq!(
            w.frighten(Some(player), steady, f, &mut Vec::new()),
            Fright::Stands
        );
        let f = fear(&w, 30);
        assert_eq!(
            w.frighten(Some(player), faint, f, &mut Vec::new()),
            Fright::Quails
        );
    }
    assert!(!severity(&w, steady, "frightened").is_some());
    let frightened = w.content().status_id("frightened").expect("frightened");
    let effect = w.state.actors[&faint].effects.get(frightened).copied();
    assert_eq!(
        effect.and_then(|e| e.by),
        Some(player),
        "caused by the player"
    );
}

#[test]
fn a_creatures_fear_on_the_player_is_resisted_by_willpower() {
    let mut w = world("berserker");
    let player = w.state.player;
    let hag = beside(&mut w, "sea_hag", Dir::E, 50, Noticed::ByPlayer);
    let hit = hag_fear(&w);
    let Affliction::Status { check, .. } = hit.what else {
        panic!("a status");
    };
    assert_eq!(check, Some((crate::stats::Stat::Willpower, 15)));
    // An iron will (+13, and 2 at least on the dice) always holds against 15.
    will(&mut w, player, 40);
    for _ in 0..30 {
        w.rider(hag, player, hit, &mut Vec::new());
        assert!(
            !severity(&w, player, "frightened").is_some(),
            "an iron will holds"
        );
    }
    // A feeble one (-4, 24 at most) never reaches 30: the same rider, harder.
    will(&mut w, player, 3);
    let hard = OnHit {
        what: match hit.what {
            Affliction::Status {
                status, severity, ..
            } => Affliction::Status {
                status,
                severity,
                check: Some((crate::stats::Stat::Willpower, 30)),
            },
            other => other,
        },
        ..hit
    };
    w.rider(hag, player, hard, &mut Vec::new());
    assert!(
        severity(&w, player, "frightened").is_some(),
        "a feeble will breaks"
    );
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
    assert!(!severity(&w, bones, "frightened").is_some());
}

#[test]
fn a_fright_replays_alike() {
    let mut w = world("berserker");
    let player = w.state.player;
    let hag = beside(&mut w, "sea_hag", Dir::E, 50, Noticed::ByPlayer);
    will(&mut w, player, 14);
    let hit = hag_fear(&w);
    let mut again = w.clone();
    w.rider(hag, player, hit, &mut Vec::new());
    again.rider(hag, player, hit, &mut Vec::new());
    assert_eq!(w.state_hash(), again.state_hash());
}

/// The built-in content with creature file `name`'s text passed through `edit`.
fn load_with(name: &str, edit: impl Fn(&str) -> String) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    let path = format!("creatures/{name}.toml");
    let text = (files.table("creatures"))
        .find(|(p, _)| p.ends_with(&path))
        .map(|(_, t)| t.to_string())
        .expect("the file");
    let edited = edit(&text);
    assert_ne!(edited, text, "the edit took");
    let (full, _) = (files.table("creatures"))
        .find(|(p, _)| p.ends_with(&path))
        .expect("the file");
    let full = full.to_string();
    files.insert(&full, &edited);
    Content::load(&files).map_err(|e| e.to_string())
}

#[test]
fn the_loader_refuses_fear_checked_by_another_stat() {
    assert!(BUILTIN.creature_id("barghest").is_some());
    // A fear rider that names no check takes Frightened's `rider_check`: Willpower,
    // 11 + level / 6, the barghest's own 13 at its level 13.
    let content = load_with("barghest", |t| {
        t.replace(", check = \"willpower\", difficulty = 13", "")
    })
    .expect("fear takes its status's check");
    let barghest = content.creature(content.creature_id("barghest").expect("barghest"));
    let checks: Vec<_> = (barghest.attack.iter().chain(&barghest.more_attacks))
        .flat_map(|a| &a.on_hit)
        .filter_map(|h| match h.what {
            Affliction::Status { status, check, .. } if content.status(status).flees => check,
            _ => None,
        })
        .collect();
    assert_eq!(checks, vec![(crate::stats::Stat::Willpower, 13)]);
    let err = load_with("barghest", |t| {
        t.replace(
            "check = \"willpower\", difficulty = 13",
            "check = \"presence\", difficulty = 13",
        )
    })
    .expect_err("fear checked by another stat");
    assert!(err.contains("is fear"), "{err}");
    let err = load_with("deathshade", |t| {
        t.replacen("check = \"willpower\"", "check = \"presence\"", 1)
    })
    .expect_err("an aura of fear checked by another stat");
    assert!(err.contains("is fear"), "{err}");
}
