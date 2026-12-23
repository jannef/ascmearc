//! `cargo xtask style ID [--gens N]`: trains the net of a cave style (`ascmearc_floors::wear`) on
//! the floors the game's caves grow on, and writes its entry for
//! `assets/data/rules/cave_styles.toml` into `target/style/ID.toml`. It prints the score of the new
//! weights and of those that ship, on floors neither was trained on, and a map of each.
//! `--gens 0` trains nothing and only shows what ships. In a release build the 75 generations it
//! trains unasked take a bit over two minutes on six cores; it uses half the machine's.
//!
//! What a style should look like is data, `xtask/styles/styles.toml`: a drawn example or goals in
//! numbers. A new style needs an entry there, and one with its net's shape and `weights = []` in
//! the game's file (which the game refuses until the weights are in).
//!
//! The training is a search by chance: a crowd of nets is drawn round a middle, each wears the same
//! few floors, and the middle moves to the mean of those that score best. The score counts in
//! floats, so a run on another machine may end in other weights. Nothing depends on that: what ships
//! is the data.

use crate::{target_dir, workspace_root};
use ascmearc_floors::regions::{NOBODY, anywhere};
use ascmearc_floors::search::{pieces, walks};
use ascmearc_floors::{CARDINALS, Dir, Grid, Pos, noise, rock::LEAST, rock::Rock, wear::Net};
use ascmearc_simulation::rng::Rng;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The floors it trains on.
const SIZE: (i32, i32) = (80, 40);
/// The nets of one generation, how many of them the next is drawn round, and the floors each wears.
const CROWD: usize = 96;
const BEST: usize = 21;
const FLOORS: u64 = 12;
/// The floors the scores that are printed are measured on, from the first of them.
const UNSEEN: u64 = 200;
const UNSEEN_FROM: u64 = 500_000;
/// How far apart (cells) the cells of a pattern lie: small shapes, and larger ones.
const STRIDES: [i32; 3] = [1, 2, 4];
/// Patterns of 3×3 cells.
const PATTERNS: usize = 512;

/// An entry of `styles.toml`.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    id: String,
    cover: i32,
    sizes: Vec<(u32, (i32, i32))>,
    pull: u32,
    loops: u32,
    example: Option<String>,
    goals: Option<BTreeMap<String, (f64, f64)>>,
}

#[derive(Deserialize)]
struct Lessons {
    style: Vec<Lesson>,
}

/// An entry of the game's `cave_styles.toml`, as the game reads it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shipped {
    id: String,
    net: Net,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShippedStyles {
    cave_style: Vec<Shipped>,
}

/// What a floor is scored against; 0 is perfect.
enum Aim {
    /// How often each pattern stands in the example, for each stride.
    Example([Vec<f64>; 3]),
    /// What to measure, wanted and how far off costs 1.
    Goals(BTreeMap<String, (f64, f64)>),
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (id, gens) = match args {
        [id] => (id, 75),
        [id, flag, n] if flag == "--gens" => (id, n.parse().map_err(|_| format!("`{n}`?"))?),
        _ => return Err("usage: cargo xtask style ID [--gens N]".into()),
    };
    let (lesson, aim, shipped) = load(id)?;
    let show = |name: &str, net: &Net| {
        println!(
            "{name}: {:.2}",
            score(&lesson, &aim, net, UNSEEN_FROM, UNSEEN)
        );
        println!("{}", picture(&floor(&lesson, net, UNSEEN_FROM)));
    };
    if shipped.check().is_ok() {
        show("the weights that ship", &shipped);
    }
    if gens > 0 {
        let net = train(&lesson, &aim, &shipped, gens);
        show("the new weights", &net);
        let to = target_dir()?.join("style").join(format!("{id}.toml"));
        let folder = to.parent().ok_or("no folder")?;
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        std::fs::write(&to, entry(id, &net)).map_err(|e| format!("{}: {e}", to.display()))?;
        println!("wrote {}", to.display());
    }
    Ok(())
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(workspace_root().join(path)).map_err(|e| format!("{path}: {e}"))
}

/// The style's lesson, what it aims at, and its net as it ships.
fn load(id: &str) -> Result<(Lesson, Aim, Net), String> {
    let lessons: Lessons =
        toml::from_str(&read("xtask/styles/styles.toml")?).map_err(|e| e.to_string())?;
    let lesson = (lessons.style.into_iter().find(|l| l.id == id))
        .ok_or(format!("no style `{id}` in xtask/styles/styles.toml"))?;
    let styles = read("assets/data/rules/cave_styles.toml")?;
    let styles: ShippedStyles = toml::from_str(&styles).map_err(|e| e.to_string())?;
    let shipped = (styles.cave_style.into_iter().find(|s| s.id == id))
        .ok_or(format!("no style `{id}` in cave_styles.toml"))?;
    let aim = match (&lesson.example, &lesson.goals) {
        (Some(file), None) => {
            let map = read(&format!("xtask/styles/{file}"))?;
            Aim::Example(patterns(
                &example(&map).ok_or(format!("{file}: rows of different lengths"))?,
            ))
        }
        (None, Some(goals)) => {
            let known = measure(&Grid::new(9, 9, true));
            if let Some(name) = goals.keys().find(|g| !known.contains_key(g.as_str())) {
                return Err(format!("style `{id}`: nothing measures `{name}`"));
            }
            Aim::Goals(goals.clone())
        }
        _ => {
            return Err(format!(
                "style `{id}` needs an example or goals, one of them"
            ));
        }
    };
    Ok((lesson, aim, shipped.net))
}

/// The floor (`.`) of an example, below the line that says where it comes from.
fn example(map: &str) -> Option<Grid<bool>> {
    let rows: Vec<&[u8]> = map.lines().skip(1).map(str::as_bytes).collect();
    let width = rows.first()?.len();
    if rows.iter().any(|r| r.len() != width) {
        return None;
    }
    let cells = rows.iter().flat_map(|r| r.iter().map(|c| *c == b'.'));
    Some(Grid::from_vec(
        width as i32,
        rows.len() as i32,
        cells.collect(),
    ))
}

/// The floor of `seed` worn by `net`: two stairs half the map apart and the caves the lesson asks
/// for, as the game's own floors have them (`mapgen/voronoi/caves.rs`), without hand-made rooms.
fn floor(lesson: &Lesson, net: &Net, seed: u64) -> Grid<bool> {
    let (w, h) = SIZE;
    let mut rng = Rng::stream(seed, "cave style");
    let stairs = loop {
        let [a, b] = [(); 2].map(|()| Pos::new(rng.range(4, w - 5), rng.range(4, h - 5)));
        if a.x.abs_diff(b.x) >= w as u32 / 2 {
            break [a, b];
        }
    };
    let ask = |rng: &mut Rng| {
        let (least, most) = rng
            .weighted(&lesson.sizes, |s| s.0)
            .map_or((LEAST, LEAST), |s| s.1);
        rng.range(least, most)
    };
    let stairs = stairs.map(|s| (s, ask(&mut rng)));
    let mut free = (w - 2) * (h - 2) * lesson.cover / 100 - stairs[0].1 - stairs[1].1;
    let mut points = Vec::new();
    while free > 0 {
        let cells = ask(&mut rng);
        free -= cells;
        points.push((anywhere(|n| rng.below(n), SIZE), cells));
    }
    let uneven = noise::field(|n| rng.below(n), SIZE, &[(4, 1)]);
    let nets = [(1, net)];
    let asked = (&stairs[..], &[][..], points);
    let rock = Rock::new(asked, (&uneven, noise::MAX), (&nets, |n| rng.below(n)));
    let mut rock = rock.expect("a region for every cave");
    rock.link(lesson.loops, |n| rng.below(n));
    rock.grow(lesson.pull);
    rock.join().expect("every link dug");
    let smooth = noise::field(|n| rng.below(n), SIZE, &[(4, 1)]);
    rock.wear((&smooth, noise::MAX), |n| rng.below(n));
    Grid::from_vec(
        w,
        h,
        rock.cave.cells().iter().map(|c| *c != NOBODY).collect(),
    )
}

/// The mean score of `net` over `floors` floors from the seed `from` on.
fn score(lesson: &Lesson, aim: &Aim, net: &Net, from: u64, floors: u64) -> f64 {
    let one = |seed| {
        let floor = floor(lesson, net, seed);
        match aim {
            Aim::Example(example) => {
                let here = patterns(&floor);
                let off = here.iter().flatten().zip(example.iter().flatten());
                off.map(|(a, b)| (a - b).abs()).sum::<f64>() * 5.0
            }
            Aim::Goals(goals) => {
                let here = measure(&floor);
                let off = goals
                    .iter()
                    .map(|(name, (want, by))| (here[name.as_str()] - want) / by);
                off.map(|v| v * v).sum()
            }
        }
    };
    (from..from + floors).map(one).sum::<f64>() / floors as f64
}

/// The share of each pattern of 3×3 cells with floor in it, for each stride; a map turned or
/// mirrored has the same.
fn patterns(floor: &Grid<bool>) -> [Vec<f64>; 3] {
    STRIDES.map(|stride| {
        let mut counts = vec![0.0; PATTERNS];
        let edge = stride + 1;
        for y in edge..floor.height() - edge {
            for x in edge..floor.width() - edge {
                let at = |i: i32| Pos::new(x + (i % 3 - 1) * stride, y + (i / 3 - 1) * stride);
                counts[(0..9).fold(0, |bits, i| bits * 2 + usize::from(floor[at(i)]))] += 1.0;
            }
        }
        counts[0] = 0.0;
        let all = counts.iter().sum::<f64>().max(1.0);
        let mut shares = vec![0.0; PATTERNS];
        for (bits, n) in counts.iter().enumerate().filter(|(_, n)| **n > 0.0) {
            for turn in 0..8 {
                shares[turned(bits, turn)] += n / 8.0 / all;
            }
        }
        shares
    })
}

/// The pattern `bits` in one of its eight turns and mirrorings.
fn turned(bits: usize, turn: usize) -> usize {
    (0..9).fold(0, |to, i| {
        let (mut x, mut y) = (i % 3, i / 3);
        if turn & 1 > 0 {
            x = 2 - x;
        }
        if turn & 2 > 0 {
            y = 2 - y;
        }
        if turn & 4 > 0 {
            (x, y) = (y, x);
        }
        to * 2 + (bits >> (8 - (y * 3 + x)) & 1)
    })
}

/// What goals may ask of a floor (`styles.toml` says what each is).
fn measure(floor: &Grid<bool>) -> BTreeMap<&'static str, f64> {
    let (w, h) = (floor.width(), floor.height());
    let is = |p: Pos| floor.get(p) == Some(&true);
    let rock = floor.iter().filter(|(_, open)| !**open).map(|(p, _)| p);
    let deep = walks(w, h, rock, |_| true);
    let wide = |p: Pos| {
        deep[p] >= 2
            || Dir::ALL
                .iter()
                .any(|d| is(p.step(*d)) && deep[p.step(*d)] >= 2)
    };
    let count = |of: &dyn Fn(Pos) -> bool| floor.iter().filter(|(p, _)| of(*p)).count() as f64;
    let share = |n: f64| 100.0 * n / count(&is).max(1.0);
    let ways = |cells: &[Pos]| {
        let beside = cells.iter().flat_map(|p| CARDINALS.map(|d| p.step(d)));
        beside.filter(|p| is(*p) && wide(*p)).count()
    };
    let narrow = pieces(w, h, |p| is(p) && !wide(p), &CARDINALS);
    let open = pieces(w, h, |p| is(p) && deep[p] >= 3, &CARDINALS);
    let sides = |p: Pos| CARDINALS.iter().filter(|d| is(p.step(**d))).count();
    let round = |p: Pos| Dir::ALL.iter().filter(|d| is(p.step(**d))).count();
    BTreeMap::from([
        ("open", 100.0 * count(&is) / f64::from(w * h)),
        ("narrow", share(count(&|p| is(p) && !wide(p)))),
        ("hall", share(count(&|p| is(p) && deep[p] >= 5))),
        (
            "biggest",
            share(open.iter().map(Vec::len).max().unwrap_or(0) as f64),
        ),
        (
            "pockets",
            narrow
                .iter()
                .filter(|c| c.len() >= 4 && ways(c) == 1)
                .count() as f64,
        ),
        ("nooks", share(count(&|p| is(p) && sides(p) == 1))),
        ("pillars", count(&|p| !is(p) && round(p) >= 7)),
    ])
}

/// Trains a net of `shape`'s shape for `gens` generations.
fn train(lesson: &Lesson, aim: &Aim, shape: &Net, gens: u64) -> Net {
    let mut rng = Rng::stream(42, "cave style training");
    let mut bell = || {
        let [a, b] = [(); 2].map(|()| f64::from(rng.next_u32()) / f64::from(u32::MAX));
        (-2.0 * a.max(1e-9).ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    };
    let net = |weights: &[f64]| Net {
        weights: weights
            .iter()
            .map(|w| (w * 4096.0).round() as i32)
            .collect(),
        ..shape.clone()
    };
    // The middle of the crowd, and how far it spreads in each weight.
    let mut middle: Vec<f64> = (0..shape.needs()).map(|_| 0.3 * bell()).collect();
    let mut spread = vec![0.4; middle.len()];
    for round in 0..gens {
        let mut crowd = vec![middle.clone()];
        crowd.resize_with(CROWD, || {
            (middle.iter().zip(&spread))
                .map(|(m, s)| m + s * bell())
                .collect()
        });
        let from = 10_000 + round % 50 * FLOORS;
        let scores = in_threads(&crowd, |w| score(lesson, aim, &net(w), from, FLOORS));
        let best = follow(&crowd, &scores, &mut middle, &mut spread);
        if round % 15 == 0 || round + 1 == gens {
            eprintln!("generation {round}: the best {best:.2}");
        }
    }
    net(&middle)
}

/// Moves the crowd's middle to the mean of those that score best, and its spread towards theirs;
/// the best score.
fn follow(crowd: &[Vec<f64>], scores: &[f64], middle: &mut [f64], spread: &mut [f64]) -> f64 {
    let mut order: Vec<usize> = (0..crowd.len()).collect();
    order.sort_by(|a, b| scores[*a].total_cmp(&scores[*b]));
    for (i, (m, s)) in middle.iter_mut().zip(spread).enumerate() {
        let best = order[..BEST].iter().map(|k| crowd[*k][i]);
        let mean = best.clone().sum::<f64>() / BEST as f64;
        let off = best.map(|w| (w - mean).powi(2)).sum::<f64>() / BEST as f64;
        // Slowly narrower, and never narrow enough to stand still.
        (*m, *s) = (mean, (0.6 * *s + 0.4 * off.sqrt()).max(0.03));
    }
    scores[order[0]]
}

/// `f` of every item, on half the machine's cores, in the items' order.
fn in_threads<T: Sync>(items: &[T], f: impl Fn(&T) -> f64 + Sync) -> Vec<f64> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let part = items.len().div_ceil(cores);
    std::thread::scope(|scope| {
        let parts: Vec<_> = (items.chunks(part))
            .map(|part| scope.spawn(|| part.iter().map(&f).collect::<Vec<f64>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("a score"))
            .collect()
    })
}

/// The style's entry for `cave_styles.toml`.
fn entry(id: &str, net: &Net) -> String {
    let mut out = format!(
        "[[cave_style]]\nid = \"{id}\"\n[cave_style.net]\nrough = {}\nhidden = {}\nmemories = {}\n",
        net.rough, net.hidden, net.memories
    );
    for (name, on) in [("directional", net.directional), ("placed", net.placed)] {
        if on {
            let _ = writeln!(out, "{name} = true");
        }
    }
    out += "weights = [\n";
    for row in net.weights.chunks(8) {
        let row: Vec<String> = row.iter().map(|w| format!("{w},")).collect();
        let _ = writeln!(out, "    {}", row.join(" "));
    }
    out + "]\n"
}

fn picture(floor: &Grid<bool>) -> String {
    let near = |p: Pos| {
        Dir::ALL
            .iter()
            .any(|d| floor.get(p.step(*d)) == Some(&true))
    };
    let glyph = |(p, open): (Pos, &bool)| match open {
        true => '.',
        false if near(p) => '#',
        false => ' ',
    };
    let glyphs: Vec<char> = floor.iter().map(glyph).collect();
    let rows = glyphs.chunks(floor.width() as usize);
    rows.map(|r| r.iter().collect::<String>().trim_end().to_owned() + "\n")
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every style of the game can be trained again, and the entry written for it is one the game
    /// reads, the same net.
    #[test]
    fn every_style_has_a_lesson_and_is_written_as_it_is_read() {
        let styles = read("assets/data/rules/cave_styles.toml").expect("the styles");
        let styles: ShippedStyles = toml::from_str(&styles).expect("the styles read");
        assert!(!styles.cave_style.is_empty());
        for id in styles.cave_style.iter().map(|s| &s.id) {
            let (_, _, net) = load(id).unwrap_or_else(|e| panic!("{e}"));
            let written: ShippedStyles = toml::from_str(&entry(id, &net)).expect("an entry");
            assert_eq!(
                (&written.cave_style[0].id, written.cave_style.len()),
                (id, 1)
            );
            assert_eq!(written.cave_style[0].net, net, "{id}");
            assert_eq!(net.check(), Ok(()), "{id}");
        }
    }

    #[test]
    fn a_floor_like_its_example_scores_nothing() {
        let (lesson, _, net) = load("worms").expect("a style");
        let aim = Aim::Example(patterns(&floor(&lesson, &net, 7)));
        assert_eq!(score(&lesson, &aim, &net, 7, 1), 0.0);
        let plain = Net {
            weights: vec![0; net.needs()],
            ..net
        };
        assert!(score(&lesson, &aim, &plain, 7, 1) > 0.0);
    }

    #[test]
    fn the_middle_moves_to_the_mean_of_the_best() {
        // The later in the crowd, the better, and the larger its one weight.
        let crowd: Vec<Vec<f64>> = (0..CROWD).map(|k| vec![k as f64]).collect();
        let scores: Vec<f64> = (0..CROWD).map(|k| (CROWD - k) as f64).collect();
        let (mut middle, mut spread) = (vec![0.0], vec![0.0]);
        follow(&crowd, &scores, &mut middle, &mut spread);
        assert_eq!(middle, [(CROWD - 1) as f64 - (BEST - 1) as f64 / 2.0]);
        assert!(spread[0] > 0.03);
    }

    #[test]
    fn a_floor_measures_what_it_holds() {
        // A hall of 7×7 with a dead end of four cells out of it.
        let map = "from nowhere\n".to_owned()
            + "##############\n"
            + &"#.......######\n".repeat(3)
            + "#...........##\n"
            + &"#.......######\n".repeat(3)
            + "##############\n";
        let floor = example(&map).expect("even rows");
        let m = measure(&floor);
        assert_eq!((m["pockets"], m["pillars"]), (1.0, 0.0));
        assert!(
            (m["narrow"] - 100.0 * 4.0 / 53.0).abs() < 1e-9,
            "{}",
            m["narrow"]
        );
        let turned = Grid::from_vec(9, 14, {
            let cells = (0..14).flat_map(|x| (0..9).map(move |y| Pos::new(x, y)));
            cells.map(|p| floor[p]).collect()
        });
        assert_eq!(patterns(&floor), patterns(&turned));
    }
}
