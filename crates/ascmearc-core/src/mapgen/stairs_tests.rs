use super::*;
use crate::content::StairsDir;
use crate::mapgen::{generate, generate_measured};
use crate::test_support::{CONTENT, scene};

/// A branch of the kind, and its folder.
const BRANCH: &str = "pushed_rooms";

/// The stair between two floors stands at the same cell of both, a floor's own are far enough
/// apart, and the floors are made with them; the last floor leads nowhere.
#[test]
fn two_floors_share_the_stair_between_them() {
    let def = CONTENT.dungeon(BRANCH).expect("the branch");
    for seed in 0..20 {
        let floors: Vec<Given> = (1..=def.depth)
            .map(|d| of_floor(&CONTENT, seed, &def.level_id(d)).expect("given"))
            .collect();
        for (above, below) in floors.iter().zip(&floors[1..]) {
            assert_eq!(above.down, below.up, "seed {seed}");
            let apart = above.up[0].chebyshev(above.down[0]);
            assert!(apart >= CONTENT.stairs_params().apart, "seed {seed}");
        }
        assert_eq!(floors.last().expect("a floor").down, []);
    }
    let first = of_floor(&CONTENT, 1, "pushed_rooms:1").expect("given");
    let level = generate(&CONTENT, ("showcase", 1), "pushed_rooms:1", None).expect("made");
    let at = |dir| (level.stairs.iter()).find(|s| s.dir == dir).map(|s| s.pos);
    assert_eq!(at(StairsDir::Up), Some(first.up[0]));
    assert_eq!(at(StairsDir::Down), Some(first.down[0]));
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
    let names = ["guard_post", "ossuary", "kennels", "reliquary"];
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
