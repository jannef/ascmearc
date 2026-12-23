//! A placement (docs/design/particles.md §3.2): where and when a kind is emitted, a
//! `[[placement]]` beside its kind that names what emits it ([`Source`]), or nothing.

use super::kind::ParticleLayer;
use super::mask::MaskSet;
use super::{ParticleKind, ParticleKindId, Particles};
use crate::looks::EffectLook;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{
    Content, CreatureDef, CreatureId, EffectDef, LevelKind, ObjectDef, ObjectId, Ref, TerrainDef,
    TerrainId, TraitDef,
};
use ascmearc_simulation::weather::Weather;
use serde::Deserialize;

/// When a placement emits. A closed list; the client turns each into emitters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParticleTrigger {
    /// Continuously, at each such cell, object on top of its pile, or creature in sight.
    #[default]
    Ambient,
    /// Terrain: a burst when a creature is seen stepping in (a splash in water).
    Step,
    /// Terrain: a burst when the cell is seen becoming this terrain (a door's dust).
    Toggle,
    /// A closed door: a burst when it is seen breaking (its splinters).
    Break,
    /// Running water: continuously, where the flow meets a known cell that is not running water,
    /// turned downstream (foam at a bank).
    Obstacle,
    /// Creatures: a burst at the target when a creature of the type is seen attacking it.
    Attack,
    /// Objects and spell effects: continuously from the missile or projectile while it flies,
    /// each particle left where it was born.
    Flight,
    /// Spell effects: a burst from each affected cell as the effect reaches it.
    Impact,
    /// Spell effects: a burst from each affected cell as the effect starts to fade.
    Linger,
    /// A weather, or a placement of its own: continuously on every cell of the view that has
    /// all the `where` masks (rain).
    Field,
    /// A placement of its own: `ambient` on every creature in sight with the `tag` (breath).
    Creatures,
    /// A placement of its own: a burst at a caster seen casting, tinted by the spell's school.
    Cast,
}

impl ParticleTrigger {
    /// The trigger as written in content files.
    pub const fn name(self) -> &'static str {
        match self {
            ParticleTrigger::Ambient => "ambient",
            ParticleTrigger::Step => "step",
            ParticleTrigger::Toggle => "toggle",
            ParticleTrigger::Break => "break",
            ParticleTrigger::Obstacle => "obstacle",
            ParticleTrigger::Attack => "attack",
            ParticleTrigger::Flight => "flight",
            ParticleTrigger::Impact => "impact",
            ParticleTrigger::Linger => "linger",
            ParticleTrigger::Field => "field",
            ParticleTrigger::Creatures => "creatures",
            ParticleTrigger::Cast => "cast",
        }
    }

    /// Whether its emitter is continuous (a kind with a `rate`), not a burst (a `count`).
    pub const fn is_continuous(self) -> bool {
        matches!(
            self,
            ParticleTrigger::Ambient
                | ParticleTrigger::Obstacle
                | ParticleTrigger::Flight
                | ParticleTrigger::Field
                | ParticleTrigger::Creatures
        )
    }

    /// The layer of a kind that names none: a flying or striking effect's particles over the
    /// creatures, the rest under them.
    pub const fn layer(self) -> ParticleLayer {
        match self {
            ParticleTrigger::Flight | ParticleTrigger::Impact | ParticleTrigger::Linger => {
                ParticleLayer::Over
            }
            _ => ParticleLayer::Under,
        }
    }
}

/// Where the sun must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sun {
    Up,
    Down,
}

/// A range either end of which may be left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    #[serde(default)]
    pub min: Option<f32>,
    #[serde(default)]
    pub max: Option<f32>,
}

impl Span {
    /// Whether `value` is in it.
    pub fn holds(&self, value: f32) -> bool {
        self.min.is_none_or(|min| value >= min) && self.max.is_none_or(|max| value <= max)
    }

    fn check(&self, field: &str, least: f32) -> Result<(), String> {
        let ends = [self.min, self.max];
        if ends.iter().all(Option::is_none) {
            return Err(format!("`when.{field}` gives a `min`, a `max`, or both"));
        }
        if let Some(bad) = (ends.iter().flatten()).find(|v| !v.is_finite() || **v < least) {
            return Err(format!(
                "`when.{field}` is {bad}: a finite number, {least} or more"
            ));
        }
        match (self.min, self.max) {
            (Some(min), Some(max)) if min > max => Err(format!(
                "`when.{field}`: its `min` {min} is above its `max` {max}"
            )),
            _ => Ok(()),
        }
    }
}

/// A placement's conditions, read against the perception snapshot each turn: all that are given
/// must hold.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementWhen {
    /// The level is under the sky and the sun is so.
    #[serde(default)]
    pub sun: Option<Sun>,
    /// The player knows the weather and it is one of these.
    #[serde(default)]
    pub weather: Option<Vec<Weather>>,
    /// The air where the player stands, in °C.
    #[serde(default)]
    pub temperature: Option<Span>,
    /// The level is of one of these kinds.
    #[serde(default)]
    pub level: Option<Vec<LevelKind>>,
    /// The source is this many cells from the player, or nearer.
    #[serde(default)]
    pub within: Option<u32>,
    /// The cell's light, as drawn; 1 is fully lit.
    #[serde(default)]
    pub light: Option<Span>,
}

impl PlacementWhen {
    fn check(&self) -> Result<(), String> {
        if self.weather.as_ref().is_some_and(Vec::is_empty) {
            return Err("`when.weather` lists no weather".into());
        }
        if self.level.as_ref().is_some_and(Vec::is_empty) {
            return Err("`when.level` lists no kind of level".into());
        }
        if let Some(span) = &self.temperature {
            span.check("temperature", f32::MIN)?;
        }
        if let Some(span) = &self.light {
            span.check("light", 0.0)?;
        }
        if self.within == Some(0) {
            return Err("`when.within` is 0: it is cells from the player, 1 or more".into());
        }
        Ok(())
    }
}

/// One placement, as written and (once [`Particles::place`] has run) with its names resolved.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    /// What emits it, by kind of thing ([`Placement::sources`]).
    #[serde(default, deserialize_with = "Ref::<TerrainDef>::once")]
    terrain: Vec<TerrainId>,
    #[serde(default, deserialize_with = "Ref::<CreatureDef>::once")]
    creature: Vec<CreatureId>,
    #[serde(default, deserialize_with = "Ref::<ObjectDef>::once")]
    object: Vec<ObjectId>,
    #[serde(default, deserialize_with = "Ref::<EffectDef>::once")]
    effect: Vec<usize>,
    #[serde(default)]
    weather: Vec<Weather>,
    /// With `weather`: while its rain falls as snow; the others are drawn while it does not.
    #[serde(default)]
    snow: bool,
    /// The kind it emits.
    #[serde(deserialize_with = "Ref::<ParticleKind>::read")]
    pub kind: ParticleKindId,
    #[serde(default)]
    pub on: ParticleTrigger,
    #[serde(default, rename = "where")]
    where_names: Vec<String>,
    /// A `field` only: the masks of the cells it spawns on.
    #[serde(skip)]
    pub spawn: MaskSet,
    #[serde(default)]
    pub when: PlacementWhen,
    /// Multiplies the kind's colours; `None` is white. The code gives it instead where the
    /// colour comes from the game (a spell's school).
    #[serde(default)]
    pub tint: Option<Rgb>,
    /// The share of the kind's particles shown, above 0 and at most 1.
    #[serde(default = "one")]
    pub density: f32,
    /// `creatures` only: the creature tag it is emitted on.
    #[serde(default, deserialize_with = "Ref::<TraitDef>::name")]
    pub tag: Option<String>,
}

fn one() -> f32 {
    1.0
}

/// What emits a placement's particles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Terrain(TerrainId),
    Creature(CreatureId),
    Object(ObjectId),
    /// A spell effect, by its place among the content's.
    Effect(usize),
    Weather(Weather),
    /// A weather while its rain falls as snow.
    Snow(Weather),
}

impl Placement {
    /// What it is on; nothing for one that names none.
    pub(super) fn sources(&self) -> Result<Vec<Source>, String> {
        if self.snow && self.weather.is_empty() {
            return Err("`snow` is for a placement on a `weather`".into());
        }
        let falls = if self.snow {
            Source::Snow
        } else {
            Source::Weather
        };
        Ok((self.terrain.iter().map(|&t| Source::Terrain(t)))
            .chain(self.creature.iter().map(|&c| Source::Creature(c)))
            .chain(self.object.iter().map(|&o| Source::Object(o)))
            .chain(self.effect.iter().map(|&e| Source::Effect(e)))
            .chain(self.weather.iter().map(|&w| falls(w)))
            .collect())
    }
}

/// What the check of a placement asks of its [`Source`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Host {
    Terrain {
        /// Whether it is running water.
        flows: bool,
    },
    Creature,
    Object,
    Effect {
        /// Whether the effect has a projectile, for `flight`.
        projectile: bool,
    },
    Weather,
    /// None: a placement that names nothing.
    Free,
}

impl Host {
    pub(super) fn of(source: Source, content: &Content, effects: &[EffectLook]) -> Self {
        match source {
            Source::Terrain(t) => Host::Terrain {
                flows: content.terrain(t).flows(),
            },
            Source::Creature(_) => Host::Creature,
            Source::Object(_) => Host::Object,
            Source::Effect(e) => Host::Effect {
                projectile: effects[e].projectile.is_some(),
            },
            Source::Weather(_) | Source::Snow(_) => Host::Weather,
        }
    }

    /// Whether a placement on this host may have the trigger `on`; if not, why.
    fn suits(self, on: ParticleTrigger) -> Result<(), String> {
        use ParticleTrigger as T;
        let (what, fits) = match self {
            Host::Terrain { flows } => {
                if on == T::Obstacle && !flows {
                    return Err("`obstacle` placements need terrain that `flows`".into());
                }
                let fits = matches!(
                    on,
                    T::Ambient | T::Step | T::Toggle | T::Break | T::Obstacle
                );
                ("a terrain", fits)
            }
            Host::Creature => ("a creature", matches!(on, T::Ambient | T::Attack)),
            Host::Object => ("an object", matches!(on, T::Ambient | T::Flight)),
            Host::Effect { projectile } => {
                let fits = match on {
                    T::Impact | T::Linger => true,
                    T::Flight => projectile,
                    _ => false,
                };
                if !fits {
                    return Err(format!(
                        "an effect has `impact` and `linger` placements, and `flight` ones \
                         with a `projectile`, not `{}`",
                        on.name()
                    ));
                }
                ("an effect", true)
            }
            Host::Weather if on != T::Field => {
                return Err(format!(
                    "a weather's placements are `field`, not `{}`",
                    on.name()
                ));
            }
            Host::Weather => ("a weather", true),
            Host::Free => {
                if !matches!(on, T::Field | T::Creatures | T::Cast) {
                    return Err(format!(
                        "a placement on nothing is `field`, `creatures`, or `cast`: `{}` names \
                         what emits it (`terrain`, `creature`, `object`, `effect`, `weather`)",
                        on.name()
                    ));
                }
                ("a placement", true)
            }
        };
        if fits {
            Ok(())
        } else {
            Err(format!("{what} cannot have `{}` placements", on.name()))
        }
    }
}

impl Particles {
    /// Checks `placement`, written on `host`, and resolves its names: its kind and masks exist,
    /// its trigger suits its host and has the kind of emission it needs, and the kind as placed
    /// is within the limits (its chain's depth and budget; on a field, its slots and reach).
    pub(super) fn place(&self, placement: &mut Placement, host: Host) -> Result<(), String> {
        let p = placement;
        let (kind, name) = (p.kind, self.kind(p.kind).id.clone());
        let err = |m: String| format!("`{name}`: {m}");
        host.suits(p.on).map_err(err)?;
        let field = p.on == ParticleTrigger::Field;
        if !field && !p.where_names.is_empty() {
            return Err(err(format!(
                "`where` is the cells a `field` spawns on: this is `{}`",
                p.on.name()
            )));
        }
        // Every mask is set only on cells in sight, so any mask keeps a field off the unseen;
        // none would spawn it everywhere.
        if field && p.where_names.is_empty() {
            return Err(err(
                "a `field` needs a `where`: at least one mask (`[\"seen\"]` for every cell \
                 in sight)"
                    .into(),
            ));
        }
        p.spawn = self.names.set("where", &p.where_names).map_err(err)?;
        match (p.on == ParticleTrigger::Creatures, &p.tag) {
            (true, None) => return Err(err("`on = \"creatures\"` needs a `tag`".into())),
            (false, Some(_)) => {
                return Err(err(format!(
                    "`tag` is for `on = \"creatures\"`: this is `{}`",
                    p.on.name()
                )));
            }
            _ => {}
        }
        if !(p.density.is_finite() && p.density > 0.0 && p.density <= 1.0) {
            return Err(err(format!(
                "`density` is {}: above 0 and at most 1 (a placement that shows nothing is \
                 not written)",
                p.density
            )));
        }
        p.when.check().map_err(err)?;
        if host == Host::Weather && p.when.weather.is_some() {
            return Err(err(
                "`when.weather`: a weather's own placements have their weather implied".into(),
            ));
        }
        let burst = self.kind(kind).is_burst();
        if burst == p.on.is_continuous() {
            let (needs, has) = if burst {
                ("a continuous kind (`rate`)", "a burst (`count`)")
            } else {
                ("a burst (`count`)", "continuous (`rate`)")
            };
            return Err(err(format!(
                "`{}` needs {needs}, and this kind is {has}",
                p.on.name()
            )));
        }
        // The kind's limits are checked at its full rate, whatever the density.
        self.check_placed(kind, field)
    }

    /// The layer the particles of `placement` are drawn on: its kind's, else its trigger's.
    pub fn layer(&self, placement: &Placement) -> ParticleLayer {
        let own = self.kind(placement.kind).layer;
        own.unwrap_or_else(|| placement.on.layer())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_know_their_emission_and_layer() {
        use ParticleTrigger as T;
        let continuous = [T::Ambient, T::Obstacle, T::Flight, T::Field, T::Creatures];
        let bursts = [
            T::Step,
            T::Toggle,
            T::Break,
            T::Attack,
            T::Impact,
            T::Linger,
            T::Cast,
        ];
        assert!(continuous.iter().all(|t| t.is_continuous()));
        assert!(bursts.iter().all(|t| !t.is_continuous()));
        for t in continuous.iter().chain(&bursts) {
            let over = matches!(t, T::Flight | T::Impact | T::Linger);
            assert_eq!(t.layer() == ParticleLayer::Over, over, "{}", t.name());
            let parsed: toml::Table = toml::from_str(&format!("on = \"{}\"", t.name())).unwrap();
            assert_eq!(parsed["on"].clone().try_into::<T>(), Ok(*t));
        }
    }

    #[test]
    fn a_span_holds_what_is_between_its_ends() {
        let span = |min, max| Span { min, max };
        assert!(span(None, Some(0.0)).holds(-3.0) && !span(None, Some(0.0)).holds(0.5));
        assert!(span(Some(10.0), None).holds(10.0) && !span(Some(10.0), None).holds(9.0));
        assert!(span(Some(0.2), Some(0.9)).holds(0.5));
    }

    #[test]
    fn conditions_are_checked() {
        let when = |text: &str| -> Result<(), String> {
            let when: PlacementWhen = toml::from_str(text).map_err(|e| e.message().to_string())?;
            when.check()
        };
        assert_eq!(
            when(
                "sun = \"down\"\nweather = [\"clear\"]\ntemperature = { min = 10 }\n\
                 level = [\"dungeon\"]\nwithin = 4\nlight = { min = 0.9 }\n"
            ),
            Ok(())
        );
        assert_eq!(when(""), Ok(()));
        for (text, why) in [
            ("weather = []", "`when.weather` lists no weather"),
            ("level = []", "`when.level` lists no kind of level"),
            (
                "temperature = {}",
                "`when.temperature` gives a `min`, a `max`, or both",
            ),
            (
                "temperature = { min = 5, max = -5 }",
                "`when.temperature`: its `min` 5 is above its `max` -5",
            ),
            (
                "light = { min = -0.5 }",
                "`when.light` is -0.5: a finite number, 0 or more",
            ),
            (
                "light = { max = nan }",
                "`when.light` is NaN: a finite number, 0 or more",
            ),
            (
                "within = 0",
                "`when.within` is 0: it is cells from the player, 1 or more",
            ),
        ] {
            assert_eq!(when(text).unwrap_err(), why);
        }
        assert!(
            when("weather = [\"fog\"]")
                .unwrap_err()
                .contains("unknown variant `fog`")
        );
        assert!(
            when("level = [\"cave\"]")
                .unwrap_err()
                .contains("unknown variant `cave`")
        );
        assert!(
            when("sun = \"low\"")
                .unwrap_err()
                .contains("unknown variant `low`")
        );
        assert!(
            when("moon = \"full\"")
                .unwrap_err()
                .contains("unknown field `moon`")
        );
    }
}
