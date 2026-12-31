//! What the mouth of a dungeon's entrance opens, and who is about before it.

use super::floors_tests::{Made, make};
use super::*;
use crate::test_support::{CONTENT, scene};
use ascmearc_floors::search::flood;
use std::sync::{Arc, LazyLock};

/// Enough to meet a mouth by a locked chamber, and one by what a vault keeps.
const SEEDS: u64 = 120;

/// The built-in content, but every chest is a mimic.
static MIMICS: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let line = |l: &str| match l.starts_with("mimic = ") {
        true => "mimic = 100\n".to_string(),
        false => l.to_string(),
    };
    (scene(""))
        .rewrite("chests", |text| {
            text.split_inclusive('\n').map(line).collect()
        })
        .content()
});

/// Every dungeon's entrance, made for the first `seeds` seeds.
fn entrances(content: &'static Content, seeds: u64) -> impl Iterator<Item = Made> {
    let all = (content.dungeons()).filter(|def| def.entrance);
    all.flat_map(move |def| {
        let campaign = def.campaign.as_deref().expect("a campaign's");
        (0..seeds).map(move |seed| make(content, (campaign, seed), (&def.first_id(), 0)))
    })
}

/// The locked doors of `level` with both their sides come to from its way in with no key and no
/// search.
fn needless_locks(level: &LevelTemplate) -> usize {
    let (ways, from) = (level.ways(&CONTENT), level.player_start.expect("a way in"));
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let known = flood(w, h, [from], |p| ways.unlocked(p));
    let both = |p: Pos, d: Dir| {
        let sides = [p.step(d), p.step(d.opposite())];
        sides.into_iter().all(|q| known.get(q) == Some(&true))
    };
    (level.locks.keys())
        .filter(|p| CONTENT.terrain(level.terrain[**p]).is_closed_door())
        .filter(|p| both(**p, Dir::N) || both(**p, Dir::E))
        .count()
}

/// The creatures of `level` from where they would keep one before the mouth from turning back.
fn before(level: &LevelTemplate) -> usize {
    let reach = population::before_mouth(level, &CONTENT, 0).expect("a mouth");
    (level.creatures.iter())
        .filter(|c| reach.contains(c.pos))
        .count()
}

#[test]
fn a_mouth_opens_no_locked_chamber() {
    for f in entrances(&CONTENT, SEEDS) {
        assert_eq!(
            needless_locks(&f.level),
            0,
            "{} seed {}",
            f.level.id,
            f.seed
        );
    }
}

#[test]
fn nobody_is_made_before_a_mouth_not_a_mimic_nor_a_vault_s_own() {
    for f in entrances(&MIMICS, SEEDS) {
        assert_eq!(before(&f.level), 0, "{} seed {}", f.level.id, f.seed);
    }
}
