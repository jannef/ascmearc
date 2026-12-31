use super::*;
use crate::mapgen::{generate, generate_measured};
use crate::test_support::{CONTENT, scene};

/// On every branch, the stair between two floors stands on one cell of the world's grid, and
/// those drawn for a floor are far enough apart. (`floors_tests.rs` holds the floors to them.)
#[test]
fn two_floors_share_the_stair_between_them() {
    for def in CONTENT.dungeons().filter(|d| d.endless.is_none()) {
        for seed in 0..4 {
            let run = format!("{} seed {seed}", def.id);
            let id = |d| match def.portal {
                Some(_) => def.pit_level_id(1, d),
                None => def.level_id(d),
            };
            let of = |d| of_floor(&CONTENT, seed, &id(d));
            let floors: Option<Vec<Given>> = def.depths().map(of).collect();
            let floors = floors.unwrap_or_else(|| panic!("{run}: no stairs"));
            for d in def.first()..def.depth {
                let (floor, next) = (
                    &floors[(d - def.first()) as usize],
                    &floors[(d + 1 - def.first()) as usize],
                );
                // A tower's next floor is the one above.
                let (on, back) = match def.tower {
                    Some(_) => (&floor.up, &next.down),
                    None => (&floor.down, &next.up),
                };
                assert_eq!((on.len(), back.len()), (1, 1), "{run}");
                let on_grid = |d, p: Pos| {
                    let lies = def.plan(d).expect("a floor").lies();
                    Pos::new(lies.x + p.x, lies.y + p.y)
                };
                assert_eq!(
                    on_grid(d, on[0]),
                    on_grid(d + 1, back[0]),
                    "{run} floor {d}"
                );
            }
            let drawn = def.plans().all(|p| p.generator.is_given_stairs());
            let floors = &floors[(def.first_generated() - def.first()) as usize..];
            for f in floors.iter().filter(|f| drawn && !f.down.is_empty()) {
                let apart = f.up[0].chebyshev(f.down[0]);
                assert!(apart >= CONTENT.stairs_params().apart, "{run}");
            }
        }
    }
}

/// A castle no site passes for (its great spaces wider than its bailey) is a stack of open halls,
/// and they share their stairs as any two floors do.
#[test]
fn a_castle_with_no_site_shares_its_stairs() {
    let toml = "[[dungeon]]\nid = \"d\"\nname = \"D\"\ndepth = 2\n[dungeon.level]\n\
                generator = { kind = \"castle\", great_least = 60 }\nsize = [120, 48]\ndanger = 1\n\
                population = [\"rat\"]\n";
    let content = scene("").file("data/dungeons/d.toml", toml).content();
    let def = content.dungeon("d").expect("the castle");
    let on_grid = |d, p: Pos| {
        let lies = def.plan(d).expect("a floor").lies();
        Pos::new(lies.x + p.x, lies.y + p.y)
    };
    for seed in 0..4 {
        assert_eq!(castle_site(&content, seed, def), None);
        let made =
            |d| generate(&content, ("showcase", seed), &def.level_id(d), None).expect("made");
        let (on, back) = (
            made(1).way(StairsDir::Down, "d:2").expect("down"),
            made(2).way(StairsDir::Up, "d:1").expect("up"),
        );
        assert_eq!(on_grid(1, on), on_grid(2, back), "seed {seed}");
    }
}

#[test]
fn a_floor_its_stairs_can_never_suit_is_refused() {
    let branch = |head: &str, size: &str, vault: &str| {
        format!(
            "[[dungeon]]\nid = \"d\"\nname = \"D\"\n{head}\n[dungeon.level]\n\
             generator = {{ kind = \"voronoi\" }}\nsize = {size}\ndanger = 1\n\
             population = [\"rat\"]\n{vault}"
        )
    };
    let path = "data/dungeons/d.toml";
    let no_room = "no room for its stairs";
    // No two cells of so small a floor are this far apart.
    let small = branch("depth = 2", "[40, 21]", "");
    let said = scene("")
        .edit("generators", "apart = 30", "apart = 32")
        .file(path, &small)
        .refusal();
    assert!(said.contains(no_room), "{said}");
    // A vault that reaches from side to side leaves no spot for a stair.
    let (wall, row) = ("#".repeat(74), ".".repeat(72));
    let map = format!("{wall}\n#{row}+\n#{row}#\n{wall}");
    let said = scene("")
        .file(
            "vaults/wide.toml",
            &format!("name = \"W\"\nmap = \"\"\"\n{map}\n\"\"\"\n"),
        )
        .file(
            path,
            &branch("depth = 1", "[80, 15]", "vaults = [\"wide\"]"),
        )
        .refusal();
    assert!(said.contains(no_room), "{said}");
}

/// Every kind of floor of an endless branch that is given its stairs has them far enough apart,
/// its lairs too, and it is made with them; no floor has the last one's.
#[test]
fn an_endless_floor_has_stairs_of_its_own() {
    let mut last = None;
    for depth in [1, 2, 5, 10, 100] {
        let id = format!("grundleas:{depth}");
        let given = (0..10).find_map(|seed| Some((seed, of_floor(&CONTENT, seed, &id)?)));
        let (seed, given) = given.expect("a floor of rooms");
        let (up, down) = (given.up[0], given.down[0]);
        assert!(up.chebyshev(down) >= CONTENT.stairs_params().apart, "{id}");
        assert_ne!(last, Some(up), "{id}");
        last = Some(down);
        let at = ("ascmearc", seed);
        let level = generate(&CONTENT, at, &id, None).expect("made");
        assert!(level.stairs.iter().any(|s| s.pos == up), "{id}");
        let lair = CONTENT
            .dungeon("grundleas")
            .is_some_and(|d| d.boss_at(depth).is_some());
        assert_eq!(level.stairs.iter().any(|s| s.pos == down), !lair, "{id}");
    }
}

/// A floor that names four vaults is made at the first attempt, which fails without them all, and
/// soon: the search for their spots took minutes.
#[test]
fn four_named_vaults_all_stand() {
    let names = ["guard_post", "watch_fire", "kennels", "reliquary"];
    let branch = format!(
        "[[dungeon]]\nid = \"d\"\nname = \"D\"\ndepth = 2\n[dungeon.level]\n\
         generator = {{ kind = \"voronoi\" }}\nsize = [80, 21]\ndanger = 1\n\
         population = [\"rat\"]\nvaults = {names:?}"
    );
    let content = scene("").file("data/dungeons/d.toml", &branch).content();
    for seed in 0..5 {
        for id in ["d:1", "d:2"] {
            let at = ("showcase", seed);
            let (level, effort) = generate_measured(&content, at, id, Default::default());
            assert!(level.is_ok(), "{id} seed {seed}: {:?}", level.err());
            assert_eq!(effort.attempts, 1, "{id} seed {seed}");
        }
    }
}
