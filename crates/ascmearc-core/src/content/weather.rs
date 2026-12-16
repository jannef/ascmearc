//! The climate (`assets/data/weather.toml`): how likely each
//! weather is in each month, how warm each month is, how each weather changes the light from the
//! sky, the temperature, and sight on the overworld, and how rain looks. What the weather is at a
//! moment is [`crate::weather`], the temperature [`crate::temperature`]. Without the file the sky
//! is always clear and every month mild ([`MILD`]).

use super::particles::Host;
use super::{Content, ContentError, Particles, Placement};
use crate::temperature::{LEVEL_TEMPERATURES, Temperature};
use crate::time::{DAY, GameTime, MONTH, MONTHS_PER_YEAR, YEAR, parse_time_of_day};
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
    /// Presentation only: the placements drawn instead of `particles` while it snows
    /// ([`crate::weather::snows`]): flakes under the open sky.
    #[serde(default)]
    pub snow: Vec<Placement>,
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
        snow: Vec::new(),
    };

    /// Checks its particle placements and resolves them against the particle table.
    fn place(&mut self, table: &Particles) -> Result<(), String> {
        for placement in &mut self.particles {
            (table.place(placement, Host::Weather)).map_err(|m| format!("particles: {m}"))?;
        }
        for placement in &mut self.snow {
            (table.place(placement, Host::Weather)).map_err(|m| format!("snow: {m}"))?;
        }
        Ok(())
    }
}

fn full_swing() -> u8 {
    100
}

/// Snow (`[snow]` in the weather file; [`crate::snow`] is the model): when rain falls as snow,
/// how the snow cover grows, settles, and melts, and what its depth does and looks like.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnowDef {
    /// Rain and heavy rain fall as snow at or below this, in °C.
    pub snow_below: i8,
    /// Light snow (the rain weather), in µm of water an hour.
    pub light: u32,
    /// Heavy snow (the heavy rain weather), in µm of water an hour.
    pub heavy: u32,
    /// New snow's density, in kg/m³.
    pub fresh: u16,
    /// Old seasonal snow's density, in kg/m³: what the cover settles toward.
    pub settled: u16,
    /// How fast it settles: percent of the gap to `settled` an hour.
    pub settle: u8,
    /// Melting: µm of water per degree above 0 °C a day (the degree-day factor).
    pub melt: u32,
    /// Snow fallen since blood was spilled that hides it, in cm.
    pub buries: u16,
    /// Presentation only: the colour a cell shifts toward under snow.
    pub color: crate::color::Rgb,
    /// The depth bands, deepest last: what a step costs and how a cell looks.
    pub band: Vec<SnowBand>,
}

/// A band of snow depth ([`SnowDef::band`]).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnowBand {
    /// Its id: look mode's word for it is the lexicon's `snow:<id>`.
    pub id: String,
    /// Look mode's adjective before the ground's name (English): "snow-covered".
    pub word: String,
    /// The shallowest snow in it, in cm.
    pub from: u16,
    /// How much dearer a step into it is, in percent.
    pub step: u16,
    /// Presentation only: how far a cell's colours shift toward snow, in percent.
    pub cover: u8,
}

impl SnowDef {
    /// The band snow `mm` deep is in, if any (shallower than the first is none).
    pub fn band(&self, mm: u32) -> Option<&SnowBand> {
        (self.band.iter()).rfind(|b| mm >= u32::from(b.from) * 10)
    }

    fn check(&self) -> Result<(), String> {
        if self.fresh == 0 || self.settled < self.fresh {
            return Err("[snow]: `fresh` must be above 0 and `settled` at least `fresh`".into());
        }
        if self.settle > 100 {
            return Err("[snow]: `settle` is a percent (0 to 100)".into());
        }
        let ordered = self.band.windows(2).all(|w| w[0].from < w[1].from);
        if self.band.is_empty() || !ordered || self.band[0].from == 0 {
            return Err(
                "[snow]: the bands go from shallowest to deepest, the first above 0".into(),
            );
        }
        if self.band.iter().any(|b| b.cover > 100) {
            return Err("[snow]: a band's `cover` is a percent (0 to 100)".into());
        }
        Ok(())
    }
}

/// The year of the deciduous trees and bushes (`[leaves]` in the weather file; [`crate::leaves`]
/// is the model): the warmth that brings their leaves out in the spring, the shortening day and
/// the cold that turn and drop them in the autumn. The sums are in degree-days.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeavesDef {
    /// The spring's warmth counts above this, in °C.
    pub warm_above: i8,
    /// The warm sum at which the buds swell.
    pub buds: u16,
    /// The warm sum at which the first leaves open, small as a mouse's ear.
    pub mouse_ear: u16,
    /// The warm sum at which the leaves are out in full, fresh.
    pub fresh: u16,
    /// The warm sum at which they are summer's dark green.
    pub summer: u16,
    /// The autumn begins on the first day after midsummer shorter than this, in minutes from
    /// sunrise to sunset; from then the cold counts.
    pub ruska_day: u16,
    /// The autumn's cold counts below this, in °C.
    pub cool_below: i8,
    /// The cold sum at which the leaves turn (the ruska).
    pub ruska: u16,
    /// The cold sum at which they thin.
    pub thinning: u16,
    /// The cold sum at which the last are down.
    pub bare: u16,
    /// How far each plant's sums stray from these, in percent either way, by its place.
    pub spread: u8,
}

impl LeavesDef {
    fn check(&self) -> Result<(), String> {
        let spring = [self.buds, self.mouse_ear, self.fresh, self.summer];
        let autumn = [self.ruska, self.thinning, self.bare];
        let rising = |s: &[u16]| s[0] > 0 && s.windows(2).all(|w| w[0] < w[1]);
        if !rising(&spring) || !rising(&autumn) {
            return Err(
                "[leaves]: the sums rise from above 0: `buds` < `mouse_ear` < `fresh` < \
                        `summer`, and `ruska` < `thinning` < `bare`"
                    .into(),
            );
        }
        if self.spread >= 100 {
            return Err("[leaves]: `spread` is a percent below 100".into());
        }
        Ok(())
    }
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
    snow: Option<SnowDef>,
    leaves: Option<LeavesDef>,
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
    /// Snow, if it ever falls.
    snow: Option<SnowDef>,
    /// The leaves' year, if the trees follow one.
    leaves: Option<LeavesDef>,
    /// A campaign's spans of weather set by hand ([`Span`]); none in the shared climate,
    /// whose run's climate ([`Content::climate_for`]) adds its campaign's.
    spans: Vec<Span>,
    /// The year a run of this climate starts in: what a span's `year = "start"` means.
    start_year: u64,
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
            snow: None,
            leaves: None,
            spans: Vec::new(),
            start_year: 1,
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
        if let Some(snow) = &parsed.snow {
            snow.check().map_err(err)?;
        }
        if let Some(leaves) = &parsed.leaves {
            leaves.check().map_err(err)?;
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
            snow: parsed.snow,
            leaves: parsed.leaves,
            spans: Vec::new(),
            start_year: 1,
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

    /// Snow, if it ever falls (`[snow]`).
    pub fn snow(&self) -> Option<&SnowDef> {
        self.snow.as_ref()
    }

    /// The leaves' year, if the trees follow one (`[leaves]`).
    pub fn leaves(&self) -> Option<&LeavesDef> {
        self.leaves.as_ref()
    }

    /// The sky a span sets at `time`, if one does.
    pub(crate) fn sky_at(&self, time: GameTime) -> Option<Weather> {
        (self.spans.iter())
            .find(|s| s.sky.is_some() && s.holds(time, self.start_year))
            .and_then(|s| s.sky)
    }

    /// The open air `t` at `time` held within the floor and the cap a span sets then, if any.
    pub(crate) fn air_at(&self, time: GameTime, t: Temperature) -> Temperature {
        let span = (self.spans.iter()).find(|s| s.air.is_some() && s.holds(time, self.start_year));
        let Some((min, max)) = span.and_then(|s| s.air) else {
            return t;
        };
        let mut tenths = t.tenths();
        if let Some(max) = max {
            tenths = tenths.min(i32::from(max) * 10);
        }
        if let Some(min) = min {
            tenths = tenths.max(i32::from(min) * 10);
        }
        Temperature::from_tenths(tenths)
    }
}

/// A campaign's `[[weather_override]]` as written (`campaign.toml`): from `from` until `until`
/// (calendar dates, `Darkening 9` or `Darkening 9 06:00`; `until` exclusive), in `year` (`"start"`,
/// the run's first; a number; omitted, every year), the sky `sky` and the open air held within
/// `air`'s `min` and `max` (°C). Only what it names is set.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverrideDef {
    pub from: String,
    pub until: String,
    #[serde(default)]
    pub year: Option<YearDef>,
    #[serde(default)]
    pub sky: Option<Weather>,
    #[serde(default)]
    pub air: Option<AirDef>,
}

/// A span's `year` as written: `"start"` or a number.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum YearDef {
    Number(u64),
    Word(String),
}

/// A span's `air`, in °C.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirDef {
    #[serde(default)]
    pub min: Option<i8>,
    #[serde(default)]
    pub max: Option<i8>,
}

/// Which years a span holds in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Year {
    Every,
    /// The run's first ([`Climate::start_year`]).
    Start,
    In(u64),
}

impl Year {
    /// Whether a span in `self` and one in `other` may hold in the same year.
    fn meets(self, other: Year) -> bool {
        match (self, other) {
            (Year::In(a), Year::In(b)) => a == b,
            _ => true,
        }
    }
}

/// A span of weather set by hand, checked ([`OverrideDef`]): its moments are seconds into the
/// year, `from` inclusive, `until` exclusive.
#[derive(Clone, Debug, PartialEq)]
struct Span {
    year: Year,
    from: u64,
    until: u64,
    sky: Option<Weather>,
    /// The floor and the cap of the open air, in °C.
    air: Option<(Option<i8>, Option<i8>)>,
}

impl Span {
    fn holds(&self, time: GameTime, start_year: u64) -> bool {
        let year = match self.year {
            Year::Every => true,
            Year::Start => time.year() == start_year,
            Year::In(y) => time.year() == y,
        };
        year && (self.from..self.until).contains(&(time.seconds() % YEAR))
    }
}

/// `Darkening 9` or `Darkening 9 06:00` as seconds into the year, by `calendar`'s month names.
fn moment_of(text: &str, calendar: &super::Calendar) -> Result<u64, String> {
    let bad = || format!("`{text}` is not a date (a month, a day 1-30, and an optional hh:mm)");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let of_day = match words.last() {
        Some(w) if w.contains(':') => parse_time_of_day(words.pop().unwrap_or_default())?,
        _ => 0,
    };
    let day: u64 = words.pop().and_then(|d| d.parse().ok()).ok_or_else(bad)?;
    let month = calendar.month_number(&words.join(" ")).ok_or_else(bad)?;
    if !(1..=MONTH / DAY).contains(&day) {
        return Err(bad());
    }
    Ok(u64::from(month - 1) * MONTH + (day - 1) * DAY + of_day)
}

/// Checks a campaign's spans (`file`, its `campaign.toml`): real dates and times, `from` before
/// `until`, a known year, an `air` that sets something, and no two spans setting the sky, or the
/// air, at once. Each error names its span.
fn check_overrides(
    file: &str,
    defs: &[OverrideDef],
    calendar: &super::Calendar,
) -> Result<Vec<Span>, ContentError> {
    let name = |i: usize, d: &OverrideDef| {
        format!("weather_override {} (`{}` to `{}`)", i + 1, d.from, d.until)
    };
    let mut spans: Vec<Span> = Vec::new();
    for (i, d) in defs.iter().enumerate() {
        let err = |m: String| ContentError::new(file, format!("{}: {m}", name(i, d)));
        let from = moment_of(&d.from, calendar).map_err(err)?;
        let until = moment_of(&d.until, calendar).map_err(err)?;
        if from >= until {
            return Err(err("`from` must come before `until`, in one year".into()));
        }
        let year = match &d.year {
            None => Year::Every,
            Some(YearDef::Word(w)) if w == "start" => Year::Start,
            Some(YearDef::Number(y)) if *y >= 1 => Year::In(*y),
            Some(_) => return Err(err("`year` is \"start\" or a year from 1".into())),
        };
        let air = d.air.map(|a| (a.min, a.max));
        let degrees = |c: Option<i8>| c.is_none_or(|c| LEVEL_TEMPERATURES.contains(&c));
        match d.air {
            Some(AirDef {
                min: None,
                max: None,
            }) => return Err(err("`air` sets a `min`, a `max`, or both".into())),
            Some(a) if !degrees(a.min) || !degrees(a.max) => {
                return Err(err("`air` is -40 to 40 °C".into()));
            }
            Some(AirDef {
                min: Some(min),
                max: Some(max),
            }) if min > max => return Err(err("`air`'s `min` is above its `max`".into())),
            _ => {}
        }
        if d.sky.is_none() && air.is_none() {
            return Err(err("it sets neither `sky` nor `air`".into()));
        }
        let span = Span {
            year,
            from,
            until,
            sky: d.sky,
            air,
        };
        for (j, other) in spans.iter().enumerate() {
            let same = (span.sky.is_some() && other.sky.is_some())
                || (span.air.is_some() && other.air.is_some());
            let meet = span.from < other.until && other.from < span.until;
            if same && meet && span.year.meets(other.year) {
                return Err(err(format!("it overlaps {}", name(j, &defs[j]))));
            }
        }
        spans.push(span);
    }
    Ok(spans)
}

impl Content {
    /// The climate of a run of `scenario`: the shared one with its campaign's spans
    /// (`[[weather_override]]`), `year = "start"` the scenario's start year.
    pub fn climate_for(&self, scenario: &str) -> &Climate {
        self.run_climates.get(scenario).unwrap_or(&self.climate)
    }

    /// Checks the campaigns' spans and makes the climate of each scenario of a campaign with
    /// any ([`Content::climate_for`]).
    pub(super) fn load_run_climates(&mut self) -> Result<(), ContentError> {
        let mut spans = std::collections::BTreeMap::new();
        for c in &self.campaigns {
            let file = format!("{}/{}/campaign.toml", super::campaign::CAMPAIGNS, c.id);
            let checked = check_overrides(&file, &c.weather_override, &self.calendar)?;
            if !checked.is_empty() {
                spans.insert(c.id.clone(), checked);
            }
        }
        for s in self.scenarios.values() {
            if let Some(spans) = s.campaign.as_ref().and_then(|c| spans.get(c)) {
                let climate = Climate {
                    spans: spans.clone(),
                    start_year: s.start.year(),
                    ..self.climate.clone()
                };
                self.run_climates.insert(s.id.clone(), climate);
            }
        }
        Ok(())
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

    /// The built-in content with the Ascmearc's spans `spans`.
    fn with_spans(spans: &str) -> Result<Content, ContentError> {
        let mut files = crate::content::ContentFiles::builtin();
        crate::test_support::weather_overrides(&mut files, spans);
        Content::load(&files)
    }

    fn span(from: &str, until: &str, rest: &str) -> String {
        format!("[[weather_override]]\nfrom = \"{from}\"\nuntil = \"{until}\"\n{rest}\n")
    }

    /// Spans that set different things, or the same thing in different years, may overlap.
    #[test]
    fn spans_of_different_fields_or_years_may_overlap() {
        let spans = span(
            "Darkening 9 06:00",
            "Darkening 11",
            "year = 1444\nsky = \"rain\"",
        ) + &span("Darkening 1", "Darkening 15", "air = { max = -1 }")
            + &span(
                "Darkening 9",
                "Darkening 12",
                "year = 1450\nsky = \"clear\"",
            )
            + &span(
                "Darkening 9",
                "Darkening 12",
                "year = 1451\nsky = \"clear\"",
            );
        with_spans(&spans).expect("valid");
    }

    #[test]
    fn rejects_bad_weather_overrides() {
        let rain = "sky = \"rain\"";
        for (bad, why) in [
            (
                span("Darkening 31", "Deepwinter 1", rain),
                "weather_override 1 (`Darkening 31` to `Deepwinter 1`): `Darkening 31` is not a date",
            ),
            (
                span("Brightmonth 2", "Deepwinter 1", rain),
                "`Brightmonth 2` is not a date",
            ),
            (
                span("Darkening 9 25:00", "Darkening 11", rain),
                "bad time of day `25:00`",
            ),
            (
                span("Darkening 11", "Darkening 9", rain),
                "`from` must come before `until`",
            ),
            (
                span("Darkening 9", "Darkening 9", rain),
                "`from` must come before `until`",
            ),
            (
                span(
                    "Darkening 9",
                    "Darkening 11",
                    "year = \"first\"\nsky = \"rain\"",
                ),
                "`year` is \"start\" or a year from 1",
            ),
            (
                span("Darkening 9", "Darkening 11", "year = 0\nsky = \"rain\""),
                "`year` is \"start\" or a year from 1",
            ),
            (
                span("Darkening 9", "Darkening 11", "sky = \"hail\""),
                "unknown variant `hail`",
            ),
            (
                span("Darkening 9", "Darkening 11", "air = {}"),
                "`air` sets a `min`, a `max`, or both",
            ),
            (
                span("Darkening 9", "Darkening 11", "air = { min = 2, max = -2 }"),
                "`air`'s `min` is above its `max`",
            ),
            (
                span("Darkening 9", "Darkening 11", "air = { max = -50 }"),
                "`air` is -40 to 40 °C",
            ),
            (span("Darkening 9", "Darkening 11", ""), "it sets neither"),
            (
                span("Darkening 9", "Darkening 11", rain)
                    + &span(
                        "Darkening 10 12:00",
                        "Darkening 12",
                        "sky = \"clear\"\nyear = \"start\"",
                    ),
                "weather_override 2 (`Darkening 10 12:00` to `Darkening 12`): it overlaps \
                 weather_override 1 (`Darkening 9` to `Darkening 11`)",
            ),
            (
                span("Darkening 9", "Darkening 11", "air = { max = 0 }")
                    + &span(
                        "Darkening 1",
                        "Darkening 10",
                        "air = { min = 0 }\nyear = 1444",
                    ),
                "it overlaps weather_override 1",
            ),
        ] {
            let e = with_spans(&bad).expect_err(why);
            assert!(e.message.contains(why), "{why}: {}", e.message);
            assert!(
                e.message.contains("weather_override") || why.contains("variant"),
                "{why}: names the span"
            );
        }
    }
}
