//! Where the built-in levels and vaults put their torches (#2508): a torch stand (`sconce`) stands
//! before a wall or in the open, and one in a wall line is a wall torch (`wall_sconce`), which
//! stops sight, light, and sound as its wall does (#2503).

use super::LevelTemplate;
use crate::geom::Pos;
use crate::test_support::builtin;

/// Each torch stand of `template` with a wall or a door on two opposite sides, as
/// `"<level> (x, y)"`. A door counts as wall, open or shut: an open door shows only what its
/// doorway shows, and a torch stand beside it would show more.
fn stands_in_a_wall_line(template: &LevelTemplate, out: &mut Vec<String>) {
    let content = builtin();
    let sconce = content.terrain_id("sconce").expect("a torch stand");
    let grid = &template.terrain;
    let walled = |p: Pos| {
        grid.get(p).is_some_and(|&t| {
            let def = content.terrain(t);
            !def.transparent || def.opens_to.is_some() || def.closes_to.is_some()
        })
    };
    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let p = Pos::new(x, y);
            if grid[p] != sconce {
                continue;
            }
            let side = |dx: i32, dy: i32| walled(Pos::new(x + dx, y + dy));
            if (side(-1, 0) && side(1, 0)) || (side(0, -1) && side(0, 1)) {
                out.push(format!("{} {p}", template.id));
            }
        }
    }
}

#[test]
fn no_torch_stand_stands_in_a_wall_line() {
    let content = builtin();
    let mut found = Vec::new();
    for template in content.levels() {
        stands_in_a_wall_line(template, &mut found);
    }
    for vault in content.vaults() {
        stands_in_a_wall_line(&vault.template, &mut found);
    }
    assert!(
        found.is_empty(),
        "torch stands in a wall line, to be wall torches (`wall_sconce`): {found:?}"
    );
}

#[test]
fn the_check_sees_a_torch_stand_between_a_wall_and_a_door() {
    // Cēaptūn's inn: `WWŧ'ŧWW`, wall torches beside an open door. As torch stands, all four.
    let content = builtin();
    let mut inn = content.level("ceaptun").expect("Cēaptūn").clone();
    let sconce = content.terrain_id("sconce").expect("a torch stand");
    let torches = [(24, 9), (26, 9), (38, 9), (40, 9)].map(|(x, y)| Pos::new(x, y));
    for p in torches {
        inn.terrain[p] = sconce;
    }
    let mut found = Vec::new();
    stands_in_a_wall_line(&inn, &mut found);
    let want: Vec<_> = torches.iter().map(|p| format!("ceaptun {p}")).collect();
    assert_eq!(found, want);
}
