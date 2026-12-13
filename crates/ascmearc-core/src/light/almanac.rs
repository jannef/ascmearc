//! The sky as the almanac tells it (#3381): each moon's phase and whether it is up, and the sky's
//! events ([`super::events`]), now (the pause menu) and on the day a character was born (Born
//! under the stars, and the story's birth paragraph). What an almanac knows: the content's sky
//! and the time, nothing of the world's state, so it tells the same under the sky and under the
//! ground. The words are `assets/lang/en/messages/sky.toml`'s.

use super::events::{self, Eclipse, SkyEvent};
use super::{Moon, MoonPhase, Sun};
use crate::character::BirthDate;
use crate::content::Content;
use crate::lang::{Arg, MessageId, Msg};
use crate::msg;
use crate::time::GameTime;

/// The sky at `time`: a line per moon (its phase, up or below the horizon), then a line per event
/// under way. Empty without moons.
pub fn now(content: &Content, time: GameTime) -> Vec<Msg> {
    let sky = content.sky();
    let sun = Sun::at(time, sky);
    let moons = (sky.moons.iter().enumerate()).map(|(i, def)| {
        let moon = Moon::at(time, &sun, sky, def, i as u8);
        let id = if moon.is_up() {
            msg::sky::MOON_UP
        } else {
            msg::sky::MOON_DOWN
        };
        Msg::new(id)
            .role("moon", content.moon_phrase(i))
            .role("phase", phase(moon.phase_name()))
    });
    let happening = (events::at(time, content.sky()).into_iter()).map(|e| told(content, e));
    moons.chain(happening).collect()
}

/// The sky on the day of `born`: every moon's phase at its noon, and every event of the day
/// ([`events::on_day`]), said as one paragraph; `None` without moons.
pub fn at_birth(content: &Content, born: &BirthDate) -> Option<Msg> {
    let sky = content.sky();
    if sky.moons.is_empty() {
        return None;
    }
    let noon =
        GameTime::from_calendar(u64::try_from(born.year).ok()?, born.month, born.day, 12, 0)?;
    let moons = (sky.moons.iter().enumerate())
        .map(|(i, def)| {
            Msg::new(msg::sky::BORN_MOON)
                .role("moon", content.moon_phrase(i))
                .role("phase", phase(MoonPhase::of(def.phase_at(noon))))
                .into()
        })
        .collect();
    let mut lines: Vec<Arg> = vec![
        Msg::new(msg::sky::BORN_MOONS)
            .role("moons", Arg::List(moons))
            .into(),
    ];
    lines.extend(
        (events::on_day(noon, sky).into_iter()).map(|e| event(content, e, Tense::Then).into()),
    );
    Some(Msg::new(msg::world::LINES).role("lines", Arg::List(lines)))
}

/// `event` as it happens, in words ("The Moon hides the sun.").
pub fn told(content: &Content, event: SkyEvent) -> Msg {
    self::event(content, event, Tense::Now)
}

/// Whether the sky is told as it is or as it was on a birth day.
#[derive(Clone, Copy)]
enum Tense {
    Now,
    Then,
}

/// An event in words.
fn event(content: &Content, event: SkyEvent, tense: Tense) -> Msg {
    let pick = |now: MessageId, then: MessageId| match tense {
        Tense::Now => now,
        Tense::Then => then,
    };
    let moon = |i: u8| Arg::from(content.moon_phrase(usize::from(i)));
    match event {
        SkyEvent::SolarEclipse { moon: i, kind } => {
            let id = match kind {
                Eclipse::Partial => pick(msg::sky::SOLAR_PARTIAL, msg::sky::BORN_SOLAR_PARTIAL),
                Eclipse::Annular => pick(msg::sky::SOLAR_ANNULAR, msg::sky::BORN_SOLAR_ANNULAR),
                Eclipse::Total => pick(msg::sky::SOLAR_TOTAL, msg::sky::BORN_SOLAR_TOTAL),
            };
            Msg::new(id).role("moon", moon(i))
        }
        SkyEvent::LunarEclipse { moon: i, kind } => {
            let id = match kind {
                Eclipse::Total => pick(msg::sky::LUNAR_TOTAL, msg::sky::BORN_LUNAR_TOTAL),
                Eclipse::Partial | Eclipse::Annular => {
                    pick(msg::sky::LUNAR_PARTIAL, msg::sky::BORN_LUNAR_PARTIAL)
                }
            };
            Msg::new(id).role("moon", moon(i))
        }
        SkyEvent::Conjunction { near, far, occults } => {
            let id = match occults {
                true => pick(msg::sky::OCCULTATION, msg::sky::BORN_OCCULTATION),
                false => pick(msg::sky::CONJUNCTION, msg::sky::BORN_CONJUNCTION),
            };
            Msg::new(id).role("near", moon(near)).role("far", moon(far))
        }
        SkyEvent::Alignment => Msg::new(pick(msg::sky::ALIGNMENT, msg::sky::BORN_ALIGNMENT)),
    }
}

/// A phase in words, as it stands after "is" or "was".
fn phase(phase: MoonPhase) -> Msg {
    Msg::new(match phase {
        MoonPhase::New => msg::sky::PHASE_NEW,
        MoonPhase::WaxingCrescent => msg::sky::PHASE_WAXING_CRESCENT,
        MoonPhase::FirstQuarter => msg::sky::PHASE_FIRST_QUARTER,
        MoonPhase::WaxingGibbous => msg::sky::PHASE_WAXING_GIBBOUS,
        MoonPhase::Full => msg::sky::PHASE_FULL,
        MoonPhase::WaningGibbous => msg::sky::PHASE_WANING_GIBBOUS,
        MoonPhase::LastQuarter => msg::sky::PHASE_LAST_QUARTER,
        MoonPhase::WaningCrescent => msg::sky::PHASE_WANING_CRESCENT,
    })
}
