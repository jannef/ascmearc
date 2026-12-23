//! Weather: one weather over every level under the open sky, changing every
//! few hours, a pure function of the run seed and the time.
//!
//! **Blocks**: time is cut into blocks of about [`BLOCK`] (three hours). Block `k` starts at
//! `k · BLOCK` plus a shift of up to [`SHIFT`] drawn for it, so the weather does not always
//! change on the hour. Each block has one weather.
//!
//! **Which weather**: every block draws a number `r_k`, uniform in `[0, 1)`, from a hash of the
//! seed and `k`. The block's value is the sum of its own and the previous [`WINDOW`] − 1 blocks'
//! numbers, turned back into a uniform value by the sum's distribution (Irwin–Hall), so
//! neighboring blocks share most of their value: weather lasts, and mostly changes to a
//! neighboring kind (clear, overcast, rain, heavy rain, in that order). The value picks the
//! weather by the chances of the block's month (`data/weather.toml`): each weather comes up
//! exactly as often as its chance says.
//!
//! **Clouds**: the weather dims the light of the sky ([`Clouds`], applied in
//! [`crate::light::Sky::at`]). Where the weather changes, the clouds change over [`CHANGE`]
//! (an hour) centred on the moment the weather changes, so the light dims and brightens
//! smoothly.
//!
//! No state: skipping time or resting needs no history. Integer math only; the hash is FNV-1a
//! over the seed, a label, and the block number, mixed by SplitMix64's finalizer, so the weather
//! is the same on every platform. A dev override ([`Override`], the `weather:` action) sets the
//! weather for [`OVERRIDE`] from the moment it is given.

use crate::content::{Climate, WeatherDef};
use crate::light::Light;
use crate::time::{Duration, GameTime, HOUR, MINUTE};
use serde::{Deserialize, Serialize};
use std::fmt;

/// The nominal length of a weather block, in seconds.
pub const BLOCK: u64 = 3 * HOUR;
/// How far past `k · BLOCK` a block may start, in seconds. Less than `BLOCK − CHANGE`, so every
/// block is longer than a change of clouds.
pub const SHIFT: u64 = 90 * MINUTE;
/// How long the clouds take to change from one weather to the next, in seconds, centred on the
/// moment the weather changes.
pub const CHANGE: u64 = HOUR;
/// How long a dev override lasts.
pub const OVERRIDE: Duration = Duration::hours(3);
/// How far back [`damp`] looks: longer than the ground takes to dry.
const DAMP_LASTS: u64 = 8 * HOUR;
/// How many blocks' draws a block's weather sums: the more, the longer weather lasts.
pub const WINDOW: usize = 4;

const _: () = assert!(SHIFT + CHANGE < BLOCK);

/// The weather, from the clearest to the wettest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    HeavyRain,
}

impl Weather {
    pub const ALL: [Weather; 4] = [
        Weather::Clear,
        Weather::Overcast,
        Weather::Rain,
        Weather::HeavyRain,
    ];

    /// Its place in [`Weather::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Its name, a message id (`messages/words.toml`): `heavy rain` (the wiki's tables ask
    /// `Bare`, "Heavy rain").
    pub const fn name(self) -> crate::lang::MessageId {
        match self {
            Weather::Clear => crate::msg::words::WEATHER_CLEAR,
            Weather::Overcast => crate::msg::words::WEATHER_OVERCAST,
            Weather::Rain => crate::msg::words::WEATHER_RAIN,
            Weather::HeavyRain => crate::msg::words::WEATHER_HEAVY_RAIN,
        }
    }

    /// Its id in action text (`weather:heavy`).
    pub const fn id(self) -> &'static str {
        match self {
            Weather::Clear => "clear",
            Weather::Overcast => "overcast",
            Weather::Rain => "rain",
            Weather::HeavyRain => "heavy",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.id() == id)
    }

    /// Whether it rains.
    pub const fn is_rain(self) -> bool {
        matches!(self, Weather::Rain | Weather::HeavyRain)
    }
}

/// Its id (`heavy`): developer text, a test's or a log's; the player is told [`Weather::name`].
impl fmt::Display for Weather {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// How much of the sky's light the clouds let through, in per mille: `direct` of the direct
/// light of the sun and the moons, `sky` of the sky's own light, and `scatter` of the direct
/// light spread over the whole sky as sky light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Clouds {
    pub direct: u16,
    pub sky: u16,
    pub scatter: u16,
}

impl Clouds {
    /// No clouds: the sky as it is.
    pub const CLEAR: Clouds = Clouds {
        direct: 1000,
        sky: 1000,
        scatter: 0,
    };

    /// The clouds of a weather.
    pub fn of(def: &WeatherDef) -> Self {
        Self {
            direct: u16::from(def.direct) * 10,
            sky: u16::from(def.sky) * 10,
            scatter: u16::from(def.scatter) * 10,
        }
    }

    /// Between `self` and `to`, `w` per mille of the way.
    fn mix(self, to: Clouds, w: u64) -> Self {
        let w = w.min(1000);
        let mix = |a: u16, b: u16| ((u64::from(a) * (1000 - w) + u64::from(b) * w) / 1000) as u16;
        Self {
            direct: mix(self.direct, to.direct),
            sky: mix(self.sky, to.sky),
            scatter: mix(self.scatter, to.scatter),
        }
    }

    /// Direct light (the sun's or a moon's) under these clouds.
    pub fn direct(&self, light: Light) -> Light {
        part(light, self.direct)
    }

    /// Sky light under these clouds: `sky`, the sky's own light, and the share of `direct`, the
    /// direct light above them, they spread.
    pub fn sky(&self, sky: Light, direct: Light) -> Light {
        part(sky, self.sky).saturating_add(part(direct, self.scatter))
    }
}

/// `per_mille` of `light`, channel by channel, rounded up: a light that shines at all still
/// shines (so the sun is still up behind the clouds and a moon still shines).
fn part(light: Light, per_mille: u16) -> Light {
    let c = |c: u16| {
        let scaled = (u32::from(c) * u32::from(per_mille)).div_ceil(1000);
        u16::try_from(scaled).unwrap_or(u16::MAX)
    };
    let [r, g, b, uv]: [u16; 4] = light.into();
    Light::new(c(r), c(g), c(b), c(uv))
}

/// The weather at one moment and the clouds it brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Conditions {
    pub weather: Weather,
    pub clouds: Clouds,
}

impl Conditions {
    /// A clear sky.
    pub const CLEAR: Conditions = Conditions {
        weather: Weather::Clear,
        clouds: Clouds::CLEAR,
    };
}

/// Dev: the weather set by hand (the `weather:` action) until `until`; then the weather of the
/// day returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Override {
    pub weather: Weather,
    /// When it was given.
    pub since: GameTime,
    pub until: GameTime,
}

impl Override {
    /// `weather` for [`OVERRIDE`] from `now`: the dev action's.
    pub fn new(weather: Weather, now: GameTime) -> Self {
        Self::lasting(weather, now, OVERRIDE)
    }

    /// `weather` at every moment: a level's own (a castle's roof's `roof_weather`), which no
    /// spell or dev override changes there.
    pub fn always(weather: Weather) -> Self {
        Self {
            weather,
            since: GameTime::from_seconds(0),
            until: GameTime::from_seconds(u64::MAX),
        }
    }

    /// `weather` for `length` from `now` (a spell's: Cloudburst's hour).
    pub fn lasting(weather: Weather, now: GameTime, length: Duration) -> Self {
        Self {
            weather,
            since: now,
            until: now + length,
        }
    }

    /// The weather it sets at `time`: from when it was given until `until`. (Ice catching up with
    /// the past asks about moments before it was given.)
    fn at(over: Option<&Override>, time: GameTime) -> Option<Weather> {
        over.filter(|o| o.since <= time && time < o.until)
            .map(|o| o.weather)
    }
}

/// The weather at `time` in the run with `seed`, with the dev override `over` if any, else the
/// sky a span of the climate sets then ([`Climate::sky_at`]).
pub fn weather_at(
    seed: u64,
    time: GameTime,
    climate: &Climate,
    over: Option<&Override>,
) -> Weather {
    if let Some(w) = Override::at(over, time).or_else(|| climate.sky_at(time)) {
        return w;
    }
    let block = Block::at(seed, time);
    block.weather(seed, climate)
}

/// What falls as snow at `time`: the rain or heavy rain of the moment
/// ([`weather_at`]) while the open air ([`crate::temperature::outdoors`], under the same
/// override) is at or below the climate's `snow_below`; `None` when nothing does, or the climate
/// has no snow.
pub fn snowfall(
    seed: u64,
    time: GameTime,
    climate: &Climate,
    over: Option<&Override>,
) -> Option<Weather> {
    let below = i32::from(climate.snow()?.snow_below) * 10;
    let weather = weather_at(seed, time, climate, over);
    (weather.is_rain() && crate::temperature::outdoors(seed, time, climate, over).tenths() <= below)
        .then_some(weather)
}

/// Whether it snows at `time` ([`snowfall`]): the one test the rules, perception, and the snow
/// cover share.
pub fn snows(seed: u64, time: GameTime, climate: &Climate, over: Option<&Override>) -> bool {
    snowfall(seed, time, climate, over).is_some()
}

/// How damp the open ground is at `now`, from dry (0) to soaked (255): what the weather of the last
/// hours gave and took ([`WeatherDef::damp`]), under those `set` by hand, the first that holds then.
/// Rain that fell as snow gave none. Presentation only.
pub fn damp(seed: u64, now: GameTime, climate: &Climate, set: [Option<&Override>; 2]) -> u8 {
    let whole = 100 * HOUR as i64;
    let (mut damp, mut ago) = (0, DAMP_LASTS);
    while ago > 0 {
        // Fine steps where rain may have just begun, so the damp grows smoothly.
        let step = if ago > HOUR { 10 * MINUTE } else { 2 * MINUTE };
        ago -= step;
        let then = GameTime::from_seconds(now.seconds().saturating_sub(ago));
        let over = (set.into_iter().flatten()).find(|o| Override::at(Some(o), then).is_some());
        let weather = weather_at(seed, then, climate, over);
        if !(weather.is_rain() && snows(seed, then, climate, over)) {
            let change = i64::from(climate.def(weather).damp);
            damp = (damp + change * step as i64).clamp(0, whole);
        }
    }
    (damp * 255 / whole) as u8
}

/// The weather at `time` and its clouds; see [`weather_at`].
pub fn conditions(
    seed: u64,
    time: GameTime,
    climate: &Climate,
    over: Option<&Override>,
) -> Conditions {
    let clouds = |w: Weather| Clouds::of(climate.def(w));
    let blend = blend(seed, time, climate, over);
    Conditions {
        weather: blend.weather,
        clouds: clouds(blend.from).mix(clouds(blend.to), blend.w),
    }
}

/// The weather at one moment, and the sky on its way between two weathers: `w` per mille of the
/// way from `from` to `to` (the clouds, and the temperature, change over [`CHANGE`] centred on
/// the moment the weather changes; away from a change both are the weather of the moment).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blend {
    pub weather: Weather,
    pub from: Weather,
    pub to: Weather,
    pub w: u64,
}

impl Blend {
    /// `of(from)` and `of(to)` mixed `w` per mille of the way, rounded down.
    pub fn mix(&self, of: impl Fn(Weather) -> i64) -> i64 {
        let w = self.w.min(1000) as i64;
        (of(self.from) * (1000 - w) + of(self.to) * w).div_euclid(1000)
    }
}

/// The weather at `time` and how the sky is changing then; see [`Blend`]. A dev override sets
/// its weather at once, with nothing on its way, and so does a span of the climate's
/// (`[[weather_override]]`, [`Climate::sky_at`]).
pub fn blend(seed: u64, time: GameTime, climate: &Climate, over: Option<&Override>) -> Blend {
    let steady = |weather| Blend {
        weather,
        from: weather,
        to: weather,
        w: 0,
    };
    if let Some(weather) = Override::at(over, time).or_else(|| climate.sky_at(time)) {
        return steady(weather);
    }
    let t = time.seconds() as i64;
    let half = (CHANGE / 2) as i64;
    let block = Block::at(seed, time);
    let weather = block.weather(seed, climate);
    // Within half a change of either end, the sky is on its way from or to the neighbor's.
    if t < block.start + half {
        let before = Block::nth(seed, block.k - 1).weather(seed, climate);
        let w = (t - (block.start - half)) as u64 * 1000 / CHANGE;
        Blend {
            weather,
            from: before,
            to: weather,
            w,
        }
    } else if t >= block.end - half {
        let after = Block::nth(seed, block.k + 1).weather(seed, climate);
        let w = (t - (block.end - half)) as u64 * 1000 / CHANGE;
        Blend {
            weather,
            from: weather,
            to: after,
            w,
        }
    } else {
        steady(weather)
    }
}

/// The weather block `k`: from `start` (inclusive) to `end` (exclusive), in seconds since the
/// epoch (the block before the epoch's first starts before it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    k: i64,
    start: i64,
    end: i64,
}

impl Block {
    fn nth(seed: u64, k: i64) -> Self {
        Self {
            k,
            start: start(seed, k),
            end: start(seed, k + 1),
        }
    }

    /// The block `time` falls in.
    fn at(seed: u64, time: GameTime) -> Self {
        let t = time.seconds() as i64;
        let k = t.div_euclid(BLOCK as i64);
        // Block `k` starts within `SHIFT` after `k · BLOCK`; before that, it is still `k − 1`.
        let k = if t < start(seed, k) { k - 1 } else { k };
        Self::nth(seed, k)
    }

    /// The block's weather: its spread value against the chances of the month it starts in.
    fn weather(&self, seed: u64, climate: &Climate) -> Weather {
        let month = GameTime::from_seconds(self.start.max(0) as u64).month_index();
        let value = spread((0..WINDOW as i64).map(|i| draw(seed, b"weather", self.k - i) >> 48));
        pick(value, climate.chances(month))
    }
}

/// When block `k` starts, in seconds since the epoch.
fn start(seed: u64, k: i64) -> i64 {
    let shift = draw(seed, b"weather/start", k) % (SHIFT + 1);
    k * BLOCK as i64 + shift as i64
}

/// The weather a value (in 1/65 536, uniform) picks by `chances` (percent, in
/// [`Weather::ALL`] order): the lowest values the clearest.
fn pick(value: u32, chances: [u8; 4]) -> Weather {
    let mut below = 0u64;
    for (w, chance) in Weather::ALL.into_iter().zip(chances) {
        below += u64::from(chance);
        if u64::from(value) * 100 < below << 16 {
            return w;
        }
    }
    Weather::HeavyRain
}

/// One unit of a draw (16 bits).
const UNIT: i128 = 1 << 16;

/// The sum of [`WINDOW`] draws (each in 1/[`UNIT`], uniform) mapped through its own distribution
/// (the Irwin–Hall CDF, `Σ_j (−1)^j C(n, j) (x − j)^n / n!` for `x` in units), so the result is
/// uniform again, in 1/65 536.
fn spread(draws: impl Iterator<Item = u64>) -> u32 {
    let x: i128 = draws.map(i128::from).sum();
    let n = WINDOW as u32;
    let mut sum: i128 = 0;
    let mut choose: i128 = 1; // C(n, j)
    for j in 0..=WINDOW as i128 {
        let d = x - j * UNIT;
        if d <= 0 {
            break;
        }
        let term = choose * d.pow(n);
        sum += if j % 2 == 0 { term } else { -term };
        choose = choose * (WINDOW as i128 - j) / (j + 1);
    }
    let factorial: i128 = (1..=WINDOW as i128).product();
    // In 1/65 536: sum · 65 536 / (n! · UNIT^n).
    let value = sum / (factorial * UNIT.pow(n - 1));
    value.clamp(0, 65_535) as u32
}

/// A 64-bit hash of the seed, a label, and a block number: FNV-1a over the seed's little-endian
/// bytes, a `0xff` separator, the label, and `k`'s little-endian bytes, then SplitMix64's
/// finalizer so every bit depends on every input bit.
pub(crate) fn draw(seed: u64, label: &[u8], k: i64) -> u64 {
    // Plain loops: as one chained iterator the optimiser sometimes leaves the fold a call.
    let mut z = 0xcbf2_9ce4_8422_2325u64;
    for part in [&seed.to_le_bytes()[..], &[0xff], label, &k.to_le_bytes()] {
        for &b in part {
            z = (z ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;
    use crate::time::DAY;

    /// A climate whose every month is `mean` °C with no swing or chill, so the open air is
    /// exactly `mean`, with snow at or below 1 °C.
    fn steady(mean: i8) -> Climate {
        let month = format!(
            "[[month]]\ntemperature = {mean}\nclear = 25\novercast = 25\nrain = 25\nheavy_rain = 25\n"
        );
        let text = format!(
            "swing = 0\n{}[overcast]\ndirect = 50\nsky = 80\ndamp = -10\n\
             [rain]\ndirect = 30\nsky = 70\ndamp = 50\n\
             [heavy_rain]\ndirect = 20\nsky = 60\ndamp = 200\n\
             [snow]\nsnow_below = 1\nlight = 150\nheavy = 600\nfresh = 100\nsettled = 350\n\
             settle = 1\nmelt = 3000\nburies = 3\ncolor = \"#e8eef4\"\n\
             shade = \"#b4c4dc\"\n\
             [[snow.band]]\nid = \"dusting\"\nword = \"snow-dusted\"\nfrom = 1\nstep = 0\n",
            month.repeat(12)
        );
        let mut files = ContentFiles::builtin();
        files.insert("data/weather.toml", &text);
        crate::content::Content::load(&files)
            .expect("content")
            .climate()
            .clone()
    }

    /// Rain wets the ground as fast as its weather says, up to soaked, and dry weather dries it:
    /// what is `set` last counts where two overlap. Snow wets nothing.
    #[test]
    fn the_ground_is_damp_after_rain_until_it_dries() {
        let start = GameTime::from_seconds(40 * DAY);
        let hours = |h| start + Duration::hours(h);
        let set = |weather, from, to| Override {
            weather,
            since: hours(from),
            until: hours(to),
        };
        // Ten hours of heavy rain, soaked long since, then whatever is set over it.
        let rain = set(Weather::HeavyRain, 0, 40);
        let damp = |mean, weather, at| {
            let over = set(weather, 10, 40);
            damp(1, hours(at), &steady(mean), [Some(&over), Some(&rain)])
        };
        for (weather, at, want) in [
            (Weather::HeavyRain, 14, 255),
            (Weather::Clear, 10, 255),
            (Weather::Clear, 12, 127),
            (Weather::Clear, 15, 0),
            (Weather::Overcast, 15, 127),
        ] {
            let got = damp(10, weather, at);
            // Within what ten minutes, the longest step, dry under a clear sky.
            assert!(
                got.abs_diff(want) <= 11,
                "{weather} at {at}: {got}, not {want}"
            );
        }
        assert_eq!(damp(-10, Weather::HeavyRain, 14), 0, "it fell as snow");
    }

    #[test]
    fn rain_in_the_cold_is_snow() {
        let now = GameTime::from_seconds(40 * DAY);
        let over = |w| Override::new(w, now);
        let (at, above, cold) = (steady(1), steady(2), steady(-10));
        for (climate, rain, heavy) in [
            (&at, Some(Weather::Rain), Some(Weather::HeavyRain)),
            (&cold, Some(Weather::Rain), Some(Weather::HeavyRain)),
            (&above, None, None),
        ] {
            let falls = |w| snowfall(1, now, climate, Some(&over(w)));
            assert_eq!(
                (falls(Weather::Rain), falls(Weather::HeavyRain)),
                (rain, heavy)
            );
            assert_eq!(falls(Weather::Clear), None);
            assert_eq!(falls(Weather::Overcast), None);
            assert_eq!(
                snows(1, now, climate, Some(&over(Weather::Rain))),
                rain.is_some()
            );
        }
    }

    fn climate() -> Climate {
        crate::content::Content::load(&ContentFiles::builtin())
            .expect("content")
            .climate()
            .clone()
    }

    fn at(seconds: u64) -> GameTime {
        GameTime::from_seconds(seconds)
    }

    /// The spread's ends and middle, exactly.
    #[test]
    fn the_spread_maps_the_ends_and_the_middle_exactly() {
        assert_eq!(spread([0u64; WINDOW].into_iter()), 0);
        let half = UNIT as u64 / 2;
        assert_eq!(spread([half; WINDOW].into_iter()), 32_768);
        assert_eq!(spread([UNIT as u64 - 1; WINDOW].into_iter()), 65_535);
    }

    /// The spread rises with the sum of the draws (it is a distribution function), never
    /// falling. That it is uniform again over many blocks shows in the weather's shares, a
    /// balance probe (`cargo xtask balance --only weather`).
    #[test]
    fn the_spread_never_falls_as_the_sum_rises() {
        let mut last = 0;
        for x in (0..WINDOW as u64 * (UNIT as u64 - 1)).step_by(97) {
            let value = spread([x].into_iter());
            assert!(value >= last, "{x}: {value} after {last}");
            last = value;
        }
    }

    /// And it is symmetric: a sum as far below the middle as another is above it maps as far
    /// from the middle.
    #[test]
    fn the_spread_is_symmetric_about_the_middle() {
        let top = WINDOW as u64 * UNIT as u64;
        for x in (1..top / 2).step_by(997) {
            let (low, high) = (spread([x].into_iter()), spread([top - x].into_iter()));
            assert!(
                (i64::from(low) + i64::from(high) - 65_535).abs() <= 2,
                "{x}: {low} {high}"
            );
        }
    }

    /// Blocks tile time with no gaps, each starting at or after its third hour (an invariant
    /// over twenty days).
    #[test]
    fn blocks_tile_time_without_gaps() {
        let mut last: Option<Block> = None;
        for t in (0..20 * DAY).step_by(600) {
            let b = Block::at(5, at(t));
            assert!(b.start <= t as i64 && (t as i64) < b.end, "{t}: {b:?}");
            assert!(b.start >= b.k * BLOCK as i64);
            if let Some(prev) = last
                && prev != b
            {
                assert_eq!((prev.k + 1, prev.end), (b.k, b.start), "no gaps");
            }
            last = Some(b);
        }
    }

    /// A block lasts its three hours, give or take a shift.
    #[test]
    fn a_block_lasts_three_hours_give_or_take_a_shift() {
        for k in 0..200 {
            let b = Block::nth(5, k);
            let len = b.end - b.start;
            assert!(
                (BLOCK - SHIFT) as i64 <= len && len <= (BLOCK + SHIFT) as i64,
                "{b:?}"
            );
        }
    }

    /// A block starts at its third hour shifted by its own draw into the shift: not all on the
    /// hour, as the draws are.
    #[test]
    fn a_block_starts_its_own_draw_into_the_shift() {
        for k in 0..50 {
            let shift = draw(5, b"weather/start", k) % (SHIFT + 1);
            assert_eq!(start(5, k), k * BLOCK as i64 + shift as i64, "block {k}");
        }
    }

    /// The weather is a pure function of the seed and the time, and the conditions' weather is
    /// it.
    #[test]
    fn the_weather_is_a_pure_function_of_seed_and_time() {
        let climate = climate();
        for t in (0..60 * DAY).step_by(4_567) {
            let a = conditions(3, at(t), &climate, None);
            assert_eq!(a, conditions(3, at(t), &climate, None));
            assert_eq!(a.weather, weather_at(3, at(t), &climate, None));
        }
    }

    /// Each month's chances pick the weather of a value: each weather on the first and the last
    /// value of its band (the lowest values the clearest). How often each comes over a month's
    /// blocks is a balance probe (`cargo xtask balance --only weather`).
    #[test]
    fn each_month_picks_by_its_chances() {
        let climate = climate();
        for month in 0..12 {
            let chances = climate.chances(month);
            let mut below = 0u64;
            for (w, chance) in Weather::ALL.into_iter().zip(chances) {
                if chance == 0 {
                    continue;
                }
                let first = (below << 16).div_ceil(100);
                below += u64::from(chance);
                let last = ((below << 16).div_ceil(100) - 1).min(65_535);
                for value in [first, last] {
                    assert_eq!(
                        pick(value as u32, chances),
                        w,
                        "month {month}, value {value}"
                    );
                }
            }
        }
    }

    #[test]
    fn clouds_change_smoothly_around_a_change_of_weather() {
        let climate = climate();
        let seed = 11;
        // The first change of weather after a few days.
        let block = (20..)
            .map(|k| Block::nth(seed, k))
            .find(|b| {
                let before = Block::nth(seed, b.k - 1).weather(seed, &climate);
                before != b.weather(seed, &climate)
            })
            .expect("the weather changes");
        let now = |t: i64| conditions(seed, at(t as u64), &climate, None);
        let half = (CHANGE / 2) as i64;
        let (from, to) = (now(block.start - 1), now(block.start));
        assert_ne!(from.weather, to.weather, "the weather changes at the start");
        let full = |t: i64| Clouds::of(climate.def(now(t).weather));
        assert_eq!(
            now(block.start - half - 1).clouds,
            full(block.start - half - 1)
        );
        assert_eq!(now(block.start + half).clouds, full(block.start + half));
        // In between, minute by minute, the clouds move a little at a time.
        let mut prev = now(block.start - half).clouds;
        for t in (block.start - half..block.start + half).step_by(60) {
            let c = now(t).clouds;
            assert!(
                c.direct.abs_diff(prev.direct) <= 20,
                "{t}: {prev:?} -> {c:?}"
            );
            prev = c;
        }
    }

    #[test]
    fn a_lasting_override_holds_from_when_it_was_given_to_its_end_only() {
        let now = GameTime::from_seconds(10 * HOUR);
        let over = Override::lasting(Weather::Rain, now, Duration::hours(1));
        let at = |s: u64| Override::at(Some(&over), GameTime::from_seconds(s));
        assert_eq!(at(10 * HOUR - 1), None, "not before it was given");
        assert_eq!(at(10 * HOUR), Some(Weather::Rain));
        assert_eq!(at(11 * HOUR - 1), Some(Weather::Rain));
        assert_eq!(at(11 * HOUR), None);
    }

    #[test]
    fn an_override_sets_the_weather_for_three_hours() {
        let climate = climate();
        let now = at(10 * DAY + 5 * HOUR);
        let over = Override::new(Weather::HeavyRain, now);
        let heavy = conditions(1, now, &climate, Some(&over));
        assert_eq!(heavy.weather, Weather::HeavyRain);
        assert_eq!(heavy.clouds, Clouds::of(climate.def(Weather::HeavyRain)));
        let later = now + Duration::hours(3);
        assert_eq!(
            conditions(1, later, &climate, Some(&over)),
            conditions(1, later, &climate, None),
            "then the weather of the day returns"
        );
    }

    #[test]
    fn clouds_dim_without_putting_out() {
        let sun = Light::new(325, 312, 280, 0);
        let sky = Light::new(58, 72, 110, 0);
        assert_eq!(Clouds::CLEAR.direct(sun), sun);
        assert_eq!(Clouds::CLEAR.sky(sky, sun), sky);
        let heavy = Clouds {
            direct: 100,
            sky: 500,
            scatter: 150,
        };
        assert_eq!(heavy.direct(sun), Light::new(33, 32, 28, 0));
        assert_eq!(
            heavy.sky(sky, sun),
            Light::new(29 + 49, 36 + 47, 55 + 42, 0)
        );
        // A glimmer stays a glimmer.
        let faint = Light::new(1, 0, 2, 0);
        assert_eq!(heavy.direct(faint), Light::new(1, 0, 1, 0));
        assert!(heavy.direct(Light::DARK).is_dark());
    }

    /// Dev: prints the weather hour by hour, a line per day (`.` clear, `o` overcast, `r` rain,
    /// `R` heavy rain), for `ASCMEARC_SEED` (default 1) from day `ASCMEARC_FROM` (`month,day`,
    /// default `1,1`) for `ASCMEARC_DAYS` days (default 30):
    /// `cargo test -p ascmearc-simulation --lib print_weather -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints the weather for tuning by eye"]
    fn print_weather() {
        let content = crate::test_support::builtin();
        let var = |name: &str| std::env::var(name).ok();
        let seed = var("ASCMEARC_SEED")
            .and_then(|s| crate::rng::parse_seed(&s).ok())
            .unwrap_or(1);
        let (month, day) = var("ASCMEARC_FROM")
            .and_then(|s| {
                let (m, d) = s.split_once(',')?;
                Some((m.parse().ok()?, d.parse().ok()?))
            })
            .unwrap_or((1, 1));
        let days: u64 = var("ASCMEARC_DAYS")
            .and_then(|s| s.parse().ok())
            .unwrap_or(30);
        let from = GameTime::from_calendar(1, month, day, 0, 0).expect("a valid date");
        println!("seed {seed}; hours 0 to 23");
        for d in 0..days {
            let day = from + Duration::seconds(d * DAY);
            let line: String = (0..24)
                .map(|h| {
                    let t = day + Duration::hours(h);
                    match weather_at(seed, t, content.climate(), None) {
                        Weather::Clear => '.',
                        Weather::Overcast => 'o',
                        Weather::Rain => 'r',
                        Weather::HeavyRain => 'R',
                    }
                })
                .collect();
            println!("{:>16}  {line}", content.calendar().date(day));
        }
    }

    /// The content with the Ascmearc's spans `spans` (`test_support::weather_overrides`).
    fn spanned(spans: &str) -> std::sync::Arc<crate::content::Content> {
        let mut files = ContentFiles::builtin();
        crate::test_support::weather_overrides(&mut files, spans);
        std::sync::Arc::new(crate::content::Content::load(&files).expect("content"))
    }

    fn darkening(year: u64, day: u32, hour: u32) -> GameTime {
        GameTime::from_calendar(year, 11, day, hour, 0).expect("a date")
    }

    /// A span sets the sky from its first moment to just before its end, steady, and outside it
    /// the climate's own draw holds.
    #[test]
    fn a_span_sets_the_sky_from_its_start_until_its_end() {
        let content = spanned(
            "[[weather_override]]\nfrom = \"Darkening 9 06:00\"\nuntil = \"Darkening 11\"\n\
             sky = \"heavy_rain\"\n",
        );
        let (climate, shared) = (content.climate_for("ascmearc"), content.climate());
        let first = darkening(1444, 9, 6);
        let last = GameTime::from_seconds(darkening(1444, 11, 0).seconds() - 1);
        for t in [first, last] {
            assert_eq!(weather_at(7, t, climate, None), Weather::HeavyRain);
            let b = blend(7, t, climate, None);
            assert_eq!((b.from, b.to), (Weather::HeavyRain, Weather::HeavyRain));
        }
        let before = GameTime::from_seconds(first.seconds() - 1);
        for t in [before, darkening(1444, 11, 0)] {
            assert_eq!(
                weather_at(7, t, climate, None),
                weather_at(7, t, shared, None)
            );
            assert_eq!(blend(7, t, climate, None), blend(7, t, shared, None));
        }
        // The dev override still sets the weather over it.
        let over = Override::new(Weather::Clear, first);
        assert_eq!(weather_at(7, first, climate, Some(&over)), Weather::Clear);
    }

    /// A span's `air` caps and floors the open air inside it only.
    #[test]
    fn a_span_holds_the_open_air_within_its_cap_and_floor() {
        let content = spanned(
            "[[weather_override]]\nfrom = \"Darkening 9\"\nuntil = \"Darkening 10\"\n\
             air = { max = -30 }\n\
             [[weather_override]]\nfrom = \"Darkening 10\"\nuntil = \"Darkening 11\"\n\
             air = { min = 30 }\n",
        );
        let (climate, shared) = (content.climate_for("ascmearc"), content.climate());
        let air = |c, t| crate::temperature::outdoors(3, t, c, None);
        let (cold, warm) = (darkening(1444, 9, 12), darkening(1444, 10, 12));
        assert_eq!(
            air(climate, cold),
            crate::temperature::Temperature::degrees(-30)
        );
        assert_eq!(
            air(climate, warm),
            crate::temperature::Temperature::degrees(30)
        );
        let after = darkening(1444, 11, 12);
        assert_eq!(air(climate, after), air(shared, after));
    }

    /// `year = "start"` holds in the year the run starts (its scenario's), a number in that
    /// year, and no year in every one.
    #[test]
    fn a_spans_year_is_the_runs_first_a_given_one_or_every_one() {
        let content = spanned(
            "[[weather_override]]\nfrom = \"Darkening 1\"\nuntil = \"Darkening 2\"\n\
             year = \"start\"\nsky = \"clear\"\n\
             [[weather_override]]\nfrom = \"Darkening 2\"\nuntil = \"Darkening 3\"\n\
             year = 1446\nsky = \"overcast\"\n\
             [[weather_override]]\nfrom = \"Darkening 3\"\nuntil = \"Darkening 4\"\n\
             sky = \"rain\"\n",
        );
        let (run, later) = (
            content.climate_for("ascmearc"),
            content.climate_for("later"),
        );
        let set = |c: &Climate, y, d| c.sky_at(darkening(y, d, 12));
        assert_eq!(set(run, 1444, 1), Some(Weather::Clear));
        assert_eq!(set(run, 1445, 1), None);
        assert_eq!(set(later, 1444, 1), None);
        assert_eq!(set(later, 1450, 1), Some(Weather::Clear));
        assert_eq!(set(run, 1446, 2), Some(Weather::Overcast));
        assert_eq!(set(run, 1444, 2), None);
        assert_eq!(set(run, 1444, 3), Some(Weather::Rain));
        assert_eq!(set(run, 1500, 3), Some(Weather::Rain));
        // A run of another campaign has none of them.
        assert_eq!(set(content.climate_for("showcase"), 1444, 3), None);
    }

    /// A run reads its campaign's spans: the air the player stands in is the span's.
    #[test]
    fn a_run_has_its_campaigns_spans() {
        let content = spanned(
            "[[weather_override]]\nfrom = \"Frostmere 1\"\nuntil = \"Frostmere 2\"\n\
             year = \"start\"\nair = { max = -30 }\n",
        );
        let w = crate::world::World::new(content, "later", Some(1)).expect("world");
        assert_eq!(
            w.temperature(),
            crate::temperature::Temperature::degrees(-30)
        );
    }

    #[test]
    fn weather_text_round_trips() {
        for w in Weather::ALL {
            assert_eq!(Weather::from_id(w.id()), Some(w));
        }
        assert_eq!(Weather::from_id("hail"), None);
        assert!(Weather::Rain.is_rain() && !Weather::Overcast.is_rain());
        assert!(Weather::Clear < Weather::HeavyRain);
    }
}
