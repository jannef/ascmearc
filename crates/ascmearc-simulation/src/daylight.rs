//! Daylight on the overworld: how far the traveller sees by time of day, moonlight, and
//! rain, and the faint night light the overworld is drawn by. The sun, the moons, and the sky
//! themselves are [`crate::light::Sky`], which lights the overworld like any level under the open
//! sky. The phase of the day is the sun's height alone ([`phase`]). Integer math only.

use crate::content::Climate;
use crate::light::{CIVIL_TWILIGHT, Light, Sky, Sun};

/// Where the day is, for the overworld's sight radius: the sun's height alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPhase {
    /// The sun is up ([`Sun::is_up`]).
    Day,
    /// The sun is down but less than 6° below the horizon ([`CIVIL_TWILIGHT`]).
    Twilight,
    /// The sun is deeper: only the moons light the land.
    Night,
}

/// Overworld sight radius in cells by day, in twilight, and at night without a moon.
pub const SIGHT_DAY: i32 = 9;
pub const SIGHT_TWILIGHT: i32 = 5;
pub const SIGHT_NIGHT: i32 = 2;
/// Moonlight (the luma of the moons' direct and sky light) that adds a cell of overworld sight:
/// a full moon high in the sky adds two, a half moon one.
pub const MOONLIGHT_PER_CELL: u16 = 20;
/// The farthest moonlight alone lets one see on the overworld, however many moons shine: less
/// than twilight.
pub const SIGHT_MOONLIT: i32 = SIGHT_TWILIGHT - 1;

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

/// How far the player sees on the overworld under `sun` (line of sight within this radius) with
/// `moonlight` (the moons' light on open ground through the clouds,
/// [`crate::light::Sky::moonlight`]) and the weather taking `lost` cells away
/// ([`crate::content::WeatherDef::sight`]): by day and in twilight as far as the daylight allows,
/// at night farther the brighter the moonlight, up to [`SIGHT_MOONLIT`]; then rain takes its
/// cells, but never below [`SIGHT_NIGHT`].
pub fn overworld_sight(sun: &Sun, moonlight: Light, lost: u8) -> i32 {
    let by_day = match phase(sun) {
        DayPhase::Day => SIGHT_DAY,
        DayPhase::Twilight => SIGHT_TWILIGHT,
        DayPhase::Night => SIGHT_NIGHT,
    };
    let by_moon = SIGHT_NIGHT + i32::from(moonlight.luma() / MOONLIGHT_PER_CELL);
    let clear = by_day.max(by_moon.min(SIGHT_MOONLIT));
    (clear - i32::from(lost)).max(SIGHT_NIGHT)
}

/// How far one sees on the overworld under `sky` ([`crate::light::Sky`]): by its daylight, the
/// moonlight through its clouds, and less in its weather's rain
/// ([`crate::content::WeatherDef::sight`]); see [`overworld_sight`].
pub fn sight_under(sky: &Sky, climate: &Climate) -> i32 {
    let lost = climate.def(sky.conditions.weather).sight;
    overworld_sight(&sky.sun, sky.moonlight(), lost)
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
    use crate::time::GameTime;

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
    fn sight_follows_the_phases_of_the_day() {
        let dark = |e| overworld_sight(&sun(e), Light::DARK, 0);
        assert_eq!(dark(300), SIGHT_DAY);
        assert_eq!(dark(-30), SIGHT_TWILIGHT);
        assert_eq!(dark(-300), SIGHT_NIGHT);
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
        const { assert!(SIGHT_MOONLIT < SIGHT_TWILIGHT) };
        assert_eq!(overworld_sight(&sun(-30), moon(500), 0), SIGHT_TWILIGHT);
        assert_eq!(overworld_sight(&sun(300), moon(500), 0), SIGHT_DAY);
    }

    #[test]
    fn rain_takes_sight_away_but_never_below_the_darkest_night() {
        let (day, dusk, night) = (sun(300), sun(-30), sun(-300));
        assert_eq!(overworld_sight(&day, Light::DARK, 2), SIGHT_DAY - 2);
        assert_eq!(overworld_sight(&day, Light::DARK, 4), SIGHT_DAY - 4);
        assert_eq!(overworld_sight(&dusk, Light::DARK, 2), SIGHT_TWILIGHT - 2);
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
