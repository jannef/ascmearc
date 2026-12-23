//! Chests on generated floors (`chest.rs`): one floor in five, on open floor that stays joined,
//! from the level's own chest
//! stream, so the rest of the level is the same without them; their loot as the bands' tables
//! say.

use super::floors_tests::SWEPT;
use super::*;
use crate::chest::{Chest, ChestState, roll_contents};
use crate::content::{Rarity, TrapId};
use crate::object::Stack;
use crate::test_support::scene;
use crate::test_support::{CONTENT, refused_files, rig_level, rig_seed, rigged_stream};
use std::sync::Arc;

/// The built-in content without the shared vaults, whose chests are their own (the Reeve's
/// Strong-room's).
fn content() -> Arc<Content> {
    scene("").without_shared_vaults().content()
}

/// [`content`] with every branch's `chests` set to `odds` (a TOML inline table).
fn with_odds(odds: &str) -> Arc<Content> {
    let odds = format!("[dungeon.level]\nchests = {odds}\n");
    let every = scene("")
        .without_shared_vaults()
        .rewrite("dungeons", |text| {
            // A branch's own odds (Hellegeat's) give way.
            let lines = text.split_inclusive('\n');
            let rest: String = lines.filter(|l| !l.starts_with("chests = ")).collect();
            rest.replace("[dungeon.level]\n", &odds)
        });
    every.content()
}

/// Whether `level`'s chest on `at` stands on open floor: its eight neighbours walkable and no
/// door, and away from the stairs.
fn stands_clear(level: &LevelTemplate, content: &Content, at: Pos) -> bool {
    let open = Dir::ALL.iter().all(|d| {
        let def = content.terrain(level.terrain[at.step(*d)]);
        def.walkable && !def.is_door()
    });
    open && (level.stairs.iter()).all(|s| s.pos.chebyshev(at) >= chest::AWAY)
}

/// The first run seed under which level `id`'s chest stream draws its chance (the branch's)
/// as `comes`.
fn chest_seed(c: &Content, id: &str, comes: bool) -> u64 {
    let (def, depth) = c.branch_level(id).expect("a branch level");
    let chance = def.plan(depth).expect("a floor").chests.chance;
    rig_seed(&format!("chests/{id}"), |r| {
        r.chance(u32::from(chance)) == comes
    })
}

/// The chests of `level` the floor laid: a treasure room's are its own (`treasury.rs`).
fn floor_chests<'l>(c: &Content, level: &'l LevelTemplate) -> Vec<(&'l Pos, &'l Chest)> {
    let treasury = |p: &Pos| {
        (level.rooms.iter()).any(|r| r.contains(*p) && c.room_effect(r.effect).treasure.is_some())
    };
    (level.chests.iter())
        .filter(|(p, _)| !treasury(p))
        .collect()
}

#[test]
fn a_floor_whose_chest_draw_comes_up_gets_its_count_of_chests() {
    let c = content();
    for id in ["depths:1", "depths:3"] {
        let seed = chest_seed(&c, id, true);
        let level = generate(&c, ("showcase", seed), id, None).expect("level");
        assert_eq!(floor_chests(&c, &level).len(), 1, "{id}: count = [1, 1]");
    }
}

#[test]
fn a_floor_whose_chest_draw_fails_gets_none() {
    let c = content();
    for id in ["depths:1", "depths:3"] {
        let seed = chest_seed(&c, id, false);
        let level = generate(&c, ("showcase", seed), id, None).expect("level");
        assert!(floor_chests(&c, &level).is_empty(), "{id}");
    }
}

#[test]
fn a_floor_chest_is_shut_of_the_floors_level_and_stands_clear() {
    let c = content();
    let shut = c.chest_terrain(ChestState::Shut).expect("chest terrain");
    for id in ["depths:1", "depths:3"] {
        let seed = chest_seed(&c, id, true);
        let level = generate(&c, ("showcase", seed), id, None).expect("level");
        for (&at, chest) in floor_chests(&c, &level) {
            assert_eq!(level.terrain[at], shut, "{id}: shut");
            assert_eq!(chest.level, level.item_level, "{id}: the floor's level");
            assert!(stands_clear(&level, &c, at), "{id}: {at}");
        }
    }
}

/// A rooms floor and a caves floor laid with chests (chance 100, two or three) and without
/// any (chance 0), from the same seed.
fn with_and_without() -> Vec<(LevelTemplate, LevelTemplate)> {
    let (with, without) = (
        with_odds("{ chance = 100, count = [2, 3] }"),
        with_odds("{ chance = 0 }"),
    );
    (["depths:2", "depths:4"].iter())
        .map(|id| {
            let level = generate(&with, ("showcase", 0), id, None).expect("level");
            let plain = generate(&without, ("showcase", 0), id, None).expect("level");
            assert!(!level.chests.is_empty() && plain.chests.is_empty(), "{id}");
            (level, plain)
        })
        .collect()
}

#[test]
fn a_levels_terrain_is_the_same_without_its_chests_but_under_them() {
    let c = content();
    for (level, plain) in with_and_without() {
        for (p, t) in level.terrain.iter() {
            if level.chests.contains_key(&p) {
                assert_eq!(c.terrain(plain.terrain[p]).id, "floor", "{p}");
                assert!(stands_clear(&level, &c, p), "{}: {p}", level.id);
            } else {
                assert_eq!(*t, plain.terrain[p], "{}: {p}", level.id);
            }
        }
    }
}

#[test]
fn a_levels_creatures_objects_traps_and_locks_are_the_same_without_its_chests() {
    let c = content();
    for (level, plain) in with_and_without() {
        // A mimic standing in for a chest is the one creature more
        // (`a_mimic_stands_in_for_a_chest_carrying_its_loot`).
        let creatures: Vec<_> = (level.creatures.iter())
            .filter(|s| !c.is_mimic(s.creature))
            .cloned()
            .collect();
        assert_eq!(creatures, plain.creatures, "{}", level.id);
        assert_eq!(level.objects, plain.objects, "{}", level.id);
        let off_chests = |keys: Vec<Pos>| -> Vec<Pos> {
            keys.into_iter()
                .filter(|p| !level.chests.contains_key(p))
                .collect()
        };
        assert_eq!(
            off_chests(level.traps.keys().copied().collect()),
            plain.traps.keys().copied().collect::<Vec<_>>()
        );
        assert_eq!(
            off_chests(level.locks.keys().copied().collect()),
            plain.locks.keys().copied().collect::<Vec<_>>()
        );
    }
}

#[test]
fn two_chests_never_touch_and_leave_the_level_valid() {
    let c = with_odds("{ chance = 100, count = [2, 3] }");
    for id in ["depths:2", "depths:4"] {
        let two = |_, l: &LevelTemplate| floor_chests(&c, l).len() > 1;
        let (_, level) = rig_level(&c, ("showcase", id), None, two);
        let at: Vec<Pos> = level.chests.keys().copied().collect();
        let apart = |a: &Pos| at.iter().all(|b| b == a || b.chebyshev(*a) > 1);
        assert!(at.iter().all(apart), "{id}: {at:?}");
        assert_eq!(connect::validate(&level, &c), Ok(()), "{id}");
    }
}

/// A coffer laid on (1, 1) of a depths:1 floor from `rng`, the branch's traps `traps`.
fn laid(c: &Content, mut rng: Rng, traps: &[TrapId]) -> (LevelTemplate, Rng) {
    let shut = c.chest_terrain(ChestState::Shut).expect("chest terrain");
    let mut level = generate(c, ("showcase", 3), "depths:1", None).expect("level");
    assert_eq!(
        c.chests().band_of(level.item_level).expect("band").id,
        "coffer"
    );
    let visit = Visit::default();
    let mut taken = std::collections::BTreeSet::new();
    let at = Pos::new(1, 1);
    chest::lay(
        &mut level,
        c,
        &mut rng,
        (at, shut),
        (traps, &visit, &mut taken),
    );
    (level, rng)
}

/// A chest stream whose lock draw is `lock` and whose trap draw is `trap` (each below 100).
fn drawn(lock: u32, trap: u32) -> Rng {
    rigged_stream("chests/x", |r| r.below(100) == lock && r.below(100) == trap)
}

#[test]
fn a_chest_is_locked_when_its_lock_draw_falls_under_the_bands_chance() {
    let c = content();
    let locked = u32::from(c.chests().band("coffer").expect("coffer").locked);
    let at = Pos::new(1, 1);
    let (level, _) = laid(&c, drawn(locked - 1, 99), &[]);
    assert!(level.locks.contains_key(&at));
    let (level, _) = laid(&c, drawn(locked, 99), &[]);
    assert!(!level.locks.contains_key(&at));
}

#[test]
fn a_chest_is_trapped_hidden_when_its_trap_draw_falls_under_the_bands_chance() {
    let c = content();
    let trapped = u32::from(c.chests().band("coffer").expect("coffer").trapped);
    let arrow = c.trap_id("arrow").expect("arrow");
    let at = Pos::new(1, 1);
    let (level, _) = laid(&c, drawn(99, trapped - 1), &[arrow]);
    let trap = level.traps.get(&at).expect("trapped");
    assert_eq!(trap.kind, arrow);
    assert!(!trap.known, "hidden");
    let (level, _) = laid(&c, drawn(99, trapped), &[arrow]);
    assert!(!level.traps.contains_key(&at));
}

#[test]
fn a_branch_without_traps_draws_the_same_for_its_chests() {
    let c = content();
    let trapped = u32::from(c.chests().band("coffer").expect("coffer").trapped);
    let arrow = c.trap_id("arrow").expect("arrow");
    let (a, ra) = laid(&c, drawn(0, trapped - 1), &[arrow]);
    let (b, rb) = laid(&c, drawn(0, trapped - 1), &[]);
    assert_eq!(ra, rb, "the same draws");
    assert_eq!(a.chests, b.chests, "the same contents");
    assert_eq!(a.locks, b.locks, "the same lock");
}

#[test]
fn a_branch_without_traps_traps_no_chest() {
    let c = content();
    let trapped = u32::from(c.chests().band("coffer").expect("coffer").trapped);
    let (level, _) = laid(&c, drawn(0, trapped - 1), &[]);
    assert!(!level.traps.contains_key(&Pos::new(1, 1)));
}

/// Every chest a mimic (the bands' `mimic` at 100): a mimic of the floor's level stands where the
/// chest would, disguised by its type, carrying what the chest would have held, neither locked
/// nor trapped; the chest stream draws the same.
#[test]
fn a_mimic_stands_in_for_a_chest_carrying_its_loot() {
    let with = |percent: u8| {
        let mimic = format!("mimic = {percent}\n");
        let bands = scene("").without_shared_vaults().rewrite("chests", |text| {
            let line = |l| {
                if str::starts_with(l, "mimic = ") {
                    &mimic
                } else {
                    l
                }
            };
            text.split_inclusive('\n').map(line).collect()
        });
        bands.content()
    };
    let (chests, mimics) = (with(0), with(100));
    let arrow = [chests.trap_id("arrow").expect("arrow")];
    let at = Pos::new(1, 1);
    // Locked and trapped, were it a chest.
    let (a, ra) = laid(&chests, drawn(0, 0), &arrow);
    let (b, rb) = laid(&mimics, drawn(0, 0), &arrow);
    assert!(a.locks.contains_key(&at) && a.traps.contains_key(&at));
    assert_eq!(ra, rb, "the same draws");
    let mimic = b.creatures.last().expect("a mimic");
    assert_eq!(mimic.pos, at);
    let want = format!("mimic_{}", b.item_level);
    assert_eq!(mimics.creature(mimic.creature).id, want);
    assert_eq!(mimic.carry, a.chests[&at].holds, "the chest's loot");
    assert!(!b.chests.contains_key(&at) && !mimics.terrain(b.terrain[at]).is_shut_chest());
    assert!(!b.locks.contains_key(&at) && !b.traps.contains_key(&at));
}

#[test]
fn a_chest_is_of_the_last_band_its_level_reaches() {
    let rules = CONTENT.chests();
    let band = |level: u8| rules.band_of(level).expect("band").id.as_str();
    assert!(rules.bands.len() > 1);
    for two in rules.bands.windows(2) {
        assert_eq!(band(two[1].from - 1), two[0].id);
        assert_eq!(band(two[1].from), two[1].id);
    }
}

/// A chest stream (`chests/x`) whose first find's grade draw (after the fork, the items' dice
/// and their count, as [`roll_contents`] draws them) satisfies `grade`, for a chest of `level`.
fn graded(c: &Content, level: u8, grade: impl Fn(u32) -> bool) -> Rng {
    use crate::magic::loot::{self, Finder, Origin, Spec};
    let table = &c.chests().band_of(level).expect("band").loot;
    let at = level.saturating_add(table.loot_level);
    rigged_stream("chests/x", |r| {
        let items = &mut r.fork().items();
        let n = u32::try_from(table.items.roll(items).max(0)).unwrap_or(0);
        let spec = Spec::new(Origin::Chest, at).count(n);
        loot::count(c, &spec, &Finder::NONE, items) > 0 && grade(items.below(100))
    })
}

/// The first find [`roll_contents`] gives a chest of `level` from `rng`: each find and then the
/// purse goes on top of the pile (`add_to_pile`), so the first find lies at the bottom.
fn first_find(c: &Content, level: u8, mut rng: Rng) -> Stack {
    let finder = crate::magic::loot::Finder::NONE;
    let holds = roll_contents(
        c.view(""),
        &mut rng,
        level,
        &finder,
        &mut Default::default(),
    );
    holds.last().expect("a find").clone()
}

#[test]
fn a_grade_draw_under_the_bands_magic_makes_the_find_magic() {
    let c = content();
    let magic = u32::from(c.chests().band("hutch").expect("hutch").loot.magic);
    let rare = u32::from(c.chests().band("hutch").expect("hutch").loot.rare);
    let rng = graded(&c, 5, |g| (rare..magic).contains(&g));
    assert_ne!(first_find(&c, 5, rng).rarity(), Rarity::Normal);
}

#[test]
fn a_grade_draw_under_the_bands_rare_makes_the_find_rare() {
    let c = content();
    let rare = u32::from(c.chests().band("hutch").expect("hutch").loot.rare);
    assert!(rare > 0);
    let rng = graded(&c, 5, |g| g < rare);
    let rarity = first_find(&c, 5, rng).rarity();
    assert!(
        matches!(rarity, Rarity::Rare | Rarity::Unique),
        "{rarity:?}"
    );
}

/// (Its lock, trap, and what its legend puts in it: `floors_tests.rs`.)
#[test]
fn a_vault_s_chest_is_of_the_floor_s_level_and_never_empty() {
    let mut chests = 0;
    for f in SWEPT.iter() {
        for (p, chest) in f.level.chests.iter().filter(|(p, _)| f.stamped[**p]) {
            let id = &f.level.id;
            assert_eq!(chest.level, CONTENT.item_level(id, 0), "{id}: {p}");
            assert!(!chest.holds.is_empty(), "{id}: {p}");
            chests += 1;
        }
    }
    assert!(chests > 0);
}

#[test]
fn a_vault_s_chests_are_the_floor_s_and_never_a_mimic() {
    let path = "vaults/test_vault.toml";
    let vault = |legend: &str, kind: &str| {
        format!(
            "name = \"V\"\n{kind}map = '''\n#+###\n#..C#\n#####\n'''\n[legend]\n\"C\" = {legend}\n"
        )
    };
    let ok = "{ terrain = \"chest\", locked = true, trap = \"arrow\" }";
    assert!(scene("").file(path, &vault(ok, "")).load().is_ok());
    let own = "of the floor's level";
    let mimic = "{ terrain = \"floor\", chest = 1, mimic = true }";
    let outdoor = "kind = \"outdoor\"\n";
    refused_files(&[
        (path, vault("{ terrain = \"chest\", chest = 7 }", ""), own),
        (
            path,
            vault("{ terrain = \"chest\", chest = \"hutch\" }", ""),
            own,
        ),
        (path, vault(mimic, ""), "cannot place a mimic"),
        (
            path,
            vault("\"chest\"", outdoor),
            "outdoor vault cannot hold chests",
        ),
    ]);
}
