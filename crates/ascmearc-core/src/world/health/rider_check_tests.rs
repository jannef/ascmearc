//! Rider checks (`status.rs` `World::rider`): a creature's rider's chance is whether the
//! blow carries it; then the target resists it with a check, its own or its status's
//! `rider_check` at the creature's level (filled in at load). A hold's is slipping the grab.

use crate::content::{Affliction, ContentFiles, OnHit};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, Noticed, beside, severity};
use crate::world::classes::class_active_tests::world;
use crate::world::*;

/// Every score of `id`'s at `score`.
fn scores(w: &mut World, id: ActorId, score: u8) {
    w.edit_actor(id).expect("there").stats =
        Stats::new(PerStat::splat(score), PerStat::splat(score));
}

/// Rider `n` of creature `creature`'s first attack.
fn rider_of(creature: &str, n: usize) -> OnHit {
    let c = BUILTIN.creature(BUILTIN.creature_id(creature).expect("the creature"));
    c.attack.as_ref().expect("an attack").on_hit[n]
}

/// The first rider of creature `creature`'s first attack.
fn first_rider(creature: &str) -> OnHit {
    rider_of(creature, 0)
}

/// `hit` with its check set to `check`.
fn checked(hit: OnHit, to: (Stat, i32)) -> OnHit {
    let what = match hit.what {
        Affliction::Status {
            status, severity, ..
        } => Affliction::Status {
            status,
            severity,
            check: Some(to),
        },
        Affliction::Hold {
            status,
            difficulty,
            damage,
            ..
        } => Affliction::Hold {
            status,
            difficulty,
            damage,
            check: Some(to),
        },
        other => other,
    };
    OnHit { what, ..hit }
}

#[test]
fn every_creatures_status_rider_has_a_check() {
    // The campaign's uniques (Attorcoppe's poison and web, Grundwyrgen's grab) and the generated
    // animated types are creatures like any other: the loop must reach them.
    for id in ["attorcoppe", "grundwyrgen", "waelcyrge", "animated_rug"] {
        assert!(BUILTIN.creature_id(id).is_some(), "{id} is loaded");
    }
    let mut riders = 0;
    for c in BUILTIN.creature_defs() {
        let all = (c.attack.iter().chain(&c.more_attacks))
            .flat_map(|a| &a.on_hit)
            .chain(c.gaze.iter().flat_map(|g| &g.riders))
            .chain(c.breath.iter().flat_map(|b| &b.riders))
            .chain(c.throw.iter().flat_map(|t| &t.attack.on_hit));
        for hit in all {
            if let Affliction::Status { check, .. } | Affliction::Hold { check, .. } = hit.what {
                assert!(check.is_some(), "{}: a rider with no check", c.id);
                riders += 1;
            }
        }
    }
    assert!(riders > 150, "{riders}");
}

#[test]
fn a_rider_with_no_check_of_its_own_takes_its_status_default_at_the_level() {
    // The basilisk (level 16) bites sluggish: Toughness, 15 + 16 / 6.
    let bite = first_rider("basilisk");
    let Affliction::Status { status, check, .. } = bite.what else {
        panic!("a status");
    };
    assert_eq!(BUILTIN.status(status).id, "sluggish");
    let level = BUILTIN
        .creature(BUILTIN.creature_id("basilisk").expect("basilisk"))
        .level;
    assert_eq!(level, 16);
    assert_eq!(check, Some((Stat::Toughness, 17)));
    // A rider that names its own keeps it: the basilisk's gaze, Toughness against 15.
    let gaze = BUILTIN
        .creature(BUILTIN.creature_id("basilisk").expect("basilisk"))
        .gaze
        .as_ref()
        .expect("a gaze")
        .riders[0];
    assert!(matches!(
        gaze.what,
        Affliction::Status {
            check: Some((Stat::Toughness, 15)),
            ..
        }
    ));
}

#[test]
fn a_rider_whose_status_has_no_rider_check_stays_unchecked() {
    let mut files = ContentFiles::builtin();
    let (path, text) = (files.table("status"))
        .find(|(p, _)| p.ends_with("-sluggish.toml"))
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .expect("sluggish");
    let edited: String = (text.lines())
        .filter(|l| !l.starts_with("rider_check"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(edited, text, "the edit took");
    files.insert(&path, &edited);
    let content = Content::load(&files).expect("loads");
    let basilisk = content.creature(content.creature_id("basilisk").expect("basilisk"));
    let bite = basilisk.attack.as_ref().expect("an attack").on_hit[0];
    assert!(matches!(bite.what, Affliction::Status { check: None, .. }));
}

#[test]
fn the_stat_decides_with_no_sure_ends() {
    let mut w = world("berserker");
    let player = w.state.player;
    let basilisk = beside(&mut w, "basilisk", Dir::E, 50, Noticed::ByPlayer);
    let bite = OnHit {
        chance: 100,
        ..first_rider("basilisk")
    };
    // A body of iron (+15, 17 at least) always holds against 17.
    scores(&mut w, player, 40);
    for _ in 0..30 {
        w.rider(basilisk, player, bite, &mut Vec::new());
        assert!(
            !severity(&w, player, "sluggish").is_some(),
            "a hardy body holds"
        );
    }
    // A feeble one (-4, 20 at most) never reaches 21.
    scores(&mut w, player, 3);
    w.rider(
        basilisk,
        player,
        checked(bite, (Stat::Toughness, 21)),
        &mut Vec::new(),
    );
    assert!(
        severity(&w, player, "sluggish").is_some(),
        "a feeble body gives way"
    );
}

#[test]
fn a_grab_is_slipped_by_its_check() {
    let mut w = world("berserker");
    let player = w.state.player;
    let leech = beside(&mut w, "giant_leech", Dir::E, 50, Noticed::ByPlayer);
    let latch = OnHit {
        chance: 100,
        ..rider_of("giant_leech", 1)
    };
    assert!(matches!(
        latch.what,
        Affliction::Hold {
            check: Some((Stat::Dexterity, _)),
            ..
        }
    ));
    scores(&mut w, player, 40);
    for _ in 0..30 {
        w.rider(
            leech,
            player,
            checked(latch, (Stat::Dexterity, 17)),
            &mut Vec::new(),
        );
        assert!(
            !severity(&w, player, "latched").is_some(),
            "a quick body slips it"
        );
    }
    scores(&mut w, player, 3);
    w.rider(
        leech,
        player,
        checked(latch, (Stat::Dexterity, 21)),
        &mut Vec::new(),
    );
    assert!(
        severity(&w, player, "latched").is_some(),
        "a slow body is caught"
    );
}

#[test]
fn a_resisted_rider_replays_alike() {
    let mut w = world("berserker");
    let player = w.state.player;
    let basilisk = beside(&mut w, "basilisk", Dir::E, 50, Noticed::ByPlayer);
    scores(&mut w, player, 14);
    let bite = first_rider("basilisk");
    let mut again = w.clone();
    for _ in 0..10 {
        w.rider(basilisk, player, bite, &mut Vec::new());
        again.rider(basilisk, player, bite, &mut Vec::new());
    }
    assert_eq!(w.state_hash(), again.state_hash());
}
