//! The drop pool, step 3b of a find: who is in it, its gate by item level, its
//! odds and the finder's `unique`, its draws (none for what is not rare, nothing more after a
//! hit), and each unique at most once, in a find's run and on a generated level.

use super::drop_pool::{self, member, open};
use super::loot::{self, Finder, Origin, Spec};
use super::{LootGrade, Rarity};
use crate::content::{Content, MAX_ITEM_LEVEL};
use crate::object::Stack;
use crate::rng::Rng;
use crate::talent::TalentMods;
use crate::test_support::{CONTENT, drawing};
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

/// The built-in content with its every rare find a unique of the pool (`rare.unique` 10,000), and
/// without the exploding item level: a find stays at the level a test names.
pub(crate) static SURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = crate::test_support::unexploded_files();
    files.replace_in_table("affixes", "\nunique = 200\n", "\nunique = 10000\n");
    Arc::new(Content::load(&files).expect("content"))
});

/// A find of `origin` of item level `level`, at least of `grade`, with no finder, none found.
fn find(
    c: &Content,
    origin: Origin,
    (level, grade): (u8, LootGrade),
    rng: &mut Rng,
) -> Option<Stack> {
    let spec = Spec::new(origin, level).grade(grade);
    loot::find(c.view(""), &spec, &Finder::NONE, &mut BTreeSet::new(), rng)
}

fn pool_ids(c: &Content) -> BTreeSet<String> {
    (c.uniques().filter(|u| u.pool))
        .map(|u| u.id.clone())
        .collect()
}

/// A unique not of the pool (`pool = false`: one content places) is no member of it, and one
/// of the pool is.
#[test]
fn a_unique_is_a_member_of_the_pool_by_its_pool_flag() {
    let c = &**CONTENT;
    for def in c.uniques() {
        let want = def.pool.then_some(def.id.as_str());
        assert_eq!(member(c, &def.stack), want, "{}", def.id);
    }
}

/// At the top item level every unique of the pool is open, and nothing else.
#[test]
fn at_the_top_item_level_every_unique_of_the_pool_is_open() {
    let c = &**CONTENT;
    let open: BTreeSet<String> = (open(c.view(""), MAX_ITEM_LEVEL, &BTreeSet::new()).into_iter())
        .map(|u| u.id.clone())
        .collect();
    assert_eq!(open, pool_ids(c));
}

/// A campaign's own unique of the pool is open to its runs alone.
#[test]
fn a_campaigns_pool_unique_is_open_to_its_own_runs() {
    let mut files = crate::content::ContentFiles::builtin();
    let shared = "data/uniques/scrift.toml";
    let (_, scrift) = files
        .table("uniques")
        .find(|&(path, _)| path == shared)
        .expect("a file");
    let scrift = scrift.to_string();
    files.remove(shared);
    files.insert("campaigns/ascmearc/data/uniques/scrift.toml", &scrift);
    let c = Content::load(&files).expect("content");
    let opens = |campaign: &str| {
        (open(c.view(campaign), MAX_ITEM_LEVEL, &BTreeSet::new()).iter()).any(|u| u.id == "scrift")
    };
    assert!(opens("ascmearc"));
    assert!(!opens("showcase"));
}

/// A unique of the pool comes whole, as its data makes it: the cursed stone cursed.
#[test]
fn a_unique_from_the_pool_comes_as_its_data_makes_it() {
    let sure = &**SURE;
    let stone = sure
        .unique("cracked_resurrection_stone")
        .expect("the stone");
    let level = stone.magic().level;
    let spec = Spec::new(Origin::Floor, level).grade(LootGrade::Rare);
    let none = &Finder::NONE;
    let find = |rng: &mut Rng| loot::find(sure.view(""), &spec, none, &mut BTreeSet::new(), rng);
    let mut rng = crate::test_support::rigged_stream("rares", |r| {
        find(r).is_some_and(|s| member(sure, &s) == Some(stone.id.as_str()))
    });
    let unique = find(&mut rng).expect("a find");
    assert_eq!(unique, stone.stack);
    assert!(unique.magic().expect("magic").cursed(sure));
}

/// The item level a find must reach for each unique of the pool, and the least of them all, below
/// which a rare find stays rare.
#[test]
fn a_unique_comes_only_where_the_item_level_reaches_its_own() {
    let c = &**SURE;
    let opens = |id: &str, level| {
        let open = open(c.view(""), level, &BTreeSet::new());
        open.iter().any(|u| u.id == id)
    };
    let mut lowest = MAX_ITEM_LEVEL;
    for u in c.uniques().filter(|u| u.pool) {
        let level = u.magic().level;
        assert!(opens(&u.id, level) && !opens(&u.id, level - 1), "{}", u.id);
        lowest = lowest.min(level);
    }
    for (level, rarity) in [(lowest - 1, Rarity::Rare), (lowest, Rarity::Unique)] {
        let rng = &mut Rng::stream(1, "rares");
        let found = find(c, Origin::Floor, (level, LootGrade::Rare), rng);
        assert_eq!(
            found.expect("a find").rarity(),
            rarity,
            "item level {level}"
        );
    }
}

/// Where every rare find is a unique, a row's find is one exactly when the row says `pool`.
#[test]
fn a_rare_find_asks_the_pool_only_for_a_row_that_says_so() {
    let c = &**SURE;
    let mut pools = BTreeSet::new();
    for origin in Origin::ALL {
        let rng = &mut Rng::stream(1, "rares");
        let found = find(c, origin, (MAX_ITEM_LEVEL, LootGrade::Rare), rng);
        let pool = origin.rule(c).pool;
        let member = found.is_some_and(|s| member(c, &s).is_some());
        assert_eq!(member, pool, "{origin:?}");
        pools.insert(pool);
    }
    assert_eq!(pools.len(), 2, "rows of both kinds");
}

/// A find that came out magic draws nothing of the pool: the floor's, whose row asks it, is the
/// stipend's, whose row does not, from the same draws.
#[test]
fn a_find_that_is_not_rare_never_asks_the_pool() {
    let c = &**SURE;
    let of = |origin, rng: &mut Rng| find(c, origin, (MAX_ITEM_LEVEL, LootGrade::Magic), rng);
    let mut floor = crate::test_support::rigged_stream("magic", |r| {
        of(Origin::Stipend, r).is_some_and(|s| s.rarity() == Rarity::Magic)
    });
    let mut stipend = floor.clone();
    let found = of(Origin::Floor, &mut floor);
    assert_eq!((found, floor), (of(Origin::Stipend, &mut stipend), stipend));
}

/// With every unique found there is nothing to draw for.
#[test]
fn the_pool_draws_nothing_once_every_unique_is_found() {
    let c = &**SURE;
    let mut rng = Rng::stream(1, "pool");
    let found = &mut pool_ids(c);
    let level = MAX_ITEM_LEVEL;
    assert!(drop_pool::draw(c.view(""), &mut rng, level, &Finder::NONE, found).is_none());
    assert_eq!(rng, Rng::stream(1, "pool"));
}

/// The pool's chance for `finder` (`rare.unique` per 10 000, scaled by its `unique`).
fn chance(c: &Content, finder: &Finder) -> u32 {
    let chance = TalentMods::scaled(u64::from(c.affixes().unique_pool), finder.unique);
    u32::try_from(chance).expect("per 10 000")
}

/// The pool's draw for `finder` on a stream whose chance draw comes to `draw` of 10 000.
fn pool_draw(finder: &Finder, draw: u32) -> Option<Stack> {
    let c = &**CONTENT;
    let mut rng = drawing("pool", &[(10_000, draw)]);
    drop_pool::draw(
        c.view(""),
        &mut rng,
        MAX_ITEM_LEVEL,
        finder,
        &mut BTreeSet::new(),
    )
}

/// A rare find is a unique of the pool on a chance draw under `rare.unique` (per 10 000), and
/// stays rare on one of it. How often that comes, one rare find in so many, is a balance probe
/// (`cargo xtask balance --only loot_unique`).
#[test]
fn a_rare_find_is_a_unique_on_a_draw_under_the_pools_chance() {
    let chance = chance(&CONTENT, &Finder::NONE);
    assert!(pool_draw(&Finder::NONE, chance - 1).is_some());
    assert!(pool_draw(&Finder::NONE, chance).is_none());
}

/// The finder's `unique` scales the chance: a draw the plain chance misses is a unique for a
/// finder of +100 %, up to its own chance.
#[test]
fn the_finders_unique_scales_the_pools_chance() {
    let doubled = Finder {
        unique: 100,
        ..Finder::NONE
    };
    let chance = chance(&CONTENT, &doubled);
    assert!(chance > self::chance(&CONTENT, &Finder::NONE));
    assert!(pool_draw(&Finder::NONE, chance - 1).is_none());
    assert!(pool_draw(&doubled, chance - 1).is_some());
    assert!(pool_draw(&doubled, chance).is_none());
}

/// A finder's `unique` of -100 % leaves no chance: not even the lowest draw is a unique.
#[test]
fn a_finders_unique_of_minus_100_finds_no_unique() {
    let never = Finder {
        unique: -100,
        ..Finder::NONE
    };
    assert!(pool_draw(&never, 0).is_none());
}

/// The pool's uniques among `stacks`, by id, as often as they come.
fn pooled<'a>(c: &Content, stacks: impl IntoIterator<Item = &'a Stack>) -> Vec<String> {
    let mut ids: Vec<String> = (stacks.into_iter())
        .filter_map(|s| member(c, s).map(str::to_string))
        .collect();
    ids.sort();
    ids
}

/// One rare find more than the pool has uniques, each a unique while one is left: each comes once
/// and is noted found, and none already found comes.
#[test]
fn finds_give_each_unique_once_and_none_already_found() {
    let c = &**SURE;
    let pool = pool_ids(c);
    let spec = Spec::new(Origin::Floor, MAX_ITEM_LEVEL)
        .grade(LootGrade::Rare)
        .count(pool.len() as u32 + 1);
    for known in [0, 1, pool.len()] {
        let mut found: BTreeSet<String> = pool.iter().take(known).cloned().collect();
        let rng = &mut Rng::stream(1, "finds");
        let stacks = loot::finds(c.view(""), &spec, &Finder::NONE, &mut found, rng);
        let left: Vec<String> = pool.iter().skip(known).cloned().collect();
        assert_eq!(pooled(c, &stacks), left, "{known} found before");
        assert_eq!(found, pool);
    }
}

/// So do the rare finds of a level's floor, for a run that has found one: the level's loot is
/// one `found` from its first cell to its last.
#[test]
fn a_levels_loot_lays_each_unique_once_and_none_the_run_has_found() {
    let c = &**SURE;
    let mut template = c.level("hub").expect("a level").clone();
    template.item_level = MAX_ITEM_LEVEL;
    template.objects.clear();
    let mut left = pool_ids(c);
    let found = BTreeSet::from([left.pop_first().expect("a pool")]);
    let visit = crate::mapgen::Visit {
        dropped: Some(&found),
        ..Default::default()
    };
    let rare = super::LootCell::from(LootGrade::Rare);
    let cells = (0..=left.len()).map(|x| (crate::geom::Pos::new(x as i32, 0), rare.clone()));
    let markers: Vec<_> = cells.collect();
    let mut loot = crate::mapgen::Loot::new(1, &template.id, &visit);
    crate::mapgen::place_loot(&mut template, c, &mut loot, &markers, (None, &visit));
    let laid = pooled(c, template.objects.values().flatten());
    assert_eq!(laid, Vec::from_iter(left));
}
