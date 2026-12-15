//! The sky's events (#3381): eclipses of the sun and of the moons, moons meeting in the night sky,
//! and the great alignment of the sun and every moon. Each is a pure function of the time and
//! the sky's frame (`data/sky.toml`), from the places [`super::astro`] gives: nothing is stored,
//! so an almanac can foretell them as surely as it tells today's.
//!
//! - **An eclipse of the sun**: a moon's disc overlaps the sun's as seen from the land
//!   ([`astro::topocentric`]: a near moon stands a little lower than it would from the world's
//!   centre), with the sun up. Total when the moon covers the whole sun, annular when a moon too
//!   small to cover it stands wholly inside it (a ring of fire), partial otherwise.
//! - **An eclipse of a moon**: the moon in the world's shadow, up over the land. The shadow's
//!   core (the umbra) at the moon's distance is `asin(1 / distance)` less the sun's radius
//!   across, seen from the world's centre; total when the whole moon is inside it, partial when
//!   part is. The faint outer shadow (the penumbra) is left out: it barely dims a moon.
//! - **A conjunction**: two moons within [`SkyDef::conjunction`] of each other as seen from the
//!   land, both up and the sun down; the nearer passes before the farther when their discs
//!   overlap.
//! - **The great alignment**: every moon (at least two) within [`SkyDef::alignment`] of the
//!   line through the sun and the world, beside the sun or opposite it, wherever it is seen from.
//!
//! **Determinism**: the angles come from `libm` as the places do and are rounded to thousandths
//! of a degree ([`milli`]) before they are compared; the rest is integer.

use super::astro::{self, Place};
use super::{Moon, Sun};
use crate::content::SkyDef;
use crate::time::GameTime;
use serde::Serialize;

/// How much of a body an eclipse covers, least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Eclipse {
    /// Part of it.
    Partial,
    /// The sun only: a moon too small to cover it wholly inside it, a ring of the sun around it.
    Annular,
    /// All of it.
    Total,
}

/// One of the sky's events at a moment. Moons are by their index in [`SkyDef::moons`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum SkyEvent {
    /// The moon passes before the sun, seen from the land, the sun up.
    SolarEclipse { moon: u8, kind: Eclipse },
    /// The moon in the world's shadow, up over the land.
    LunarEclipse { moon: u8, kind: Eclipse },
    /// Two moons together in the night sky; `occults` when `near`, the nearer, covers part of
    /// `far`.
    Conjunction { near: u8, far: u8, occults: bool },
    /// The sun and every moon in one line.
    Alignment,
}

impl SkyEvent {
    /// The same event over a whole day: the moon or moons it is about, not how much it covers.
    fn slot(self) -> SkyEvent {
        match self {
            SkyEvent::SolarEclipse { moon, .. } => SkyEvent::SolarEclipse {
                moon,
                kind: Eclipse::Partial,
            },
            SkyEvent::LunarEclipse { moon, .. } => SkyEvent::LunarEclipse {
                moon,
                kind: Eclipse::Partial,
            },
            SkyEvent::Conjunction { near, far, .. } => SkyEvent::Conjunction {
                near: near.min(far),
                far: near.max(far),
                occults: false,
            },
            SkyEvent::Alignment => SkyEvent::Alignment,
        }
    }
}

/// How often [`on_day`] looks at the sky: every two minutes.
pub const STEP: u64 = 120;

/// `degrees` in whole thousandths of a degree, rounded: what the events compare.
pub fn milli(degrees: f64) -> i32 {
    libm::round(degrees * 1000.0) as i32
}

/// A moon at a moment, as the events read it.
struct Seen {
    /// Seen from the world's centre.
    centre: Place,
    /// Seen from the land.
    local: Place,
    /// Above the horizon, as [`Moon::is_up`] says.
    up: bool,
    /// Its distance from the land, in world radii.
    distance: f64,
    /// Its apparent radius from the world's centre and from the land, in thousandths of a degree.
    radius: i32,
    local_radius: i32,
    /// The world's umbra's radius where it crosses the moon's path, in thousandths of a degree
    /// (negative where the umbra ends before it).
    umbra: i32,
}

/// The sky's events at `time`, in a fixed order: eclipses of the sun moon by moon, eclipses of
/// the moons, conjunctions pair by pair, the alignment.
pub fn at(time: GameTime, sky: &SkyDef) -> Vec<SkyEvent> {
    let sun = Sun::at(time, sky);
    let sun_place = astro::sun(time, sky);
    let anti = Place {
        east: -sun_place.east,
        north: -sun_place.north,
        up: -sun_place.up,
    };
    let sun_radius = sky.sun_diameter / 2.0;
    let seen: Vec<Seen> = (sky.moons.iter().enumerate())
        .map(|(i, def)| {
            let centre = astro::moon(time, sky, def);
            let (local, distance) = astro::topocentric(centre, def.distance);
            let radius = def.diameter(sky) / 2.0;
            let parallax = astro::deg(libm::asin(1.0 / def.distance));
            Seen {
                centre,
                local,
                up: Moon::at(time, &sun, sky, def, i as u8).is_up(),
                distance,
                radius: milli(radius),
                local_radius: milli(radius * def.distance / distance),
                umbra: milli(parallax - sun_radius),
            }
        })
        .collect();
    let sun_r = milli(sun_radius);
    let mut events = Vec::new();
    if sun.is_up() {
        for (i, moon) in seen.iter().enumerate() {
            let apart = milli(astro::separation(moon.local, sun_place));
            let r = moon.local_radius;
            if apart >= r + sun_r {
                continue;
            }
            let kind = if apart <= r - sun_r {
                Eclipse::Total
            } else if apart <= sun_r - r {
                Eclipse::Annular
            } else {
                Eclipse::Partial
            };
            events.push(SkyEvent::SolarEclipse {
                moon: i as u8,
                kind,
            });
        }
    }
    for (i, moon) in seen.iter().enumerate() {
        if !moon.up || moon.umbra <= 0 {
            continue;
        }
        let apart = milli(astro::separation(moon.centre, anti));
        let kind = if apart + moon.radius <= moon.umbra {
            Eclipse::Total
        } else if apart - moon.radius < moon.umbra {
            Eclipse::Partial
        } else {
            continue;
        };
        events.push(SkyEvent::LunarEclipse {
            moon: i as u8,
            kind,
        });
    }
    if !sun.is_up() {
        let within = milli(sky.conjunction);
        for (i, a) in seen.iter().enumerate() {
            for (j, b) in seen.iter().enumerate().skip(i + 1) {
                if !(a.up && b.up) {
                    continue;
                }
                let apart = milli(astro::separation(a.local, b.local));
                if apart > within {
                    continue;
                }
                let (near, far) = if b.distance < a.distance {
                    (j, i)
                } else {
                    (i, j)
                };
                events.push(SkyEvent::Conjunction {
                    near: near as u8,
                    far: far as u8,
                    occults: apart < a.local_radius + b.local_radius,
                });
            }
        }
    }
    let within = milli(sky.alignment);
    let in_line = |m: &Seen| {
        let beside = milli(astro::separation(m.centre, sun_place));
        let opposite = milli(astro::separation(m.centre, anti));
        beside.min(opposite) <= within
    };
    if seen.len() >= 2 && seen.iter().all(in_line) {
        events.push(SkyEvent::Alignment);
    }
    events
}

/// The sky's events on the day of `time` (midnight to midnight), each once, at the most it
/// covered that day (an eclipse total at its height is total), looked at every [`STEP`]
/// seconds; in [`SkyEvent`]'s order. Only the hours around a moment some event could be near
/// ([`near`], looked at hourly) are looked at closely: that is the whole answer, faster.
pub fn on_day(time: GameTime, sky: &SkyDef) -> Vec<SkyEvent> {
    const HOUR: u64 = 3600;
    let midnight = time.seconds() - u64::from(time.second_of_day());
    let Some(slack) = slack(sky) else {
        return Vec::new();
    };
    let mut close = [false; 24];
    for hour in 0..=24 {
        if near(GameTime::from_seconds(midnight + hour * HOUR), sky, slack) {
            // The hour before the moment and the hour after it.
            for h in hour.saturating_sub(1)..(hour + 1).min(24) {
                close[h as usize] = true;
            }
        }
    }
    let mut day: Vec<SkyEvent> = Vec::new();
    for (hour, _) in close.iter().enumerate().filter(|(_, c)| **c) {
        let from = midnight + hour as u64 * HOUR;
        for t in (from..from + HOUR).step_by(STEP as usize) {
            for event in at(GameTime::from_seconds(t), sky) {
                match day.iter_mut().find(|e| e.slot() == event.slot()) {
                    Some(seen) => *seen = (*seen).max(event),
                    None => day.push(event),
                }
            }
        }
    }
    day.sort();
    day
}

/// How far, in degrees, any two of the sun and the moons can draw together in an hour, seen
/// from the world's centre (the fastest moon's pace against the sun, which also bounds two
/// moons' pace against each other, doubled), with a degree to spare; `None` without moons.
fn slack(sky: &SkyDef) -> Option<f64> {
    let fastest = sky.moons.iter().map(|m| m.period()).min()?;
    Some(2.0 * 360.0 * 3600.0 / fastest as f64 + 1.0)
}

/// Whether some event could be under way within an hour of `time`: from the world's centre,
/// a moon within reach of the sun, of the shadow, of another moon, or of the line through the
/// sun, each reach widened by the moons' parallax and by `slack`. Never false when an event
/// is under way within the hour ([`on_day`] skips the hours it is false for).
fn near(time: GameTime, sky: &SkyDef, slack: f64) -> bool {
    let sun = astro::sun(time, sky);
    let anti = Place {
        east: -sun.east,
        north: -sun.north,
        up: -sun.up,
    };
    let sun_radius = sky.sun_diameter / 2.0;
    let moons: Vec<(Place, f64, f64)> = (sky.moons.iter())
        .map(|def| {
            let parallax = astro::deg(libm::asin(1.0 / def.distance));
            (
                astro::moon(time, sky, def),
                def.diameter(sky) / 2.0,
                parallax,
            )
        })
        .collect();
    let eclipse = moons.iter().any(|&(place, radius, parallax)| {
        astro::separation(place, sun) < sun_radius + radius + parallax + slack
            || astro::separation(place, anti) < parallax + radius + slack
    });
    let meet = moons.iter().enumerate().any(|(i, a)| {
        moons[i + 1..]
            .iter()
            .any(|b| astro::separation(a.0, b.0) < sky.conjunction + a.1 + b.1 + a.2 + b.2 + slack)
    });
    let line = moons.len() >= 2
        && moons.iter().all(|m| {
            let off = astro::separation(m.0, sun).min(astro::separation(m.0, anti));
            off < sky.alignment + slack
        });
    eclipse || meet || line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{MoonDef, STANDARD_SIZE};
    use crate::light::Light;
    use crate::time::{DAY, YEAR};

    /// A moon new at the epoch on a 30-day cycle, its node `node` degrees along the sun's path.
    fn moon(id: &str, size: u16, distance: f64, node: f64) -> MoonDef {
        MoonDef {
            id: id.into(),
            name: id.into(),
            color: Light::new(48, 28, 66, 0),
            sky: Light::DARK,
            size,
            period_days: 30,
            period_hours: 0,
            phase_offset_days: 0,
            inclination: 5.0,
            node_longitude: node,
            node_period_days: 0,
            distance,
        }
    }

    /// A sky on the latitude `latitude`, tilted as Earth, midsummer on the first day, its sun
    /// 0.53° across, a standard moon 0.55°, with `moons`.
    fn sky(latitude: f64, moons: Vec<MoonDef>) -> SkyDef {
        SkyDef {
            latitude,
            tilt: 23.44,
            midsummer: 0,
            sun_diameter: 0.53,
            moon_diameter: 0.55,
            conjunction: 1.0,
            alignment: 2.0,
            moons,
            ..SkyDef::default()
        }
    }

    /// The sun's ecliptic longitude at `time`, in degrees: where a node puts a new moon on the
    /// sun's path.
    fn sun_at(time: GameTime, sky: &SkyDef) -> f64 {
        astro::deg(astro::sun_longitude(time, sky))
    }

    /// Midnight before midsummer's noon at the pole: the sun up all night, 23° high.
    const POLE_MIDNIGHT: GameTime = GameTime::EPOCH;

    #[test]
    fn a_new_moon_on_its_node_eclipses_the_sun_totally_or_in_a_ring_by_its_size() {
        // A moon so far its place is the same from anywhere on the world: on its node at new
        // moon, it stands on the sun's centre.
        let probe = sky(90.0, vec![]);
        let node = sun_at(POLE_MIDNIGHT, &probe);
        let far = 1e6;
        let big = sky(90.0, vec![moon("big", STANDARD_SIZE, far, node)]);
        assert!(
            Sun::at(POLE_MIDNIGHT, &big).is_up(),
            "the premise: the sun is up"
        );
        assert_eq!(
            at(POLE_MIDNIGHT, &big),
            [SkyEvent::SolarEclipse {
                moon: 0,
                kind: Eclipse::Total
            }],
            "0.55° covers 0.53°"
        );
        let small = sky(90.0, vec![moon("small", 50, far, node)]);
        assert_eq!(
            at(POLE_MIDNIGHT, &small),
            [SkyEvent::SolarEclipse {
                moon: 0,
                kind: Eclipse::Annular
            }],
            "0.275° stands inside 0.53°"
        );
    }

    #[test]
    fn a_new_moon_off_its_node_passes_the_sun_by() {
        let probe = sky(90.0, vec![]);
        let node = sun_at(POLE_MIDNIGHT, &probe) + 90.0;
        let off = sky(90.0, vec![moon("off", STANDARD_SIZE, 1e6, node)]);
        assert!(at(POLE_MIDNIGHT, &off).is_empty(), "5° from the sun's path");
    }

    #[test]
    fn a_new_moon_half_a_disc_off_the_suns_centre_eclipses_it_in_part() {
        // Its node a little behind it: it stands north of the sun by `sin β = sin i sin(λ − Ω)`.
        let probe = sky(90.0, vec![]);
        let lambda = sun_at(POLE_MIDNIGHT, &probe);
        // β = 0.4°: the discs (radii 0.275° and 0.265°) overlap, neither inside the other.
        let from_node = astro::deg(libm::asin(
            libm::sin(astro::rad(0.4)) / libm::sin(astro::rad(5.0)),
        ));
        let part = sky(
            90.0,
            vec![moon("part", STANDARD_SIZE, 1e6, lambda - from_node)],
        );
        assert_eq!(
            at(POLE_MIDNIGHT, &part),
            [SkyEvent::SolarEclipse {
                moon: 0,
                kind: Eclipse::Partial
            }]
        );
    }

    #[test]
    fn a_near_moon_stands_lower_from_the_land_by_its_parallax() {
        let overhead = Place {
            east: 0.0,
            north: 0.0,
            up: 1.0,
        };
        let (place, distance) = astro::topocentric(overhead, 60.0);
        assert_eq!(
            (place, distance),
            (overhead, 59.0),
            "overhead: one radius nearer"
        );
        let rising = Place {
            east: 1.0,
            north: 0.0,
            up: 0.0,
        };
        let (place, _) = astro::topocentric(rising, 60.0);
        let parallax = astro::deg(libm::atan(1.0 / 60.0));
        assert!(
            (-place.elevation() - parallax).abs() < 1e-9,
            "on the horizon: lowered by atan(1/60)"
        );
    }

    /// Midnight at the equator on the night of a full moon: a 30-day moon full at the epoch.
    fn full(def: MoonDef) -> MoonDef {
        MoonDef {
            phase_offset_days: 15,
            ..def
        }
    }

    #[test]
    fn a_full_moon_on_its_node_goes_wholly_into_the_worlds_shadow() {
        let probe = sky(0.0, vec![]);
        let node = sun_at(GameTime::EPOCH, &probe) + 180.0;
        let on = sky(0.0, vec![full(moon("moon", STANDARD_SIZE, 60.0, node))]);
        // The umbra at 60 radii: asin(1/60) = 0.955°, less the sun's 0.265°, 0.690° across from
        // the shadow's centre; the moon's 0.275° radius fits inside.
        assert_eq!(
            at(GameTime::EPOCH, &on),
            [SkyEvent::LunarEclipse {
                moon: 0,
                kind: Eclipse::Total
            }]
        );
        let off = sky(
            0.0,
            vec![full(moon("moon", STANDARD_SIZE, 60.0, node + 90.0))],
        );
        assert!(at(GameTime::EPOCH, &off).is_empty(), "5° from the shadow");
        let beyond = sky(0.0, vec![full(moon("moon", STANDARD_SIZE, 300.0, node))]);
        assert!(
            at(GameTime::EPOCH, &beyond).is_empty(),
            "at 300 radii the umbra (asin(1/300) = 0.19° < 0.265°) ends before the moon"
        );
    }

    #[test]
    fn a_days_eclipse_is_told_once_at_its_greatest() {
        let probe = sky(0.0, vec![]);
        let node = sun_at(GameTime::EPOCH, &probe) + 180.0;
        let on = sky(0.0, vec![full(moon("moon", STANDARD_SIZE, 60.0, node))]);
        // Late in the day the moon is still in the shadow, but only in part or not at all; the
        // day is told by midnight's total eclipse.
        let evening = GameTime::from_seconds(DAY - 60);
        assert_eq!(
            on_day(evening, &on),
            [SkyEvent::LunarEclipse {
                moon: 0,
                kind: Eclipse::Total
            }]
        );
    }

    #[test]
    fn two_moons_in_one_place_meet_and_the_nearer_covers_the_farther() {
        let probe = sky(0.0, vec![]);
        let node = sun_at(GameTime::EPOCH, &probe) + 90.0;
        // Both full and off the shadow's line (their node a quarter turn away), so they stand
        // together high at midnight, 5° off the line through the sun; nearly as far, so the land
        // shifts them alike.
        let a = full(moon("a", STANDARD_SIZE, 60.0, node));
        let b = full(moon("b", 50, 58.0, node));
        let both = sky(0.0, vec![a.clone(), b.clone()]);
        assert_eq!(
            at(GameTime::EPOCH, &both),
            [SkyEvent::Conjunction {
                near: 1,
                far: 0,
                occults: true
            }]
        );
        // A day apart along their paths: 12° apart in the sky.
        let later = MoonDef {
            phase_offset_days: 16,
            ..b
        };
        let apart = sky(0.0, vec![a, later]);
        assert!(at(GameTime::EPOCH, &apart).is_empty());
    }

    #[test]
    fn the_sun_and_every_moon_in_one_line_is_the_great_alignment() {
        let probe = sky(0.0, vec![]);
        let sun = sun_at(GameTime::EPOCH, &probe);
        // Each a quarter turn from its node: 5° off the line, too far for an eclipse, too far for
        // the alignment unless it reaches past 5°.
        let full_one = full(moon("a", STANDARD_SIZE, 60.0, sun + 90.0));
        let new_one = moon("b", 50, 30.0, sun - 90.0);
        let mut aligned = sky(0.0, vec![full_one.clone(), new_one.clone()]);
        aligned.alignment = 4.9;
        assert!(!at(GameTime::EPOCH, &aligned).contains(&SkyEvent::Alignment));
        aligned.alignment = 5.1;
        assert!(at(GameTime::EPOCH, &aligned).contains(&SkyEvent::Alignment));
        let quarter = MoonDef {
            phase_offset_days: 7,
            ..new_one
        };
        let mut not = sky(0.0, vec![full_one.clone(), quarter]);
        not.alignment = 5.1;
        assert!(!at(GameTime::EPOCH, &not).contains(&SkyEvent::Alignment));
        let mut alone = sky(0.0, vec![full_one]);
        alone.alignment = 5.1;
        assert!(
            !at(GameTime::EPOCH, &alone).contains(&SkyEvent::Alignment),
            "one moon is no alignment"
        );
    }

    #[test]
    fn a_moons_nodes_slide_westward_once_a_node_period() {
        let def = MoonDef {
            node_longitude: 30.0,
            node_period_days: 360,
            ..moon("m", STANDARD_SIZE, 60.0, 0.0)
        };
        let node = |t: u64| astro::deg(astro::node_longitude(GameTime::from_seconds(t), &def));
        assert!((node(0) - 30.0).abs() < 1e-9);
        assert!((node(YEAR / 4) - -60.0).abs() < 1e-9, "a quarter turn west");
        assert!((node(YEAR) - 30.0).abs() < 1e-9, "once round in a year");
        let still = moon("m", STANDARD_SIZE, 60.0, 30.0);
        let fixed = astro::deg(astro::node_longitude(
            GameTime::from_seconds(YEAR / 4),
            &still,
        ));
        assert!(
            (fixed - 30.0).abs() < 1e-9,
            "a node period of 0 stands still"
        );
    }

    /// The built-in sky's events, a line per day with any, and their counts: `ASCMEARC_FROM`
    /// (a year, default 1444) for `ASCMEARC_YEARS` (default 10) years. `cargo test --release -p
    /// ascmearc-core --lib print_sky_events -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn print_sky_events() {
        let content = crate::test_support::builtin();
        let sky = content.sky();
        let var = |name: &str, default: u64| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        let (from, years) = (var("ASCMEARC_FROM", 1444), var("ASCMEARC_YEARS", 10));
        let mut counts: std::collections::BTreeMap<String, u32> = Default::default();
        for day in 0..years * 360 {
            let t = GameTime::from_seconds((from - 1) * YEAR + day * DAY);
            let events = on_day(t, sky);
            if events.is_empty() {
                continue;
            }
            println!("{t}: {events:?}");
            for e in events {
                let key = format!("{e:?}");
                *counts.entry(key).or_default() += 1;
            }
        }
        for (k, n) in counts {
            println!("{n:5} {k}");
        }
    }
}
