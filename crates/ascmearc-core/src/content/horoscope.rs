//! The horoscope (`assets/data/horoscope.toml`): the sign a
//! character is born under, from their birth year.
//!
//! Every year has an **animal** and an **element**. Both advance one step a year, in file order,
//! on the 1st of the first month (Frostmere), so with 12 animals and 5 elements every pair comes
//! exactly once in a **great cycle** of 60 years. The file's `anchor_year` starts a great cycle:
//! it is the year of the first animal and the first element. A sign adjusts the starting scores
//! (the animal's and the element's adjustments both apply), and it is a flag later rules may ask
//! about ([`Sign::is_element`], [`Sign::is_animal`]).
//!
//! A sign **gives**: an animal and an element each name talents of the
//! `stars` tree in `grants` (an animal's flaw among them), given at birth and never picked
//! ([`Horoscope::grants`]). A **lucky day** (`[[lucky]]`, [`Lucky`]) is an animal–element pair
//! and a day of the month: born in that year and on that day, a character has a title and one
//! gift more.

use super::talent::TalentBook;

use super::ContentError;
use super::kit::{Kit, KitLineSpec};
use crate::dice::Dice;
use crate::stats::{PerStat, Stat, adjustments};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoroscopeFile {
    anchor_year: i64,
    #[serde(default)]
    animal: Vec<SignSpec>,
    #[serde(default)]
    element: Vec<SignSpec>,
    #[serde(default)]
    lucky: Vec<LuckySpec>,
    flavour: Option<FlavourSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlavourSpec {
    #[serde(default = "hundred")]
    birthday_healing: u32,
    #[serde(default = "hundred")]
    birth_month_cooldown: u32,
    #[serde(default)]
    full_moon_reach: i32,
    full_moon_light: Option<String>,
    #[serde(default)]
    seasons: BTreeMap<String, SeasonSpec>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct SeasonSpec {
    from: String,
    to: String,
    more: i32,
}

fn hundred() -> u32 {
    100
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignSpec {
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    stats: BTreeMap<Stat, Dice>,
    #[serde(default)]
    grants: Vec<String>,
    #[serde(default)]
    alignment: i32,
    #[serde(default)]
    kit: Vec<KitLineSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LuckySpec {
    animal: String,
    element: String,
    day: u32,
    title: String,
    description: String,
    #[serde(default)]
    grants: Vec<String>,
}

/// An animal or an element of the horoscope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignPart {
    pub id: String,
    pub name: String,
    /// One line for the wiki: what those born under it are like.
    pub description: String,
    /// Adjustments to the starting scores of those born under it.
    pub stats: PerStat<Dice>,
    /// The talents those born under it are given (gifts, and an animal's flaw), by id, in
    /// order.
    pub grants: Vec<String>,
    /// An animal's part of a new character's hidden alignment score,
    /// added to the race's and the class's; 0 for an element (elements have none).
    pub alignment: i32,
    /// The starting kit as written; resolved by the loader into `kit`.
    pub(super) kit_spec: Vec<KitLineSpec>,
    /// What those born under it add to their starting kit, after the class's and the race's
    /// ([`super::kit`]); filled in by the loader.
    pub kit: Kit,
}

/// A lucky day (`[[lucky]]`): those born in the year of `animal` and `element` on day `day` of
/// any month have a title and the gifts of `grants` besides their sign's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lucky {
    pub animal: String,
    pub element: String,
    /// The day of the month, 1 to 30.
    pub day: u32,
    /// What follows the name: "the Iron Scourge".
    pub title: String,
    /// The reveal's line of legend.
    pub description: String,
    pub grants: Vec<String>,
}

/// The animals and elements, in the order the years go through them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Horoscope {
    /// A year that starts a great cycle: the first animal's and the first element's.
    pub anchor_year: i64,
    pub animals: Vec<SignPart>,
    pub elements: Vec<SignPart>,
    /// The lucky days, in file order.
    pub lucky: Vec<Lucky>,
    /// The calendar and the moons' small touches on the gifts (`[flavour]`); none without the
    /// table.
    pub flavour: Option<Flavour>,
}

/// The calendar and moon flavour of the gifts (`[flavour]`): pure
/// functions of the time and the birth date, read at one hook each (`world/character/flavour.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flavour {
    /// Percent of the healing pace on the character's birthday (125: a quarter faster).
    pub birthday_healing: u32,
    /// Percent of a sign active's cooldown when it is used in the birth month (50: half).
    pub birth_month_cooldown: u32,
    /// Cells added to the gifts with a reach while a full moon is up (Hound's nose, the
    /// Transfixing stare, Eyes of the heights at night).
    pub full_moon_reach: i32,
    /// The light preset Inner light burns as while a full moon is up, as written; resolved by
    /// the loader into `full_moon_light`.
    pub(super) full_moon_light_spec: Option<String>,
    /// The light preset Inner light burns as while a full moon is up.
    pub full_moon_light: Option<crate::content::LightId>,
    /// The elements' seasons, as written; resolved by the loader into `seasons`.
    pub(super) season_specs: BTreeMap<String, SeasonSpec>,
    /// The elements' seasons, by element id: while the calendar is in one, the element's first
    /// gift is a little stronger.
    pub seasons: BTreeMap<String, Season>,
}

/// An element's season (`[flavour.seasons]`): the months `from` to `to`, both in, counted on
/// past the year's end when `to` comes before `from` (Water's, Darkening to Thawmonth); in it,
/// the element's first gift is `more` stronger (in its own unit: Dodge, a die of Blaze,
/// Protection, threat, a search's ease).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Season {
    /// The first month, 1 to 12.
    pub from: u32,
    /// The last month, 1 to 12.
    pub to: u32,
    /// How much stronger the element's first gift is in it.
    pub more: i32,
}

impl Season {
    /// Whether month `month` (1 to 12) is in the season.
    pub fn holds(&self, month: u32) -> bool {
        if self.from <= self.to {
            (self.from..=self.to).contains(&month)
        } else {
            month >= self.from || month <= self.to
        }
    }
}

/// [`crate::content::MoonDef::phase_at`]'s distance from full within which a moon counts as
/// full: a sixtieth of its cycle either way (a thirtieth of the cycle in all, half a day each
/// side of the moment for the built-in 30-day moon).
pub const FULL_MOON_WITHIN: u32 = super::sky::PHASE_ONE / 60;

/// Whether a full moon is up at `time` (the flavour): some moon of
/// `sky` that gives light at all (a dark moon pulls nothing, #3381) within [`FULL_MOON_WITHIN`]
/// of full, above the horizon, and the sun down. Wherever
/// the player is, under the sky, under clouds, or underground: the moon pulls all the same.
pub fn full_moon_up(time: crate::time::GameTime, sky: &super::SkyDef) -> bool {
    use crate::light::{Moon, Sun};
    let sun = Sun::at(time, sky);
    if sun.is_up() {
        return false;
    }
    (sky.moons.iter().enumerate()).any(|(i, def)| {
        if Moon::brightest(def).is_dark() {
            return false;
        }
        let phase = def.phase_at(time);
        phase.abs_diff(super::sky::PHASE_ONE / 2) <= FULL_MOON_WITHIN
            && Moon::at(time, &sun, sky, def, i as u8).is_up()
    })
}

impl Flavour {
    /// What a full moon adds to a gift's reach at `time` (0 without one up).
    pub fn reach_at(&self, time: crate::time::GameTime, sky: &super::SkyDef) -> i32 {
        if self.full_moon_reach == 0 || !full_moon_up(time, sky) {
            return 0;
        }
        self.full_moon_reach
    }

    /// What element `element`'s season adds to its first gift at `time`: its `more` in the
    /// season, else 0 (and 0 for an element without one). The one read.
    pub fn season_more(&self, element: &str, time: crate::time::GameTime) -> i32 {
        (self.seasons.get(element))
            .filter(|s| s.holds(time.month()))
            .map_or(0, |s| s.more)
    }

    /// The light preset Inner light burns as at `time`, if a full moon changes it.
    pub fn inner_light_at(
        &self,
        time: crate::time::GameTime,
        sky: &super::SkyDef,
    ) -> Option<crate::content::LightId> {
        self.full_moon_light.filter(|_| full_moon_up(time, sky))
    }

    fn parse(spec: FlavourSpec) -> Self {
        Self {
            birthday_healing: spec.birthday_healing,
            birth_month_cooldown: spec.birth_month_cooldown,
            full_moon_reach: spec.full_moon_reach,
            full_moon_light_spec: spec.full_moon_light,
            full_moon_light: None,
            season_specs: spec.seasons,
            seasons: BTreeMap::new(),
        }
    }
}

/// A birth sign: the animal and the element of a year, by id. A flag for the rules: "is this
/// character Fire-born?" is `sign.is_element("fire")`, "born in the year of the Manticore?"
/// `sign.is_animal("manticore")`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sign {
    pub animal: String,
    pub element: String,
}

impl Sign {
    /// Whether this sign's element is `element` (an id: `fire`).
    pub fn is_element(&self, element: &str) -> bool {
        self.element == element
    }

    /// Whether this sign's animal is `animal` (an id: `manticore`).
    pub fn is_animal(&self, animal: &str) -> bool {
        self.animal == animal
    }
}

impl Horoscope {
    /// Parses `data/horoscope.toml`.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: HoroscopeFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        // A year's sign indexes both lists.
        let parts = |kind: &str, specs: Vec<SignSpec>| -> Result<Vec<SignPart>, ContentError> {
            if specs.is_empty() {
                return Err(err(format!("at least one {kind} is required")));
            }
            let mut list: Vec<SignPart> = Vec::new();
            for spec in specs {
                let id = &spec.id;
                if list.iter().any(|p| &p.id == id) {
                    return Err(err(format!("duplicate {kind} id `{id}`")));
                }
                // `Horoscope::alignment` reads only the animal's: an element's would be lost.
                if kind == "element" && spec.alignment != 0 {
                    return Err(err(format!(
                        "element `{id}`: only an animal nudges the alignment"
                    )));
                }
                list.push(SignPart {
                    id: spec.id,
                    name: spec.name,
                    description: spec.description,
                    stats: adjustments(&spec.stats),
                    grants: spec.grants,
                    alignment: spec.alignment,
                    kit_spec: spec.kit,
                    kit: Kit::default(),
                });
            }
            Ok(list)
        };
        let animals = parts("animal", parsed.animal)?;
        let elements = parts("element", parsed.element)?;
        let mut lucky: Vec<Lucky> = Vec::new();
        for spec in parsed.lucky {
            let pair = format!("{} {}", spec.element, spec.animal);
            if !animals.iter().any(|a| a.id == spec.animal)
                || !elements.iter().any(|e| e.id == spec.element)
            {
                return Err(err(format!(
                    "lucky day `{pair}`: no such animal or element"
                )));
            }
            if lucky
                .iter()
                .any(|l| l.animal == spec.animal && l.element == spec.element)
            {
                return Err(err(format!("lucky day `{pair}` twice")));
            }
            lucky.push(Lucky {
                animal: spec.animal,
                element: spec.element,
                day: spec.day,
                title: spec.title,
                description: spec.description,
                grants: spec.grants,
            });
        }
        let flavour = parsed.flavour.map(Flavour::parse);
        Ok(Self {
            anchor_year: parsed.anchor_year,
            animals,
            elements,
            lucky,
            flavour,
        })
    }

    /// The lucky day of `sign` if one falls on day `day` of the month.
    pub fn lucky(&self, sign: &Sign, day: u32) -> Option<&Lucky> {
        (self.lucky.iter())
            .find(|l| l.animal == sign.animal && l.element == sign.element && l.day == day)
    }

    /// The talents born under `sign` on day `day` of the month gives, by id, in order: the
    /// animal's, the element's, then a lucky day's.
    pub fn grants(&self, sign: &Sign, day: u32) -> Vec<&str> {
        let Some((animal, element)) = self.parts(sign) else {
            return Vec::new();
        };
        let lucky = self.lucky(sign, day).map(|l| l.grants.as_slice());
        (animal.grants.iter())
            .chain(&element.grants)
            .chain(lucky.into_iter().flatten())
            .map(String::as_str)
            .collect()
    }

    /// The length of a great cycle in years: every animal–element pair once (60 for 12 animals
    /// and 5 elements).
    pub fn great_cycle(&self) -> usize {
        self.animals.len() * self.elements.len()
    }

    /// The animal and the element of `year` (any year, also before the calendar's first).
    pub fn parts_of_year(&self, year: i64) -> (&SignPart, &SignPart) {
        let since = year - self.anchor_year;
        let at = |n: usize| since.rem_euclid(n as i64) as usize;
        (
            &self.animals[at(self.animals.len())],
            &self.elements[at(self.elements.len())],
        )
    }

    /// The sign of `year`: of those born in it.
    pub fn sign_of_year(&self, year: i64) -> Sign {
        let (animal, element) = self.parts_of_year(year);
        Sign {
            animal: animal.id.clone(),
            element: element.id.clone(),
        }
    }

    /// What `sign` adds to a new character's alignment score: its
    /// animal's nudge (elements have none); 0 if this horoscope lacks the animal.
    pub fn alignment(&self, sign: &Sign) -> i32 {
        (self.animals.iter().find(|a| a.id == sign.animal)).map_or(0, |a| a.alignment)
    }

    /// The animal and the element of `sign`; `None` if this horoscope lacks either.
    pub fn parts(&self, sign: &Sign) -> Option<(&SignPart, &SignPart)> {
        let animal = self.animals.iter().find(|a| a.id == sign.animal)?;
        let element = self.elements.iter().find(|e| e.id == sign.element)?;
        Some((animal, element))
    }

    /// The sign as players say it: element, then animal (`Fire Manticore`).
    pub fn name(&self, sign: &Sign) -> String {
        match self.parts(sign) {
            Some((animal, element)) => format!("{} {}", element.name, animal.name),
            None => format!("{} {}", sign.element, sign.animal),
        }
    }
}

/// Resolves the `[flavour]` table's light preset against the loaded lights: an unknown one is
/// an error.
pub(super) fn resolve_flavour(
    horoscope: &mut Horoscope,
    light_id: impl Fn(&str) -> Option<crate::content::LightId>,
) -> Result<(), ContentError> {
    let Some(flavour) = horoscope.flavour.as_mut() else {
        return Ok(());
    };
    if let Some(name) = &flavour.full_moon_light_spec {
        let id = light_id(name).ok_or_else(|| {
            ContentError::new(
                "data/horoscope.toml",
                format!("flavour: `full_moon_light` names an unknown light `{name}`"),
            )
        })?;
        flavour.full_moon_light = Some(id);
    }
    Ok(())
}

/// Resolves the `[flavour]` table's seasons: each names an element of the horoscope and two
/// months of the calendar by name, and is `more` 0 to 10 stronger; anything else is an error.
pub(super) fn resolve_seasons(
    horoscope: &mut Horoscope,
    calendar: &super::Calendar,
) -> Result<(), ContentError> {
    let err = |m: String| ContentError::new("data/horoscope.toml", m);
    let elements: Vec<String> = horoscope.elements.iter().map(|e| e.id.clone()).collect();
    let Some(flavour) = horoscope.flavour.as_mut() else {
        return Ok(());
    };
    for (element, spec) in &flavour.season_specs {
        if !elements.contains(element) {
            return Err(err(format!(
                "flavour: a season for an unknown element `{element}`"
            )));
        }
        let month = |name: &str| {
            calendar.month_number(name).ok_or_else(|| {
                err(format!(
                    "flavour: `{element}`'s season names an unknown month `{name}`"
                ))
            })
        };
        if !(0..=10).contains(&spec.more) {
            return Err(err(format!(
                "flavour: `{element}`'s season: `more` must be 0 to 10"
            )));
        }
        let season = Season {
            from: month(&spec.from)?,
            to: month(&spec.to)?,
            more: spec.more,
        };
        flavour.seasons.insert(element.clone(), season);
    }
    Ok(())
}

/// Resolves the horoscope and the talents against each other: every
/// talent a sign or a lucky day grants exists, and every sign a talent asks for (`animal`,
/// `element`) is in the horoscope. Without a horoscope a talent that asks for a sign is never
/// taken; without talents, nothing is granted.
pub(super) fn check_talents(
    horoscope: Option<&Horoscope>,
    talents: &TalentBook,
) -> Result<(), ContentError> {
    let file = "data/horoscope.toml";
    let err = |m: String| ContentError::new(file, m);
    let Some(h) = horoscope else {
        return Ok(());
    };
    // Content without the `stars` tree (a fixture's talents) grants nothing.
    if talents.tree_id("stars").is_none() {
        return Ok(());
    }
    let granted = |what: &str, ids: &[String]| -> Result<(), ContentError> {
        match ids.iter().find(|id| talents.id(id).is_none()) {
            Some(id) => Err(err(format!("{what} grants an unknown talent `{id}`"))),
            None => Ok(()),
        }
    };
    for a in &h.animals {
        granted(&format!("animal `{}`", a.id), &a.grants)?;
    }
    for e in &h.elements {
        granted(&format!("element `{}`", e.id), &e.grants)?;
    }
    for l in &h.lucky {
        granted(
            &format!("lucky day `{} {}`", l.element, l.animal),
            &l.grants,
        )?;
    }
    for (_, def) in talents.iter() {
        if let Some(animal) = &def.needs.animal
            && !h.animals.iter().any(|a| &a.id == animal)
        {
            return Err(err(format!(
                "talent `{}` needs an unknown animal `{animal}`",
                def.id
            )));
        }
        if let Some(element) = &def.needs.element
            && !h.elements.iter().any(|e| &e.id == element)
        {
            return Err(err(format!(
                "talent `{}` needs an unknown element `{element}`",
                def.id
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_dark_moon_full_overhead_is_no_full_moon() {
        // On the equator, at midnight, a 30-day moon full at the epoch stands overhead.
        let lit = crate::content::MoonDef {
            id: "lit".into(),
            name: "Lit".into(),
            color: crate::light::Light::new(48, 28, 66, 0),
            sky: crate::light::Light::DARK,
            size: 100,
            period_days: 30,
            period_hours: 0,
            phase_offset_days: 15,
            inclination: 0.0,
            node_longitude: 0.0,
            node_period_days: 0,
            distance: 60.0,
        };
        let dark = crate::content::MoonDef {
            color: crate::light::Light::DARK,
            ..lit.clone()
        };
        let sky = |moon| super::super::SkyDef {
            moons: vec![moon],
            ..Default::default()
        };
        let midnight = crate::time::GameTime::EPOCH;
        assert!(
            full_moon_up(midnight, &sky(lit)),
            "the premise: full and up"
        );
        assert!(!full_moon_up(midnight, &sky(dark)));
    }

    fn part(kind: &str, id: &str) -> String {
        format!("[[{kind}]]\nid = \"{id}\"\nname = \"{id}\"\ndescription = \"\"\n")
    }

    /// A horoscope with `animals` animals `a0`… and `elements` elements `e0`….
    fn text(anchor: i64, animals: usize, elements: usize) -> String {
        let mut text = format!("anchor_year = {anchor}\n");
        for i in 0..animals {
            text += &part("animal", &format!("a{i}"));
        }
        for i in 0..elements {
            text += &part("element", &format!("e{i}"));
        }
        text
    }

    fn parse(text: &str) -> Result<Horoscope, ContentError> {
        Horoscope::parse("horoscope.toml", text)
    }

    #[test]
    fn every_pair_comes_once_a_great_cycle_from_the_anchor() {
        let h = parse(&text(1441, 12, 5)).expect("valid");
        assert_eq!(h.great_cycle(), 60);
        // The anchor year has the first animal and the first element; each advances a year.
        assert_eq!(
            h.sign_of_year(1441),
            Sign {
                animal: "a0".into(),
                element: "e0".into()
            }
        );
        assert_eq!(
            h.sign_of_year(1442),
            Sign {
                animal: "a1".into(),
                element: "e1".into()
            }
        );
        assert_eq!(
            h.sign_of_year(1446),
            Sign {
                animal: "a5".into(),
                element: "e0".into()
            }
        );
        assert_eq!(
            h.sign_of_year(1453),
            Sign {
                animal: "a0".into(),
                element: "e2".into()
            }
        );
        // Sixty years later (or earlier) it all repeats, also before year 1.
        for year in [-200, -1, 0, 1, 2, 1381, 1440, 1441, 1444, 1500, 1501, 9999] {
            assert_eq!(h.sign_of_year(year), h.sign_of_year(year + 60), "{year}");
            assert_eq!(h.sign_of_year(year), h.sign_of_year(year - 60), "{year}");
        }
        let cycle: BTreeSet<Sign> = (1441..1501).map(|y| h.sign_of_year(y)).collect();
        assert_eq!(cycle.len(), 60, "every pair once in sixty years");
        let shifted: BTreeSet<Sign> = (-17..43).map(|y| h.sign_of_year(y)).collect();
        assert_eq!(shifted, cycle, "any sixty years in a row");
        // The anchor is any first year of a great cycle: 1 and 1441 are the same cycle.
        let one = parse(&text(1, 12, 5)).expect("valid");
        for year in -100..1600 {
            assert_eq!(one.sign_of_year(year), h.sign_of_year(year));
        }
    }

    #[test]
    fn signs_answer_whether_they_are_an_element_or_an_animal() {
        let sign = Sign {
            animal: "manticore".into(),
            element: "fire".into(),
        };
        assert!(sign.is_element("fire") && !sign.is_element("water"));
        assert!(sign.is_animal("manticore") && !sign.is_animal("roc"));
        let h = parse(&format!(
            "anchor_year = 1\n{}name = \"Manticore\"\n{}",
            "[[animal]]\nid = \"manticore\"\ndescription = \"\"\nstats = { strength = 1 }\n",
            "[[element]]\nid = \"fire\"\nname = \"Fire\"\ndescription = \"\"\n"
        ))
        .expect("valid");
        assert_eq!(h.name(&sign), "Fire Manticore");
        assert_eq!(h.animals[0].stats[Stat::Strength], Dice::fixed(1));
        assert_eq!(
            h.animals[0].alignment, 0,
            "no nudge unless the file gives one"
        );
        assert_eq!(h.sign_of_year(1444), sign);
        let unknown = Sign {
            animal: "roc".into(),
            element: "fire".into(),
        };
        assert!(h.parts(&unknown).is_none());
        let json = serde_json::to_string(&sign).expect("json");
        assert_eq!(json, r#"{"animal":"manticore","element":"fire"}"#);
    }

    #[test]
    fn bad_horoscopes_are_refused() {
        for (text, why) in [
            (text(1, 0, 5), "at least one animal"),
            (text(1, 12, 0), "at least one element"),
            (
                format!("{}{}", text(1, 1, 1), part("animal", "a0")),
                "duplicate animal id `a0`",
            ),
            (
                format!("{}stats = {{ luck = 1 }}\n", text(1, 1, 1)),
                "unknown stat `luck`",
            ),
            (
                text(1, 1, 1).replace("anchor_year = 1\n", ""),
                "missing field `anchor_year`",
            ),
            (
                format!("{}alignment = 50\n", text(1, 1, 1)),
                "element `e0`: only an animal nudges the alignment",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
        // One animal and one element is a (dull) horoscope.
        assert_eq!(parse(&text(1, 1, 1)).expect("valid").great_cycle(), 1);
    }
}

/// A birth sign's active gift: a talent of the `stars` tree with an
/// active effect, used from the abilities menu's Birth sign group as
/// [`crate::action::Action::Gift`] (`use:horns_grace`, `use:transfixing_stare:12,5`, `use:blaze`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignActive {
    /// The Unicorn's: Bleeding and Poisoned end and a disease that shows is shaken off, then a
    /// cooldown.
    HornsGrace,
    /// The Basilisk's: a hostile that sees you, at a cell you see nearby, is transfixed, then a
    /// cooldown.
    TransfixingStare,
    /// Fire's: a burst of flame around you, then a cooldown.
    Blaze,
    /// The Wyvern's pick (Fire breath): a bolt of fire toward a cell, then a cooldown.
    FireBreath,
    /// A profane gift's breath of another damage type (#1828; [`SignActive::breath_of`]): a
    /// bolt toward a cell, as Fire breath is, then a cooldown. Frost-breathed's cold.
    FrostBreath,
    /// Bile-spitting's acid.
    BileSpit,
    /// Rot-breathed's necrotic.
    RotBreath,
    /// Thunder-throated's electricity.
    ThunderBreath,
    /// The Barghest's pick (Hound's bay): a howl that sends lesser foes who hear it fleeing,
    /// then a cooldown.
    HoundsBay,
}

impl SignActive {
    /// Every one, in menu order.
    pub const ALL: &[SignActive] = &[
        SignActive::HornsGrace,
        SignActive::TransfixingStare,
        SignActive::Blaze,
        SignActive::FireBreath,
        SignActive::FrostBreath,
        SignActive::BileSpit,
        SignActive::RotBreath,
        SignActive::ThunderBreath,
        SignActive::HoundsBay,
    ];

    /// Its id: the id of the talent that has it, and its replay text (`use:horns_grace`).
    pub const fn id(self) -> &'static str {
        match self {
            SignActive::HornsGrace => "horns_grace",
            SignActive::TransfixingStare => "transfixing_stare",
            SignActive::Blaze => "blaze",
            SignActive::FireBreath => "fire_breath",
            SignActive::FrostBreath => "frost_breath",
            SignActive::BileSpit => "bile_spit",
            SignActive::RotBreath => "rot_breath",
            SignActive::ThunderBreath => "thunder_breath",
            SignActive::HoundsBay => "hounds_bay",
        }
    }

    /// The one with id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }

    /// The breath of damage type `damage_type` (an id in `data/damage_types.toml`): a
    /// `fire_breath` talent effect is the active of its damage type, one breath per type (#1828);
    /// `None` for a type no breath has.
    pub fn breath_of(damage_type: &str) -> Option<Self> {
        Some(match damage_type {
            "fire" => SignActive::FireBreath,
            "cold" => SignActive::FrostBreath,
            "acid" => SignActive::BileSpit,
            "necrotic" => SignActive::RotBreath,
            "electricity" => SignActive::ThunderBreath,
            _ => return None,
        })
    }

    /// Whether it is a breath ([`SignActive::breath_of`]).
    pub const fn breath(self) -> bool {
        matches!(
            self,
            SignActive::FireBreath
                | SignActive::FrostBreath
                | SignActive::BileSpit
                | SignActive::RotBreath
                | SignActive::ThunderBreath
        )
    }

    /// Whether it asks for a cell before it is used.
    pub const fn aimed(self) -> bool {
        matches!(self, SignActive::TransfixingStare) || self.breath()
    }

    /// What it costs, as an action of this kind (`data/actions.toml`).
    pub const fn cost(self) -> super::ActionKind {
        match self {
            SignActive::HornsGrace | SignActive::TransfixingStare | SignActive::HoundsBay => {
                super::ActionKind::Wait
            }
            SignActive::Blaze
            | SignActive::FireBreath
            | SignActive::FrostBreath
            | SignActive::BileSpit
            | SignActive::RotBreath
            | SignActive::ThunderBreath => super::ActionKind::Cast,
        }
    }
}
