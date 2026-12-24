//! Moonlight on levels under the open sky, and the sky as a whole
//! ([`Sky`]).
//!
//! **Moons** are content ([`MoonDef`], `data/sky.toml`), each with its own cycle from new moon to
//! new moon ([`MoonDef::phase_at`]).
//!
//! **Where a moon stands** ([`super::astro`]): on the sun's path through the stars (the
//! ecliptic), its phase ahead of the sun (its elongation: a new moon beside the sun, a first
//! quarter a quarter turn east of it, a full moon opposite), tilted off that path by its
//! `inclination`. So a full moon stands high on a winter night and low on a summer one, as the
//! sun does six months later; a new moon is up by day, and a full moon rises about when the sun
//! sets. Its elevation, its direction, and the shadows it casts come from the same functions as
//! the sun's.
//!
//! **Light**: its `color` (direct light, shaded by tall terrain like sunlight) and its `sky`
//! (on every cell under the sky, shaded or not), both scaled by
//! - the lit fraction of its disc, `(1 − cos phase) / 2`: none at new moon, all at full moon;
//! - its height ([`RISE`]): fading in over its first degrees above the horizon, all from 40°;
//! - the daylight, which drowns it: it grows by as much as the sky's light at sunset has faded
//!   ([`Sun::dusk`]), so dusk never brightens towards a moonlit night;
//! - its apparent size: the square of its `size` over [`STANDARD_SIZE`].
//!
//! Its place is rounded to tenths of a degree and its lit fraction to 1/65 536, and the light is
//! integer math from there, so moonlight is the same on every platform.
//!
//! **The sky** ([`Sky::at`]) puts the sun and every moon of a moment together under the weather
//! of that moment: it is the one place where light from the sky is assembled, and where the
//! clouds ([`Clouds`]) dim it: the direct light of the sun and the moons, their sky light, and
//! the share of the direct light the clouds spread over the whole sky.

use super::Light;
use super::astro;
use super::sun::{ShadowSteps, Sun, shadow_of};
use crate::content::{MoonDef, PHASE_ONE, STANDARD_SIZE, SkyDef};
use crate::time::GameTime;
use crate::weather::{Clouds, Conditions};
use serde::Serialize;

/// [`Moon::lit_fraction`] of a whole disc.
pub const LIT_ONE: u32 = 1 << 16;

/// Moonlight by the moon's elevation (tenths of a degree), in per mille of its full light: it
/// fades in over its first degrees above the horizon and is full from 40°.
const RISE: [(i32, u32); 6] = [
    (0, 0),
    (20, 150),
    (60, 400),
    (120, 650),
    (250, 900),
    (400, 1000),
];

/// A moon at one moment: where it stands, how full it is, and the light it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Moon {
    /// The moon's index in [`crate::content::Content::moons`].
    pub index: u8,
    /// How far through its cycle it is, in 1/[`PHASE_ONE`]: 0 new, a half full.
    pub phase: u32,
    /// Height above the horizon in tenths of a degree; negative below it.
    pub elevation: i16,
    /// The shadow a cell one unit tall casts, pointing away from the moon, in
    /// 1/[`super::SHADOW_ONE`] cells: `[0, 0]` while it is down.
    pub shadow: [i16; 2],
    /// Direct moonlight on a cell it reaches; dark while it is down, new, or drowned by daylight.
    pub light: Light,
    /// Light from the sky around the moon on every cell under it, shaded or not.
    pub sky: Light,
}

impl Moon {
    /// The moon `def` (index `index`) of the sky `sky` at `time`, with `sun` the sun of that
    /// moment.
    pub fn at(time: GameTime, sun: &Sun, sky: &SkyDef, def: &MoonDef, index: u8) -> Moon {
        let phase = def.phase_at(time);
        let place = astro::moon(time, sky, def);
        let elevation = libm::round(place.elevation() * 10.0) as i16;
        let up = elevation > 0;
        let (lit, rise) = if up {
            (lit_fraction(phase), rise(elevation))
        } else {
            (0, 0)
        };
        let scale = |light| scale(light, def.size, lit, rise, sun.dusk());
        Moon {
            index,
            phase,
            elevation,
            shadow: if up { shadow_of(place) } else { [0, 0] },
            light: scale(def.color),
            sky: scale(def.sky),
        }
    }

    /// The light of the moon `def` when full and high in the night sky, direct and sky light
    /// together: the most it ever gives.
    pub fn brightest(def: &MoonDef) -> Light {
        let full = |light| scale(light, def.size, LIT_ONE, 1000, 1000);
        full(def.color).saturating_add(full(def.sky))
    }

    /// Whether the moon is above the horizon (it may still give no light: new, or by day).
    pub fn is_up(&self) -> bool {
        self.elevation > 0
    }

    /// Whether its light falls on the land: it is up, not new, and the sun does not drown it.
    pub fn shines(&self) -> bool {
        !self.light.is_dark()
    }

    /// The lit fraction of its disc, in 1/[`LIT_ONE`].
    pub fn lit_fraction(&self) -> u32 {
        lit_fraction(self.phase)
    }

    /// Its phase by name.
    pub fn phase_name(&self) -> MoonPhase {
        MoonPhase::of(self.phase)
    }

    /// The cells a caster `height` cells tall shades from the moon, as offsets from it, nearest
    /// first (the line [`Sun::shadow_steps`] draws). Empty while the moon is down.
    pub fn shadow_steps(&self, height: u8) -> ShadowSteps {
        ShadowSteps::new(self.shadow, height)
    }
}

/// A moon's light through `clouds`.
fn dim(moon: Moon, clouds: Clouds) -> Moon {
    Moon {
        light: clouds.direct(moon.light),
        sky: clouds.sky(moon.sky, moon.light),
        ..moon
    }
}

/// `light` scaled by a moon's `size` (percent of [`STANDARD_SIZE`], by area), its `lit` fraction
/// (1/[`LIT_ONE`]), its `rise` (per mille, [`RISE`]), and the `dusk` ([`Sun::dusk`]).
fn scale(light: Light, size: u16, lit: u32, rise: u32, dusk: u32) -> Light {
    let size = u128::from(size);
    let num = u128::from(lit) * u128::from(rise) * u128::from(dusk) * size * size;
    let standard = u128::from(STANDARD_SIZE);
    let den = u128::from(LIT_ONE) * 1000 * 1000 * standard * standard;
    let [r, g, b, uv]: [u16; 4] = light.into();
    let c = |c: u16| u16::try_from(u128::from(c) * num / den).unwrap_or(u16::MAX);
    Light::new(c(r), c(g), c(b), c(uv))
}

/// The lit fraction of a moon's disc at `phase` (1/[`PHASE_ONE`] of its cycle), in
/// 1/[`LIT_ONE`]: `(1 − cos phase) / 2`, rounded.
fn lit_fraction(phase: u32) -> u32 {
    let lit = (1.0 - libm::cos(astro::elongation(phase))) / 2.0;
    libm::round(lit * f64::from(LIT_ONE)) as u32
}

/// Per mille of the full moonlight at `elevation` (tenths of a degree); see [`RISE`].
fn rise(elevation: i16) -> u32 {
    let e = i32::from(elevation);
    if e <= 0 {
        return 0;
    }
    for pair in RISE.windows(2) {
        let ((lo, a), (hi, b)) = (pair[0], pair[1]);
        if e <= hi {
            return a + (b - a) * (e - lo) as u32 / (hi - lo) as u32;
        }
    }
    RISE[RISE.len() - 1].1
}

/// The eight phases a moon is named by, each an eighth of its cycle centred on its moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum MoonPhase {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}

impl MoonPhase {
    const ALL: [MoonPhase; 8] = [
        MoonPhase::New,
        MoonPhase::WaxingCrescent,
        MoonPhase::FirstQuarter,
        MoonPhase::WaxingGibbous,
        MoonPhase::Full,
        MoonPhase::WaningGibbous,
        MoonPhase::LastQuarter,
        MoonPhase::WaningCrescent,
    ];

    /// The phase at `phase` (1/[`PHASE_ONE`] of the cycle, 0 new).
    pub fn of(phase: u32) -> Self {
        let eighth = (u64::from(phase % PHASE_ONE) * 16 + u64::from(PHASE_ONE)) / 2;
        Self::ALL[(eighth / u64::from(PHASE_ONE)) as usize % 8]
    }

    pub fn name(self) -> &'static str {
        match self {
            MoonPhase::New => "New moon",
            MoonPhase::WaxingCrescent => "Waxing crescent",
            MoonPhase::FirstQuarter => "First quarter",
            MoonPhase::WaxingGibbous => "Waxing gibbous",
            MoonPhase::Full => "Full moon",
            MoonPhase::WaningGibbous => "Waning gibbous",
            MoonPhase::LastQuarter => "Last quarter",
            MoonPhase::WaningCrescent => "Waning crescent",
        }
    }
}

/// The sun and every moon at one moment, over a level under the open sky, and the weather.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sky {
    /// The sun, its light as it comes through the clouds.
    pub sun: Sun,
    /// Every moon, in content order (up or not), their light as it comes through the clouds.
    pub moons: Vec<Moon>,
    /// The weather and its clouds.
    pub conditions: Conditions,
}

impl Sky {
    /// The sky `sky` at `time` under the weather `conditions`. The one place light from the sky
    /// is assembled: the clouds dim it here.
    pub fn at(time: GameTime, sky: &SkyDef, conditions: Conditions) -> Self {
        Self::clear(time, sky).under(conditions)
    }

    /// The sky `sky` at `time` with no clouds.
    pub fn clear(time: GameTime, sky: &SkyDef) -> Self {
        let sun = Sun::at(time, sky);
        let moons = (sky.moons.iter().enumerate())
            .map(|(i, def)| Moon::at(time, &sun, sky, def, i as u8))
            .collect();
        Self {
            sun,
            moons,
            conditions: Conditions::CLEAR,
        }
    }

    /// This clear sky ([`Sky::clear`]) under the weather `conditions`: its light through the
    /// clouds.
    pub fn under(&self, conditions: Conditions) -> Self {
        let clear = self.sun;
        let clouds = conditions.clouds;
        let sun = Sun {
            light: clouds.direct(clear.light),
            sky: clouds.sky(clear.sky, clear.light),
            ..clear
        };
        let moons = (self.moons.iter()).map(|&m| dim(m, clouds)).collect();
        Self {
            sun,
            moons,
            conditions,
        }
    }

    /// Light from the whole sky on every cell under it, shaded or not: the sun's sky light plus
    /// every moon's.
    pub fn glow(&self) -> Light {
        (self.moons.iter()).fold(self.sun.sky, |acc, m| acc.saturating_add(m.sky))
    }

    /// The light on open ground that nothing shades: the sky's, the sun's, and every moon's.
    pub fn open_ground(&self) -> Light {
        (self.moons.iter()).fold(self.glow().saturating_add(self.sun.light), |acc, m| {
            acc.saturating_add(m.light)
        })
    }

    /// The moons' light on open ground: direct and sky light of every moon together.
    pub fn moonlight(&self) -> Light {
        (self.moons.iter()).fold(Light::DARK, |acc, m| {
            acc.saturating_add(m.light).saturating_add(m.sky)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MOON_INCLINATION;

    /// The built-in moon's numbers (pinned here so the tests pin the math, not the content).
    fn moon() -> MoonDef {
        MoonDef {
            id: "moon".into(),
            name: "Moon".into(),
            color: Light::new(48, 28, 66, 0),
            sky: Light::new(11, 7, 15, 0),
            size: STANDARD_SIZE,
            period_days: 30,
            period_hours: 0,
            phase_offset_days: 0,
            inclination: MOON_INCLINATION,
            node_longitude: 0.0,
            node_period_days: 0,
            distance: crate::content::MOON_DISTANCE,
        }
    }

    /// Helsinki's latitude and Earth's tilt, midsummer on the 21st of the sixth month.
    fn helsinki(moons: Vec<MoonDef>) -> SkyDef {
        SkyDef {
            latitude: 60.17,
            tilt: 23.44,
            midsummer: 5 * 30 + 20,
            moons,
            ..SkyDef::default()
        }
    }

    fn at(month: u32, day: u32, hour: u32, minute: u32) -> GameTime {
        GameTime::from_calendar(1, month, day, hour, minute).expect("valid")
    }

    fn moon_at(def: &MoonDef, time: GameTime) -> Moon {
        let sky = helsinki(vec![def.clone()]);
        Moon::at(time, &Sun::at(time, &sky), &sky, def, 0)
    }

    /// A moon full at midnight before the 21st of `month`'s day.
    fn full_on_the_21st() -> MoonDef {
        MoonDef {
            phase_offset_days: 25,
            ..moon()
        }
    }

    #[test]
    fn the_moon_is_the_same_bits_everywhere() {
        // FNV-1a over the moon every ten minutes of a whole cycle: libm and IEEE arithmetic,
        // rounded, so the same on every platform. A deliberate change updates this value.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let def = moon();
        for step in 0..(30 * 24 * 6) {
            let m = moon_at(&def, GameTime::from_seconds(step * 600));
            let words = [m.elevation, m.shadow[0], m.shadow[1]].map(|w| w as u16);
            let [r, g, b, uv]: [u16; 4] = m.light.into();
            let [sr, sg, sb, suv]: [u16; 4] = m.sky.into();
            let values = [r, g, b, uv, sr, sg, sb, suv];
            let bytes = (m.phase.to_le_bytes().into_iter())
                .chain(words.iter().flat_map(|w| w.to_le_bytes()))
                .chain(values.iter().flat_map(|c| c.to_le_bytes()));
            for byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(hash, 0x2957_e08b_787d_dba5, "moon hash {hash:#018x}");
    }

    #[test]
    fn the_phases_wax_and_wane_over_the_cycle() {
        let def = moon();
        let lit = |day| moon_at(&def, at(1, day, 0, 0)).lit_fraction();
        let half = |day| {
            moon_at(&def, at(1, day, 12, 0))
                .lit_fraction()
                .abs_diff(LIT_ONE / 2)
        };
        assert_eq!(lit(1), 0, "new on the first");
        assert_eq!(lit(16), LIT_ONE, "full on the sixteenth");
        assert!(half(8) < 10, "first quarter: half lit");
        assert!(half(23) < 10, "last quarter: half lit");
        for day in 1..16 {
            assert!(lit(day + 1) > lit(day), "waxes on day {day}");
        }
        for day in 16..30 {
            assert!(lit(day + 1) < lit(day), "wanes on day {day}");
        }
        let names: Vec<_> = [1, 4, 8, 12, 16, 19, 23, 27, 30]
            .map(|d| moon_at(&def, at(1, d, 0, 0)).phase_name().name())
            .into();
        assert_eq!(
            names,
            [
                "New moon",
                "Waxing crescent",
                "First quarter",
                "Waxing gibbous",
                "Full moon",
                "Waning gibbous",
                "Last quarter",
                "Waning crescent",
                "New moon"
            ]
        );
    }

    #[test]
    fn a_full_moon_stands_opposite_the_sun_high_in_winter_and_low_in_summer() {
        let def = full_on_the_21st();
        // At midwinter's midnight the full moon stands where the midsummer sun does, and its
        // path's tilt lifts it 5.14° more: 90° − 60.17° + 23.44° + 5.14° ≈ 58.4°, due south.
        let winter = moon_at(&def, at(12, 21, 0, 0));
        assert_eq!(winter.phase, PHASE_ONE / 2);
        assert!((580..=587).contains(&winter.elevation), "{winter:?}");
        assert_eq!(winter.shadow[0], 0, "due south: its shadows point north");
        assert!(winter.shadow[1] < 0);
        // At midsummer's midnight it barely clears the horizon: 90° − 60.17° − 28.58° ≈ 1.3°.
        let summer = moon_at(&def, at(6, 21, 0, 0));
        assert!((5..=20).contains(&summer.elevation), "{summer:?}");
        // Without the tilt of its path it would stand lower in winter.
        let flat = MoonDef {
            inclination: 0.0,
            ..def.clone()
        };
        let lower = moon_at(&flat, at(12, 21, 0, 0)).elevation;
        assert!((winter.elevation - lower - 51).abs() <= 2, "{lower}");
    }

    #[test]
    fn a_new_moon_keeps_by_the_sun_and_a_full_moon_rises_as_it_sets() {
        let def = moon();
        // New on the 1st: up with the sun at noon, down at midnight.
        assert!(moon_at(&def, at(3, 1, 12, 0)).is_up());
        assert!(!moon_at(&def, at(3, 1, 0, 0)).is_up());
        // Full on the night to the 16th: down at noon, up at midnight.
        assert!(!moon_at(&def, at(3, 16, 12, 0)).is_up());
        assert!(moon_at(&def, at(3, 16, 0, 0)).is_up());
        // In the evening it stands in the east, so its shadows point west; in the morning east.
        let evening = moon_at(&def, at(3, 15, 21, 0));
        let morning = moon_at(&def, at(3, 16, 3, 0));
        assert!(evening.shadow[0] < 0 && morning.shadow[0] > 0);
    }

    #[test]
    fn moonlight_fades_with_height_daylight_and_phase() {
        let def = full_on_the_21st();
        // A full winter moon rising in the afternoon brightens as it climbs and the dusk fades.
        let mut last = 0;
        for minute in (14 * 60..24 * 60).step_by(10) {
            let m = moon_at(&def, at(12, 20, minute / 60, minute % 60));
            assert!(m.light.luma() >= last, "{minute}: {m:?}");
            last = m.light.luma();
        }
        let midnight = moon_at(&def, at(12, 21, 0, 0));
        assert!(midnight.shines());
        // Daylight drowns it: a first quarter moon up in the afternoon gives nothing.
        let quarter = moon_at(&moon(), at(6, 8, 15, 0));
        assert!(quarter.is_up() && !quarter.shines(), "{quarter:?}");
        // A new moon never shines.
        for minute in (0..24 * 60).step_by(7) {
            assert!(!moon_at(&moon(), at(12, 1, minute / 60, minute % 60)).shines());
        }
        // The light stays the moon's hue: faintly purple.
        let [r, g, b] = midnight.light.rgb;
        assert!(b > r && r > g, "{midnight:?}");
    }

    #[test]
    fn dusk_only_darkens_into_the_night_whatever_the_moon_and_the_weather() {
        use crate::test_support::CONTENT;
        use crate::time::Duration;
        use crate::weather::{Clouds, Weather};
        let (sky, climate) = (helsinki(Vec::new()), CONTENT.climate());
        let set = Sun::next_set(at(11, 11, 12, 0), &sky).expect("the sun sets");
        for (weather, quarters) in Weather::ALL
            .into_iter()
            .flat_map(|w| (0..=4).map(move |q| (w, q)))
        {
            let conditions = Conditions {
                weather,
                clouds: Clouds::of(climate.def(weather)),
            };
            // The light on open ground and the sight on the overworld, under a moon that stands
            // still and leaves the dusk to the sun alone.
            let dusk: Vec<(u16, i32)> = (0..150)
                .map(|minute| {
                    let time = set + Duration::minutes(minute);
                    let sun = Sun::at(time, &sky);
                    let lit = LIT_ONE / 4 * quarters;
                    let shine = |light| scale(light, STANDARD_SIZE, lit, 1000, sun.dusk());
                    let moon = Moon {
                        light: shine(moon().color),
                        sky: shine(moon().sky),
                        ..Moon::at(time, &sun, &sky, &moon(), 0)
                    };
                    let clear = Sky {
                        sun,
                        moons: vec![moon],
                        conditions: Conditions::CLEAR,
                    };
                    let sky = clear.under(conditions);
                    let sight = crate::daylight::sight_under(&sky, climate);
                    (sky.open_ground().luma(), sight)
                })
                .collect();
            let (mut darkest, night) = (u16::MAX, dusk[dusk.len() - 1].1);
            for (minute, (light, sight)) in dusk.into_iter().enumerate() {
                let what = format!("{weather}, {quarters}/4 moon, {minute} min after sunset");
                // The sun's light and the moon's are each rounded by themselves.
                assert!(
                    light <= darkest.saturating_add(2),
                    "{what}: {light} after {darkest}"
                );
                assert!(sight >= night, "{what}: {sight} cells, {night} at night");
                darkest = darkest.min(light);
            }
        }
    }

    #[test]
    fn brightest_is_a_full_moon_high_in_the_night() {
        let def = moon();
        let full = scale(def.color, def.size, LIT_ONE, 1000, 1000);
        assert_eq!(full, def.color);
        assert_eq!(
            Moon::brightest(&def),
            def.color.saturating_add(def.sky),
            "the most it gives"
        );
    }

    #[test]
    fn size_scales_the_light_by_area_and_moons_add_up() {
        let big = MoonDef {
            size: 200,
            ..full_on_the_21st()
        };
        let time = at(12, 21, 0, 0);
        let normal = moon_at(&full_on_the_21st(), time).light;
        let [r, g, b] = normal.rgb;
        assert_eq!(
            moon_at(&big, time).light,
            Light::new(4 * r, 4 * g, 4 * b, 0)
        );
        let small = MoonDef {
            name: "Small".into(),
            size: 50,
            period_days: 7,
            phase_offset_days: 3,
            ..moon()
        };
        let sky = Sky::clear(time, &helsinki(vec![full_on_the_21st(), small]));
        assert_eq!(sky.moons.len(), 2);
        let (a, b) = (sky.moons[0], sky.moons[1]);
        assert_eq!((a.index, b.index), (0, 1));
        assert_ne!(a.phase, b.phase, "each has its own cycle");
        assert_ne!(a.elevation, b.elevation, "and its own place in the sky");
        let both = a.sky.saturating_add(b.sky);
        assert_eq!(sky.glow(), sky.sun.sky.saturating_add(both));
        let light = a.light.saturating_add(b.light).saturating_add(both);
        assert_eq!(sky.moonlight(), light);
        let none = helsinki(Vec::new());
        assert!(Sky::clear(time, &none).moonlight().is_dark());
        assert_eq!(Sky::clear(time, &none).glow(), Sun::at(time, &none).sky);
    }

    #[test]
    fn clouds_dim_the_sun_the_moons_and_the_sky() {
        use crate::weather::{Clouds, Weather};
        let clouds = Clouds {
            direct: 300,
            sky: 800,
            scatter: 200,
        };
        let rain = Conditions {
            weather: Weather::Rain,
            clouds,
        };
        let sky = helsinki(vec![full_on_the_21st()]);
        for time in [at(12, 21, 0, 0), at(12, 21, 12, 0), at(12, 21, 9, 25)] {
            let (clear, cloudy) = (Sky::clear(time, &sky), Sky::at(time, &sky, rain));
            assert_eq!(cloudy.conditions, rain);
            assert_eq!(cloudy.sun.light, clouds.direct(clear.sun.light));
            assert_eq!(cloudy.sun.sky, clouds.sky(clear.sun.sky, clear.sun.light));
            assert_eq!(
                (cloudy.sun.elevation, cloudy.sun.shadow),
                (clear.sun.elevation, clear.sun.shadow)
            );
            assert_eq!(cloudy.sun.is_up(), clear.sun.is_up());
            assert_eq!(cloudy.sun.is_night(), clear.sun.is_night());
            let (m, c) = (clear.moons[0], cloudy.moons[0]);
            assert_eq!(c.light, clouds.direct(m.light));
            assert_eq!(c.sky, clouds.sky(m.sky, m.light));
            assert_eq!(
                (c.phase, c.shadow, c.shines()),
                (m.phase, m.shadow, m.shines())
            );
        }
        // At midnight under the full moon, the moonlight and the glow are both less.
        let (clear, cloudy) = (
            Sky::clear(at(12, 21, 0, 0), &sky),
            Sky::at(at(12, 21, 0, 0), &sky, rain),
        );
        assert!(cloudy.moonlight().luma() < clear.moonlight().luma());
        assert!(cloudy.moons[0].light.luma() < clear.moons[0].light.luma());
    }
}
