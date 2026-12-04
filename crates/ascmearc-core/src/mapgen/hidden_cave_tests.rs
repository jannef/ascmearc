//! Hidden caves (`hidden_cave.rs`, #2688; docs/design/level-generators.md §9): never reached from
//! the `<` without breaking a wall and reached once the breach is broken, the breach sound, only
//! the dead inside, the floor's own cells the same as without them, the vein that leads there, a
//! snapshot of a floor with a chain (in play: `world/fixtures/hidden_cave_tests.rs`).

use super::tests::describe_in;
use super::*;
use crate::content::{ContentFiles, breach_fault};
use proptest::prelude::*;
use std::sync::LazyLock;

/// The built-in content plus a caves branch and a tunnels branch whose every floor has hidden
/// caves (`chance`), chains as often as `system` says, with a danger the dead fit under.
pub(crate) fn fixture(chance: u32, system: u32) -> Content {
    let mut files = ContentFiles::builtin();
    let hidden = format!(
        "hidden_caves = {{ chance = {chance}, count = [1, 2], size = [12, 60], system = {system}, \
         tip_weight = 3 }}"
    );
    let fixture = format!(
        "\n[[dungeon]]\nid = \"fixture_hollow\"\ndepth = 3\n[dungeon.level]\n\
         generator = {{ kind = \"caves\", {hidden} }}\nsize = [100, 40]\n\
         danger = 9\npopulation = [\"rat\"]\npopulation_count = 0\nspawn = {{ chance = 0 }}\n\
         [[dungeon.levels]]\nfrom = 2\ngenerator = {{ kind = \"tunnels\", {hidden} }}\n\
         size = [120, 60]\n"
    );
    let mut once = Some(fixture);
    files.edit_table("dungeons", |text| {
        format!("{text}{}", once.take().unwrap_or_default())
    });
    files.insert(
        "scenarios/test_hollow.toml",
        "name = \"T\"\nstart_level = \"fixture_hollow:1\"\n",
    );
    Content::load(&files).expect("fixture content")
}

static HOLLOW: LazyLock<Content> = LazyLock::new(|| fixture(100, 50));
static SOLID: LazyLock<Content> = LazyLock::new(|| fixture(0, 50));

fn floor(content: &Content, id: &str, seed: u64) -> LevelTemplate {
    generate(content, ("showcase", seed), id, None).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// The level's hidden caves.
fn caves<'a>(content: &Content, level: &'a LevelTemplate) -> Vec<&'a SpecialRoom> {
    (level.rooms.iter())
        .filter(|r| content.room_effect(r.effect).cave.is_some())
        .collect()
}

/// The cells reached from the `<` (as `connect::validate` reaches them).
fn reached(content: &Content, level: &LevelTemplate) -> Grid<bool> {
    let terrain = &level.terrain;
    let passable = |p: Pos| {
        level.secrets.contains_key(&p)
            || terrain.get(p).is_some_and(|t| {
                let def = content.terrain(*t);
                def.walkable || def.is_closed_door()
            })
    };
    let up = level.player_start.expect("a start");
    connect::flood(terrain.width(), terrain.height(), up, passable)
}

/// Checks every rule of a floor's hidden caves (the module docs); returns how many it has.
fn check(content: &Content, level: &LevelTemplate) -> usize {
    assert!(connect::validate(level, content).is_ok(), "{}", level.id);
    let caves = caves(content, level);
    let reach = reached(content, level);
    let walkable = |l: &LevelTemplate, p: Pos| content.terrain(l.terrain[p]).walkable;
    for room in &caves {
        let breach = room.breach.expect("a breach");
        assert!(
            breach_fault(&level.terrain, content, room, breach, |p| reach[p]).is_none(),
            "{}: breach {breach}",
            level.id
        );
        let floor: Vec<Pos> = (room.cells().into_iter())
            .filter(|&p| walkable(level, p))
            .collect();
        // Its light crystals stand on its floor too.
        let crystal = |p: &Pos| content.terrain(level.terrain[*p]).id == "crystal";
        let crystals = room.cells().iter().filter(|p| crystal(p)).count();
        assert!(
            floor.len() + crystals >= 12,
            "{}: {} cells",
            level.id,
            floor.len()
        );
        assert!(
            floor.iter().all(|&p| !reach[p]),
            "{}: reached without breaking a wall",
            level.id
        );
        // No cell of it beside (eight ways) open ground outside it.
        for &p in &floor {
            for d in Dir::ALL {
                let q = p.step(d);
                assert!(
                    room.contains(q) || !walkable(level, q),
                    "{}: {p} opens",
                    level.id
                );
            }
        }
        // Broken, the breach lets the player in to every cell.
        let mut broken = level.clone();
        broken.terrain[breach] = broken.floor.expect("a floor");
        let reach = reached(content, &broken);
        assert!(
            floor.iter().all(|&p| reach[p]),
            "{}: not all reached",
            level.id
        );
        // Only its dead inside, of the effect's types, at or under the floor's danger.
        let dwellers = content
            .room_effect(room.effect)
            .dwellers
            .as_ref()
            .expect("dead");
        // (A mimic in its chest's place is the chest's.)
        let inside = |c: &&CreatureSpawn| room.contains(c.pos) && !content.is_mimic(c.creature);
        for c in level.creatures.iter().filter(inside) {
            assert!(
                dwellers.types.iter().any(|(t, _)| *t == c.creature),
                "{}: {} inside",
                level.id,
                content.creature(c.creature).id
            );
            assert!(content.creature(c.creature).level <= 9);
        }
        // Nothing the level needs inside, and no trap.
        assert!(!level.stairs.iter().any(|s| room.contains(s.pos)));
        assert!(!level.traps.keys().any(|p| room.contains(*p)));
    }
    caves.len()
}

#[test]
fn caves_and_tunnels_floors_get_them_by_their_chance() {
    let mut found = 0;
    for seed in 0..12 {
        for id in ["fixture_hollow:1", "fixture_hollow:2"] {
            found += check(&HOLLOW, &floor(&HOLLOW, id, seed));
            assert_eq!(check(&SOLID, &floor(&SOLID, id, seed)), 0);
        }
    }
    assert!(found >= 12, "{found} caves on 24 floors");
}

#[test]
fn the_floor_is_its_own_self_without_them() {
    for seed in 0..8 {
        for id in ["fixture_hollow:1", "fixture_hollow:2"] {
            let (hollow, solid) = (floor(&HOLLOW, id, seed), floor(&SOLID, id, seed));
            let caves = caves(&HOLLOW, &hollow);
            let inside = |p: Pos| caves.iter().any(|r| r.contains(p));
            let walkable =
                |c: &Content, l: &LevelTemplate, p: Pos| c.terrain(l.terrain[p]).walkable;
            for (p, _) in hollow.terrain.iter().filter(|(p, _)| !inside(*p)) {
                assert_eq!(
                    walkable(&HOLLOW, &hollow, p),
                    walkable(&SOLID, &solid, p),
                    "{id} seed {seed}: {p}"
                );
            }
            assert_eq!(hollow.stairs, solid.stairs);
            // The floor's own creatures are the same, the dead come after them.
            let own: Vec<_> = (hollow.creatures.iter())
                .filter(|c| !inside(c.pos))
                .map(|c| (c.creature, c.pos))
                .collect();
            let before: Vec<_> = solid
                .creatures
                .iter()
                .map(|c| (c.creature, c.pos))
                .collect();
            assert_eq!(own, before, "{id} seed {seed}");
        }
    }
}

#[test]
fn a_vein_leads_to_the_breach() {
    let mining = HOLLOW.mining().expect("mining rules");
    let mut led = 0;
    for seed in 0..12 {
        let level = floor(&HOLLOW, "fixture_hollow:1", seed);
        for room in caves(&HOLLOW, &level) {
            let breach = room.breach.expect("a breach");
            let ore = |p: Pos| mining.vein_of(level.terrain[p]).is_some();
            assert!(!ore(breach), "the breach never holds ore");
            if CARDINALS.iter().any(|d| ore(breach.step(*d))) {
                led += 1;
            }
        }
    }
    assert!(led > 0, "no vein beside a breach");
}

#[test]
fn chains_hold_a_chest_in_their_last_pocket_and_finds_inside() {
    let chained = fixture(100, 100);
    let shut = chained
        .chest_terrain(crate::chest::ChestState::Shut)
        .expect("chests");
    let (mut chests, mut finds) = (0, 0);
    for seed in 0..8 {
        let level = floor(&chained, "fixture_hollow:1", seed);
        check(&chained, &level);
        for room in caves(&chained, &level) {
            let cells = room.cells();
            chests += cells.iter().filter(|p| level.terrain[**p] == shut).count();
            chests += (level.creatures.iter())
                .filter(|c| room.contains(c.pos) && chained.is_mimic(c.creature))
                .count();
            finds += cells
                .iter()
                .filter(|p| level.objects.contains_key(p))
                .count();
        }
    }
    assert!(chests > 0 && finds > 0, "{chests} chests, {finds} finds");
}

#[test]
fn hidden_cave_snapshot() {
    let chained = fixture(100, 100);
    let level = floor(&chained, "fixture_hollow:1", 3);
    assert!(!caves(&chained, &level).is_empty());
    insta::assert_snapshot!("hidden_cave_100x40", describe_in(&chained, &level));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// Every floor with hidden caves keeps their rules and is the same when made twice.
    #[test]
    fn every_floor_with_hidden_caves_keeps_their_rules(seed: u64, depth in 1u32..=3) {
        let id = format!("fixture_hollow:{depth}");
        let level = floor(&HOLLOW, &id, seed);
        check(&HOLLOW, &level);
        prop_assert_eq!(
            describe_in(&HOLLOW, &level),
            describe_in(&HOLLOW, &floor(&HOLLOW, &id, seed))
        );
    }
}
