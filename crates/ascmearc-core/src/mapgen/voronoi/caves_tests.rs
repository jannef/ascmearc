//! What a floor of caves grown from regions is by construction, whatever the seed, the size, and
//! the stairs it is given.

use super::*;
use crate::content::{Generator, Growth, Vault};
use crate::mapgen::Palette;
use crate::mapgen::one_way_tests::{PILLAR, holes_of};
use crate::mapgen::voronoi::tests::{faults, sound};
use crate::test_support::CONTENT;

/// The least size of a caves floor, and the largest.
const SIZES: [(i32, i32); 3] = [(60, 30), (100, 40), (120, 60)];

/// The settings of every such floor the game has, halls, and a warren in every style, two
/// hand-made rooms on each whenever they fit.
fn settings() -> Vec<CavesParams> {
    let shipped = (CONTENT.dungeons().flat_map(|d| d.plans())).filter_map(|p| match &p.generator {
        Generator::Caves(p) if p.growth == Growth::Regions => Some(p.clone()),
        _ => None,
    });
    let mut all: Vec<CavesParams> = Vec::new();
    for p in shipped {
        if !all.contains(&p) {
            all.push(p);
        }
    }
    let of = |cover, sizes: &[(u32, (i32, i32))], pull, loops| CavesParams {
        cover,
        sizes: sizes.to_vec(),
        pull,
        loops,
        ..all[0].clone()
    };
    let halls = of(70, &[(1, (230, 430)), (1, (80, 140))], 35, 60);
    let warren = of(25, &[(1, (12, 40))], 90, 0);
    all.push(halls);
    all.extend(CONTENT.cave_styles().map(|style| CavesParams {
        styles: vec![(1, style)],
        ..warren.clone()
    }));
    for p in &mut all {
        (p.vault_chance, p.second_vault_chance) = (100, 100);
    }
    all
}

fn fault(size: (i32, i32), given: &Given, p: &CavesParams, seed: u64) -> Result<(), String> {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let def = (CONTENT.dungeons())
        .find(|d| d.plans().any(|p| p.generator.is_given_stairs()))
        .expect("a branch");
    let odds = def.room_odds(1).expect("odds");
    let vaults: Vec<&Vault> = (CONTENT.vaults().iter())
        .filter(|v| !v.pinned && v.stamps_on(def, 1))
        .collect();
    let needs = Needs {
        down: !given.down.is_empty(),
        creatures: &[],
        key: None,
        vaults: &[],
        seals: [0, 0],
    };
    let blank = Canvas::new(&CONTENT, pal, (odds, None), vaults, size);
    let rng = || Rng::map(seed, "caves", 0);

    let mut laid = blank.clone();
    let (rock, _) = lay_out(&mut laid, &mut rng(), (needs, given), p).ok_or("not laid out")?;
    if let Some(cave) =
        (rock.caves.iter()).find(|c| rock.cave[c.first] == NOBODY && !c.links.is_empty())
    {
        return Err(format!("no cave at {}", cave.first));
    }
    for (q, &a) in rock.cave.iter().filter(|(_, c)| **c != NOBODY) {
        for b in Dir::ALL.map(|d| rock.cave.get(q.step(d)).copied().unwrap_or(NOBODY)) {
            let pair = (usize::from(a.min(b)), usize::from(a.max(b)));
            if a != b && b != NOBODY && !rock.links.contains(&pair) {
                return Err(format!("no wall between two caves at {q}"));
            }
        }
    }

    let mut canvas = blank.clone();
    build(&mut canvas, &mut rng(), (needs, given), p).ok_or("not built")?;
    let mut again = blank;
    build(&mut again, &mut rng(), (needs, given), p).ok_or("not built again")?;
    if canvas.terrain != again.terrain {
        return Err("another floor from the same seed".into());
    }
    if p.one_way {
        let made = |q| rock.boxes.iter().any(|b| b.contains(q));
        let holes = holes_of(size, |q| made(q) || !canvas.is_passable(q));
        if let Some(n) = holes.into_iter().find(|n| *n > PILLAR) {
            return Err(format!("a second route round {n} cells"));
        }
    }
    sound(given, &laid, &canvas)
}

#[test]
fn a_floor_of_caves_holds_together_wherever_its_stairs_are() {
    let mut failed = faults(&SIZES[..1], 0..4, &settings(), fault);
    failed.extend(faults(&SIZES[2..], 0..1, &settings(), fault));
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn a_floor_of_caves_holds_together_for_many_seeds() {
    let failed = faults(&SIZES, 4..60, &settings(), fault);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
