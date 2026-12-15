//! The sky's frame (`assets/data/sky.toml`): where on its world the land lies (its latitude), how
//! far that world's axis is tilted, the day of midsummer, and the moons: how many there are, how
//! they look, how fast they wax and wane, and how far their paths lean from the sun's. Where the
//! sun and the moons stand and the light they give at a moment is [`crate::light::Sky`]. Without
//! the file the land lies on the equator of an untilted world (the sun rises at six and sets at
//! six every day, straight overhead at noon) and there are no moons: nights are dark.

use super::ContentError;
use crate::light::Light;
use crate::time::{DAY, DAYS_PER_MONTH, GameTime, MONTHS_PER_YEAR};
use serde::Deserialize;

/// Apparent size of a standard moon, in percent: one of this size gives its `color` and `sky`
/// at full moon, high in the night sky.
pub const STANDARD_SIZE: u16 = 100;
/// [`MoonDef::phase_at`] of a whole cycle (16-bit fixed point).
pub const PHASE_ONE: u32 = 1 << 16;

/// The tilt of a moon's path against the sun's where its data gives none, in degrees: Earth's
/// Moon's.
pub const MOON_INCLINATION: f64 = 5.14;

/// A moon's distance where its data gives none, in radii of the world: Earth's Moon's (60.3),
/// rounded.
pub const MOON_DISTANCE: f64 = 60.0;

/// The sky over the land: the frame the sun moves in, and the moons.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyDef {
    /// How far north of the equator the land lies, in degrees (south is negative).
    pub latitude: f64,
    /// The tilt of the world's axis against its path around the sun, in degrees: how far the sun
    /// stands north of the equator at midsummer.
    pub tilt: f64,
    /// The day of the year (0 the first day of the first month) whose noon is midsummer, the
    /// sun farthest north; midwinter is half a year later, the equinoxes a quarter either side.
    pub midsummer: u32,
    /// The sun's apparent diameter, in degrees.
    pub sun_diameter: f64,
    /// The apparent diameter of a standard moon ([`STANDARD_SIZE`]) seen from the world's
    /// centre, in degrees: a moon's is this times its `size` over the standard.
    pub moon_diameter: f64,
    /// Two moons within this many degrees of each other in the night sky are in conjunction.
    pub conjunction: f64,
    /// Every moon within this many degrees of the line through the sun and the world (beside the
    /// sun or opposite it) is the great alignment.
    pub alignment: f64,
    /// In file order.
    pub moons: Vec<MoonDef>,
    /// How the sky's light reaches into roofed rooms (none without the file).
    pub indoors: IndoorLight,
}

/// Daylight and moonlight indoors (#3483; `[indoors]` in `data/sky.toml`): a roofed cell that
/// lets light through gets the light of open ground, less a share for each step from the open
/// sky (through cells that let light through), up to `reach` steps ([`crate::light::SkyView`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndoorLight {
    /// The percent of the light kept at each step, 0 to 100.
    pub keep: u16,
    /// The most steps it goes in, 0 to [`IndoorLight::MAX_REACH`]; 0: none.
    pub reach: u8,
}

impl IndoorLight {
    /// The farthest the light may be set to go in, which bounds the cells it is found over.
    pub const MAX_REACH: u8 = 16;
}

/// One moon of the sky.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoonDef {
    /// Its id: its name is the lexicon's `moon:<id>`.
    pub id: String,
    /// Its name as English says it, a proper name with its own article if it has one ("the
    /// Moon", "Wrecca").
    pub name: String,
    /// Direct light of this moon when full and high in the night sky, `[r, g, b, uv]` (it falls
    /// on every cell under the open sky that no taller terrain shades from it).
    pub color: Light,
    /// Light from the sky around it at the same moment, on every cell under the open sky, shaded
    /// or not (default none).
    #[serde(default)]
    pub sky: Light,
    /// Apparent diameter in percent of a standard moon (default 100); its light scales with its
    /// area, the square of this.
    #[serde(default = "standard_size")]
    pub size: u16,
    /// Days from new moon to new moon.
    pub period_days: u32,
    /// Hours on top of `period_days` (default 0, under 24): a cycle that is not a whole number
    /// of days brings its new and full moons at a different hour each time.
    #[serde(default)]
    pub period_hours: u32,
    /// The moon's age (days since its last new moon) at the calendar epoch (default 0: new on
    /// the first day of the first year).
    #[serde(default)]
    pub phase_offset_days: u32,
    /// The tilt of its path against the sun's, in degrees (default [`MOON_INCLINATION`]): how far
    /// north or south of the sun's path it may stand.
    #[serde(default = "moon_inclination")]
    pub inclination: f64,
    /// Where its path crosses the sun's going north (its ascending node) at the calendar epoch,
    /// in degrees of the sun's path from the spring point (default 0).
    #[serde(default)]
    pub node_longitude: f64,
    /// Days its nodes take to slide once round the sky, westward, against the moon's own motion
    /// (default 0: they stand still).
    #[serde(default)]
    pub node_period_days: u32,
    /// How far it is from the world's centre, in radii of the world (default [`MOON_DISTANCE`]):
    /// how much its place shifts with where on the world it is seen from, and how wide the
    /// world's shadow is where it crosses it.
    #[serde(default = "moon_distance")]
    pub distance: f64,
}

fn standard_size() -> u16 {
    STANDARD_SIZE
}

fn moon_inclination() -> f64 {
    MOON_INCLINATION
}

fn moon_distance() -> f64 {
    MOON_DISTANCE
}

impl MoonDef {
    /// How far through its cycle the moon is at `time`, in 1/[`PHASE_ONE`]: 0 at new moon, a
    /// quarter at first quarter, half at full moon, three quarters at last quarter.
    pub fn phase_at(&self, time: GameTime) -> u32 {
        let period = self.period();
        let age = (time.seconds() + u64::from(self.phase_offset_days) * DAY) % period;
        (age * u64::from(PHASE_ONE) / period) as u32
    }

    /// Seconds from new moon to new moon.
    pub fn period(&self) -> u64 {
        u64::from(self.period_days) * DAY + u64::from(self.period_hours) * crate::time::HOUR
    }

    /// Its apparent diameter seen from the world's centre, in degrees.
    pub fn diameter(&self, sky: &SkyDef) -> f64 {
        sky.moon_diameter * f64::from(self.size) / f64::from(STANDARD_SIZE)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkyFile {
    #[serde(default)]
    latitude: f64,
    #[serde(default)]
    tilt: f64,
    /// `[month, day]`, both from 1.
    #[serde(default = "first_day")]
    midsummer: [u32; 2],
    #[serde(default = "sun_diameter")]
    sun_diameter: f64,
    #[serde(default = "standard_diameter")]
    moon_diameter: f64,
    #[serde(default = "conjunction")]
    conjunction: f64,
    #[serde(default = "alignment")]
    alignment: f64,
    #[serde(default)]
    moon: Vec<MoonDef>,
    #[serde(default)]
    indoors: IndoorLight,
}

fn first_day() -> [u32; 2] {
    [1, 1]
}

/// The sun's apparent diameter where the file gives none, in degrees: Earth's sun's (0.533).
fn sun_diameter() -> f64 {
    0.53
}

/// A standard moon's apparent diameter where the file gives none, in degrees: Earth's Moon's
/// (0.518).
fn standard_diameter() -> f64 {
    0.52
}

fn conjunction() -> f64 {
    1.0
}

fn alignment() -> f64 {
    2.0
}

/// Parses and checks `data/sky.toml`.
pub(super) fn parse(file: &str, text: &str) -> Result<SkyDef, ContentError> {
    let err = |m: String| ContentError::new(file, m);
    let parsed: SkyFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    if !(-90.0..=90.0).contains(&parsed.latitude) {
        return Err(err("`latitude` is from -90 to 90 degrees".into()));
    }
    if !(0.0..=90.0).contains(&parsed.tilt) {
        return Err(err("`tilt` is from 0 to 90 degrees".into()));
    }
    let [month, day] = parsed.midsummer;
    if !(1..=MONTHS_PER_YEAR as u32).contains(&month) || !(1..=DAYS_PER_MONTH as u32).contains(&day)
    {
        return Err(err(format!(
            "`midsummer` is [month, day]: [{month}, {day}] is not a day of the calendar"
        )));
    }
    if let Some((i, moon)) =
        (parsed.moon.iter().enumerate()).find(|(_, m)| !(0.0..=90.0).contains(&m.inclination))
    {
        return Err(err(format!(
            "moon {} (`{}`): `inclination` is from 0 to 90 degrees",
            i + 1,
            moon.name
        )));
    }
    for (field, value, range) in [
        ("sun_diameter", parsed.sun_diameter, 0.0..=10.0),
        ("moon_diameter", parsed.moon_diameter, 0.0..=10.0),
        ("conjunction", parsed.conjunction, 0.0..=90.0),
        ("alignment", parsed.alignment, 0.0..=90.0),
    ] {
        if !range.contains(&value) {
            return Err(err(format!(
                "`{field}` is from {} to {} degrees",
                range.start(),
                range.end()
            )));
        }
    }
    if let Some((i, moon)) =
        (parsed.moon.iter().enumerate()).find(|(_, m)| !(2.0..=1e6).contains(&m.distance))
    {
        return Err(err(format!(
            "moon {} (`{}`): `distance` is from 2 to 1000000 radii of the world",
            i + 1,
            moon.name
        )));
    }
    if let Some((i, moon)) = (parsed.moon.iter().enumerate())
        .find(|(i, m)| parsed.moon[..*i].iter().any(|o| o.id == m.id))
    {
        return Err(err(format!(
            "moon {} (`{}`): another moon has the id `{}`",
            i + 1,
            moon.name,
            moon.id
        )));
    }
    // The phase is the time modulo the period.
    if let Some((i, moon)) = (parsed.moon.iter().enumerate()).find(|(_, m)| m.period_hours >= 24) {
        return Err(err(format!(
            "moon {} (`{}`): `period_hours` is under 24",
            i + 1,
            moon.name
        )));
    }
    if let Some((i, moon)) = (parsed.moon.iter().enumerate()).find(|(_, m)| m.period_days == 0) {
        return Err(err(format!(
            "moon {} (`{}`): `period_days` is at least 1",
            i + 1,
            moon.name
        )));
    }
    let indoors = parsed.indoors;
    if indoors.keep > 100 || indoors.reach > IndoorLight::MAX_REACH {
        return Err(err(format!(
            "`indoors`: `keep` is from 0 to 100 percent and `reach` from 0 to {} steps",
            IndoorLight::MAX_REACH
        )));
    }
    Ok(SkyDef {
        latitude: parsed.latitude,
        tilt: parsed.tilt,
        midsummer: (month - 1) * DAYS_PER_MONTH as u32 + day - 1,
        sun_diameter: parsed.sun_diameter,
        moon_diameter: parsed.moon_diameter,
        conjunction: parsed.conjunction,
        alignment: parsed.alignment,
        moons: parsed.moon,
        indoors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"
[[moon]]
id = "moon"
name = "Moon"
color = [48, 28, 66, 0]
sky = [11, 7, 15, 0]
period_days = 30
"#;

    #[test]
    fn parses_moons_with_defaults() {
        let sky = parse("sky", ONE).expect("valid");
        assert_eq!(sky.moons.len(), 1);
        let moon = &sky.moons[0];
        assert_eq!((moon.size, moon.phase_offset_days), (STANDARD_SIZE, 0));
        assert_eq!(moon.inclination, MOON_INCLINATION);
        assert_eq!(moon.color, Light::new(48, 28, 66, 0));
        assert_eq!((sky.latitude, sky.tilt, sky.midsummer), (0.0, 0.0, 0));
        assert!(parse("sky", "").expect("no moons").moons.is_empty());
        let placed = parse(
            "sky",
            &format!("latitude = 60.17\ntilt = 23.44\nmidsummer = [6, 21]\n{ONE}"),
        )
        .expect("valid");
        assert_eq!((placed.latitude, placed.tilt), (60.17, 23.44));
        assert_eq!(placed.midsummer, 5 * 30 + 20, "the 21st of the sixth month");
    }

    #[test]
    fn rejects_bad_moons() {
        for (bad, why) in [
            (ONE.replace("30", "0"), "period_days"),
            (format!("{ONE}tides = 2\n"), "unknown field"),
            (format!("latitude = 91.0\n{ONE}"), "latitude"),
            (format!("tilt = -1.0\n{ONE}"), "tilt"),
            (format!("midsummer = [13, 1]\n{ONE}"), "midsummer"),
            (format!("{ONE}inclination = 95.0\n"), "inclination"),
        ] {
            let e = parse("sky", &bad).expect_err(why);
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn the_phase_runs_through_one_cycle_per_period() {
        let sky = parse("sky", ONE).expect("valid");
        let moon = &sky.moons[0];
        let at = |month, day, hour| GameTime::from_calendar(1, month, day, hour, 0).expect("valid");
        assert_eq!(moon.phase_at(at(1, 1, 0)), 0, "new at the epoch");
        assert_eq!(
            moon.phase_at(at(1, 16, 0)),
            PHASE_ONE / 2,
            "full on the 16th"
        );
        assert_eq!(moon.phase_at(at(1, 8, 12)), PHASE_ONE / 4, "first quarter");
        assert_eq!(
            moon.phase_at(at(4, 1, 0)),
            0,
            "a 30-day moon follows the month"
        );
        let mut last = 0;
        for day in 1..=30 {
            let phase = moon.phase_at(at(2, day, 6));
            assert!(phase > last || day == 1, "waxes through the month");
            last = phase;
        }
        let offset = MoonDef {
            phase_offset_days: 15,
            ..moon.clone()
        };
        assert_eq!(
            offset.phase_at(at(1, 1, 0)),
            PHASE_ONE / 2,
            "full at the epoch"
        );
        let week = MoonDef {
            period_days: 7,
            ..moon.clone()
        };
        assert_eq!(week.phase_at(at(1, 8, 0)), 0);
        assert_eq!(week.phase_at(at(1, 4, 12)), PHASE_ONE / 2);
    }
}
