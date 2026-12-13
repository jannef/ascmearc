//! Where the sun and the moons stand in the sky: spherical astronomy on the sky's frame
//! ([`SkyDef`]: the land's latitude, the world's tilt, the day of midsummer).
//!
//! **The sun** moves along the ecliptic once a game year (the calendar's 360 days, not Earth's
//! 365.24: the game's year is its own), evenly (a circular orbit): its ecliptic longitude is a
//! quarter turn at noon on the day of midsummer, so the spring equinox is a quarter of a year
//! before it and midwinter half a year after. Its declination follows from the tilt, `sin δ =
//! sin ε sin λ`; its hour angle from the clock, 0 at 12:00 (the clock is local solar time: no
//! longitude in a time zone, no equation of time). Its height is `sin h = sin φ sin δ + cos φ cos δ
//! cos H`. Nothing is stored: day length, white nights, and the low winter sun all follow from
//! the height alone.
//!
//! **A moon** stands on the ecliptic its phase ahead of the sun (its elongation: a new moon with
//! the sun, a full moon opposite), lifted off it by its inclination, `sin β = sin i sin(λ − Ω)`,
//! where `Ω` is its ascending node, sliding westward once every `node_period_days` (#3381: so
//! its eclipses wander through the year, as Earth's Moon's do). Its right ascension and
//! declination follow from the tilt, and its hour angle is the sun's plus the difference of their
//! right ascensions. That is its place seen from the world's centre; [`topocentric`] shifts it
//! for the land, by the moon's `distance` (the sky's events need it; the light does not).
//!
//! **Determinism**: floating point with `libm`'s pure-Rust functions only, never the
//! platform's (`f64::sin` and kin round their last bits differently from one system to the
//! next); the rest is IEEE arithmetic, exact everywhere. Callers round the results to whole
//! tenths of a degree and 1/256 cells before any rule reads them.

use crate::content::{MoonDef, PHASE_ONE, SkyDef};
use crate::time::{DAY, GameTime, YEAR};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The height of the sun's centre at sunrise and sunset, in degrees: its upper rim on the
/// horizon, lifted by the air's refraction (the standard −50′).
pub const SUNRISE: f64 = -0.833;

/// `d` degrees in radians.
pub(crate) fn rad(d: f64) -> f64 {
    d * (PI / 180.0)
}

/// `r` radians in degrees.
pub(crate) fn deg(r: f64) -> f64 {
    r * (180.0 / PI)
}

/// A body's direction in the local sky, a unit vector: east, north, and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub east: f64,
    pub north: f64,
    pub up: f64,
}

impl Place {
    /// Its height above the horizon, in degrees (negative below).
    pub fn elevation(&self) -> f64 {
        deg(libm::asin(self.up.clamp(-1.0, 1.0)))
    }
}

/// The sun's ecliptic longitude at `time`: 0 at the spring equinox, a quarter turn at noon on
/// midsummer's day, once round each year.
pub(crate) fn sun_longitude(time: GameTime, sky: &SkyDef) -> f64 {
    let midsummer = u64::from(sky.midsummer) * DAY + DAY / 2;
    let since = (time.seconds() % YEAR + YEAR - midsummer) % YEAR;
    TAU * (since as f64 / YEAR as f64) + FRAC_PI_2
}

/// The sun's hour angle at `time`: 0 at noon (12:00), a half turn at midnight, growing westward.
pub(crate) fn sun_hour_angle(time: GameTime) -> f64 {
    TAU * ((f64::from(time.second_of_day()) - (DAY / 2) as f64) / DAY as f64)
}

/// A point at ecliptic longitude `lambda` and latitude `beta` in right ascension and
/// declination, on a world tilted `tilt` (all radians).
pub(crate) fn equatorial(lambda: f64, beta: f64, tilt: f64) -> (f64, f64) {
    let (sl, cl) = (libm::sin(lambda), libm::cos(lambda));
    let (sb, cb) = (libm::sin(beta), libm::cos(beta));
    let (se, ce) = (libm::sin(tilt), libm::cos(tilt));
    let dec = libm::asin((sb * ce + cb * se * sl).clamp(-1.0, 1.0));
    let ra = libm::atan2(sl * cb * ce - sb * se, cl * cb);
    (ra, dec)
}

/// Where a body at declination `dec` and hour angle `hour` stands, seen from `latitude` (all
/// radians).
pub(crate) fn horizontal(latitude: f64, dec: f64, hour: f64) -> Place {
    let (sp, cp) = (libm::sin(latitude), libm::cos(latitude));
    let (sd, cd) = (libm::sin(dec), libm::cos(dec));
    let (sh, ch) = (libm::sin(hour), libm::cos(hour));
    Place {
        east: -cd * sh,
        north: cp * sd - sp * cd * ch,
        up: sp * sd + cp * cd * ch,
    }
}

/// The sun's declination at `time`, in radians.
pub(crate) fn sun_declination(time: GameTime, sky: &SkyDef) -> f64 {
    let sin = libm::sin(rad(sky.tilt)) * libm::sin(sun_longitude(time, sky));
    libm::asin(sin.clamp(-1.0, 1.0))
}

/// Where the sun stands at `time`.
pub(crate) fn sun(time: GameTime, sky: &SkyDef) -> Place {
    let dec = sun_declination(time, sky);
    horizontal(rad(sky.latitude), dec, sun_hour_angle(time))
}

/// How far east of the sun along the ecliptic a moon at `phase` (1/[`PHASE_ONE`] of its cycle)
/// stands, in radians: none at new moon, a quarter turn at first quarter, half at full.
pub fn elongation(phase: u32) -> f64 {
    TAU * (f64::from(phase) / f64::from(PHASE_ONE))
}

/// The longitude of the moon `def`'s ascending node at `time`, in radians: its
/// `node_longitude` at the epoch, less a whole turn every `node_period_days` (none when 0).
pub(crate) fn node_longitude(time: GameTime, def: &MoonDef) -> f64 {
    let start = rad(def.node_longitude);
    if def.node_period_days == 0 {
        return start;
    }
    let period = u64::from(def.node_period_days) * DAY;
    start - TAU * ((time.seconds() % period) as f64 / period as f64)
}

/// The moon `def`'s ecliptic longitude and latitude at `time` (radians), seen from the world's
/// centre.
pub(crate) fn moon_ecliptic(time: GameTime, sky: &SkyDef, def: &MoonDef) -> (f64, f64) {
    let lambda = sun_longitude(time, sky) + elongation(def.phase_at(time));
    let from_node = lambda - node_longitude(time, def);
    let beta = libm::asin(libm::sin(rad(def.inclination)) * libm::sin(from_node));
    (lambda, beta)
}

/// Where the moon `def` stands at `time`, seen from the world's centre.
pub(crate) fn moon(time: GameTime, sky: &SkyDef, def: &MoonDef) -> Place {
    let tilt = rad(sky.tilt);
    let sun = sun_longitude(time, sky);
    let (lambda, beta) = moon_ecliptic(time, sky, def);
    let (sun_ra, _) = equatorial(sun, 0.0, tilt);
    let (ra, dec) = equatorial(lambda, beta, tilt);
    horizontal(rad(sky.latitude), dec, sun_hour_angle(time) + sun_ra - ra)
}

/// The moon at `place` (seen from the world's centre) `distance` world radii away, seen from the
/// land on the world's surface: its direction (a unit vector) and its distance from there, in
/// world radii. The land is one radius up from the centre, so the moon stands a little lower,
/// most of all near the horizon (its parallax).
pub(crate) fn topocentric(place: Place, distance: f64) -> (Place, f64) {
    let (east, north, up) = (
        place.east * distance,
        place.north * distance,
        place.up * distance - 1.0,
    );
    let length = libm::sqrt(east * east + north * north + up * up);
    let unit = Place {
        east: east / length,
        north: north / length,
        up: up / length,
    };
    (unit, length)
}

/// The angle between two directions (unit vectors), in degrees.
pub(crate) fn separation(a: Place, b: Place) -> f64 {
    let dot = a.east * b.east + a.north * b.north + a.up * b.up;
    let cross = [
        a.north * b.up - a.up * b.north,
        a.up * b.east - a.east * b.up,
        a.east * b.north - a.north * b.east,
    ];
    let sine = libm::sqrt(cross.iter().map(|c| c * c).sum::<f64>());
    deg(libm::atan2(sine, dot))
}

/// The first whole second after `from`, within three days, at which the sun has risen
/// (`rising`) or set: `up` (the sun is above [`SUNRISE`] at a moment) turns true, or false. The
/// hour angle of the crossing comes from the height's formula solved for it, `cos H = (sin h₀ −
/// sin φ sin δ) / (cos φ cos δ)`, three times over with the declination of the last guess; the
/// last few seconds are found by asking `up` itself, so the answer agrees with it exactly.
/// `None` where the sun neither rises nor sets in that time (a polar day or night).
pub(crate) fn sun_crossing(
    from: GameTime,
    sky: &SkyDef,
    rising: bool,
    up: impl Fn(GameTime) -> bool,
) -> Option<GameTime> {
    let latitude = rad(sky.latitude);
    let (sp, cp) = (libm::sin(latitude), libm::cos(latitude));
    let sin_h0 = libm::sin(rad(SUNRISE));
    let midnight = from.seconds() - u64::from(from.second_of_day());
    for day in 0..3 {
        let noon = (midnight + day * DAY + DAY / 2) as f64;
        let mut at = noon;
        let mut crosses = true;
        for _ in 0..3 {
            let dec = sun_declination(GameTime::from_seconds(at.max(0.0) as u64), sky);
            let cos_h = (sin_h0 - sp * libm::sin(dec)) / (cp * libm::cos(dec));
            if !(-1.0..=1.0).contains(&cos_h) {
                crosses = false;
                break;
            }
            let hour = libm::acos(cos_h) / TAU * DAY as f64;
            at = if rising { noon - hour } else { noon + hour };
        }
        if !crosses || at < 0.0 {
            continue;
        }
        // The exact second: the first at which `up` says it has happened.
        let mut t = libm::round(at) as u64;
        let happened = |t: u64| up(GameTime::from_seconds(t)) == rising;
        for _ in 0..600 {
            if happened(t) {
                break;
            }
            t += 1;
        }
        for _ in 0..600 {
            if t == 0 || !happened(t - 1) {
                break;
            }
            t -= 1;
        }
        if t > from.seconds() && happened(t) {
            return Some(GameTime::from_seconds(t));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moons_phase_is_its_elongation_from_the_sun() {
        assert_eq!(elongation(0), 0.0);
        assert_eq!(
            elongation(PHASE_ONE / 4),
            FRAC_PI_2,
            "first quarter: 90° east"
        );
        assert_eq!(elongation(PHASE_ONE / 2), PI, "full: opposite the sun");
        assert_eq!(elongation(3 * PHASE_ONE / 4), 3.0 * FRAC_PI_2);
    }

    #[test]
    fn the_ecliptic_on_the_equator_is_the_equator() {
        for lambda in [0.0, 0.7, FRAC_PI_2, 2.0, -1.0] {
            let (ra, dec) = equatorial(lambda, 0.0, 0.0);
            assert!((ra - libm::atan2(libm::sin(lambda), libm::cos(lambda))).abs() < 1e-12);
            assert!(dec.abs() < 1e-12);
        }
        // At the solstice point the declination is the tilt.
        let (_, dec) = equatorial(FRAC_PI_2, 0.0, rad(23.44));
        assert!((deg(dec) - 23.44).abs() < 1e-9);
    }
}
