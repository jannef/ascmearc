//! The climate (`assets/data/weather.toml`): how likely each
//! weather is in each month, how warm each month is, how each weather changes the light from the
//! sky, the temperature, and sight on the overworld, and how rain looks. What the weather is at a
//! moment is [`crate::weather`], the temperature [`crate::temperature`]. Without the file the sky
//! is always clear and every month mild ([`MILD`]).

use super::particles::Host;
use super::{ContentError, Particles, Placement};
use crate::time::MONTHS_PER_YEAR;
use crate::weather::Weather;
use serde::Deserialize;

/// Without a weather file, every month's mean temperature, in °C.
pub const MILD: i8 = 10;
/// Without a weather file, the day's swing of temperature under a clear sky, in °C.
pub const MILD_SWING: u8 = 8;

/// One weather's effects. Clear weather is the sky as it is: all of its light, no particles.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherDef {
    /// Percent of the direct light of the sun and the moons that gets through the clouds.
    pub direct: u8,
    /// Percent of the sky's own light that gets through.
    pub sky: u8,
    /// Percent of the direct light the clouds spread over the whole sky, as sky light: soft light
    /// that reaches the shade too.
    #[serde(default)]
    pub scatter: u8,
    /// Cells of overworld sight lost.
    #[serde(default)]
    pub sight: u8,
    /// How much of a clear sky's daily swing of temperature is left under it, in percent: clouds
    /// keep the day cooler and the night milder.
    #[serde(default = "full_swing")]
    pub swing: u8,
    /// How much cooler the air is under it, in °C: rain cools it.
    #[serde(default)]
    pub chill: i8,
    /// Presentation only: its particle placements (`data/particles/`), each a `field`: a kind
    /// emitted on every cell of the view that has the placement's `where` masks (drops under
    /// the open sky, splashes on open ground, rings on still water).
    #[serde(default)]
    pub particles: Vec<Placement>,
}

impl WeatherDef {
    /// The clear sky: everything gets through, nothing falls.
    pub const CLEAR: WeatherDef = WeatherDef {
        direct: 100,
        sky: 100,
        scatter: 0,
        sight: 0,
        swing: 100,
        chill: 0,
        particles: Vec::new(),
    };

    /// Checks its particle placements and resolves them against the particle table.
    fn place(&mut self, table: &Particles) -> Result<(), String> {
        for placement in &mut self.particles {
            (table.place(placement, Host::Weather)).map_err(|m| format!("particles: {m}"))?;
        }
        Ok(())
    }
}

fn full_swing() -> u8 {
    100
}

/// One month: the chance of each weather in percent (they add up to 100), and its mean
/// temperature in °C.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct MonthSpec {
    clear: u8,
    overcast: u8,
    rain: u8,
    heavy_rain: u8,
    temperature: i8,
    /// The month's own clear-day swing, in °C (default the file's `swing`).
    #[serde(default)]
    swing: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeatherFile {
    /// The day's swing of temperature under a clear sky, in °C: from the coldest hour, before
    /// dawn, to the warmest, in the afternoon.
    swing: u8,
    month: Vec<MonthSpec>,
    overcast: WeatherDef,
    rain: WeatherDef,
    heavy_rain: WeatherDef,
}

/// How likely each weather is in each month, how warm each month is, and what each weather
/// does.
#[derive(Clone, Debug, PartialEq)]
pub struct Climate {
    /// Per month (calendar order), the chance of each weather in percent, in [`Weather::ALL`]
    /// order.
    months: [[u8; 4]; MONTHS_PER_YEAR as usize],
    /// Per month (calendar order), its mean temperature in °C.
    temperatures: [i8; MONTHS_PER_YEAR as usize],
    /// Per month (calendar order), the day's swing of temperature under a clear sky, in °C.
    swings: [u8; MONTHS_PER_YEAR as usize],
    /// In [`Weather::ALL`] order.
    defs: [WeatherDef; 4],
}

impl Default for Climate {
    /// Without a weather file the sky is always clear.
    fn default() -> Self {
        Self {
            months: [[100, 0, 0, 0]; MONTHS_PER_YEAR as usize],
            temperatures: [MILD; MONTHS_PER_YEAR as usize],
            swings: [MILD_SWING; MONTHS_PER_YEAR as usize],
            defs: [
                WeatherDef::CLEAR,
                WeatherDef::CLEAR,
                WeatherDef::CLEAR,
                WeatherDef::CLEAR,
            ],
        }
    }
}

impl Climate {
    pub(super) fn parse(file: &str, text: &str, table: &Particles) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let mut parsed: WeatherFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if parsed.month.len() as u64 != MONTHS_PER_YEAR {
            return Err(err(format!(
                "expected {MONTHS_PER_YEAR} [[month]] entries, found {}",
                parsed.month.len()
            )));
        }
        let mut months = [[0; 4]; MONTHS_PER_YEAR as usize];
        let mut temperatures = [0; MONTHS_PER_YEAR as usize];
        let mut swings = [0; MONTHS_PER_YEAR as usize];
        for (i, m) in parsed.month.iter().enumerate() {
            temperatures[i] = m.temperature;
            swings[i] = m.swing.unwrap_or(parsed.swing);
            let chances = [m.clear, m.overcast, m.rain, m.heavy_rain];
            let sum: u32 = chances.iter().map(|&c| u32::from(c)).sum();
            if sum != 100 {
                return Err(err(format!(
                    "month {}: the chances add up to {sum}, not 100",
                    i + 1
                )));
            }
            months[i] = chances;
        }
        for (name, def) in [
            ("overcast", &mut parsed.overcast),
            ("rain", &mut parsed.rain),
            ("heavy_rain", &mut parsed.heavy_rain),
        ] {
            def.place(table)
                .map_err(|m| err(format!("[{name}]: {m}")))?;
        }
        Ok(Self {
            months,
            temperatures,
            swings,
            defs: [
                WeatherDef::CLEAR,
                parsed.overcast,
                parsed.rain,
                parsed.heavy_rain,
            ],
        })
    }

    /// The chance of each weather in percent in the month with index `month` (0 to 11), in
    /// [`Weather::ALL`] order.
    pub fn chances(&self, month: usize) -> [u8; 4] {
        self.months[month % self.months.len()]
    }

    /// What `weather` does.
    pub fn def(&self, weather: Weather) -> &WeatherDef {
        &self.defs[weather.index()]
    }

    /// The mean temperature of the month with index `month` (0 to 11), in °C.
    pub fn temperature(&self, month: usize) -> i8 {
        self.temperatures[month % self.temperatures.len()]
    }

    /// The day's swing of temperature under a clear sky in the month with index `month` (0 to
    /// 11), in °C: from the coldest hour, before dawn, to the warmest, in the afternoon.
    pub fn swing(&self, month: usize) -> u8 {
        self.swings[month % self.swings.len()]
    }
}

impl super::RulesFile for Climate {
    const PATH: &'static str = "data/weather.toml";

    fn parse(path: &str, text: &str, content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content.particles())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(months: &str, extra: &str) -> String {
        format!(
            "swing = 10\n{months}\n[overcast]\ndirect = 40\nsky = 90\nscatter = 20\nswing = 50\n\
             [rain]\ndirect = 25\nsky = 70\nsight = 2\n{extra}\n\
             [heavy_rain]\ndirect = 10\nsky = 50\nsight = 4\nchill = 3\n"
        )
    }

    /// A drop and a splash to place.
    fn table() -> Particles {
        let kind = |id: &str, emission: &str| {
            format!(
                "[[particle]]\nid = \"{id}\"\nglyphs = \"′\"\ncolors = [\"#8090a0\"]\n\
                 life = 0.2\n{emission}\n"
            )
        };
        let text = kind("drop", "rate = 0.5") + &kind("splash", "count = 2");
        crate::content::particles::tests::table(&text).expect("kinds")
    }

    fn parse(file: &str, text: &str) -> Result<Climate, ContentError> {
        Climate::parse(file, text, &table())
    }

    fn months(chances: [u8; 4]) -> String {
        some_months(chances, 12)
    }

    fn some_months(chances: [u8; 4], n: usize) -> String {
        let [c, o, r, h] = chances;
        let month = format!(
            "[[month]]\nclear = {c}\novercast = {o}\nrain = {r}\nheavy_rain = {h}\ntemperature = -4\n"
        );
        month.repeat(n)
    }

    #[test]
    fn parses_the_months_and_the_weathers() {
        let text = file(
            &months([50, 25, 20, 5]),
            "[[rain.particles]]\nkind = \"drop\"\non = \"field\"\nwhere = [\"sky\"]\n",
        );
        let climate = parse("weather", &text).expect("valid");
        assert_eq!(climate.chances(3), [50, 25, 20, 5]);
        assert_eq!(*climate.def(Weather::Clear), WeatherDef::CLEAR);
        let rain = climate.def(Weather::Rain);
        assert_eq!(
            (rain.direct, rain.sky, rain.scatter, rain.sight),
            (25, 70, 0, 2)
        );
        assert_eq!(rain.particles.len(), 1);
        assert_eq!(rain.particles[0].spawn, crate::content::MaskSet::SKY);
        assert_eq!(climate.def(Weather::Overcast).scatter, 20);
        assert_eq!(Climate::default().chances(5), [100, 0, 0, 0]);
        // Temperature: the months' means, the clear sky's swing, and what each weather keeps of
        // it and how much it cools the air.
        assert_eq!((climate.temperature(11), climate.swing(11)), (-4, 10));
        assert_eq!((rain.swing, rain.chill), (100, 0));
        assert_eq!(climate.def(Weather::Overcast).swing, 50);
        assert_eq!(climate.def(Weather::HeavyRain).chill, 3);
        assert_eq!(Climate::default().temperature(0), MILD);
    }

    #[test]
    fn rejects_bad_climates() {
        let good = months([50, 25, 20, 5]);
        for (bad, why) in [
            (file(&months([50, 25, 20, 6]), ""), "add up to 101"),
            (file(&some_months([50, 25, 20, 5], 11), ""), "expected 12"),
            (
                file(&good, "").replace("temperature = -4\n", ""),
                "missing field `temperature`",
            ),
            (file(&good, "fog = 1"), "unknown field"),
            (
                file(
                    &good,
                    "[[rain.particles]]\nkind = \"splash\"\non = \"step\"\n",
                ),
                "[rain]: particles: `splash`: a weather's placements are `field`, not `step`",
            ),
            (
                file(
                    &good,
                    "[[rain.particles]]\nkind = \"splash\"\non = \"field\"\nwhere = [\"sky\"]\n",
                ),
                "`field` needs a continuous kind (`rate`), and this kind is a burst (`count`)",
            ),
            (
                file(
                    &good,
                    "[[rain.particles]]\nkind = \"mist\"\non = \"field\"\n",
                ),
                "[rain]: particles: no particle kind `mist`",
            ),
            (
                file(
                    &good,
                    "[[rain.particles]]\nkind = \"drop\"\non = \"field\"\nwhere = [\"sky\"]\n\
                     when = { weather = [\"rain\"] }\n",
                ),
                "`when.weather`: a weather's own placements have their weather implied",
            ),
            (good.clone(), "missing field"),
        ] {
            let e = parse("weather", &bad).expect_err(why);
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }
}
