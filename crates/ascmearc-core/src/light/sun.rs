//! Sunlight and sky light on levels under the open sky.
//!
//! **Where the sun stands** is a function of the moment and the sky's frame ([`Sun::at`],
//! [`super::astro`]): the land's latitude, the world's tilt, and the day of the year. The sun
//! rises in the east and sets in the west, stands due south at noon (12:00) north of the tropics,
//! and climbs higher and stays up longer toward midsummer. Nothing is stored: whether it is day,
//! twilight, or night follows from its height alone. At Helsinki's latitude with Earth's tilt
//! (the built-in sky) midsummer has about 19 hours of sun and a night that never gets darker than
//! a deep twilight, and midwinter under 6 hours of a low sun.
//!
//! **Light** follows the height: [`Sun::light`] is warm, dim, and orange just after sunrise and
//! before sunset, and bright neutral white once the sun is high; [`Sun::sky`] is a dimmer bluish
//! light from the whole sky, which also glows in the twilight, fading out as the sun sinks to
//! 12° below the horizon. Below that both are dark, and the moons light the land
//! ([`super::Moon`]). The sun is up from the moment its rim clears the horizon
//! ([`super::astro::SUNRISE`]).
//!
//! **Shadows** are directional: terrain stands [`crate::content::TerrainDef::height`] cells tall,
//! and a cell `h` tall casts a shadow `h ×` [`Sun::shadow`] long, away from the sun: long at dawn
//! and dusk, short at noon. The shadow covers the cells an integer line from the caster passes
//! through ([`Sun::shadow_steps`]); a cell is in shade if, marching from it toward the sun, a
//! cell taller than itself is within that cell's shadow ([`Sunlight`]). Moons cast their shadows
//! the same way. Roofed terrain never receives sun, moon, or sky.
//!
//! The sun's place is floating point with `libm` ([`super::astro`]); it is rounded to tenths of
//! a degree and 1/[`SHADOW_ONE`] cells here, and everything after is integer math, so the sun is
//! the same on every platform.

use super::Light;
use super::astro::{self, Place, SUNRISE};
use super::bounce::Area;
use super::shade::Shade;
use crate::content::SkyDef;
use crate::geom::Pos;
use crate::time::GameTime;
use serde::Serialize;

/// [`Sun::shadow`] is in these fractions of a cell.
pub const SHADOW_ONE: i32 = 256;

/// Longest shadow a cell of height 1 casts, in cells (the sun's first and last minutes would
/// otherwise cast shadows across any level).
pub const MAX_SHADOW: i32 = 12;

/// How deep the sun is below the horizon, in tenths of a degree, when the evening twilight ends
/// and the night begins (the civil twilight's −6°).
pub const CIVIL_TWILIGHT: i16 = -60;

/// The sun and the sky at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Sun {
    /// Height above the horizon in tenths of a degree; negative below it.
    pub elevation: i16,
    /// The shadow a cell one unit tall casts, pointing away from the sun, in 1/[`SHADOW_ONE`]
    /// cells (`x` east, `y` south): `[0, 0]` while the sun is down (or straight overhead).
    pub shadow: [i16; 2],
    /// Direct sunlight on a cell it reaches; dark while the sun is down.
    pub light: Light,
    /// Light from the whole sky on every cell under it, shaded or not; dark at night.
    pub sky: Light,
}

impl Sun {
    /// The sun at `time` under the sky `sky`.
    pub fn at(time: GameTime, sky: &SkyDef) -> Sun {
        Sun::of(astro::sun(time, sky))
    }

    /// The sun standing at `place`.
    fn of(place: Place) -> Sun {
        let height = place.elevation();
        let hundredths = libm::round(height * 100.0) as i32;
        let up = height > SUNRISE;
        let light = if up {
            // Never quite dark while it is up: `is_up` reads the light.
            let [r, g, b] = color_at(&SUN_COLORS, hundredths).rgb;
            Light::new(r.max(1), g, b, 0)
        } else {
            Light::DARK
        };
        Sun {
            elevation: libm::round(height * 10.0) as i16,
            shadow: if up { shadow_of(place) } else { [0, 0] },
            light,
            sky: color_at(&SKY_COLORS, hundredths),
        }
    }

    /// The first moment after `from` (within three days) at which the sun has risen: the
    /// first second it [`Sun::is_up`]; `None` in a polar night.
    pub fn next_rise(from: GameTime, sky: &SkyDef) -> Option<GameTime> {
        astro::sun_crossing(from, sky, true, |t| Sun::at(t, sky).is_up())
    }

    /// The first moment after `from` (within three days) at which the sun has set: the first
    /// second it is no longer up; `None` in a polar day.
    pub fn next_set(from: GameTime, sky: &SkyDef) -> Option<GameTime> {
        astro::sun_crossing(from, sky, false, |t| Sun::at(t, sky).is_up())
    }

    /// Whether the sun is up: it shines and casts shadows.
    pub fn is_up(&self) -> bool {
        !self.light.is_dark()
    }

    /// Night: neither sun nor sky light.
    pub fn is_night(&self) -> bool {
        self.light.is_dark() && self.sky.is_dark()
    }

    /// The cells a caster `height` cells tall shades, as offsets from it, nearest first: an
    /// integer line away from the sun, one step per cell along its major axis, as many steps as
    /// the shadow is long along that axis (rounded to whole cells). Empty while the sun is down.
    pub fn shadow_steps(&self, height: u8) -> ShadowSteps {
        ShadowSteps::new(self.shadow, height)
    }
}

/// The shadow per unit of height of a body in the sky at `place` (the sun's or a moon's), in
/// 1/[`SHADOW_ONE`] cells, pointing away from it: `cot h` long, at most [`MAX_SHADOW`] (and that
/// long while it is on or just below the horizon); `[0, 0]` when it stands straight overhead.
pub(crate) fn shadow_of(place: Place) -> [i16; 2] {
    let across = libm::sqrt(place.east * place.east + place.north * place.north);
    if across < 1e-9 {
        return [0, 0];
    }
    let max = f64::from(MAX_SHADOW);
    let length = if place.up <= 0.0 {
        max
    } else {
        (across / place.up).min(max)
    };
    let k = length * f64::from(SHADOW_ONE) / across;
    // Away from the body: west of an eastern sun (x east), south of a northern one (y south).
    [
        libm::round(-place.east * k) as i16,
        libm::round(place.north * k) as i16,
    ]
}

/// Iterator over the cells of a shadow; see [`Sun::shadow_steps`].
#[derive(Clone, Debug)]
pub struct ShadowSteps {
    shadow: [i32; 2],
    major: i32,
    step: i32,
    len: i32,
}

impl ShadowSteps {
    /// The cells a caster `height` cells tall shades from a body in the sky whose shadow per
    /// unit of height is `shadow` (1/[`SHADOW_ONE`] cells; `[0, 0]` while it is down): see
    /// [`Sun::shadow_steps`].
    pub fn new(shadow: [i16; 2], height: u8) -> Self {
        let [x, y] = shadow.map(i32::from);
        let major = x.abs().max(y.abs());
        let len = if major == 0 {
            0
        } else {
            (i32::from(height) * major + SHADOW_ONE / 2) / SHADOW_ONE
        };
        Self {
            shadow: [x, y],
            major,
            step: 0,
            len,
        }
    }
}

impl Iterator for ShadowSteps {
    type Item = (i32, i32);

    fn next(&mut self) -> Option<(i32, i32)> {
        if self.step >= self.len {
            return None;
        }
        self.step += 1;
        // Rounding halves away from zero, a line and its mirror image visit mirrored cells.
        let at = |c: i32| round_div(i64::from(self.step * c), i64::from(self.major)) as i32;
        Some((at(self.shadow[0]), at(self.shadow[1])))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = (self.len - self.step).max(0) as usize;
        (left, Some(left))
    }
}

impl ExactSizeIterator for ShadowSteps {}

#[cfg(test)]
thread_local! {
    /// How many times a shade was marched for a reader (a test's count).
    pub(crate) static MARCHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Where the sun (or a moon) shines within an area this turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sunlight {
    area: Area,
    light: Light,
    /// Row-major over `area`: whether the light reaches the cell.
    lit: Vec<bool>,
    /// The transparent cells the light reaches, row-major, each with its light.
    pub cells: Vec<(Pos, Light)>,
}

/// The march toward a body in the sky that finds the shade: the cells of the longest shadow,
/// nearest first ([`ShadowSteps`] for the tallest terrain), and how many of them the shadow of a
/// cell `d` taller than the receiver covers. Two shadows with one march shade the same cells:
/// the shade stored on a level is kept for its march (`shade.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct March {
    steps: Vec<(i32, i32)>,
    /// `reach[d]`: how many steps the shadow of a cell `d` taller than the receiver covers.
    reach: Vec<usize>,
}

impl March {
    /// The march for a body whose shadow per unit of height is `shadow`, terrain at most
    /// `tallest` high.
    pub fn new(shadow: [i16; 2], tallest: u8) -> Self {
        Self {
            steps: ShadowSteps::new(shadow, tallest).collect(),
            reach: (0..=tallest)
                .map(|h| ShadowSteps::new(shadow, h).len())
                .collect(),
        }
    }

    /// How far from a cell the march reads, along either axis.
    pub fn margin(&self) -> i32 {
        (self.steps.last()).map_or(0, |&(dx, dy)| dx.abs().max(dy.abs()))
    }

    /// The cell farthest from `p` whose shade a change at `p` may change: the end of the
    /// longest shadow `p` casts (the march's cells all lie between them).
    pub fn farthest(&self, p: Pos) -> Pos {
        let (dx, dy) = self.steps.last().copied().unwrap_or((0, 0));
        Pos::new(p.x + dx, p.y + dy)
    }

    /// Row-major over `area`: whether the body's light reaches each cell, on every cell
    /// `exposed` (not roofed) that no taller cell shades. `height` gives a cell's height (0 off
    /// the level).
    pub fn sunny(
        &self,
        area: Area,
        height: impl Fn(Pos) -> u8,
        exposed: impl Fn(Pos) -> bool,
    ) -> Vec<bool> {
        let tallest = (self.reach.len() - 1) as u8;
        let (steps, reach) = (&self.steps, &self.reach);
        // Heights around the area, out to the longest shadow, so the march reads an array.
        let margin = self.margin();
        let around = Area {
            min: Pos::new(area.min.x - margin, area.min.y - margin),
            max: Pos::new(area.max.x + margin, area.max.y + margin),
        };
        let heights: Vec<u8> = (0..around.len()).map(|i| height(around.pos(i))).collect();
        let height_at = |p: Pos| around.index(p).map_or(0, |i| heights[i]);

        // Whether the light reaches `p`: marching toward the body, the cell `k + 1` steps away
        // shades `p` if it is taller and `p` lies within its shadow.
        let sunny = |p: Pos| {
            if !exposed(p) {
                return false;
            }
            let own = height_at(p);
            let taller = usize::from(tallest.saturating_sub(own));
            let shaded = steps[..reach[taller]]
                .iter()
                .enumerate()
                .any(|(k, &(dx, dy))| {
                    let h = height_at(Pos::new(p.x - dx, p.y - dy));
                    h > own && k < reach[usize::from(h - own).min(taller)]
                });
            !shaded
        };
        (0..area.len()).map(|i| sunny(area.pos(i))).collect()
    }
}

impl Sunlight {
    /// Where the `light` of a body in the sky whose shadow per unit of height is `shadow` (the
    /// sun's or a moon's; `[0, 0]` while it is down) falls within `area`: on every cell `exposed`
    /// (not roofed) that no taller cell shades. `height` gives a cell's height (0 off the level)
    /// and `tallest` bounds it, which bounds how far shadows reach. Marched afresh: a reader on
    /// a level takes [`Sunlight::of`], which reads the stored shade.
    pub fn compute(
        shadow: [i16; 2],
        light: Light,
        area: Area,
        tallest: u8,
        height: impl Fn(Pos) -> u8,
        exposed: impl Fn(Pos) -> bool,
        is_opaque: impl Fn(Pos) -> bool,
    ) -> Self {
        #[cfg(test)]
        MARCHES.with(|n| n.set(n.get() + 1));
        Self::marched(shadow, light, area, tallest, height, exposed, is_opaque)
    }

    /// [`Sunlight::compute`], uncounted.
    fn marched(
        shadow: [i16; 2],
        light: Light,
        area: Area,
        tallest: u8,
        height: impl Fn(Pos) -> u8,
        exposed: impl Fn(Pos) -> bool,
        is_opaque: impl Fn(Pos) -> bool,
    ) -> Self {
        let lit = if light.is_dark() {
            vec![false; area.len()]
        } else {
            March::new(shadow, tallest).sunny(area, height, exposed)
        };
        Self::lit(area, light, lit, is_opaque)
    }

    /// [`Sunlight::compute`] for body `body` of the sky (`shade.rs`: 0 the sun, then the moons)
    /// on a level whose stored shade is `shade`: read from it where it holds `area` for this
    /// `shadow`, else marched afresh (a level not under the sky, or a clock a test moved). Debug
    /// builds check a read against a fresh march.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        shade: &Shade,
        body: usize,
        (shadow, light): ([i16; 2], Light),
        area: Area,
        tallest: u8,
        height: impl Fn(Pos) -> u8,
        exposed: impl Fn(Pos) -> bool,
        is_opaque: impl Fn(Pos) -> bool,
    ) -> Self {
        if !shade.holds(body, shadow, area) {
            return Self::compute(shadow, light, area, tallest, height, exposed, is_opaque);
        }
        let up = !light.is_dark();
        let lit = (area.cells())
            .map(|p| up && shade.reaches(body, p))
            .collect();
        let stored = Self::lit(area, light, lit, &is_opaque);
        debug_assert_eq!(
            stored,
            Self::marched(shadow, light, area, tallest, height, exposed, is_opaque),
            "the stored shade is the shade marched afresh"
        );
        stored
    }

    /// The light of `light` on the cells of `area` that `lit` (row-major) marks.
    fn lit(area: Area, light: Light, lit: Vec<bool>, is_opaque: impl Fn(Pos) -> bool) -> Self {
        let cells = lit
            .iter()
            .enumerate()
            .filter(|&(i, lit)| *lit && !is_opaque(area.pos(i)))
            .map(|(i, _)| (area.pos(i), light))
            .collect();
        Self {
            area,
            light,
            lit,
            cells,
        }
    }

    /// The light at `p` (opaque cells included); dark in shade, under a roof, or outside the
    /// area.
    pub fn at(&self, p: Pos) -> Light {
        match self.area.index(p) {
            Some(i) if self.lit[i] => self.light,
            _ => Light::DARK,
        }
    }
}

/// `a / b` rounded to the nearest integer, halves away from zero; `b > 0`.
pub(super) const fn round_div(a: i64, b: i64) -> i64 {
    if a >= 0 {
        (2 * a + b) / (2 * b)
    } else {
        -((-2 * a + b) / (2 * b))
    }
}

/// Sunlight by the sun's height (hundredths of a degree): deep orange as it rises, warm gold,
/// then bright neutral white.
const SUN_COLORS: [(i32, [i32; 3]); 7] = [
    (-83, [0, 0, 0]),
    (200, [150, 60, 25]),
    (600, [230, 115, 50]),
    (1200, [290, 190, 115]),
    (2500, [320, 275, 215]),
    (4000, [325, 312, 280]),
    (9000, [325, 312, 280]),
];

/// Sky light by the sun's height (hundredths of a degree): none until 12° below the horizon, then
/// a violet twilight that grows quickly: by the end of the evening's civil twilight (6° below)
/// normal eyes (threshold 40) still just make out open ground, and toward sunrise the sky is a
/// little brighter than that; then a bluish light that grows with the sun. A midsummer night at
/// Helsinki's latitude, the sun 6.4° below, stays a dim twilight.
const SKY_COLORS: [(i32, [i32; 3]); 9] = [
    (-1200, [0, 0, 0]),
    (-900, [10, 9, 18]),
    (-600, [42, 38, 64]),
    (-300, [48, 44, 72]),
    (0, [52, 48, 78]),
    (600, [54, 56, 86]),
    (2000, [55, 66, 100]),
    (4000, [58, 72, 110]),
    (9000, [58, 72, 110]),
];

/// The color at `height` (hundredths of a degree), interpolated between `keys`; dark below the
/// first key.
fn color_at<const N: usize>(keys: &[(i32, [i32; 3]); N], height: i32) -> Light {
    for pair in keys.windows(2) {
        let ((lo, a), (hi, b)) = (pair[0], pair[1]);
        if (lo..=hi).contains(&height) {
            let c = |i: usize| (a[i] + (b[i] - a[i]) * (height - lo) / (hi - lo)) as u16;
            return Light::new(c(0), c(1), c(2), 0);
        }
    }
    Light::DARK
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{Duration, MINUTE};

    /// Helsinki's latitude and Earth's tilt, midsummer on the 21st of the sixth month (the
    /// built-in sky's numbers, pinned here so the tests pin the math, not the content).
    fn helsinki() -> SkyDef {
        SkyDef {
            latitude: 60.17,
            tilt: 23.44,
            midsummer: 5 * 30 + 20,
            moons: Vec::new(),
        }
    }

    fn at(month: u32, day: u32, hour: u32, minute: u32) -> GameTime {
        GameTime::from_calendar(1, month, day, hour, minute).expect("valid")
    }

    fn sun(month: u32, day: u32, hour: u32, minute: u32) -> Sun {
        Sun::at(at(month, day, hour, minute), &helsinki())
    }

    /// Minutes from the first sunrise of the day to the sunset after it.
    fn day_length(sky: &SkyDef, month: u32, day: u32) -> u64 {
        let rise = Sun::next_rise(at(month, day, 0, 0), sky).expect("the sun rises");
        let set = Sun::next_set(rise, sky).expect("and sets");
        set.since(rise).as_seconds() / MINUTE
    }

    #[test]
    fn helsinki_has_19_hours_of_sun_at_midsummer_and_under_6_at_midwinter() {
        // Helsinki's sunrise to sunset: 18 h 57 min at midsummer, 5 h 49 min at midwinter.
        let summer = day_length(&helsinki(), 6, 21);
        assert!(
            summer.abs_diff(18 * 60 + 57) <= 5,
            "midsummer: {summer} minutes"
        );
        let winter = day_length(&helsinki(), 12, 21);
        assert!(
            winter.abs_diff(5 * 60 + 49) <= 5,
            "midwinter: {winter} minutes"
        );
        // The equinoxes, a quarter of a year either side: about twelve hours (a little more:
        // the sun is up while its rim shows, and the air lifts it).
        for (month, day) in [(3, 21), (9, 21)] {
            let equinox = day_length(&helsinki(), month, day);
            assert!(
                (12 * 60..12 * 60 + 20).contains(&equinox),
                "{month}/{day}: {equinox}"
            );
        }
    }

    #[test]
    fn the_noon_sun_stands_53_degrees_high_at_midsummer_and_6_at_midwinter() {
        // 90° − 60.17° ± 23.44°.
        assert!((531..=535).contains(&sun(6, 21, 12, 0).elevation));
        assert!((62..=66).contains(&sun(12, 21, 12, 0).elevation));
        // Noon is the day's highest moment, and its shadow points due north.
        let noon = sun(6, 21, 12, 0);
        assert!(noon.elevation >= sun(6, 21, 11, 50).elevation);
        assert!(noon.elevation >= sun(6, 21, 12, 10).elevation);
        assert_eq!(noon.shadow[0], 0);
        assert!(noon.shadow[1] < 0);
    }

    #[test]
    fn a_midsummer_night_never_gets_dark() {
        // The sun sinks no deeper than 6.4° (90° − 60.17° − 23.44°): a twilight all night.
        for minute in (0..24 * 60).step_by(5) {
            let s = sun(6, 21, minute / 60, minute % 60);
            assert!(s.elevation > -70, "{minute}: {s:?}");
            assert!(!s.sky.is_dark() && !s.is_night(), "{minute}: {s:?}");
        }
        assert!(!sun(6, 21, 0, 0).is_up(), "but the sun does set");
        // At midwinter the night is dark from evening to morning.
        assert!(sun(12, 21, 0, 0).is_night());
        assert!(sun(12, 21, 19, 0).is_night());
    }

    #[test]
    fn on_the_equator_of_an_untilted_world_the_sun_rises_at_six_every_day() {
        let flat = SkyDef::default();
        for month in [1, 4, 7, 10] {
            let rise = Sun::next_rise(at(month, 1, 0, 0), &flat).expect("rises");
            let early = at(month, 1, 6, 0).since(rise).as_seconds();
            assert!(early > 0 && early < 5 * MINUTE, "{rise}");
            assert_eq!(Sun::at(at(month, 1, 12, 0), &flat).elevation, 900);
        }
    }

    #[test]
    fn rise_and_set_are_the_moments_the_sun_comes_up_and_goes_down() {
        let sky = helsinki();
        let from = at(4, 10, 0, 0);
        let rise = Sun::next_rise(from, &sky).expect("rises");
        let before = GameTime::from_seconds(rise.seconds() - 1);
        assert!(Sun::at(rise, &sky).is_up() && !Sun::at(before, &sky).is_up());
        let set = Sun::next_set(rise, &sky).expect("sets");
        let before = GameTime::from_seconds(set.seconds() - 1);
        assert!(!Sun::at(set, &sky).is_up() && Sun::at(before, &sky).is_up());
        // Strictly after: from the very moment of sunrise, the next is tomorrow's.
        let next = Sun::next_rise(rise, &sky).expect("rises again");
        assert!(next.since(rise) > Duration::hours(23));
        // A polar night: no sunrise at all.
        let polar = SkyDef {
            latitude: 80.0,
            ..helsinki()
        };
        assert_eq!(Sun::next_rise(at(12, 21, 0, 0), &polar), None);
        assert_eq!(Sun::next_set(at(6, 21, 0, 0), &polar), None);
    }

    #[test]
    fn the_sun_rises_in_the_east_and_sets_in_the_west() {
        let morning = sun(6, 21, 8, 0);
        assert!(morning.is_up() && morning.shadow[0] < 0, "{morning:?}");
        let evening = sun(6, 21, 16, 0);
        assert!(evening.shadow[0] > 0, "{evening:?}");
        // Midsummer's day is symmetric about its noon.
        assert_eq!(evening.shadow, [-morning.shadow[0], morning.shadow[1]]);
        assert_eq!((evening.light, evening.sky), (morning.light, morning.sky));
        // At midsummer the sun rises north of east: its first shadows point south-west.
        let early = sun(6, 21, 4, 0);
        assert!(
            early.is_up() && early.shadow[0] < 0 && early.shadow[1] > 0,
            "{early:?}"
        );
    }

    #[test]
    fn shadows_shorten_as_the_sun_climbs() {
        // The length in cells, not the steps along the major axis: those can grow as the shadow
        // turns toward an axis.
        let length = |s: Sun| f64::from(s.shadow[0]).hypot(f64::from(s.shadow[1]));
        let mut last = (i16::MIN, f64::MAX);
        for minute in (4 * 60)..=(12 * 60) {
            let s = sun(6, 21, minute / 60, minute % 60);
            let now = (s.elevation, length(s));
            assert!(now.0 >= last.0 && now.1 <= last.1 + 1.5, "{minute}: {s:?}");
            last = now;
        }
        // Noon at midsummer: cot 53.3° ≈ 0.75 cells per unit of height.
        assert_eq!(sun(6, 21, 12, 0).shadow_steps(1).len(), 1);
        assert_eq!(sun(6, 21, 12, 0).shadow_steps(4).len(), 3);
        // A winter noon: cot 6.4° ≈ 8.9.
        assert_eq!(sun(12, 21, 12, 0).shadow_steps(1).len(), 9);
        let rise = Sun::next_rise(at(3, 21, 0, 0), &helsinki()).expect("rises");
        let first = Sun::at(rise, &helsinki());
        let length = f64::from(first.shadow[0]).hypot(f64::from(first.shadow[1]));
        let cap = f64::from(MAX_SHADOW * SHADOW_ONE);
        assert!((length - cap).abs() <= 1.0, "capped: {first:?}");
    }

    #[test]
    fn light_is_warm_and_dim_low_and_bright_white_high() {
        let low = sun(6, 21, 4, 30);
        let high = sun(6, 21, 12, 0);
        let [r, g, b] = low.light.rgb;
        assert!(r > g && g > b, "orange at dawn: {low:?}");
        assert!(low.light.luma() < high.light.luma());
        let [r, _, b] = high.light.rgb;
        assert!(
            r >= 255 && b >= 255 && r - b < 60,
            "neutral at noon: {high:?}"
        );
        let [r, g, b] = high.sky.rgb;
        assert!(b > g && g > r, "the sky is bluish: {high:?}");
        assert!(high.sky.luma() < high.light.luma() / 3, "and dimmer");
        assert!(high.sky.luma() >= 40, "shade stays visible to normal eyes");
        // A winter noon is a low, warm sun.
        let winter = sun(12, 21, 12, 0);
        assert!(winter.is_up() && winter.light.luma() < high.light.luma() / 2);
    }

    #[test]
    fn the_sun_is_the_same_bits_everywhere() {
        // libm's pure-Rust functions and IEEE arithmetic: the same on every platform. A
        // deliberate change to the sun's math updates these values.
        let sky = helsinki();
        let up = |t| astro::sun(t, &sky).up.to_bits();
        assert_eq!(up(at(6, 21, 12, 0)), 0x3fe9_a594_eef5_6cb4);
        assert_eq!(up(at(12, 21, 9, 30)), 0x3f91_6507_af45_4570);
        assert_eq!(up(at(3, 14, 18, 47)), 0xbfc2_1e63_fc23_7be8);
        let pinned = [
            sun(6, 21, 12, 0),
            sun(12, 21, 9, 30),
            sun(3, 14, 18, 47),
            sun(9, 2, 5, 13),
        ]
        .map(|s| (s.elevation, s.shadow, s.light.rgb, s.sky.rgb));
        assert_eq!(
            pinned,
            [
                (533, [0, -191], [325, 312, 280], [58, 72, 110]),
                (10, [-1716, -2548], [95, 38, 15], [52, 49, 79]),
                (-81, [0, 0], [0, 0, 0], [19, 17, 31]),
                (8, [-2982, 739], [85, 34, 14], [52, 49, 79]),
            ]
        );
    }

    #[test]
    fn shadow_lines_are_unbroken_and_point_away_from_the_sun() {
        for minute in (0..24 * 60).step_by(3) {
            let s = sun(6, 21, minute / 60, minute % 60);
            let mut last = (0, 0);
            for (dx, dy) in s.shadow_steps(4) {
                assert!(
                    (dx - last.0).abs() <= 1 && (dy - last.1).abs() <= 1 && (dx, dy) != last,
                    "{minute}: step from {last:?} to {:?}",
                    (dx, dy)
                );
                assert!(dx * i32::from(s.shadow[0]) >= 0 && dy * i32::from(s.shadow[1]) >= 0);
                last = (dx, dy);
            }
        }
    }

    /// The cells shaded (`s`) on a map of grass (`.`), walls (`#`, 1 tall), trees (`T`, 2),
    /// boulders (`O`, 3), and roofed floor (`r`); opaque cells and roofs keep their letter.
    fn shaded(map: &[&str], lit: &Sunlight) -> Vec<String> {
        map.iter()
            .enumerate()
            .map(|(y, row)| {
                row.chars()
                    .enumerate()
                    .map(|(x, c)| match c {
                        '.' if lit.at(Pos::new(x as i32, y as i32)).is_dark() => 's',
                        c => c,
                    })
                    .collect()
            })
            .collect()
    }

    fn compute(sun: &Sun, map: &[&str]) -> Sunlight {
        let (width, height) = (map[0].len() as i32, map.len() as i32);
        let cell = |p: Pos| {
            ((0..width).contains(&p.x) && (0..height).contains(&p.y))
                .then(|| map[p.y as usize].as_bytes()[p.x as usize])
        };
        let area = Area {
            min: Pos::new(0, 0),
            max: Pos::new(width - 1, height - 1),
        };
        Sunlight::compute(
            sun.shadow,
            sun.light,
            area,
            3,
            |p| match cell(p) {
                Some(b'#') => 1,
                Some(b'T') => 2,
                Some(b'O') => 3,
                _ => 0,
            },
            |p| cell(p).is_some_and(|c| c != b'r'),
            |p| cell(p).is_none_or(|c| b"#TO".contains(&c)),
        )
    }

    fn sunlight(sun: &Sun, map: &[&str]) -> Vec<String> {
        shaded(map, &compute(sun, map))
    }

    /// The shaded cells of `rows`.
    fn shade_cells(rows: &[String]) -> Vec<(i32, i32)> {
        let mut cells = Vec::new();
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == 's' {
                    cells.push((x as i32, y as i32));
                }
            }
        }
        cells
    }

    /// A sun straight from the east (shadows due west), `length` cells per unit of height.
    fn from_the_east(length_256: i16) -> Sun {
        Sun {
            elevation: 100,
            shadow: [-length_256, 0],
            light: Light::new(300, 300, 300, 0),
            sky: Light::new(50, 60, 90, 0),
        }
    }

    #[test]
    fn shade_falls_away_from_the_sun_and_mirrors_from_morning_to_evening() {
        let row = ".".repeat(21);
        let tree = format!("{}T{}", ".".repeat(10), ".".repeat(10));
        let map = [&row[..], &row, &row, &row, &tree, &row, &row, &row, &row];
        // Noon: a short shadow due north.
        assert_eq!(shade_cells(&sunlight(&sun(6, 21, 12, 0), &map)), [(10, 3)]);
        let mut last = usize::MAX;
        for hour in [7, 8, 9, 10, 11, 12] {
            let s = sun(6, 21, hour, 0);
            let morning = shade_cells(&sunlight(&s, &map));
            assert_eq!(morning.len(), s.shadow_steps(2).len(), "{hour}:00");
            assert!(morning.len() <= last, "shorter as the sun climbs");
            last = morning.len();
            // The sun is in the east: shade lies west of the tree.
            assert!(morning.iter().all(|&(x, _)| x <= 10), "{morning:?}");
            // The evening at the same distance from noon is the mirror image.
            let mut evening = shade_cells(&sunlight(&sun(6, 21, 24 - hour, 0), &map));
            evening.sort();
            let mut mirrored: Vec<_> = morning.iter().map(|&(x, y)| (20 - x, y)).collect();
            mirrored.sort();
            assert_eq!(evening, mirrored, "{hour}:00 and {}:00", 24 - hour);
        }
        // Night: no sun anywhere.
        assert!(
            sunlight(&sun(12, 21, 22, 0), &map)
                .iter()
                .all(|r| !r.contains('.'))
        );
    }
    #[test]
    fn taller_casters_shade_lower_ones_and_roofs_keep_the_sun_out() {
        // 1.5 cells per unit of height: walls 2 cells, trees 3, boulders 5 (rounded).
        let sun = from_the_east(384);
        let map = ["........", "..#O....", "...O#...", "........"];
        let lit = compute(&sun, &map);
        let rows = shaded(&map, &lit);
        assert_eq!(rows[1], "ss#O....", "the boulder's shade covers the wall's");
        assert!(
            lit.at(Pos::new(2, 1)).is_dark(),
            "the boulder shades the wall"
        );
        assert_eq!(rows[2], "sssO#...", "a wall never shades a boulder");
        assert_eq!(lit.at(Pos::new(3, 2)), sun.light);
        // Roofed cells: no sun, shaded or not.
        let roofed = compute(&sun, &["....", ".rr.", "...."]);
        assert!(roofed.at(Pos::new(1, 1)).is_dark() && roofed.at(Pos::new(2, 1)).is_dark());
        assert_eq!(roofed.at(Pos::new(3, 1)), sun.light);
        assert!(
            roofed
                .cells
                .iter()
                .all(|(p, _)| p.y != 1 || p.x == 0 || p.x == 3)
        );
        // Only transparent cells are listed, row-major.
        let cells: Vec<Pos> = lit.cells.iter().map(|(p, _)| *p).collect();
        assert!(
            cells
                .windows(2)
                .all(|w| (w[0].y, w[0].x) < (w[1].y, w[1].x))
        );
        assert!(!cells.contains(&Pos::new(3, 1)), "the boulder is opaque");
    }
}
