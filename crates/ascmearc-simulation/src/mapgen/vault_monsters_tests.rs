//! A vault's monster pools: who comes, where, and what is refused.
//! How they stand with the spawner's cap: `world/creatures/spawn_tests.rs`.

use super::*;
use crate::content::Turn;
use crate::object::Stack;
use crate::test_support::{Scene, refused_by, refused_files, rig_level, scene, stamps};
use std::collections::BTreeSet;
use std::sync::Arc;

/// A hall behind a door: twelve marked cells, its pool from `legend`.
fn vault_file(legend: &str) -> String {
    format!(
        "name = \"Crowd\"\nmap = '''\n########\n#mmmmmm#\n#......#\n#mmmmmm#\n####+###\n'''\n\
         [legend]\n\"m\" = {{ terrain = \"floor\", {legend} }}\n"
    )
}

/// The branch's one floor stamps the vault for certain.
const NAMED: &str = "[[dungeon.levels]]\nfrom = 1\nvaults = [\"crowd\"]\n";

/// A rooms branch of one floor of `danger` that stamps the vault above.
fn content_with(legend: &str, danger: u8) -> Arc<Content> {
    crowded(&vault_file(legend), danger, NAMED).content()
}

/// [`content_with`] for a whole vault file, with `levels` the branch's `[[dungeon.levels]]`: none,
/// and the vault is drawn at random, turned. No other vault has a pool: three plain ones keep it
/// company, so that the phase a floor offers (one vault in four, `spaced_vaults`) may hold it.
fn crowded(vault: &str, danger: u8, levels: &str) -> Scene {
    let plain = "name = \"Plain\"\nmap = '''\n##+##\n#...#\n#####\n'''\n";
    let branch = format!(
        "[[dungeon]]\nid = \"crowded\"\nname = \"Crowded\"\ndepth = 1\n[dungeon.level]\n\
         generator = {{ kind = \"voronoi\" }}\nsize = [80, 40]\ndanger = {danger}\n\
         population = [\"kobold\", \"rat\"]\npopulation_count = 25\n\
         spawn = {{ every = \"1m\", chance = 100 }}\n{levels}"
    );
    (scene("").without_shared_vaults())
        .file("vaults/plain_a.toml", plain)
        .file("vaults/plain_b.toml", plain)
        .file("vaults/plain_c.toml", plain)
        .file("vaults/crowd.toml", vault)
        .file("data/dungeons/crowded.toml", &branch)
}

fn floor(content: &Content, seed: u64) -> LevelTemplate {
    generate(content, ("showcase", seed), "crowded:1", None).expect("the floor")
}

/// The spawns of the floor's vault pool, by the cells the floor says stand outside the cap.
fn drawn(level: &LevelTemplate) -> Vec<&CreatureSpawn> {
    (level.creatures.iter())
        .filter(|c| level.outside_cap.contains(&c.pos))
        .collect()
}

/// The draws of a goblin pool of ten at danger 5 on the floors of two seeds.
fn goblins() -> (Arc<Content>, Vec<LevelTemplate>) {
    let content = content_with("monsters = { pool = \"goblin\", count = 10 }", 5);
    let floors = (1..=2).map(|seed| floor(&content, seed)).collect();
    (content, floors)
}

#[test]
fn a_tag_pool_draws_its_count_each_on_a_cell_of_its_own() {
    let (_, floors) = goblins();
    for level in &floors {
        let spawns = drawn(level);
        assert_eq!(spawns.len(), 10);
        let cells: BTreeSet<Pos> = spawns.iter().map(|s| s.pos).collect();
        assert_eq!(cells.len(), 10, "a cell each");
    }
}

#[test]
fn a_tag_pool_draws_only_its_tribe_never_a_unique_at_the_floor_s_danger() {
    let (content, floors) = goblins();
    for level in &floors {
        for spawn in drawn(level) {
            let def = content.creature(spawn.creature);
            assert!(content.kind_is(spawn.creature, "goblin"), "{}", def.id);
            assert!(!def.unique, "{}", def.id);
            // At the danger, or an exploding step deeper as any draw may be.
            assert!(def.level <= 5 + 6, "{} at danger 5", def.id);
        }
    }
}

/// The dead a branch lists stand among the undead of a vault, at its danger, and never among the
/// tribe they were of.
#[test]
fn a_tag_pool_draws_the_templated_creatures_a_branch_lists() {
    let vault = |tag: &str| {
        let pool = format!("monsters = {{ pool = \"{tag}\", count = 12 }}");
        let listing = "[[dungeon]]\nid = \"mound\"\nname = \"Mound\"\ndepth = 1\n\
             [dungeon.level]\ngenerator = { kind = \"voronoi\" }\nsize = [80, 21]\n\
             danger = 2\npopulation = [\"kobold+zombie\"]\n";
        let content = (crowded(&vault_file(&pool), 2, NAMED))
            .file("data/dungeons/mound.toml", listing)
            .content();
        let dead = content.creature_id("kobold+zombie").expect("the zombie");
        let floors: Vec<_> = (1..=8).map(|seed| floor(&content, seed)).collect();
        let all: Vec<_> = floors.iter().flat_map(drawn).map(|s| s.creature).collect();
        assert!(all.len() > 12, "{tag}: they came");
        all.contains(&dead)
    };
    assert!(vault("undead"));
    assert!(!vault("kobold"));
}

#[test]
fn a_pool_s_draws_are_armed_with_the_rest() {
    let (_, floors) = goblins();
    for level in &floors {
        assert!(drawn(level).iter().all(|s| !s.rolls_gear));
    }
}

#[test]
fn the_level_pool_draws_from_the_floor_s_population_and_its_strays() {
    let content = content_with("monsters = { pool = \"level\" }", 3);
    let (_, _, spawning) = content.spawning("crowded:1").expect("spawning");
    let level = floor(&content, 1);
    // Without a count every marked cell gets one.
    let spawns = drawn(&level);
    assert_eq!(spawns.len(), 12);
    for spawn in spawns {
        let c = spawn.creature;
        let id = &content.creature(c).id;
        assert!(
            spawning.population.contains(&c) || spawning.generic.contains(&c),
            "{id}"
        );
    }
}

#[test]
fn they_come_on_top_of_the_population_which_keeps_off_their_cells() {
    let content = content_with("monsters = { pool = \"level\", count = 4 }", 3);
    for seed in 1..=8 {
        let level = floor(&content, seed);
        assert_eq!(drawn(&level).len(), 4, "seed {seed}");
        // The population's count stands (the generator's own patrols come on top of it too).
        assert!(level.creatures.len() >= 25 + 4, "seed {seed}");
        let cells: BTreeSet<Pos> = level.creatures.iter().map(|c| c.pos).collect();
        assert_eq!(
            cells.len(),
            level.creatures.len(),
            "seed {seed}: no cell twice"
        );
    }
}

#[test]
fn a_tribe_with_nothing_at_the_danger_leaves_the_cells_bare_and_nothing_else_moves() {
    // Trolls are far deeper than danger 1; the floor stands as it would.
    let trolls = content_with("monsters = { pool = \"troll\", count = 5 }", 1);
    let goblins = content_with("monsters = { pool = \"goblin\", count = 5 }", 1);
    let bare = |level: &LevelTemplate| {
        (
            level.terrain.clone(),
            level.traps.len(),
            level.objects.len(),
        )
    };
    for seed in 1..=4 {
        let (t, g) = (floor(&trolls, seed), floor(&goblins, seed));
        assert_eq!(drawn(&t).len(), 0, "seed {seed}");
        assert_eq!(bare(&t), bare(&g), "seed {seed}");
    }
}

/// A tag no type that may be drawn carries brings no one, and a count beyond the cells brings as
/// many as they hold: the data author's choice.
#[test]
fn a_pool_of_nobody_or_of_too_many_loads() {
    for pool in ["[\"goblin\", \"nobody\"]", "\"level\", count = 13"] {
        content_with(&format!("monsters = {{ pool = {pool} }}"), 3);
    }
}

#[test]
fn a_bad_pool_is_refused() {
    let load = |fields: &str| crowded(&vault_file(fields), 3, NAMED).load();
    let level = "monsters = { pool = \"level\" }";
    refused_by(
        load,
        &[
            (
                "monsters = { pool = [\"level\", \"goblin\"] }",
                "stands alone",
            ),
            ("monsters = { pool = \"level\", count = 0 }", "at least 1"),
            ("monsters = { pool = \"level\", extra = 1 }", "extra"),
            (&format!("{level}, creature = \"kobold\""), "holds no"),
            (&format!("{level}, trap = \"spear\""), "holds no"),
        ],
    );
}

#[test]
fn only_a_dungeon_vault_draws_monsters() {
    let floor = |terrain: &str| {
        format!(
            "map = '''\n...\n.m.\n...\n'''\n[legend]\n\".\" = \"{terrain}\"\n\
             \"m\" = {{ terrain = \"{terrain}\", monsters = {{ pool = \"level\" }} }}\n"
        )
    };
    let open = format!(
        "name = \"Open\"\nkind = \"outdoor\"\n{}",
        floor("flagstones")
    );
    let level = format!("name = \"Pooled\"\n{}", floor("floor"));
    refused_files(&[
        // The local areas have no danger.
        ("vaults/open.toml", open, "no danger"),
        ("levels/pooled.toml", level, "only in vaults"),
    ]);
}

/// A crowd in a hall before a locked store room, `legend` on its ten pool cells (`m`); the brass
/// key opens it.
fn treasury(legend: &str) -> String {
    format!(
        "name = \"Treasury\"\nmap = '''\n#########\n#mmmmm#.#\n#.....L.#\n#mmmmm#.#\n\
         ####+####\n'''\n[legend]\n\"m\" = {{ terrain = \"floor\", {legend} }}\n\
         \"L\" = {{ terrain = \"door_closed\", lock = \"guard_post\" }}\n"
    )
}

fn holds_key(content: &Content, stacks: &[Stack]) -> bool {
    (stacks.iter()).any(|s| content.object(s.object).id == "brass_key")
}

#[test]
fn a_sleeping_pool_places_every_draw_asleep() {
    let legend =
        "monsters = { pool = \"goblin\", count = 10 }, status = [\"asleep\", \"weakened*2\"]";
    let content = content_with(legend, 5);
    let asleep = content.status_id("asleep").expect("asleep");
    let weakened = content.status_id("weakened").expect("weakened");
    for seed in 1..=6 {
        let level = floor(&content, seed);
        let spawns = drawn(&level);
        assert_eq!(spawns.len(), 10, "seed {seed}");
        for spawn in spawns {
            assert_eq!(
                spawn.status,
                vec![(asleep, 1), (weakened, 2)],
                "seed {seed}"
            );
        }
        // The floor's own population sleeps no more than it did.
        let others = (level.creatures.iter()).filter(|c| !level.outside_cap.contains(&c.pos));
        assert!(
            others.into_iter().all(|c| c.status.is_empty()),
            "seed {seed}"
        );
    }
}

/// A goblin pool of four, one carrying the brass key.
fn key_bearers() -> Arc<Content> {
    let legend = "monsters = { pool = \"goblin\", count = 4 }, carry = [\"brass_key\"]";
    crowded(&treasury(legend), 5, NAMED).content()
}

#[test]
fn a_pool_s_key_is_carried_by_exactly_one_draw() {
    let content = key_bearers();
    let level = floor(&content, 1);
    let spawns = drawn(&level);
    assert_eq!(spawns.len(), 4);
    let bearers = (spawns.iter()).filter(|s| holds_key(&content, &s.carry));
    assert_eq!(bearers.count(), 1, "one key-bearer");
    let lying = level.objects.values().any(|pile| holds_key(&content, pile));
    assert!(!lying, "the key is carried, not laid");
}

#[test]
fn a_key_bearer_s_rolled_gear_comes_before_its_key() {
    let content = key_bearers();
    let bearer = |l: &LevelTemplate| -> Option<Vec<Stack>> {
        (drawn(l).into_iter())
            .find(|s| holds_key(&content, &s.carry))
            .map(|s| s.carry.clone())
    };
    let (_, level) = rig_level(&content, ("showcase", "crowded:1"), None, |_, l| {
        bearer(l).is_some_and(|carry| carry.len() > 1)
    });
    let carry = bearer(&level).expect("a key-bearer");
    assert!(holds_key(&content, &carry[carry.len() - 1..]));
    assert!(!holds_key(&content, &carry[..carry.len() - 1]));
}

#[test]
fn a_key_no_draw_carries_lies_on_the_pool_s_first_cell() {
    // Trolls are far deeper than danger 1: nobody is drawn.
    let legend = "monsters = { pool = \"troll\", count = 4 }, carry = [\"brass_key\"]";
    let content = crowded(&treasury(legend), 1, NAMED).content();
    for seed in 1..=4 {
        let level = floor(&content, seed);
        assert!(drawn(&level).is_empty(), "seed {seed}");
        let piles = (level.objects.values()).filter(|pile| holds_key(&content, pile));
        assert_eq!(piles.count(), 1, "seed {seed}: the key lies");
    }
}

#[test]
fn a_pool_s_route_is_walked_by_every_draw_and_turns_with_the_vault() {
    // Drawn at random (only here: `dungeons`), so it comes turned.
    let vault = "name = \"Hall\"\ndungeons = [\"crowded\"]\n\
         map = '''\n########\n#mmmmmm#\n#......#\n###+####\n'''\n\
         [legend]\n\"m\" = { terrain = \"floor\", monsters = { pool = \"goblin\", count = 4 }, \
         route = \"S1 N1\" }\n";
    let content = crowded(vault, 5, "").content();
    let way = |turn: Turn| vec![turn.dir(Dir::S), turn.dir(Dir::N)];
    let hall = content.vault("crowd").expect("the hall");
    // The vault itself, every way it may lie.
    for turn in Turn::ALL {
        assert_eq!(hall.turned(turn).template.monsters[0].route, way(turn));
    }
    // A floor it lies on turned: every draw walks the route turned with it.
    let turned = |l: &LevelTemplate| -> Option<Turn> {
        let found = stamps(l, hall);
        (found.len() == 1).then(|| found[0].1)
    };
    let (_, level) = rig_level(&content, ("showcase", "crowded:1"), None, |_, l| {
        !drawn(l).is_empty() && turned(l).is_some_and(|t| t != Turn::NONE)
    });
    let turn = turned(&level).expect("the hall lies one way");
    let spawns = drawn(&level);
    assert_eq!(spawns.len(), 4);
    for spawn in spawns {
        assert_eq!(spawn.route, way(turn));
        let step = spawn.pos.step(spawn.route[0]);
        assert!(content.terrain(level.terrain[step]).walkable);
    }
}

#[test]
fn no_hidden_trap_lies_on_a_route_a_pool_s_map_writes() {
    // Every cell drawn (no `count`), walking a written route, on a floor thick with traps: the
    // draws come after the traps, so `hide_traps` keeps off the route from every marked cell.
    let vault = "name = \"Hall\"\nmap = '''\n########\n#mmmmmm#\n#......#\n###+####\n'''\n\
         [legend]\n\"m\" = { terrain = \"floor\", monsters = { pool = \"goblin\" }, \
         route = \"S1 N1\" }\n";
    let levels = "traps = [\"pit\"]\ntraps_per_level = [400, 400]\n\
                  [[dungeon.levels]]\nfrom = 1\nvaults = [\"crowd\"]\n";
    let content = crowded(vault, 5, levels).content();
    let (_, level) = rig_level(&content, ("showcase", "crowded:1"), None, |_, l| {
        !drawn(l).is_empty()
    });
    let spawns = drawn(&level);
    assert!(level.traps.len() > 100, "a floor thick with traps");
    assert_eq!(spawns.len(), 6, "no trap on a marked cell");
    for spawn in spawns {
        let mut p = spawn.pos;
        for dir in &spawn.route {
            p = p.step(*dir);
            assert!(!level.traps.contains_key(&p), "a trap at {p}");
        }
    }
}

#[test]
fn a_pool_s_status_carry_and_route_are_checked_as_a_placed_creature_s() {
    let rows = [
        // From the cells of the far row the walk leaves the floor; from any it must come back.
        (
            "monsters = { pool = \"goblin\" }, route = \"S1 N1\"",
            "leaves walkable",
        ),
        (
            "monsters = { pool = \"goblin\" }, route = \"S1\"",
            "loop back",
        ),
        (
            "monsters = { pool = \"goblin\" }, route = \"Q2\"",
            "legend `m`",
        ),
        (
            "monsters = { pool = \"goblin\" }, status = [\"nothing\"]",
            "unknown status",
        ),
        (
            "monsters = { pool = \"goblin\" }, carry = [\"nothing\"]",
            "carry",
        ),
        // A faction is not yet a pool's (F6), and its draws roll their own arms.
        (
            "monsters = { pool = \"goblin\" }, faction = \"peaceful\"",
            "not a faction",
        ),
        (
            "monsters = { pool = \"goblin\" }, wield = [\"dagger\"]",
            "not a faction",
        ),
    ];
    refused_by(
        |fields| crowded(&vault_file(fields), 3, NAMED).load(),
        &rows,
    );
}
