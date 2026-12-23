//! What a floor is by construction, whatever the seed, the size, and the stairs it is given.

use super::*;
use crate::content::{Generator, GeneratorKind};
use crate::mapgen::connect::{distances, flood, reach};
use crate::mapgen::stairs::of_floor;
use crate::mapgen::{Palette, generate_measured};
use crate::test_support::CONTENT;
use std::ops::Range;
use std::panic::AssertUnwindSafe;

/// The sizes, the largest a dungeon has the last.
const SIZES: [(i32, i32); 3] = [(80, 21), (100, 40), (120, 60)];

/// Stairs at awkward places of a floor `w` by `h`, `[up, down]`: in the corners, on the edges,
/// side by side at the least distance, three each way at the least distance, and none down.
pub(super) fn stairs((w, h): (i32, i32)) -> Vec<Given> {
    let at = |x: i32, y: i32| Pos::new(x, y);
    let (r, b, mx, my) = (w - 5, h - 5, w / 2, h / 2);
    let given = |up: &[Pos], down: &[Pos]| Given {
        up: up.to_vec(),
        down: down.to_vec(),
    };
    vec![
        given(&[at(4, 4)], &[at(r, b)]),
        given(&[at(r, 4)], &[at(4, 4)]),
        given(&[at(4, my)], &[at(mx, b)]),
        given(&[at(mx, my)], &[at(mx + 7, my)]),
        given(&[at(mx, 4)], &[at(mx, 11)]),
        given(
            &[at(mx, 4), at(mx + 7, 4), at(mx - 7, 4)],
            &[at(mx, 11), at(mx + 7, 11), at(4, b)],
        ),
        given(&[at(mx, my)], &[]),
    ]
}

/// The settings of every floor of the kind the game has, a hand-made room on it whenever one fits.
fn settings() -> Vec<VoronoiParams> {
    let mut all: Vec<VoronoiParams> = Vec::new();
    for plan in CONTENT.dungeons().flat_map(|d| d.plans()) {
        if let Generator::Voronoi(p) = &plan.generator
            && !all.contains(p)
        {
            all.push(p.clone());
        }
    }
    all.iter_mut().for_each(|p| p.vault_chance = 100);
    all
}

/// What is wrong with the floor of a size, given stairs, settings, and a seed.
type Fault<P> = fn((i32, i32), &Given, &P, u64) -> Result<(), String>;

/// Every floor of `seeds` at each size, with each stairs and each of `settings`: what `fault`
/// finds wrong, a panic too. The seeds are spread over half the machine's cores, 12 at most.
pub(super) fn faults<P: Sync>(
    sizes: &[(i32, i32)],
    seeds: Range<u64>,
    settings: &[P],
    fault: Fault<P>,
) -> Vec<String> {
    let of_seed = |seed: u64| {
        let mut faults = Vec::new();
        for &size in sizes {
            for (i, given) in stairs(size).iter().enumerate() {
                for (k, p) in settings.iter().enumerate() {
                    let found =
                        std::panic::catch_unwind(AssertUnwindSafe(|| fault(size, given, p, seed)));
                    if let Err(e) = found.unwrap_or_else(|_| Err("a panic, above".into())) {
                        faults.push(format!("{size:?} stairs {i} settings {k} seed {seed}: {e}"));
                    }
                }
            }
        }
        faults
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 12));
    std::thread::scope(|s| {
        let spread: Vec<_> = (seeds.clone().take(threads))
            .map(|first| {
                let mine = (first..seeds.end).step_by(threads);
                s.spawn(move || mine.flat_map(of_seed).collect::<Vec<_>>())
            })
            .collect();
        (spread.into_iter())
            .flat_map(|t| t.join().expect("a thread"))
            .collect()
    })
}

fn no_names(size: (i32, i32), given: &Given, p: &VoronoiParams, seed: u64) -> Result<(), String> {
    fault(size, (given, &[]), p, seed)
}

/// `named`: the vaults the floor names.
fn fault(
    size: (i32, i32),
    (given, named): (&Given, &[String]),
    p: &VoronoiParams,
    seed: u64,
) -> Result<(), String> {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let def = CONTENT.dungeon("pushed_rooms").expect("the branch");
    let odds = def.room_odds(1).expect("odds");
    let vaults: Vec<&Vault> = (CONTENT.vaults().iter())
        .filter(|v| !v.pinned && v.stamps_on(def, 1))
        .collect();
    let needs = Needs {
        down: !given.down.is_empty(),
        creatures: &[],
        key: CONTENT.object_id("rusty_key"),
        vaults: named,
        seals: [0, 0],
    };
    let blank = Canvas::new(&CONTENT, pal, (odds, None), vaults, size);
    let rng = || Rng::map(seed, "pushed_rooms:1", 0);

    // The rooms as they settle.
    let mut laid = blank.clone();
    let (rooms, _) = lay_out(&mut laid, &mut rng(), (needs, given), p).ok_or("not laid out")?;
    if rooms.iter().filter(|r| r.vault).count() < named.len() {
        return Err("a named vault is missing".into());
    }
    let boxes: Vec<(bool, Rect)> = (rooms.iter())
        .map(|r| (r.vault, Rect::new(r.x, r.y, r.w, r.h)))
        .collect();
    for (i, (vault, a)) in boxes.iter().enumerate() {
        for (other, b) in &boxes[..i] {
            let apart = if *vault && *other { BOXES_APART } else { 2 };
            if a.gap(b) < apart {
                return Err(format!("{a:?} and {b:?} too near"));
            }
        }
    }

    let mut canvas = blank.clone();
    build(&mut canvas, &mut rng(), (needs, given), p).ok_or("not built")?;
    let mut again = blank;
    build(&mut again, &mut rng(), (needs, given), p).ok_or("not built again")?;
    if canvas.terrain != again.terrain || canvas.objects != again.objects {
        return Err("another floor from the same seed".into());
    }
    sound(given, &laid, &canvas)?;
    let (w, h) = size;
    let ways = canvas.ways();
    let locked = |p: &Pos| !canvas.is_stamped(*p) && canvas.locks.contains_key(p);
    if canvas.locks.keys().any(locked) {
        let near = distances(w, h, [given.up[0]], |p| ways.unlocked(p));
        let lies = |p: &Pos| {
            !canvas.is_stamped(*p) && near[*p] != u32::MAX && {
                canvas.objects[p]
                    .iter()
                    .any(|s| Some(s.object) == needs.key)
            }
        };
        if !canvas.objects.keys().any(lies) {
            return Err("the key is behind its door".into());
        }
    }
    Ok(())
}

/// What any floor made round `given` stairs keeps to, from `laid`, where its hand-made rooms were
/// just stamped, to `canvas`, where it is whole.
pub(super) fn sound(given: &Given, laid: &Canvas, canvas: &Canvas) -> Result<(), String> {
    let pal = canvas.pal;
    let is = |p: &Pos, t| canvas.get(*p) == t;
    if !(given.up.iter().all(|p| is(p, pal.stairs_up)))
        || !given.down.iter().all(|p| is(p, pal.stairs_down))
    {
        return Err("a stair moved".into());
    }
    let hidden = |p: &Pos| {
        (canvas.rooms.iter())
            .any(|r| CONTENT.room_effect(r.effect).secret_doors.is_some() && r.contains(*p))
    };
    if given.up.iter().chain(&given.down).any(hidden) {
        return Err("a stair is behind secret doors".into());
    }
    if let Some(p) = laid
        .cells()
        .find(|p| laid.stamped[*p] && laid.get(*p) != canvas.get(*p))
    {
        return Err(format!("a hand-made room changed at {p}"));
    }
    let (w, h) = (canvas.width(), canvas.height());
    let ways = canvas.ways();
    let reached = flood(w, h, [given.up[0]], |p| ways.passable(p));
    // In a hand-made room as the player walks: it may be drawn with a diagonal way.
    let walked = reach(w, h, [given.up[0]], |p| ways.passable(p));
    // A sealed room waits in the rock to be dug to.
    let sealed = |p: &Pos| {
        (canvas.rooms.iter())
            .any(|r| CONTENT.room_effect(r.effect).sealed.is_some() && r.contains(*p))
    };
    let cut_off = |p: &Pos| match canvas.is_stamped(*p) {
        true => !walked[*p],
        false => !reached[*p] && !sealed(p),
    };
    if let Some(p) = canvas.cells().find(|p| ways.passable(*p) && cut_off(p)) {
        return Err(format!("{p} is cut off"));
    }
    Ok(())
}

#[test]
fn a_floor_holds_together_wherever_its_stairs_are() {
    let mut failed = faults(&SIZES[..1], 0..4, &settings(), no_names);
    failed.extend(faults(&SIZES[1..], 0..1, &settings(), no_names));
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn a_floor_holds_together_for_many_seeds() {
    let failed = faults(&SIZES, 4..60, &settings(), no_names);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A floor that names its vaults, each with a run's own stairs, which leave them their place.
#[test]
fn a_floor_holds_together_with_the_vaults_it_names() {
    let mut floors = 0;
    for def in CONTENT.dungeons() {
        for depth in 1..=def.depth {
            let plan = def.plan(depth).expect("a floor");
            let Generator::Voronoi(p) = &plan.generator else {
                continue;
            };
            if plan.vaults.is_empty() {
                continue;
            }
            floors += 1;
            for seed in 0..10 {
                let given = of_floor(&CONTENT, seed, &def.level_id(depth)).expect("given");
                let size = (plan.width, plan.height);
                let made = fault(size, (&given, &plan.vaults), p, seed);
                assert_eq!(made, Ok(()), "{} {depth} seed {seed}", def.id);
            }
        }
    }
    assert!(floors > 0);
}

/// The floors of `seeds` that took a second attempt, which is only insurance.
fn retried(seeds: Range<u64>) -> Vec<String> {
    let mut retried = Vec::new();
    for def in CONTENT.dungeons() {
        let campaign = def.campaign.as_deref().unwrap_or("showcase");
        let floors = (1..=def.depth).chain(def.pinned_floors());
        for depth in floors.chain(def.bosses.iter().map(|b| b.depth)) {
            let id = def.level_id(depth);
            for seed in seeds.clone() {
                if of_floor(&CONTENT, seed, &id).is_none() {
                    continue;
                }
                let at = (campaign, seed);
                let (_, effort) = generate_measured(&CONTENT, at, &id, Default::default());
                if effort.attempts != 1 {
                    retried.push(format!("{id} seed {seed}: {} attempts", effort.attempts));
                }
            }
        }
    }
    retried
}

#[test]
fn the_first_attempt_stands() {
    let failed = retried(0..20);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn the_first_attempt_stands_for_many_seeds() {
    let failed: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (20..1000)
            .step_by(82)
            .map(|from| s.spawn(move || retried(from..1000.min(from + 82))))
            .collect();
        let parts = parts.into_iter();
        parts.flat_map(|p| p.join().expect("a part")).collect()
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn the_largest_floor_has_a_distance_across_it() {
    let (w, h) = GeneratorKind::Caves.size_limits().1.into();
    let corner = Pos::new(w - 1, h - 1);
    let (dx, dy) = (f64::from(corner.x * 160), f64::from(corner.y * 272));
    let far = regions::distance(Pos::new(0, 0), corner);
    assert_eq!(far, dx.hypot(dy) as i32);
}

/// A hand-made room stands with a door facing the floor: past one that faces the edge the corridor
/// would run round the whole room.
#[test]
fn a_named_vault_opens_onto_the_floor() {
    let def = CONTENT.dungeon("banfeld").expect("the branch");
    let plan = def.plan(4).expect("a floor");
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let (size, odds) = ((plan.width, plan.height), def.room_odds(4).expect("odds"));
    let needs = Needs {
        down: false,
        creatures: &[],
        key: None,
        vaults: &plan.vaults,
        seals: [0, 0],
    };
    let canvas = Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), size);
    for seed in 0..40 {
        let given = of_floor(&CONTENT, seed, "banfeld:4").expect("stairs");
        let mut rng = Rng::map(seed, "banfeld:4", 0);
        let made = hand_made(&canvas, &mut rng, (needs, &given.up), (0, &[])).expect("a spot");
        let (vault, spot) = &made[0];
        assert_eq!(facing(vault, Turn::NONE, *spot, size), 1, "seed {seed}");
    }
}

/// A hall between two rooms, a door at each end: each door leads to the room it faces.
#[test]
fn each_door_of_a_hall_has_its_own_corridor() {
    let (hall, west, east) = (0, 1, 2);
    let front = |x: i32, out: Dir| (Pos::new(x, 5), out);
    let fronts = [
        vec![front(9, Dir::W), front(21, Dir::E)],
        vec![front(5, Dir::E)],
        vec![front(25, Dir::W)],
    ];
    let mut owner = Grid::new(31, 11, 0);
    for (p, _) in Grid::new(31, 11, ()).iter() {
        owner[p] = [west, hall, east][p.x as usize / 11] as u16;
    }
    let rooms = links::Rooms {
        fronts: &fronts,
        boxes: 1,
        last: None,
    };
    let links = links::plan(&rooms, &owner, 3).expect("joined");
    for ends in [
        [(hall, Dir::W), (west, Dir::E)],
        [(hall, Dir::E), (east, Dir::W)],
    ] {
        assert!(links.contains(&ends), "{ends:?} in {links:?}");
    }
}
