//! The pause menu's line on the world (#1679): the date, the weather, and the temperature as one
//! short sentence ending ", the world waits." in place of the status bar's old segments, and
//! under it the sky as the almanac tells it (#3381): each moon's phase and whether it is up, and
//! any event of the sky under way (`ascmearc_core::light::almanac`). Drawn from what the player
//! perceives only: the weather only under the open sky, where they know it; the sky from the
//! clock, as an almanac knows it. The words are `assets/lang/en/ui/almanac.toml`'s and
//! `messages/sky.toml`'s.

use super::text::{UiText, almanac as T, ui, ui_msg, ui_with};
use crate::settings::TemperatureUnit;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::temperature::Temperature;
use ascmearc_core::time::GameTime;
use ascmearc_core::weather::Weather;

/// What the pause menu tells of the world, read when it opens (no time passes while it is open).
#[derive(Debug, Clone, PartialEq)]
pub struct Almanac {
    /// `The 11th of Darkening, 1444`.
    date: String,
    /// The weather and whether it snows; `None` where the player does not know the weather.
    sky: Option<(Weather, bool)>,
    temperature: Temperature,
    /// The heavens: a line per moon, then a line per event under way; empty without moons.
    heavens: Vec<String>,
}

impl Almanac {
    pub fn of(view: &PerceptionView<'_>) -> Self {
        let time = view.time();
        Self {
            date: date(time),
            sky: view.weather().map(|w| (w, view.snows())),
            temperature: view.temperature(),
            heavens: (ascmearc_core::light::almanac::now(view.content(), time).into_iter())
                .map(ui_msg)
                .collect(),
        }
    }

    /// The sentence in lines of at most `width` characters, at most two: the weather gives way
    /// before a third line would be needed.
    pub fn lines(&self, unit: TemperatureUnit, width: i32) -> Vec<String> {
        let lines = super::menu::wrap(&self.sentence(self.sky, unit), width);
        if lines.len() <= 2 {
            return lines;
        }
        super::menu::wrap(&self.sentence(None, unit), width)
    }

    /// The heavens' lines, each wrapped to `width` characters.
    pub fn heavens(&self, width: i32) -> Vec<String> {
        (self.heavens.iter())
            .flat_map(|line| super::menu::wrap(line, width))
            .collect()
    }

    /// `The 11th of Darkening, 1444, clear skies at -2 °C, the world waits.`; out of the weather,
    /// `the air at 10 °C`.
    fn sentence(&self, sky: Option<(Weather, bool)>, unit: TemperatureUnit) -> String {
        let degrees = Arg::text(unit.show(self.temperature));
        let air = match sky {
            Some(weather) => {
                let sky = Arg::text(ui(sky_words(weather)));
                ui_with(T::AIR_SKY, &[("sky", sky), ("degrees", degrees)])
            }
            None => ui_with(T::AIR, &[("degrees", degrees)]),
        };
        let args = [
            ("date", Arg::text(self.date.as_str())),
            ("air", Arg::text(air)),
        ];
        ui_with(T::SENTENCE, &args)
    }
}

/// `The 11th of Darkening, 1444`: the language gives the day's ordinal, and the month's name
/// is its line of data (`calendar:months.<n>`, Finnish's in the partitive: "11. hämäräkuuta").
fn date(time: GameTime) -> String {
    let month = ascmearc_core::content::data_line::month(time.month());
    let args = [
        ("day", Arg::Number(i64::from(time.day()))),
        ("month", Arg::said(month)),
        ("year", Arg::Number(time.year() as i64)),
    ];
    ui_with(T::DATE, &args)
}

/// The weather as the sentence says it, and whether it snows: snow, not rain.
fn sky_words((weather, snows): (Weather, bool)) -> UiText {
    match (weather, snows) {
        (Weather::Clear, _) => T::SKY_CLEAR,
        (Weather::Overcast, _) => T::SKY_OVERCAST,
        (Weather::Rain, false) => T::SKY_RAIN,
        (Weather::HeavyRain, false) => T::SKY_HEAVY_RAIN,
        (Weather::Rain, true) => T::SKY_SNOW,
        (Weather::HeavyRain, true) => T::SKY_HEAVY_SNOW,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::{Action, World};
    use std::sync::Arc;

    #[test]
    fn days_take_their_ordinals() {
        let at = |day| GameTime::from_calendar(1444, 11, day, 0, 0).expect("valid");
        let said: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 30]
            .into_iter()
            .map(|d| date(at(d)))
            .collect();
        let days: Vec<&str> = said.iter().map(|s| s.split(' ').nth(1).unwrap()).collect();
        assert_eq!(
            days,
            [
                "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "30th"
            ]
        );
        assert_eq!(date(at(11)), "The 11th of Darkening, 1444");
    }

    #[test]
    fn tells_each_moon_by_its_phase_and_whether_it_is_up() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        // The showcase starts at 08:00 on the 11th of Darkening, 1444.
        let hub = World::new(content, "showcase", None).expect("starts");
        let almanac = Almanac::of(&hub.perception());
        assert_eq!(
            almanac.heavens(200),
            [
                "The Moon is waxing gibbous, below the horizon.",
                "Wrecca is at its last quarter, above the horizon."
            ]
        );
    }

    #[test]
    fn tells_the_weather_only_under_the_open_sky() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        // Underground: no weather, the air's temperature.
        let mut hub = World::new(content.clone(), "showcase", None).expect("starts");
        hub.apply(&Action::SetWeather(Weather::Rain));
        let below = Almanac::of(&hub.perception()).lines(TemperatureUnit::Celsius, 200);
        assert_eq!(
            below,
            [
                "The 11th of Darkening, 1444, the air at 10 °C, the world waits."
            ]
        );
        let fahrenheit = Almanac::of(&hub.perception()).lines(TemperatureUnit::Fahrenheit, 200);
        assert!(fahrenheit[0].contains("the air at 50 °F"), "{fahrenheit:?}");
        // Outdoors, the weather with the temperature: the courtyard's Darkening dawn is cold
        // enough that its heavy rain falls as heavy snow (#3377).
        let mut yard = World::new(content, "courtyard", None).expect("starts");
        yard.apply(&Action::SetWeather(Weather::HeavyRain));
        let line = Almanac::of(&yard.perception()).lines(TemperatureUnit::Celsius, 200);
        assert!(line[0].contains("1444, heavy snow at "), "{line:?}");
        assert!(line[0].ends_with(", the world waits."), "{line:?}");
    }

    #[test]
    fn says_snow_where_the_rain_falls_as_snow() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        // A Frostmere dawn, well below freezing.
        let mut yard = World::new(content, "winter", None).expect("starts");
        yard.apply(&Action::SetWeather(Weather::Rain));
        let line = Almanac::of(&yard.perception()).lines(TemperatureUnit::Celsius, 200);
        assert!(line[0].contains(", snow at -"), "{line:?}");
    }

    #[test]
    fn fits_two_lines_giving_up_the_weather() {
        let almanac = Almanac {
            date: "The 23rd of Deepwinter, 1444".into(),
            sky: Some((Weather::HeavyRain, false)),
            temperature: Temperature::degrees(-12),
            heavens: Vec::new(),
        };
        let unit = TemperatureUnit::Celsius;
        assert_eq!(
            almanac.lines(unit, 40),
            [
                "The 23rd of Deepwinter, 1444, heavy rain",
                "at -12 °C, the world waits.",
            ]
        );
        assert_eq!(
            almanac.lines(unit, 30),
            [
                "The 23rd of Deepwinter, 1444,",
                "the air at -12 °C, the world",
                "waits."
            ]
        );
    }
}
