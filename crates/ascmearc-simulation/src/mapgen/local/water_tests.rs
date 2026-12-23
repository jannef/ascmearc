//! The bands of lakes and rivers as one world function: a square's band depends only on
//! the map and the seed, so two squares give one answer for one world cell, and the water runs on
//! across a chunk line as one body.

use super::*;
use crate::content::local_area_id;
use crate::test_support::CONTENT;

/// The continuous world's square.
const SQUARE: (i32, i32) = (120, 120);

/// Every overworld cell of `campaign` with a local area beside a lake or near a river's course,
/// and its setting for `seed`.
fn beside_water(campaign: &str, seed: u64) -> Vec<(Pos, Setting)> {
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    (0..map.terrain.height())
        .flat_map(|y| (0..map.terrain.width()).map(move |x| Pos::new(x, y)))
        .filter_map(|p| {
            let area = CONTENT.local_area(campaign, &local_area_id(p))?;
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            (!setting.course.is_empty() || !setting.lakes.is_empty()).then_some((p, setting))
        })
        .collect()
}

/// Every square of `campaign`'s surface the local generator makes (land, a river's, a crossing,
/// a location's) with a lake beside it or a river's course near, and its setting for `seed`.
fn world_beside_water(campaign: &str, seed: u64) -> Vec<(Pos, Setting)> {
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    (map.terrain.iter().map(|(p, _)| p))
        .filter_map(|p| {
            let area = world_area(&CONTENT, campaign, p)?;
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            (!setting.course.is_empty() || !setting.lakes.is_empty()).then_some((p, setting))
        })
        .collect()
}

/// The guard of the owner's rule (a square depends on the map and the seed only, never on
/// another square's cells) for the bands: for every square of the world beside water (a river's
/// own too) and every such square around it, both read the same water, depth, flow, and
/// deep water at every world cell both reach, the shared rims and one cell beyond each. A band
/// that read anything of its own square (which of its sides has water, how it is thinned at a
/// corner, a field read from its own corner, the part of a river's course it sees) would differ
/// across the line.
#[test]
fn a_band_reads_alike_from_every_square_beside_it() {
    let mut compared = 0;
    for campaign in ["showcase", "ascmearc"] {
        for seed in [1, 2] {
            let read = |setting: &Setting| {
                let bands = water::Bands::of(setting, SQUARE);
                let depths = water::Depths::of(&bands);
                (bands, depths)
            };
            let wet: BTreeMap<Pos, _> = (world_beside_water(campaign, seed).iter())
                .map(|(p, setting)| (*p, read(setting)))
                .collect();
            for (a, (mine, my_depths)) in &wet {
                for dir in Dir::ALL {
                    let b = a.step(dir);
                    let dry;
                    let (theirs, their_depths) = match wet.get(&b) {
                        // The pair is compared from the other square.
                        Some(_) if b < *a => continue,
                        Some(theirs) => theirs,
                        None => {
                            let Some(area) = world_area(&CONTENT, campaign, b) else {
                                continue;
                            };
                            dry = read(&Setting::read(&CONTENT, &area, seed, SQUARE));
                            &dry
                        }
                    };
                    let (dx, dy) = dir.delta();
                    let (w, h) = SQUARE;
                    let near = |p: Pos| (-1..=w).contains(&p.x) && (-1..=h).contains(&p.y);
                    for y in -1..=h {
                        for x in -1..=w {
                            let p = Pos::new(x, y);
                            let q = Pos::new(x - dx * w, y - dy * h);
                            if !near(q) {
                                continue;
                            }
                            compared += 1;
                            // Where it is water: how deep, and the flow (a square with no
                            // water near enough reads none where the other reads dry land).
                            let wet = |d: Option<(i32, Option<Dir>)>| d.filter(|(d, _)| *d > 0);
                            assert_eq!(
                                wet(mine.depth(p)),
                                wet(theirs.depth(q)),
                                "{campaign} seed {seed}: {a} {p} against {b} {q}"
                            );
                            assert_eq!(
                                mine.deep(my_depths, p),
                                theirs.deep(their_depths, q),
                                "{campaign} seed {seed}: {a} {p} against {b} {q}"
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(compared > 10_000, "{compared} cells compared");
}

/// A stream that runs into a lake ends in the lake's deep water at its port (the rim facing a
/// lake's square is deep, as the lake is): its port's cells pass the port check, so the square
/// never needs its last attempt for it (the reviewer's case, `local:94,4` of `ascmearc` on seed
/// 0, was refused as a bad port).
#[test]
fn a_stream_into_a_lake_ends_in_its_deep_water_and_its_port_holds() {
    let mut into_lakes = 0;
    for campaign in ["showcase", "ascmearc"] {
        let map = CONTENT.overworld_of(campaign).expect("an overworld");
        for seed in 0..2 {
            let fall = fall::Fall::of(&CONTENT, map, seed);
            for (cell, setting) in beside_water(campaign, seed) {
                let area = CONTENT.local_area_at(map, cell).expect("an area");
                let streams = fall.at(cell);
                let ports = ports::route(&CONTENT, &area, &setting, &streams);
                if !(ports.iter())
                    .any(|p| p.kind == PortKind::Stream && setting.lakes.contains(&p.side))
                {
                    continue;
                }
                into_lakes += 1;
                let id = local_area_id(cell);
                let (made, _) =
                    generate_sized(&CONTENT, (campaign, seed), &id, SQUARE, Default::default());
                let level = made.expect("made");
                let checked = reach::validate(
                    &level,
                    &CONTENT,
                    Kit::resolve(&CONTENT).expect("the kit"),
                    (&ports, &[]),
                );
                assert!(
                    !matches!(
                        checked,
                        Err(reach::Invalid::BadPort(_) | reach::Invalid::PortCutOff(_))
                    ),
                    "{campaign} seed {seed}: {id} {checked:?}"
                );
            }
        }
    }
    assert!(into_lakes > 0, "a stream runs into a lake");
}

/// Deep water reaching the rim never costs a square its first attempt (the reviewer's check):
/// every square beside a lake or a river, of both campaigns for three seeds, is made by its first
/// attempt. A shallow pocket the deep closes off, or an islet in a band, is made deep with the
/// band (`water::sides`), so the join never meets one. Before this change the branch sent 61
/// of these squares to the last attempt, `main` 8.
#[test]
fn every_square_beside_water_is_made_at_its_first_attempt() {
    let mut last = Vec::new();
    let mut squares = 0;
    for campaign in ["showcase", "ascmearc"] {
        for seed in 1..=3 {
            for (cell, _) in beside_water(campaign, seed) {
                squares += 1;
                let id = local_area_id(cell);
                let (made, effort) =
                    generate_sized(&CONTENT, (campaign, seed), &id, SQUARE, Default::default());
                assert!(made.is_ok(), "{campaign} seed {seed}: {id}");
                if effort.attempts > 1 {
                    last.push(format!("{campaign} seed {seed}: {id}"));
                }
            }
        }
    }
    assert!(squares > 1000, "{squares} squares");
    assert!(last.is_empty(), "{last:?}");
}
