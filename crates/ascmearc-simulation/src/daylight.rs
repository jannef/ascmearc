//! Daylight on the overworld: how far the traveller sees by time of day, moonlight, and
//! rain, and the faint night light the overworld is drawn by. The sun, the moons, and the sky
//! themselves are [`crate::light::Sky`], which lights the overworld like any level under the open
//! sky. Sight and the phase of the day ([`phase`]) read the sun's height. Integer math only.

use crate::content::Climate;
use crate::light::{CIVIL_TWILIGHT, Light, Sky, Sun};

/// Where the day is: the sun's height alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPhase {
    /// The sun is up ([`Sun::is_up`]).
    Day,
    /// The sun is down but less than 6° below the horizon ([`CIVIL_TWILIGHT`]).
    Twilight,
    /// The sun is deeper: only the moons light the land.
    Night,
}

/// Overworld sight radius in cells by day and at night without a moon.
pub const SIGHT_DAY: i32 = 9;
pub const SIGHT_NIGHT: i32 = 2;
/// Tenths of a degree of the sun's height that add a cell of sight above [`SIGHT_NIGHT`], from
/// the end of twilight ([`CIVIL_TWILIGHT`]) up to [`SIGHT_DAY`].
const TENTHS_PER_CELL: i32 = 10;
/// Moonlight (the luma of the moons' direct and sky light) that adds a cell of overworld sight:
/// a full moon high in the sky adds two, a half moon one.
pub const MOONLIGHT_PER_CELL: u16 = 20;
/// The farthest moonlight alone lets one see on the overworld, however many moons shine: less
/// than in the middle of twilight.
pub const SIGHT_MOONLIT: i32 = 4;

/// The least light on the overworld: a faint, cold light. Sight there does not depend on light,
/// so this only draws the land in sight at night apart from the darker remembered map. Local
/// levels get no such light: at night they are dark.
pub const OVERWORLD_NIGHT: Light = Light::new(48, 56, 90, 0);

/// The phase of the day under `sun`.
pub fn phase(sun: &Sun) -> DayPhase {
    if sun.is_up() {
        DayPhase::Day
    } else if sun.elevation > CIVIL_TWILIGHT {
        DayPhase::Twilight
    } else {
        DayPhase::Night
    }
}

/// The cells daylight adds to [`SIGHT_NIGHT`]: one less for each degree the sun sinks through
/// twilight, so dusk never jumps.
fn daylight_cells(sun: &Sun) -> i32 {
    let above = i32::from(sun.elevation - CIVIL_TWILIGHT).max(0);
    // Rounded up: all of the day's with the sun above the horizon, the night's only after dusk.
    ((above + TENTHS_PER_CELL - 1) / TENTHS_PER_CELL).min(SIGHT_DAY - SIGHT_NIGHT)
}

/// The cells of a gift that adds `by_day` to overworld sight by day and `by_night` at night: in
/// twilight, between the two as the daylight is.
pub fn gift_sight(sun: &Sun, by_day: i32, by_night: i32) -> i32 {
    let (day, all) = (daylight_cells(sun), SIGHT_DAY - SIGHT_NIGHT);
    (by_day * day + by_night * (all - day)) / all
}

/// How far the player sees on the overworld under `sun` (line of sight within this radius) with
/// `moonlight` (the moons' light on open ground through the clouds,
/// [`crate::light::Sky::moonlight`]) and the weather taking `lost` cells away
/// ([`crate::content::WeatherDef::sight`]): as far as the daylight allows ([`daylight_cells`]), at
/// night farther the brighter the moonlight, up to [`SIGHT_MOONLIT`]; then rain takes its cells,
/// but never below [`SIGHT_NIGHT`].
pub fn overworld_sight(sun: &Sun, moonlight: Light, lost: u8) -> i32 {
    let by_day = SIGHT_NIGHT + daylight_cells(sun);
    let by_moon = SIGHT_NIGHT + i32::from(moonlight.luma() / MOONLIGHT_PER_CELL);
    let clear = by_day.max(by_moon.min(SIGHT_MOONLIT));
    (clear - i32::from(lost)).max(SIGHT_NIGHT)
}

/// How far one sees on the overworld under `sky` ([`crate::light::Sky`]): by its daylight, the
/// light of its night sky (the moons' and what is left of the twilight's) through its clouds, and
/// less in its weather's rain ([`crate::content::WeatherDef::sight`]); see [`overworld_sight`].
pub fn sight_under(sky: &Sky, climate: &Climate) -> i32 {
    let lost = climate.def(sky.conditions.weather).sight;
    overworld_sight(&sky.sun, sky.moonlight().saturating_add(sky.sun.sky), lost)
}

/// The light the overworld gets on top of the `sky`'s so that together they are never darker
/// than [`OVERWORLD_NIGHT`] (channel by channel): all of it at night, none by day.
pub fn overworld_night(sky: Light) -> Light {
    let [r, g, b] = std::array::from_fn(|i| OVERWORLD_NIGHT.rgb[i].saturating_sub(sky.rgb[i]));
    Light::new(r, g, b, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::SkyDef;
    use crate::time::{Duration, GameTime};

    /// The sun at `elevation` tenths of a degree, as the light model has it.
    fn sun(elevation: i16) -> Sun {
        let up = elevation > -8;
        Sun {
            elevation,
            shadow: [0, 0],
            light: if up {
                Light::new(200, 150, 100, 0)
            } else {
                Light::DARK
            },
            sky: Light::new(30, 30, 50, 0),
        }
    }

    #[test]
    fn the_phase_of_the_day_is_the_suns_height() {
        assert_eq!(phase(&sun(300)), DayPhase::Day);
        assert_eq!(phase(&sun(-5)), DayPhase::Day, "its rim still shows");
        assert_eq!(phase(&sun(-10)), DayPhase::Twilight);
        assert_eq!(phase(&sun(-59)), DayPhase::Twilight);
        assert_eq!(phase(&sun(-60)), DayPhase::Night);
        assert_eq!(phase(&sun(-400)), DayPhase::Night);
    }

    #[test]
    fn sight_falls_a_cell_for_each_degree_of_twilight() {
        for (elevation, cells) in [
            (300, SIGHT_DAY),
            (1, SIGHT_DAY),
            (0, 8),
            (-9, 8),
            (-10, 7),
            (-30, 5),
            (-59, 3),
            (-60, SIGHT_NIGHT),
            (-900, SIGHT_NIGHT),
        ] {
            let sight = overworld_sight(&sun(elevation), Light::DARK, 0);
            assert_eq!(sight, cells, "{elevation}");
        }
    }

    #[test]
    fn a_sight_gift_passes_from_day_to_night_a_cell_at_a_time() {
        for (by_day, by_night) in [(2, 1), (-1, 3), (-2, 0), (-1, 5)] {
            let gift = |e| gift_sight(&sun(e), by_day, by_night);
            assert_eq!((gift(1), gift(-60)), (by_day, by_night));
            for e in -70..10 {
                let (low, high) = (gift(e), gift(e + 1));
                assert!((high - low).abs() <= 1, "{e}: {low} to {high}");
            }
        }
    }

    #[test]
    fn clear_sight_changes_at_most_a_cell_in_five_minutes_of_any_day() {
        let sky = SkyDef {
            latitude: 60.17,
            tilt: 23.44,
            midsummer: 170,
            moons: Vec::new(),
            ..SkyDef::default()
        };
        let see = |at| overworld_sight(&Sun::at(at, &sky), Light::DARK, 0);
        let new_year = |y| GameTime::from_calendar(y, 1, 1, 0, 0).expect("valid time");
        let (mut at, end) = (new_year(1), new_year(2));
        let mut before = see(at);
        let mut steps = 0;
        while at < end {
            at += Duration::minutes(5);
            let now = see(at);
            assert!((now - before).abs() <= 1, "{at:?}: {before} to {now}");
            before = now;
            steps += 1;
        }
        assert!(steps > 100_000, "{steps}");
    }

    #[test]
    fn moonlight_lets_one_see_farther_at_night_but_never_as_far_as_twilight() {
        let moon = |luma: u16| Light::new(luma, luma, luma, 0);
        let night = sun(-300);
        assert_eq!(
            overworld_sight(&night, moon(MOONLIGHT_PER_CELL - 1), 0),
            SIGHT_NIGHT
        );
        assert_eq!(
            overworld_sight(&night, moon(MOONLIGHT_PER_CELL), 0),
            SIGHT_NIGHT + 1
        );
        assert_eq!(overworld_sight(&night, moon(45), 0), SIGHT_NIGHT + 2);
        assert_eq!(overworld_sight(&night, moon(500), 0), SIGHT_MOONLIT);
        assert_eq!(overworld_sight(&sun(-30), moon(500), 0), 5);
        assert_eq!(overworld_sight(&sun(300), moon(500), 0), SIGHT_DAY);
    }

    #[test]
    fn rain_takes_sight_away_but_never_below_the_darkest_night() {
        let (day, dusk, night) = (sun(300), sun(-30), sun(-300));
        assert_eq!(overworld_sight(&day, Light::DARK, 2), SIGHT_DAY - 2);
        assert_eq!(overworld_sight(&day, Light::DARK, 4), SIGHT_DAY - 4);
        assert_eq!(overworld_sight(&dusk, Light::DARK, 2), 5 - 2);
        assert_eq!(overworld_sight(&dusk, Light::DARK, 4), SIGHT_NIGHT);
        assert_eq!(overworld_sight(&night, Light::DARK, 4), SIGHT_NIGHT);
        let moon = Light::new(200, 200, 200, 0);
        assert_eq!(overworld_sight(&night, moon, 1), SIGHT_MOONLIT - 1);
    }

    #[test]
    fn the_night_light_tops_the_sky_up_and_vanishes_by_day() {
        assert_eq!(overworld_night(Light::DARK), OVERWORLD_NIGHT);
        let sky = SkyDef {
            latitude: 60.17,
            tilt: 23.44,
            midsummer: 170,
            moons: Vec::new(),
            ..SkyDef::default()
        };
        let at = |h, m| GameTime::from_calendar(1, 3, 21, h, m).expect("valid time");
        for (h, m) in [
            (0, 0),
            (5, 30),
            (6, 10),
            (12, 0),
            (17, 50),
            (18, 30),
            (22, 0),
        ] {
            let light = Sun::at(at(h, m), &sky).sky;
            let total = light.saturating_add(overworld_night(light));
            assert_eq!(total, light.max(OVERWORLD_NIGHT), "{h}:{m:02}");
        }
        assert!(overworld_night(Sun::at(at(12, 0), &sky).sky).is_dark());
    }
}
