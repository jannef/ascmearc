//! Leavings (`leavings.rs`): laid near what a population draw and a vault's pool place, from the
//! level's stream, the same every time.

use super::*;
use crate::content::{ContentFiles, Laid, Leaving};
use crate::test_support::rig_level;

/// A webbing test type in the barrow spider's body, tagged `webber` for a vault's pool.
fn webber() -> String {
    include_str!("../../../../assets/data/creatures/barrow_spider.toml")
        .replace("id = \"barrow_spider\"", "id = \"webber\"")
        .replace("tags = [\"vermin\"]", "tags = [\"webber\"]")
}

/// The builtin content with a rooms branch of `danger` peopled by `population`, its draws dread
/// one in `one_in`, its floor stamping `vault` if given.
fn content(population: &str, danger: u8, one_in: u16, vault: Option<&str>) -> Content {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/webber.toml", &webber());
    let mut levels = String::new();
    if let Some(vault) = vault {
        files.remove_shared_vaults();
        files.insert("vaults/den.toml", vault);
        levels = "[[dungeon.levels]]\nfrom = 1\nvaults = [\"den\"]\n".into();
    }
    let branch = format!(
        "\n[[dungeon]]\nid = \"lair\"\nname = \"Lair\"\ndepth = 1\n[dungeon.level]\ngenerator = {{ kind = \"voronoi\" }}\n\
         size = [80, 40]\ndanger = {danger}\npopulation = [{population}]\n\
         dread_one_in = {one_in}\nspawn = {{ every = \"1m\", chance = 100 }}\n{levels}"
    );
    let dungeons = format!(
        "{}{branch}",
        include_str!("../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    Content::load(&files).expect("content")
}

fn floor(content: &Content, seed: u64) -> LevelTemplate {
    generate(content, ("showcase", seed), "lair:1", None).expect("the floor")
}

fn terrain_is(content: &Content, level: &LevelTemplate, p: Pos, leaving: Leaving) -> bool {
    content.leaving(leaving) == Some(Laid::Terrain(level.terrain[p]))
}

/// Every draw dread: the basilisks, with hobgoblins for the statues to be of.
fn basilisks() -> Content {
    content("\"basilisk\", \"hobgoblin_legionnaire\"", 16, 1, None)
}

/// The basilisks' floor from the first seed that lays statues.
fn with_statues(content: &Content) -> LevelTemplate {
    rig_level(content, ("showcase", "lair:1"), None, |_, l| {
        !l.statues.is_empty()
    })
    .1
}

fn basilisks_on(content: &Content, level: &LevelTemplate) -> Vec<Pos> {
    let basilisk = content.creature_id("basilisk").expect("basilisk");
    (level.creatures.iter())
        .filter(|c| c.creature == basilisk)
        .map(|c| c.pos)
        .collect()
}

#[test]
fn with_every_draw_dread_basilisks_are_drawn() {
    let content = basilisks();
    assert!(!basilisks_on(&content, &floor(&content, 1)).is_empty());
}

#[test]
fn a_statue_is_of_a_nobody_of_the_floor_s_holding_nothing() {
    let content = basilisks();
    let legionnaire = content
        .creature_id("hobgoblin_legionnaire")
        .expect("a type");
    let level = with_statues(&content);
    for (&p, statue) in &level.statues {
        assert!(terrain_is(&content, &level, p, Leaving::Statue), "{p}");
        assert_eq!(statue.of, legionnaire, "a nobody of the floor's");
        assert!(statue.holds.is_empty(), "holding nothing");
    }
}

#[test]
fn a_statue_stands_near_a_basilisk_where_it_cuts_no_way() {
    let content = basilisks();
    let level = with_statues(&content);
    let basilisks = basilisks_on(&content, &level);
    for &p in level.statues.keys() {
        let near = basilisks.iter().any(|b| b.chebyshev(p) <= leavings::NEAR);
        assert!(near, "the statue at {p} is near a basilisk");
        // It cuts no way: open ground all about it.
        for d in Dir::ALL {
            let def = content.terrain(level.terrain[p.step(d)]);
            assert!(def.walkable, "beside the statue at {p}");
        }
        assert!(!level.creatures.iter().any(|c| c.pos == p));
    }
}

#[test]
fn a_floor_with_leavings_is_the_same_every_time() {
    let content = basilisks();
    let (seed, level) = rig_level(&content, ("showcase", "lair:1"), None, |_, l| {
        !l.statues.is_empty()
    });
    assert_eq!(level, floor(&content, seed));
}

/// Whether a creature on `level` whose type leaves `leaving` stands within reach of `p`.
fn left_by_one_near(content: &Content, level: &LevelTemplate, p: Pos, leaving: Leaving) -> bool {
    (level.creatures.iter()).any(|c| {
        content.creature(c.creature).leavings.contains(&leaving)
            && c.pos.chebyshev(p) <= leavings::NEAR
    })
}

#[test]
fn every_leaving_lies_near_one_that_leaves_it() {
    let content = content("\"kobold\"", 3, 100, None);
    for seed in 1..=6 {
        let level = floor(&content, seed);
        for (p, t) in level.terrain.iter() {
            if let Some(leaving) = content.leaving_terrain(*t) {
                assert!(
                    left_by_one_near(&content, &level, p, leaving),
                    "seed {seed}: {p}"
                );
            }
        }
    }
}

#[test]
fn a_vault_s_pool_leaves_its_webs_about_it() {
    let vault = "name = \"Den\"\nmap = '''\n#########\n#.......#\n#..mmm..#\n#.......#\n\
                 #.......#\n####+####\n'''\n[legend]\n\"m\" = { terrain = \"floor\", monsters = \
                 { pool = \"webber\", count = 3 } }\n";
    let content = content("\"kobold\"", 3, 100, Some(vault));
    let webber = content.creature_id("webber").expect("webber");
    let webbers = |l: &LevelTemplate| -> Vec<Pos> {
        (l.creatures.iter())
            .filter(|c| c.creature == webber)
            .map(|c| c.pos)
            .collect()
    };
    // The kobolds leave nothing: every web is the pool's.
    let (_, level) = rig_level(&content, ("showcase", "lair:1"), None, |_, l| {
        !webbers(l).is_empty()
    });
    let webs: Vec<Pos> = (level.terrain.iter())
        .filter(|(p, _)| terrain_is(&content, &level, *p, Leaving::Web))
        .map(|(p, _)| p)
        .collect();
    // Two to four about each webber.
    assert!(webs.len() >= 2, "{webs:?}");
    for p in webs {
        let near = webbers(&level)
            .iter()
            .any(|w| w.chebyshev(p) <= leavings::NEAR);
        assert!(near, "{p}");
    }
}
