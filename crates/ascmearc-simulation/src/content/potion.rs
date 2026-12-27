//! Potions (the combat progression design §10): an object with an
//! `[object.drink]` table is drunk from the Consume list (Eat's command and action), and does
//! what its `kind` says, at once.
//!
//! ```toml
//! [object.drink]
//! kind = "heal"              # heal, cure, mana, elixir, harm, boost, vision, haste, resistance,
//!                            # nourish, restore, blink, polymorph, status, gamble
//! dice = "2d8"               # heal: hit points back; mana: mana back; harm: degrees of sickness
//! cures = ["antidote"]       # heal, cure: means named in the statuses' and diseases' `cured_by`
//!                            # (a heal cures `magical_healing`'s besides: bleeding)
//! diseases = true            # cure: ends every disease the drinker has
//! status = "poisoned"        # harm: the status it gives, `dice` degrees of it; boost, vision,
//!                            # resistance: the status it gives (a raise, eyes, a `resist`);
//!                            # status: any status that ends (Willow's sway)
//! severity = 1               # boost, haste, status: the degrees it gives (past the status's
//!                            # `max`, its max)
//! stat = "strength"          # elixir: the stat it raises for good
//! points = 1                 # elixir: by how much (a trained rise each)
//! potential = "1d2"          # elixir: the potential's further rise, rolled once
//! satiation = 1500           # nourish: the nutrition it gives, as a meal's
//! outcomes = "draught_of_chance"  # gamble: the table of data/outcomes/ it draws one outcome of
//! colour = "red"             # what an unknown one is called by ("a fizzy red potion")
//! marks = { toughness = 5 }  # sure training marks it gives, by stat
//! tags = ["guard"]           # status: what it is good for ([`Drink::tags`])
//! ```
//!
//! Only its kind's fields: a heal has `dice` and maybe `cures`; a cure has `cures` and/or
//! `diseases`; a mana potion `dice`; an elixir `stat`, `points`, and `potential`; a harm `dice`
//! and `status`; a boost `status` (one that raises a stat, `penalty`) and `severity`; a vision
//! `status` (one with `vision`); a haste `severity` (of Hasted, the Haste spell's status); a
//! resistance `status` (one with `resist`); a status `status` and `severity`, of any status (which
//! status suits which kind is the author's: each lends it the same way); a nourish `satiation`; a gamble `outcomes`; a restore, a blink, and a polymorph nothing. The colour's hue is its
//! family's (the design's rule, kept in data as the object's `fg`): potions that share a colour
//! name share their `fg`.
//!
//! **Flasks** (the potions wave 2 design §3): a potion with an `[object.throw]` table is thrown
//! at a cell and casts a spell where it shatters, as a scroll casts one where it is read
//! (`world/health/flask.rs`):
//!
//! ```toml
//! [object.throw]
//! spell = "sleep"            # the spell its splash casts, an id of data/spells/
//! rungs = 0                  # the rung of each of the spell's ladders it casts at (default 0)
//! range = 6                  # how far it is thrown, in cells (default 6)
//! noise = { sound = "shatter", loudness = 30 }   # what its shattering is heard as (the default)
//! words = "A sweet mist puffs from the shards."   # said to a thrower who sees it (default: the
//!                                                 # spell's `cast.message`, if any)
//! ```
//!
//! The splash is meant for a hex or a damage spell a cell can hold: a burst (of any range: one
//! about its caster is centred where the flask breaks), or a hex that is a ray or a bolt (it
//! falls on whoever stands where the flask breaks). The loader checks only that the spell exists
//! (the owner: the data author is trusted); `world/health/flask.rs` casts whatever it names as a
//! burst's damage or a hex's status or zone on the cells it reaches. A flask is meant to be a
//! potion too, with a `drink` table.

use super::table::Ref;
use super::{Content, SpellData, SpellId, StatusDef, StatusId, Tag, Tags, TrapNoise};
use crate::dice::{Dice, Roll};
use crate::noise::{SHATTER_NOISE, SoundKind};
use crate::stats::Stat;
use serde::Deserialize;
use std::collections::BTreeMap;

/// How far a flask is thrown unless its `range` says otherwise.
const FLASK_RANGE: i32 = 6;

/// The status a haste gives: the Haste spell's.
const HASTE: &str = "hasted";

/// What drinking a potion does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Draught {
    /// Hit points back at once, never past the maximum, and what `cures` names cured.
    Heal { dice: Dice, cures: Vec<String> },
    /// What `cures` names cured ([`crate::world::World`]'s one cure path), and with `diseases`
    /// every disease.
    Cure { cures: Vec<String>, diseases: bool },
    /// Mana back at once, never past the maximum.
    Mana { dice: Dice },
    /// `stat` raised for good by `points` (each a trained rise: the potential lifted to the score
    /// first if below), then its potential by a roll of `potential` (the design's §10.5).
    Elixir {
        stat: Stat,
        points: u8,
        potential: Dice,
    },
    /// Sickness: degrees of `status` (poisoned), as rotten food gives. Fear (a status that
    /// flees: a vial of nightmares' dread) takes the drinker by the fear rule, its Willpower
    /// check against `difficulty`.
    Harm {
        dice: Dice,
        status: StatusId,
        difficulty: Option<i32>,
    },
    /// A stat raised for a while: `severity` degrees of `status` (Fortified), a raise.
    Boost { status: StatusId, severity: u16 },
    /// Eyes for the dark for a while: `status` (Owl-eyed), which lends a vision profile.
    Vision { status: StatusId },
    /// Quickness for a while: `severity` degrees of `status`, Hasted (the Haste spell's).
    Haste { status: StatusId, severity: u16 },
    /// A resistance for a while: `status` (Fire-proof), which resists as gear does.
    Resistance { status: StatusId },
    /// A meal's worth at once: `satiation` nutrition, never into Bloated (the potions wave 2
    /// design §4.2).
    Nourish { satiation: i32 },
    /// The scroll of restoration's cleanse: stat damage mended, drained points back, Stiffening
    /// ended ([`crate::world::World`]'s one cleanse).
    Restore,
    /// The drinker is teleported elsewhere on the level at once.
    Blink,
    /// The drinker becomes another race for good, drawn at random, as a polymorph trap's victim
    /// does (`world/character/polymorph.rs`).
    Polymorph,
    /// Any status that ends, lent for a while: `severity` degrees of `status` (Willow's sway; the
    /// potions wave 2 design §4.1).
    Status { status: StatusId, severity: u16 },
    /// One outcome drawn from the table `outcomes` of `data/outcomes/` and applied, as a
    /// healing spring's drink draws (the potions wave 2 design §4.3; loaded after the objects,
    /// so its id is checked once the tables are: [`check_gambles`]).
    Gamble { outcomes: String },
}

impl Draught {
    /// Its kind's id, as data writes it.
    pub const fn kind(&self) -> &'static str {
        match self {
            Draught::Heal { .. } => "heal",
            Draught::Cure { .. } => "cure",
            Draught::Mana { .. } => "mana",
            Draught::Elixir { .. } => "elixir",
            Draught::Harm { .. } => "harm",
            Draught::Boost { .. } => "boost",
            Draught::Vision { .. } => "vision",
            Draught::Haste { .. } => "haste",
            Draught::Resistance { .. } => "resistance",
            Draught::Nourish { .. } => "nourish",
            Draught::Restore => "restore",
            Draught::Blink => "blink",
            Draught::Polymorph => "polymorph",
            Draught::Status { .. } => "status",
            Draught::Gamble { .. } => "gamble",
        }
    }

    /// The status it gives the drinker for a while and the degrees of it, for the kinds that
    /// give one (boost, vision, haste, resistance, status); not a harm's sickness, whose degrees
    /// are rolled.
    pub fn lends(&self) -> Option<(StatusId, u16)> {
        match *self {
            Draught::Boost { status, severity }
            | Draught::Haste { status, severity }
            | Draught::Status { status, severity } => Some((status, severity)),
            Draught::Vision { status } | Draught::Resistance { status } => Some((status, 1)),
            _ => None,
        }
    }

    /// What it cures, as means of the statuses' and diseases' `cured_by`.
    pub fn cures(&self) -> &[String] {
        match self {
            Draught::Heal { cures, .. } | Draught::Cure { cures, .. } => cures,
            _ => &[],
        }
    }

    /// Every means it cures by: its [`Draught::cures`], and a healing potion's
    /// [`crate::status::MAGICAL_HEALING`] (it heals by magic).
    pub fn cure_means(&self) -> Vec<&str> {
        let healing =
            matches!(self, Draught::Heal { .. }).then_some(crate::status::MAGICAL_HEALING);
        (self.cures().iter().map(String::as_str))
            .chain(healing)
            .collect()
    }
}

/// A potion, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drink {
    pub does: Draught,
    /// What a creature may drink it for in a fight (`world/creatures/draught.rs`): its kind tells,
    /// but a `status`, whose `tags` its file says. None: it is no use in one.
    pub tags: Tags,
    /// The colour's name ("red"): an unknown potion is called by it; its `fg` is the object's.
    pub colour: String,
    /// The training marks it gives, by stat, in stat order (sure marks: the `drank` use).
    pub marks: Vec<(Stat, u16)>,
}

/// `[object.drink]` as data writes it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrinkSpec {
    kind: String,
    dice: Option<Dice>,
    #[serde(default)]
    cures: Vec<String>,
    #[serde(default)]
    diseases: bool,
    status: Option<Ref<StatusDef>>,
    severity: Option<u16>,
    stat: Option<String>,
    points: Option<u8>,
    potential: Option<Dice>,
    satiation: Option<i32>,
    outcomes: Option<String>,
    /// A harm's fear's Willpower difficulty.
    difficulty: Option<i32>,
    colour: String,
    #[serde(default)]
    marks: BTreeMap<String, u16>,
    #[serde(default)]
    tags: Tags,
}

impl DrinkSpec {
    /// Resolves it against the statuses (loaded before objects): only its kind's fields (another
    /// kind's would never be read), the ones its kind needs, and marks of known stats. The rest
    /// is the data author's: `Effects::add` clamps a severity to its status's max.
    pub(super) fn resolve(self, content: &Content) -> Result<Drink, String> {
        let only = |fields: &[(&str, bool)]| match fields.iter().find(|(_, set)| *set) {
            Some((field, _)) => Err(format!("`drink`: a {} has no `{field}`", self.kind)),
            None => Ok(()),
        };
        let dice = |dice: Option<Dice>| {
            dice.ok_or_else(|| format!("`drink`: a {} needs `dice`", self.kind))
        };
        // The kinds that lend a status have no dice, cures, or diseases.
        let lending = [
            ("dice", self.dice.is_some()),
            ("cures", !self.cures.is_empty()),
            ("diseases", self.diseases),
        ];
        let status = || {
            (self.status.map(Ref::id))
                .ok_or_else(|| format!("`drink`: a {} names its `status`", self.kind))
        };
        let severity = |_: StatusId| {
            (self.severity).ok_or_else(|| format!("`drink`: a {} needs `severity`", self.kind))
        };
        // An elixir's fields belong to it alone.
        if self.kind != "elixir" {
            only(&[
                ("stat", self.stat.is_some()),
                ("points", self.points.is_some()),
                ("potential", self.potential.is_some()),
            ])?;
        }
        // A nourish's field belongs to it alone.
        if self.kind != "nourish" {
            only(&[("satiation", self.satiation.is_some())])?;
        }
        // A gamble's field belongs to it alone.
        if self.kind != "gamble" {
            only(&[("outcomes", self.outcomes.is_some())])?;
        }
        // The kinds that do one fixed thing take none of the others' fields.
        let fixed = [
            lending.as_slice(),
            &[
                ("status", self.status.is_some()),
                ("severity", self.severity.is_some()),
            ],
        ]
        .concat();
        if self.difficulty.is_some() && self.kind != "harm" {
            return Err(format!("`drink`: a {} has no `difficulty`", self.kind));
        }
        let does = match self.kind.as_str() {
            "heal" => {
                only(&[
                    ("diseases", self.diseases),
                    ("status", self.status.is_some()),
                    ("severity", self.severity.is_some()),
                ])?;
                Draught::Heal {
                    dice: dice(self.dice)?,
                    cures: self.cures.clone(),
                }
            }
            "cure" => {
                only(&[
                    ("dice", self.dice.is_some()),
                    ("status", self.status.is_some()),
                    ("severity", self.severity.is_some()),
                ])?;
                Draught::Cure {
                    cures: self.cures.clone(),
                    diseases: self.diseases,
                }
            }
            "mana" => {
                only(&[
                    ("cures", !self.cures.is_empty()),
                    ("diseases", self.diseases),
                    ("status", self.status.is_some()),
                    ("severity", self.severity.is_some()),
                ])?;
                Draught::Mana {
                    dice: dice(self.dice)?,
                }
            }
            "elixir" => {
                only(&[
                    ("dice", self.dice.is_some()),
                    ("cures", !self.cures.is_empty()),
                    ("diseases", self.diseases),
                    ("status", self.status.is_some()),
                    ("severity", self.severity.is_some()),
                ])?;
                let name = (self.stat.as_deref())
                    .ok_or_else(|| "`drink`: an elixir names its `stat`".to_string())?;
                let stat = Stat::from_id(name)
                    .ok_or_else(|| format!("`drink`: `stat` names no stat `{name}`"))?;
                let points = self.points.unwrap_or(1);
                let potential = (self.potential)
                    .ok_or_else(|| "`drink`: an elixir needs `potential` dice".to_string())?;
                Draught::Elixir {
                    stat,
                    points,
                    potential,
                }
            }
            "harm" => {
                only(&[
                    ("cures", !self.cures.is_empty()),
                    ("diseases", self.diseases),
                    ("severity", self.severity.is_some()),
                ])?;
                let status = status()?;
                let def = content.status(status);
                // Fear is the fear rule's: a Willpower difficulty, and only fear has one.
                match (def.flees, self.difficulty) {
                    (true, None) => {
                        return Err(format!(
                            "`drink`: `{}` is fear: it takes a `difficulty`",
                            def.id
                        ));
                    }
                    (false, Some(_)) => {
                        return Err("`drink`: only fear has a `difficulty`".into());
                    }
                    _ => {}
                }
                Draught::Harm {
                    dice: dice(self.dice)?,
                    status,
                    difficulty: self.difficulty,
                }
            }
            "boost" => {
                only(&lending)?;
                let status = status()?;
                Draught::Boost {
                    status,
                    severity: severity(status)?,
                }
            }
            "vision" => {
                only(&[lending.as_slice(), &[("severity", self.severity.is_some())]].concat())?;
                let status = status()?;
                Draught::Vision { status }
            }
            "haste" => {
                only(&[lending.as_slice(), &[("status", self.status.is_some())]].concat())?;
                let status = (content.status_id(HASTE))
                    .ok_or_else(|| format!("`drink`: no status `{HASTE}` in data/status/"))?;
                Draught::Haste {
                    status,
                    severity: severity(status)?,
                }
            }
            "resistance" => {
                only(&[lending.as_slice(), &[("severity", self.severity.is_some())]].concat())?;
                let status = status()?;
                Draught::Resistance { status }
            }
            "nourish" => {
                only(&fixed)?;
                let satiation = (self.satiation)
                    .ok_or_else(|| "`drink`: a nourish needs `satiation`".to_string())?;
                Draught::Nourish { satiation }
            }
            "restore" => {
                only(&fixed)?;
                Draught::Restore
            }
            "blink" => {
                only(&fixed)?;
                Draught::Blink
            }
            "polymorph" => {
                only(&fixed)?;
                Draught::Polymorph
            }
            "gamble" => {
                only(&fixed)?;
                let outcomes = (self.outcomes.clone())
                    .ok_or_else(|| "`drink`: a gamble names its `outcomes` table".to_string())?;
                Draught::Gamble { outcomes }
            }
            "status" => {
                only(&lending)?;
                let status = status()?;
                Draught::Status {
                    status,
                    severity: severity(status)?,
                }
            }
            other => {
                return Err(format!(
                    "`drink`: unknown kind `{other}` (heal, cure, mana, elixir, harm, boost, \
                     vision, haste, resistance, status, nourish, restore, blink, polymorph, gamble)"
                ));
            }
        };
        let mut marks = Vec::new();
        for (name, &count) in &self.marks {
            let stat = Stat::from_id(name)
                .ok_or_else(|| format!("`drink`: `marks` names no stat `{name}`"))?;
            marks.push((stat, count));
        }
        marks.sort_by_key(|&(stat, _)| Stat::ALL.iter().position(|&s| s == stat));
        let tags = match &does {
            Draught::Status { .. } if self.tags.is_empty() => {
                return Err("`drink`: a status needs `tags`".into());
            }
            Draught::Status { .. } => self.tags,
            _ if !self.tags.is_empty() => {
                return Err(format!("`drink`: a {} has no `tags`", self.kind));
            }
            Draught::Heal { .. } | Draught::Cure { .. } | Draught::Restore => {
                Tags::of(&[Tag::Heal])
            }
            Draught::Boost { .. } | Draught::Haste { .. } => Tags::of(&[Tag::Strengthen]),
            Draught::Resistance { .. } => Tags::of(&[Tag::Guard]),
            Draught::Vision { .. } => Tags::of(&[Tag::Explore]),
            Draught::Mana { .. } => Tags::of(&[Tag::Magic]),
            Draught::Blink => Tags::of(&[Tag::Flee]),
            // An elixir is for life, a gamble may do anything, and the rest does its drinker no
            // good in a fight.
            Draught::Elixir { .. }
            | Draught::Gamble { .. }
            | Draught::Harm { .. }
            | Draught::Nourish { .. }
            | Draught::Polymorph => Tags::default(),
        };
        Ok(Drink {
            does,
            tags,
            colour: self.colour,
            marks,
        })
    }
}

/// A flask (`[object.throw]`, module docs): what its splash casts, and how it is thrown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flask {
    /// The spell it casts where it shatters.
    pub spell: SpellId,
    /// The rung of each of the spell's ladders it casts at.
    pub rungs: u8,
    /// How far it is thrown, in cells, before the thrower's talents and items.
    pub range: i32,
    /// What its shattering is heard as, where it shatters.
    pub noise: TrapNoise,
    /// Said to a thrower who sees it shatter: a line of data, said by its key
    /// ([`super::data_line::flask_words`]).
    pub words: Option<String>,
}

/// What a flask's splash is, at its rung and nobody's stats (the spell's own numbers at that
/// rung of each ladder): what the cast path, the item description, and the wiki read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Splash {
    /// Its harm, a damage spell's.
    pub roll: Option<Roll>,
    /// A burst's radius.
    pub radius: Option<i32>,
    /// A hex's degrees of its status.
    pub degrees: Option<u16>,
}

impl Flask {
    /// Its splash's numbers (module docs).
    pub fn splash(&self, content: &Content) -> Splash {
        let def = content.spell(self.spell);
        let rung = usize::from(self.rungs);
        let at = |ladder: Option<&super::SpellLadder>, base: i32| {
            (ladder.and_then(|l| l.value(rung.min(l.len()))))
                .and_then(super::RungValue::number)
                .unwrap_or(base)
        };
        let most = i32::from(content.spell_rules().max_radius());
        Splash {
            roll: def.roll_at(rung),
            radius: (def.radius)
                .map(|base| at(def.grows.radius.as_ref(), i32::from(base)).clamp(1, most)),
            degrees: (def.base_degrees())
                .map(|base| at(def.grows.degrees.as_ref(), i32::from(base)).max(1))
                .map(|d| u16::try_from(d).unwrap_or(u16::MAX)),
        }
    }
}

/// `[object.throw]` as data writes it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrowSpec {
    spell: Ref<SpellData>,
    #[serde(default)]
    rungs: u8,
    range: Option<u8>,
    noise: Option<TrapNoise>,
    words: Option<String>,
}

impl ThrowSpec {
    /// Resolves it against the spells (loaded before objects): the spell id must name one. The
    /// rest is the data author's (the owner): a rung past a ladder's end casts at its
    /// last, and a splash of any spell goes off as `world/health/flask.rs` says.
    pub(super) fn resolve(self, content: &Content) -> Result<Flask, String> {
        let spell = self.spell.id();
        let def = content.spell(spell);
        Ok(Flask {
            spell,
            rungs: self.rungs,
            range: self.range.map_or(FLASK_RANGE, i32::from),
            noise: self.noise.unwrap_or(TrapNoise {
                sound: SoundKind::Shatter,
                loudness: SHATTER_NOISE,
            }),
            words: self.words.or_else(|| def.look.message.clone()),
        })
    }
}

/// Every gamble's `outcomes` names a table of `data/outcomes/` (loaded after the objects, so
/// checked once they are).
pub(super) fn check_gambles(content: &Content) -> Result<(), super::ContentError> {
    for def in content.object_defs() {
        if let Some(Drink {
            does: Draught::Gamble { outcomes },
            ..
        }) = &def.drink
            && content.outcomes().get(outcomes).is_none()
        {
            let m = format!("`drink`: no outcome table `{outcomes}` in data/outcomes/");
            return Err(content.objects.err(&def.id, m));
        }
    }
    Ok(())
}
