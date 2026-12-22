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

/// The built-in content with its every rare find a unique of the pool (`rare.unique` 10,000).
pub(crate) fn sure() -> Content {
    // Without the exploding item level: a find stays at the level a test names, and
    // draws as the step list says from step 1.
    let mut files = crate::test_support::unexploded_files();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/data/affixes.toml"
    );
    let text = std::fs::read_to_string(path).expect("data/affixes.toml");
    assert!(
        text.contains("\nunique = 200\n"),
        "the odds as the wiki states them"
    );
    files.insert(
        "data/affixes.toml",
        &text.replace("\nunique = 200\n", "\nunique = 10000\n"),
    );
    Content::load(&files).expect("content")
}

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

/// Rare finds of the floor row at item level `level`, one a seed, with no finder, none found.
fn rare_finds(c: &Content, level: u8, n: u64) -> Vec<Stack> {
    (0..n)
        .filter_map(|seed| {
            let rng = &mut Rng::stream(seed, "rares");
            find(c, Origin::Floor, (level, LootGrade::Rare), rng)
        })
        .collect()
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

/// A rare find that is a unique is one of the pool, never one content places, however sure the
/// pool (an invariant of each find).
#[test]
fn a_unique_found_is_of_the_pool() {
    let sure = sure();
    for unique in rare_finds(&sure, MAX_ITEM_LEVEL, 100) {
        assert!(member(&sure, &unique).is_some(), "{unique:?}");
    }
}

/// A unique of the pool comes whole, as its data makes it: the cursed stone cursed.
#[test]
fn a_unique_from_the_pool_comes_as_its_data_makes_it() {
    let sure = sure();
    let stone = sure
        .unique("cracked_resurrection_stone")
        .expect("the stone");
    let level = stone.magic().level;
    let spec = Spec::new(Origin::Floor, level).grade(LootGrade::Rare);
    let none = &Finder::NONE;
    let find = |rng: &mut Rng| loot::find(sure.view(""), &spec, none, &mut BTreeSet::new(), rng);
    let mut rng = crate::test_support::rigged_stream("rares", |r| {
        find(r).is_some_and(|s| member(&sure, &s) == Some(stone.id.as_str()))
    });
    let unique = find(&mut rng).expect("a find");
    assert_eq!(unique, stone.stack);
    assert!(unique.magic().expect("magic").cursed(&sure));
}

#[test]
fn a_unique_comes_only_where_the_item_level_reaches_its_own() {
    let c = sure();
    let found = BTreeSet::new();
    for u in c.uniques().filter(|u| u.pool) {
        let level = u.magic().level;
        assert!(open(c.view(""), level, &found).iter().any(|o| o.id == u.id));
        assert!(
            !open(c.view(""), level - 1, &found)
                .iter()
                .any(|o| o.id == u.id)
        );
    }
    let lowest = (c.uniques().filter(|u| u.pool))
        .map(|u| u.magic().level)
        .min()
        .expect("a pool");
    // Below the lowest of them a rare find stays rare, even with every rare find a unique.
    for rare in rare_finds(&c, lowest - 1, 200) {
        assert_eq!(rare.magic().map(|m| m.rarity), Some(Rarity::Rare));
    }
    // At it, every rare find is one, of a level the find reaches.
    for unique in rare_finds(&c, lowest, 200) {
        assert_eq!(unique.magic().map(|m| m.rarity), Some(Rarity::Unique));
        assert!(unique.magic().expect("magic").level <= lowest);
    }
}

#[test]
fn a_hit_draws_the_base_the_rarity_and_the_pool_and_never_an_affix() {
    let c = sure();
    let spec = Spec::new(Origin::Floor, MAX_ITEM_LEVEL).grade(LootGrade::Rare);
    let open = open(c.view(""), MAX_ITEM_LEVEL, &BTreeSet::new()).len();
    let rare = c.affixes().rarity_weight(Rarity::Rare);
    for seed in 0..300 {
        let mut rng = Rng::stream(seed, "hit");
        let unique = find(
            &c,
            Origin::Floor,
            (MAX_ITEM_LEVEL, LootGrade::Rare),
            &mut rng,
        )
        .expect("a find");
        assert!(member(&c, &unique).is_some());
        // The same draws by hand: the base (a rare find is never a scroll, so no grimoire),
        // ammunition's count, the rarity among the rare alone, the pool's chance and its pick.
        let mut by_hand = Rng::stream(seed, "hit");
        let base = loot::base(&c, &spec, &mut by_hand).expect("a base");
        if c.object(base).kind == Some(crate::content::ItemKind::Ammo) {
            let [least, most] = c.loot_sources().ammo;
            by_hand.range(least, most);
        }
        by_hand.below(rare);
        by_hand.below(10_000);
        by_hand.index(open);
        assert_eq!(rng, by_hand, "seed {seed}: nothing more is drawn for it");
    }
}

#[test]
fn only_a_rare_find_of_a_pool_row_draws_and_never_for_a_unique_found() {
    let c = sure();
    // The stipend's row is the floor's but for the pool (and the exploding item level, which
    // `sure` leaves out): what is not rare, a rare find with every unique found, and any find
    // of a row without the pool draw the same.
    let all = pool_ids(&c);
    for seed in 0..400 {
        for grade in [LootGrade::Any, LootGrade::Magic] {
            let (mut floor, mut stipend) = (Rng::stream(seed, "f"), Rng::stream(seed, "f"));
            let a = find(&c, Origin::Floor, (MAX_ITEM_LEVEL, grade), &mut floor);
            let b = find(&c, Origin::Stipend, (MAX_ITEM_LEVEL, grade), &mut stipend);
            if a.as_ref().is_some_and(|s| s.rarity() == Rarity::Unique) {
                continue;
            }
            assert_eq!(
                (a, &floor),
                (b, &stipend),
                "seed {seed}: no draw of the pool"
            );
        }
        let spec = Spec::new(Origin::Floor, MAX_ITEM_LEVEL).grade(LootGrade::Rare);
        let (mut floor, mut stipend) = (Rng::stream(seed, "f"), Rng::stream(seed, "f"));
        let a = loot::find(
            c.view(""),
            &spec,
            &Finder::NONE,
            &mut all.clone(),
            &mut floor,
        );
        let b = find(
            &c,
            Origin::Stipend,
            (MAX_ITEM_LEVEL, LootGrade::Rare),
            &mut stipend,
        );
        assert_eq!((a, &floor), (b, &stipend), "seed {seed}: every one found");
    }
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

/// The same stream finds the same.
#[test]
fn a_rare_find_is_the_same_from_the_same_stream() {
    let draw = || {
        let rng = &mut Rng::stream(5, "pool");
        find(
            &CONTENT,
            Origin::Floor,
            (MAX_ITEM_LEVEL, LootGrade::Rare),
            rng,
        )
    };
    assert_eq!(draw(), draw());
}

#[test]
fn finds_give_each_unique_once_and_none_already_found() {
    let c = sure();
    let pool = pool_ids(&c);
    let spec = Spec::new(Origin::Floor, MAX_ITEM_LEVEL)
        .grade(LootGrade::Rare)
        .count(200);
    let pooled = |stacks: &[Stack]| -> Vec<String> {
        let mut ids: Vec<String> = (stacks.iter())
            .filter_map(|s| member(&c, s).map(str::to_string))
            .collect();
        ids.sort();
        ids
    };
    let mut found = BTreeSet::new();
    let stacks = loot::finds(
        c.view(""),
        &spec,
        &Finder::NONE,
        &mut found,
        &mut Rng::stream(1, "finds"),
    );
    assert_eq!(
        pooled(&stacks),
        pool.iter().cloned().collect::<Vec<_>>(),
        "each once"
    );
    assert_eq!(found, pool, "each noted found");
    // Those found never come.
    let first = pool.iter().next().expect("a pool").clone();
    let mut found = BTreeSet::from([first.clone()]);
    let stacks = loot::finds(
        c.view(""),
        &spec,
        &Finder::NONE,
        &mut found,
        &mut Rng::stream(1, "finds"),
    );
    assert!(!pooled(&stacks).contains(&first));
    assert_eq!(pooled(&stacks).len(), pool.len() - 1);
    let mut found = pool.clone();
    let stacks = loot::finds(
        c.view(""),
        &spec,
        &Finder::NONE,
        &mut found,
        &mut Rng::stream(1, "finds"),
    );
    assert!(pooled(&stacks).is_empty());
}

/// The pool's uniques laid on generated level `depths:8` of seed `seed` (on floors, in chests,
/// carried), with the run's `dropped` found already.
fn laid(c: &Content, seed: u64, dropped: &BTreeSet<String>) -> Vec<String> {
    let visit = crate::mapgen::Visit {
        dropped: Some(dropped),
        ..Default::default()
    };
    let t = crate::mapgen::generate_for(c, ("showcase", seed), "depths:8", None, &visit)
        .expect("level");
    let piles = t.objects.values().flatten();
    let held = t.chests.values().flat_map(|h| h.holds.iter());
    let carried = t.creatures.iter().flat_map(|s| s.carry.iter());
    (piles.chain(held).chain(carried))
        .filter_map(|s| member(c, s).map(str::to_string))
        .collect()
}

/// The first seed whose level `depths:8` lays a unique of the pool, none found yet, and the
/// first it lays.
fn laying(c: &Content) -> (u64, String) {
    (0..500)
        .find_map(|seed| Some(seed).zip(laid(c, seed, &BTreeSet::new()).into_iter().next()))
        .expect("a seed whose level lays a unique")
}

/// A generated level lays each unique of the pool at most once.
#[test]
fn a_generated_level_lays_each_unique_once() {
    let c = sure();
    let (seed, _) = laying(&c);
    let ids = laid(&c, seed, &BTreeSet::new());
    let once: BTreeSet<&String> = ids.iter().collect();
    assert_eq!(once.len(), ids.len(), "{ids:?}");
}

/// A unique the run has found is laid no more: the level that laid it lays it not, once it is
/// found.
#[test]
fn a_generated_level_lays_none_the_run_has_found() {
    let c = sure();
    let (seed, first) = laying(&c);
    let ids = laid(&c, seed, &BTreeSet::from([first.clone()]));
    assert!(!ids.contains(&first), "{ids:?}");
}
