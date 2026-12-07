//! Random vaults come turned on real floors (#959); pinned ones do not. The turn itself:
//! `content/vault_turn_tests.rs`.

use super::*;
use crate::content::{ContentFiles, Turn, validate_route};
use crate::test_support::{CONTENT, rig_level, rigged_stream};
use std::borrow::Cow;
use std::collections::{BTreeSet, VecDeque};

fn shared(id: &str) -> &'static Vault {
    (CONTENT.vaults().iter())
        .find(|v| v.id() == id)
        .expect("the vault")
}

/// Every way `vault` lies stamped on `level`, by the top-left corner: its terrain as laid, so
/// shallows the floor graded deeper (`shallows.rs`) still match its `shallow_water`.
pub(super) fn stamps(level: &LevelTemplate, vault: &Vault) -> Vec<(Pos, Turn)> {
    let (lw, lh) = (level.terrain.width(), level.terrain.height());
    let mut found = Vec::new();
    for turn in Turn::ALL {
        let turned = vault.turned(turn);
        let v = &turned.template.terrain;
        for y in 0..=lh - v.height() {
            for x in 0..=lw - v.width() {
                let at = Pos::new(x, y);
                let same = v.iter().all(|(p, t)| {
                    let here = level.terrain.get(Pos::new(at.x + p.x, at.y + p.y));
                    here.map(|h| shallows::laid(*h)) == Some(*t)
                });
                if same {
                    found.push((at, turn));
                }
            }
        }
    }
    found
}

/// The cells reachable from the up stairs, doors and water and all (no locked door stops this:
/// a kick opens one; nor a secret door: a search finds one).
pub(super) fn reached(level: &LevelTemplate) -> BTreeSet<Pos> {
    let up = (level.stairs.iter())
        .find(|s| s.dir == StairsDir::Up)
        .expect("stairs up")
        .pos;
    let passable = |p: Pos| {
        level.secrets.contains_key(&p)
            || level.terrain.get(p).is_some_and(|t| {
                let def = CONTENT.terrain(*t);
                def.walkable || def.is_closed_door() || def.is_open_door()
            })
    };
    let mut seen = BTreeSet::from([up]);
    let mut queue = VecDeque::from([up]);
    while let Some(p) = queue.pop_front() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if passable(q) && seen.insert(q) {
                queue.push_back(q);
            }
        }
    }
    seen
}

/// A floor of `level_id` (of `campaign`) on which `vault` lies turned, the first seed's, with
/// where and how it lies.
fn turned_on(vault: &Vault, (campaign, level_id): (&str, &str)) -> (LevelTemplate, Pos, Turn) {
    let lies = |l: &LevelTemplate| stamps(l, vault).into_iter().find(|(_, t)| *t != Turn::NONE);
    let (_, level) = rig_level(&CONTENT, (campaign, level_id), None, |_, l| {
        lies(l).is_some()
    });
    let (at, turn) = lies(&level).expect("turned");
    (level, at, turn)
}

/// On a floor of a rooms and of a cave branch, the shared vault lies turned, and its doors lead
/// out to the stairs.
#[test]
fn flooded_cell_and_guard_post_come_turned_and_their_doors_lead_out() {
    for id in ["flooded_cell", "guard_post"] {
        let vault = shared(id);
        for floor in [("showcase", "depths:4"), ("ascmearc", "wulfeshol:2")] {
            let (level, at, turn) = turned_on(vault, floor);
            let reach = reached(&level);
            for (door, _) in &vault.turned(turn).entrances {
                let door = Pos::new(at.x + door.x, at.y + door.y);
                assert!(reach.contains(&door), "{id} on {}: {door}", floor.1);
            }
        }
    }
}

#[test]
fn a_vault_turned_across_lies_across() {
    for id in ["flooded_cell", "guard_post"] {
        let vault = shared(id);
        let sizes: BTreeSet<(i32, i32)> = (Turn::ALL.into_iter())
            .map(|t| (vault.turned(t).width(), vault.turned(t).height()))
            .collect();
        let (w, h) = (vault.width(), vault.height());
        assert_eq!(sizes, BTreeSet::from([(w, h), (h, w)]), "{id}");
    }
}

/// The guard post's patrol and key come along, wherever it lands turned.
#[test]
fn a_stamped_guard_post_keeps_its_patrol_and_its_key() {
    let key = CONTENT.object_id("brass_key").expect("the key");
    let (level, _, _) = turned_on(shared("guard_post"), ("showcase", "depths:4"));
    let guard = (level.creatures.iter())
        .find(|c| c.carry.iter().any(|s| s.object == key))
        .expect("the guard");
    validate_route(&level, &CONTENT, guard).expect("the patrol");
    let (_, lock) = (level.locks.iter())
        .find(|(_, l)| l.id.as_deref() == Some("guard_post"))
        .expect("the lock");
    assert!(level.has_key_for(&CONTENT, lock, |p| p == guard.pos));
}

#[test]
fn the_same_seed_gives_the_same_turn() {
    for seed in 1..=8 {
        for depth in 1..=4 {
            let id = format!("depths:{depth}");
            let a = generate(&CONTENT, ("showcase", seed), &id, None).expect("a floor");
            let b = generate(&CONTENT, ("showcase", seed), &id, None).expect("a floor");
            assert_eq!(a, b, "{id} seed {seed}");
        }
    }
}

#[test]
fn a_draw_of_the_turn_lies_the_vault_the_eighth_it_names() {
    let vault = shared("guard_post");
    for (i, turn) in Turn::ALL.into_iter().enumerate() {
        let mut rng = rigged_stream("test", |r| r.index(Turn::ALL.len()) == i);
        let got = vault::turned(vault, &mut rng).template.terrain.clone();
        assert_eq!(got, vault.turned(turn).template.terrain, "{turn:?}");
    }
}

#[test]
fn a_vault_that_may_not_turn_draws_nothing() {
    let mut files = ContentFiles::builtin();
    files.insert(
        "vaults/still.toml",
        "name = \"Still\"\nturns = false\nmap = '''\n##+##\n#...#\n#####\n'''\n",
    );
    let content = Content::load(&files).expect("content");
    let still = (content.vaults().iter())
        .find(|v| v.id() == "still")
        .expect("the vault");
    let pinned = (CONTENT.vaults().iter())
        .find(|v| v.pinned)
        .expect("a pinned vault");
    let mut rng = Rng::stream(1, "test");
    let before = rng.clone();
    for v in [still, pinned] {
        assert!(matches!(vault::turned(v, &mut rng), Cow::Borrowed(_)));
    }
    assert_eq!(rng, before, "no draw");
}

/// A floor that names a vault has it as its file draws it, whatever the seed.
#[test]
fn a_pinned_vault_keeps_its_orientation() {
    let vault = shared("barrow_chamber");
    assert!(vault.pinned);
    for seed in 1..=8 {
        let level = generate(&CONTENT, ("ascmearc", seed), "cealdhlaw:2", None).expect("a floor");
        // Its map is the same mirrored; the patrol is not.
        let found = stamps(&level, vault);
        assert!(found.iter().any(|(_, t)| *t == Turn::NONE), "seed {seed}");
        let key = CONTENT.object_id("bronze_key").expect("the key");
        let guardian = (level.creatures.iter())
            .find(|c| c.carry.iter().any(|s| s.object == key))
            .expect("its guardian");
        assert_eq!(guardian.route[0], Dir::E, "seed {seed}");
    }
}

/// A vault whose shallows the floor graded deeper (`shallows.rs`, #3148) is still found where it
/// lies: the Drowned Stair's shallow hall runs along its water, so it is graded thigh-deep (#3260).
#[test]
fn a_vault_is_found_with_its_shallows_graded() {
    let vault = shared("drowned_stair");
    let mut level = generate(&CONTENT, ("ascmearc", 1), "banfeld:1", None).expect("a floor");
    let at = Pos::new(2, 2);
    for (p, t) in vault.template.terrain.iter() {
        level.terrain.set(Pos::new(at.x + p.x, at.y + p.y), *t);
    }
    let laid = level.terrain.clone();
    shallows::grade(&mut level.terrain, &CONTENT);
    assert_ne!(level.terrain, laid, "the grade deepens its hall");
    assert!(stamps(&level, vault).contains(&(at, Turn::NONE)));
}
