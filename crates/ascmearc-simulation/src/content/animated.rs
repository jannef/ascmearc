//! Animated objects (docs/dev/creatures.md): `data/animated.toml` (the
//! tiers, the drop rule, what every animated type is) and `data/animated/` (the household bodies,
//! one file each). Each body becomes an ordinary creature type when content loads,
//! `animated_<body>`, at the body's level, and each tier without bodies one type per level of
//! its range, `animated_<tier>_<level>` (a family: `animated_blade_5` … `animated_blade_20`),
//! their numbers by the tier's formulas: every rule reads them as it reads a kobold. Generation
//! is a pure function of the content (no draws), so the ids, their order, and the fingerprint
//! are the same on every load.

use super::burst::BurstSpec;
use super::creature::{BodyKind, CreatureSpec, Hide, NaturalAttackSpec, NaturalAttacks};
use super::damage_type::{DamageTypeDef, DamageTypeId};
use super::faction::FactionDef;
use super::light::LightPreset;
use super::parsed::Parsed;
use super::starter;
use super::status::OnHitSpec;
use super::table::{Ref, Table};
use super::{Content, ContentError, ContentFiles, CreatureId, ItemClassDef, ObjectDef, ObjectId};
use super::{ItemClassId, SlotDef, SlotId};
use crate::damage::Kinds;
use crate::stats::Stat;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The rules file.
pub(super) const RULES: &str = "data/animated.toml";

/// Generated types' ids with their files, and families' ids with their first members'.
pub(super) type Names<'a> = (Vec<(&'a str, String)>, Vec<(String, String)>);

/// The prefix of a generated type's id (`animated_candlestick`).
pub const ID_PREFIX: &str = "animated_";

/// The dice the formula picks from, by average × 10, smallest first: the roster's ladder
/// with 1d2 below it, for the household tier's two steps under the curve.
const LADDER: &[(&str, u32)] = &[
    ("1d2", 15),
    ("1d3", 20),
    ("1d4", 25),
    ("1d6", 35),
    ("1d8", 45),
    ("1d10", 55),
    ("2d6", 70),
    ("2d8", 90),
    ("3d6", 105),
    ("3d8", 135),
    ("4d6", 140),
    ("3d10", 165),
    ("4d8", 180),
    ("3d12", 195),
    ("4d10", 220),
    ("4d12", 260),
    ("5d10", 275),
    ("5d12", 325),
];

/// Animated objects as content defines them (`data/animated.toml`).
#[derive(Clone, Debug, Default)]
pub struct Animated {
    pub drops: Drops,
    pub creature: Common,
    /// What a household body's base material gives its type, by the material's group.
    pub groups: Vec<Group>,
    /// In file order.
    pub tiers: Vec<Tier>,
    /// The household bodies, in path order (their types' order).
    pub bodies: Table<Body>,
    /// Each tier's slot lines, resolved (by tier index).
    pub lines: Vec<Vec<Line>>,
}

/// What becomes of what an animated thing is made of when it falls.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drops {
    /// The chance in percent that a component falls whole; else it breaks into its parts.
    pub intact: u8,
    /// The percent of a broken part's weight that falls as pieces of its material
    /// ([`crate::piece::break_up`]).
    pub pieces: u8,
}

/// What every animated type is.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Common {
    /// As a creature file's `faction`.
    pub faction: Option<Ref<FactionDef>>,
    #[serde(default, deserialize_with = "super::Ref::<super::TraitDef>::names")]
    pub traits: Vec<String>,
    /// As a creature file's `vision`.
    #[serde(deserialize_with = "Ref::<super::VisionProfile>::read")]
    pub vision: usize,
    pub sight: i32,
    pub ears: i32,
    /// Status ids it never suffers (`diseased`: every disease).
    #[serde(default)]
    pub immune: Vec<String>,
}

/// What a household body's base material gives its type, by the material's group.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// The material group (`metal`, `wood`, ...; data/materials/).
    pub id: String,
    /// Resistances in percent by damage type.
    #[serde(default, deserialize_with = "super::status::by_kind")]
    pub resist: Vec<(DamageTypeId, i32)>,
    /// Natural Protection, its hide named by the group.
    #[serde(default)]
    pub protection: i32,
    /// The verb of its death line ("splinters").
    pub dies: String,
}

/// A tier of animated things: the household tier (one type per body file), or a family (one
/// type per level of `levels`: blades).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tier {
    pub id: String,
    /// What the wiki calls it.
    pub name: String,
    /// One type per body file (the household tier); else one type per level of `levels`.
    #[serde(default)]
    pub bodies: bool,
    /// The levels its types lie within, least first.
    pub levels: [u8; 2],
    /// What it adds to the base stats.
    #[serde(default)]
    pub stats: BTreeMap<Stat, i32>,
    /// The factor on `base_hp` (2.5 × L × it).
    pub hp_factor: f64,
    /// Steps along the dice ladder from the curve's nearest.
    #[serde(default)]
    pub dice_steps: i32,
    /// Its types' size (data/sizes.toml).
    pub size: Ref<super::SizeDef>,
    /// How loud its steps are.
    #[serde(default)]
    pub footsteps: u16,
    /// The death line's verb of a body whose base material has no group, and of every type of
    /// a family.
    pub dies: String,
    /// A family's name, and every member's ("animated blade").
    pub creature: Option<String>,
    /// A family's own glyph and colour (`"#rrggbb"`): what shows without the piece it is shown
    /// by.
    pub glyph: Option<char>,
    pub fg: Option<String>,
    /// A family: the slot whose piece it is shown by (in its material's colour; with
    /// `item_glyph`, by its glyph too).
    pub shown_by: Option<Ref<SlotDef>>,
    #[serde(default)]
    pub item_glyph: bool,
    /// A family's rarity (`data/creature_rarities.toml`); none: common.
    pub rarity: Option<Ref<super::CreatureRarity>>,
    /// A family's speed by level; none: the default.
    pub speed: Option<Ramp>,
    /// A family's natural Defence by level, and its hide's name.
    pub defence: Option<Ramp>,
    pub hide: Option<String>,
    /// A family's resistances in percent by damage type.
    #[serde(default, deserialize_with = "super::status::by_kind")]
    pub resist: Vec<(DamageTypeId, i32)>,
    /// What a family's creature is made of: one line per slot, tried in order as it spawns.
    #[serde(default)]
    pub slots: Vec<SlotLine>,
    /// The chance in percent by level that a piece is at least magic, and that it is rare.
    pub magic: Option<Ramp>,
    pub rare: Option<Ramp>,
    /// Its value by level in the weapon skill of what it wields.
    pub weapon_value: Option<Ramp>,
    /// Its value by level in the fighting style of a weapon and a shield (Sword and board),
    /// while it holds both.
    pub shield_value: Option<Ramp>,
    /// A family's own blow, its dice by the tier's formula (hollow armour's gauntlets); none:
    /// it wields what it fights with.
    pub attack: Option<BodyAttack>,
    /// The traits its types add to every animated type's (gauntlets: `opens-doors`).
    #[serde(default, deserialize_with = "super::Ref::<super::TraitDef>::names")]
    pub traits: Vec<String>,
    /// The words of its lesser and greater grade (the blades' "notched" and
    /// "keen"): with them its types are graded, without them never (the household things, the
    /// composites).
    pub grade_words: Option<[String; 2]>,
    /// A family's id (`animated_blade`): what populations, kill quests, and first kills name.
    #[serde(skip)]
    pub family: String,
}

impl Tier {
    /// Whether it is a family: one type per level, no bodies.
    pub fn is_family(&self) -> bool {
        !self.bodies
    }
}

/// A number by level L: nothing below `from`, else `base + per_level × (L − from)` rounded
/// down, at most `most`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ramp {
    #[serde(default)]
    pub from: u8,
    #[serde(default)]
    pub base: f64,
    #[serde(default)]
    pub per_level: f64,
    pub most: Option<f64>,
}

impl Ramp {
    /// Its value at level `level`.
    pub fn at(&self, level: u8) -> i32 {
        if level < self.from {
            return 0;
        }
        let v = self.base + self.per_level * f64::from(level - self.from);
        let v = self.most.map_or(v, |m| v.min(m));
        // A hair over, so that 0.1 × 30 is 3 and never 2.999….
        (v + 1e-9).floor() as i32
    }
}

/// One line of what a family's creature is made of: a piece for `slot`, drawn among the base
/// items of `classes`, by `chance` in percent; only for types of level `from` or more, and tried
/// `count` times (a ring for each hand: each further piece goes to a free slot of the kind
/// `slot` is, `fits`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotLine {
    pub slot: Ref<SlotDef>,
    pub classes: Vec<Ref<ItemClassDef>>,
    #[serde(default = "super::de::n_u8::<100>")]
    pub chance: u8,
    #[serde(default)]
    pub from: u8,
    #[serde(default = "super::de::n_u8::<1>")]
    pub count: u8,
}

/// A [`SlotLine`] resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The slot it fills first.
    pub slot: SlotId,
    /// The slots its pieces may go to, `slot` first: those of the kind it is when it is tried
    /// more than once (the ring slots), else `slot` alone.
    pub slots: Vec<SlotId>,
    pub classes: Vec<ItemClassId>,
    pub chance: u8,
    pub from: u8,
    pub count: u8,
}

/// A household body's blow, as its file writes it: its dice come from the tier's formula.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyAttack {
    pub damage_type: Ref<DamageTypeDef>,
    pub name: String,
    pub verb: String,
}

/// A household body (`data/animated/<id>.toml`): a real object and how it moves and hits.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodySpec {
    pub id: String,
    pub object: Ref<ObjectDef>,
    pub level: u8,
    pub rarity: Option<Ref<super::CreatureRarity>>,
    pub speed: Option<u32>,
    pub attack: BodyAttack,
    #[serde(default)]
    pub(super) on_hit: Vec<OnHitSpec>,
    pub name: Option<String>,
    pub plural: Option<String>,
    pub count: Option<[u32; 2]>,
    pub moves: Option<String>,
    pub dies: Option<String>,
    pub light: Option<Ref<LightPreset>>,
    /// Its burst, as a creature file's `[creature.burst]` (the lantern's death throes).
    pub(super) burst: Option<BurstSpec>,
}

impl super::table::Record for Body {
    type Id = usize;
    const KIND: &'static str = "animated body";
    fn id(&self) -> &str {
        &self.spec.id
    }
}

/// A household body, its object resolved.
#[derive(Clone, Debug)]
pub struct Body {
    pub spec: BodySpec,
    /// The object it is made of.
    pub object: ObjectId,
    /// How many of its object it is, least and most (a clatter of cutlery: 3 to 6).
    pub count: (u32, u32),
    /// The tier it is of.
    pub tier: usize,
    /// The file it came from.
    pub path: String,
}

/// What makes a creature type an animated one (`CreatureDef::animated`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimatedDef {
    /// Its tier, an index into [`Animated::tiers`].
    pub tier: usize,
    /// The first type of its family: a household type is its own.
    pub family: CreatureId,
    /// Its place in its family, 0 for the first (its level less the tier's least).
    pub member: u8,
    /// Its household body, an index into [`Animated::bodies`]; none in a family.
    pub body: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    drops: Drops,
    creature: Common,
    #[serde(default)]
    group: Vec<Group>,
    #[serde(default)]
    tier: Vec<Tier>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyFile {
    #[serde(default)]
    body: Vec<BodySpec>,
}

impl Animated {
    /// Reads `data/animated.toml` and the bodies of `data/animated/` (path order), checking them
    /// against the objects, materials, and lights loaded before.
    pub(super) fn parse(files: &ContentFiles, content: &Content) -> Result<Self, ContentError> {
        let bodies: Vec<(&str, &str)> = files
            .table("animated")
            .filter(|(p, _)| *p != RULES)
            .collect();
        let text = files.get(RULES)?;
        let err = |m: String| ContentError::new(RULES, m);
        let rules: RulesFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut lines = Vec::new();
        let mut tiers = rules.tier;
        for tier in &mut tiers {
            let [from, to] = tier.levels;
            if tier.bodies
                && (!tier.slots.is_empty() || tier.creature.is_some() || tier.attack.is_some())
            {
                return Err(err(format!(
                    "tier `{}`: a tier of bodies has no `creature`, `slots`, or `attack`",
                    tier.id
                )));
            }
            lines.push(if tier.is_family() {
                tier.family = format!("{ID_PREFIX}{}", tier.id);
                family_lines(tier, content).map_err(err)?
            } else {
                Vec::new()
            });
            // A family is numbered in a row of its levels, least first.
            if from > to {
                return Err(err(format!(
                    "tier `{}`: `levels` must be least first",
                    tier.id
                )));
            }
        }
        if tiers.iter().filter(|t| t.bodies).count() > 1 {
            return Err(err("one tier of bodies at most".into()));
        }
        let household = (tiers.iter()).position(|t| t.bodies);
        let mut out = Self {
            drops: rules.drops,
            creature: rules.creature,
            groups: rules.group,
            tiers,
            bodies: Table::default(),
            lines,
        };
        for (path, text) in bodies {
            let err = |m: String| ContentError::new(path, m);
            if super::campaign::of_path(path).is_some() {
                return Err(err("animated bodies are shared: data/animated/ only".into()));
            }
            let file: BodyFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            for spec in file.body {
                let tier = household.ok_or_else(|| err("no tier of bodies".into()))?;
                let body = out.resolve(spec, tier, path, content).map_err(err)?;
                out.bodies.push(path, body)?;
            }
        }
        Ok(out)
    }

    fn resolve(
        &self,
        spec: BodySpec,
        tier: usize,
        path: &str,
        content: &Content,
    ) -> Result<Body, String> {
        let id = &spec.id;
        let object = spec.object.id();
        let def = content.object(object);
        let count = match spec.count {
            None => (1, 1),
            Some([least, most]) if least >= 1 && least <= most && def.stackable => (least, most),
            Some(_) => {
                return Err(format!(
                    "body `{id}`: `count` is [least, most], 1 or more, of a stackable object"
                ));
            }
        };
        if spec.name.is_none() && spec.plural.is_some() {
            return Err(format!("body `{id}`: `plural` only with `name`"));
        }
        Ok(Body {
            spec,
            object,
            count,
            tier,
            path: path.to_string(),
        })
    }

    /// The creature types the tiers generate, tiers in file order: the bodies' in body order, a
    /// family's by level, least first. Each comes with the file it came from and what makes it
    /// animated (its family filled in once it is numbered). Their numbers are the tier's
    /// formulas at the type's level ([`Numbers`]).
    pub(super) fn specs(
        &self,
        content: &Content,
    ) -> Result<Vec<(String, CreatureSpec)>, ContentError> {
        let mut out = Vec::new();
        for (t, tier) in self.tiers.iter().enumerate() {
            if tier.is_family() {
                for level in tier.levels[0]..=tier.levels[1] {
                    let err = |m: String| {
                        ContentError::new(RULES, format!("tier `{}` at {level}: {m}", tier.id))
                    };
                    let spec = self.member(t, level, content).map_err(err)?;
                    out.push((RULES.to_string(), spec));
                }
                continue;
            }
            for (index, body) in self.bodies.iter().enumerate() {
                let err = |m: String| {
                    ContentError::new(&body.path, format!("body `{}`: {m}", body.spec.id))
                };
                let spec = self.spec(index, body, content).map_err(err)?;
                out.push((body.path.clone(), spec));
            }
        }
        Ok(out)
    }

    /// The type of family tier `t` at `level`: `animated_<tier>_<level>`.
    fn member(&self, t: usize, level: u8, content: &Content) -> Result<CreatureSpec, String> {
        let tier = &self.tiers[t];
        let numbers = Numbers::at(level, tier);
        let mut spec = self.common(tier, &numbers, level, content);
        spec.id = format!("{}_{level}", tier.family);
        spec.name = tier.creature.clone().unwrap_or_default();
        spec.glyph = tier.glyph.unwrap_or('?');
        spec.fg = tier.fg.as_deref().unwrap_or_default().parse()?;
        if let Some(speed) = tier.speed {
            let speed = speed.at(level);
            spec.speed = u32::try_from(speed).map_err(|_| format!("speed {speed} is below 0"))?;
        }
        spec.rarity.clone_from(&tier.rarity);
        if let Some(defence) = tier.defence.map(|d| d.at(level)).filter(|&d| d > 0) {
            let name = tier.hide.clone().unwrap_or_else(|| "edge".into());
            spec.natural = Some(Hide {
                defence,
                protection: 0,
                name,
                body: BodyKind::Hide,
            });
        }
        spec.resist.clone_from(&tier.resist);
        spec.dies = Some(tier.dies.clone());
        spec.traits.extend(tier.traits.iter().cloned());
        spec.grade_words.clone_from(&tier.grade_words);
        if let Some(blow) = &tier.attack {
            spec.attack = Some(natural_attack(numbers.dice, blow, Vec::new())?);
        }
        spec.animated = Some(AnimatedDef {
            tier: t,
            family: CreatureId(0),
            member: level - tier.levels[0],
            body: None,
        });
        Ok(spec)
    }

    /// What every generated type of `tier` at `level` holds: its weight, size, faction, tags,
    /// senses, footsteps, stats, hit points, level, experience, no blood, and its
    /// immunities.
    fn common(&self, tier: &Tier, numbers: &Numbers, level: u8, content: &Content) -> CreatureSpec {
        CreatureSpec {
            // It weighs what it is made of, which it carries: of its own, nothing to speak of.
            weight: 1,
            size: Some(tier.size),
            faction: self.creature.faction,
            traits: self.creature.traits.clone(),
            vision: Some(Ref::of(self.creature.vision)),
            sight: self.creature.sight,
            ears: Some(self.creature.ears),
            footsteps: tier.footsteps,
            stats: numbers.stats.clone(),
            base_hp: numbers.base_hp,
            level,
            xp: content.experience().guideline().xp(level),
            blood: Some("none".into()),
            immune: self.creature.immune.clone(),
            // Graded only where its tier names the words (the blades).
            grades: tier.grade_words.is_some(),
            ..CreatureSpec::default()
        }
    }

    /// The family `tier` belongs to, by its index; `None` for the tier of bodies.
    pub fn family_tier(&self, def: Option<&AnimatedDef>) -> Option<&Tier> {
        let tier = self.tiers.get(def?.tier)?;
        tier.is_family().then_some(tier)
    }

    /// The ids [`Animated::specs`] gives, in its order and each with its file, and the families'
    /// ids with their first members' (`animated_blade`, `animated_blade_5`): from the files
    /// alone, for the creatures' first pass ([`Content::name_creatures`]).
    fn names(files: &ContentFiles) -> Result<Names<'_>, ContentError> {
        let read = |path, text| {
            toml::from_str::<toml::Table>(text).map_err(|e| ContentError::new(path, e.to_string()))
        };
        let rows = |table: &toml::Table, key: &str| {
            let rows = table.get(key).and_then(toml::Value::as_array);
            rows.cloned().unwrap_or_default()
        };
        let text = |row: &toml::Value, key: &str| {
            (row.get(key)
                .and_then(toml::Value::as_str)
                .unwrap_or_default())
            .to_string()
        };
        let (mut ids, mut families) = (Vec::new(), Vec::new());
        for tier in rows(&read(RULES, files.get(RULES)?)?, "tier") {
            if tier.get("bodies").and_then(toml::Value::as_bool) == Some(true) {
                for (path, body) in files.table("animated").filter(|(p, _)| *p != RULES) {
                    for row in rows(&read(path, body)?, "body") {
                        ids.push((path, format!("{ID_PREFIX}{}", text(&row, "id"))));
                    }
                }
                continue;
            }
            let family = format!("{ID_PREFIX}{}", text(&tier, "id"));
            let levels = (tier.get("levels").and_then(toml::Value::as_array)).map(|l| {
                l.iter()
                    .filter_map(toml::Value::as_integer)
                    .collect::<Vec<_>>()
            });
            let Some(&[from, to]) = levels.as_deref() else {
                continue;
            };
            ids.extend((from..=to).map(|level| (RULES, format!("{family}_{level}"))));
            families.push((family.clone(), format!("{family}_{from}")));
        }
        Ok((ids, families))
    }

    fn spec(&self, index: usize, body: &Body, content: &Content) -> Result<CreatureSpec, String> {
        let tier = &self.tiers[body.tier];
        let object = content.object(body.object);
        let material = content.material(object.material());
        let group =
            (material.group.as_deref()).and_then(|g| self.groups.iter().find(|x| x.id == g));
        let level = body.spec.level;
        let numbers = Numbers::at(level, tier);
        let mut spec = self.common(tier, &numbers, level, content);
        spec.id = format!("{ID_PREFIX}{}", body.spec.id);
        spec.name = (body.spec.name.clone()).unwrap_or_else(|| format!("animated {}", object.name));
        spec.plural.clone_from(&body.spec.plural);
        spec.glyph = object.glyph;
        spec.fg = object.fg;
        if let Some(speed) = body.spec.speed {
            spec.speed = speed;
        }
        spec.rarity.clone_from(&body.spec.rarity);
        let blow = natural_attack(numbers.dice, &body.spec.attack, body.spec.on_hit.clone())?;
        spec.attack = Some(blow);
        if let Some(group) = group {
            if group.protection > 0 {
                spec.natural = Some(Hide {
                    defence: 0,
                    protection: group.protection,
                    name: material.name.clone(),
                    body: BodyKind::Hide,
                });
            }
            spec.resist.clone_from(&group.resist);
        }
        spec.light.clone_from(&body.spec.light);
        spec.burst.clone_from(&body.spec.burst);
        let dies = (body.spec.dies.as_deref())
            .or(group.map(|g| g.dies.as_str()))
            .unwrap_or(&tier.dies);
        spec.dies = Some(dies.to_string());
        spec.animated = Some(AnimatedDef {
            tier: body.tier,
            family: CreatureId(0),
            member: 0,
            body: Some(index),
        });
        Ok(spec)
    }

    /// The body of animated type `def`, if it has one.
    pub fn body_of(&self, def: Option<&AnimatedDef>) -> Option<&Body> {
        def.and_then(|a| self.bodies.get(a.body?))
    }
}

/// A generated type's one blow: `blow`'s name, verb, and damage type at `dice`, with `on_hit`.
fn natural_attack(
    dice: &str,
    blow: &BodyAttack,
    on_hit: Vec<OnHitSpec>,
) -> Result<NaturalAttacks, String> {
    Ok(NaturalAttacks(vec![NaturalAttackSpec {
        share: 0,
        armed: false,
        damage: dice.parse()?,
        damage_type: Kinds::one(blow.damage_type.id()),
        name: blow.name.clone(),
        verb: blow.verb.clone(),
        threat: None,
        crit: None,
        to_hit: 0,
        on_hit,
    }]))
}

/// The slot lines of family `tier`, resolved, after checking what a family must have: a
/// `creature` name, its glyph and colour, its slots and their classes, and a `shown_by` slot
/// among them.
fn family_lines(tier: &Tier, content: &Content) -> Result<Vec<Line>, String> {
    let id = &tier.id;
    if tier.creature.as_deref().is_none_or(str::is_empty) || tier.glyph.is_none() {
        return Err(format!(
            "tier `{id}`: a family needs `creature` and `glyph`"
        ));
    }
    if tier.fg.is_none() || tier.slots.is_empty() {
        return Err(format!("tier `{id}`: a family needs `fg` and `slots`"));
    }
    let mut lines = Vec::new();
    for line in &tier.slots {
        let slot = line.slot.id();
        let slot_name = &content.slot(slot).id;
        let classes: Vec<ItemClassId> = line.classes.iter().map(|c| c.id()).collect();
        // The draw indexes the classes.
        if classes.is_empty() {
            return Err(format!(
                "tier `{id}`: slot `{slot_name}`: `classes` is empty"
            ));
        }
        // Tried more than once, its pieces go to the slots of its slot's kind (`fits`).
        let kind = content.slot(slot).fits.clone();
        let mut slots = vec![slot];
        if line.count > 1 {
            slots.extend(
                // A creature's slots: never a class's own (the aristocrat's extra rings).
                (content.slots_for(None))
                    .map(|(s, _)| s)
                    .filter(|&s| s != slot && content.slot(s).fits == kind),
            );
            if slots.len() < usize::from(line.count) {
                return Err(format!(
                    "tier `{id}`: slot `{slot_name}`: `count` {} needs as many slots of its kind",
                    line.count
                ));
            }
        }
        lines.push(Line {
            slot,
            slots,
            classes,
            chance: line.chance,
            from: line.from,
            count: line.count,
        });
    }
    if let Some(shown) = tier.shown_by
        && !tier.slots.iter().any(|l| l.slot == shown)
    {
        return Err(format!(
            "tier `{id}`: `shown_by` names no slot of its `slots`"
        ));
    }
    Ok(lines)
}

impl Content {
    /// The first type of creature type `creature`'s family: the
    /// first of an animated tier's run of levels (`animated_blade_5` for every blade); any other
    /// type is its own.
    pub fn family(&self, creature: CreatureId) -> CreatureId {
        let def = self.creature(creature);
        if let Some(m) = def.mimic {
            return m.family;
        }
        def.animated.map_or(creature, |a| a.family)
    }

    /// The id first kills, kill quests, and the kill tally know creature type `creature` by:
    /// its family's (`animated_blade`), else its own. A first kill asks of a templated type's
    /// base; quests and the tally tell the two apart.
    pub fn family_key(&self, creature: CreatureId) -> &str {
        let def = self.creature(creature);
        if def.mimic.is_some() {
            return &self.mimics.family;
        }
        (self.animated.family_tier(def.animated.as_ref())).map_or(def.id.as_str(), |t| &t.family)
    }

    /// The levels of creature type `creature`'s family, least and most, if it is one (its
    /// members are numbered in a row from [`Content::family`]).
    pub fn family_levels(&self, creature: CreatureId) -> Option<(u8, u8)> {
        let def = self.creature(creature);
        if def.mimic.is_some() {
            return Some((self.mimics.levels[0], self.mimics.levels[1]));
        }
        (self.animated.family_tier(def.animated.as_ref())).map(|t| (t.levels[0], t.levels[1]))
    }

    /// Names every creature type before any is read (the id-only first pass): the shared
    /// files' rows, then the generated types (animated, then mimics) from their files alone, in
    /// the order [`Animated::specs`] and [`Mimics::specs`](super::mimic::Mimics::specs) give them,
    /// then each campaign's; and each family by its id (`animated_blade`) for its first member, so
    /// that populations and quests can name it (a creature file of that id is an error).
    pub(super) fn name_creatures(
        &mut self,
        files: &ContentFiles,
        table: &[Parsed],
    ) -> Result<(), ContentError> {
        let campaigns = |f: &Parsed| super::campaign::of_path(f.path).is_some();
        let at = table.iter().position(campaigns).unwrap_or(table.len());
        let (shared, campaigns) = table.split_at(at);
        self.creatures.name_rows(shared, "creature")?;
        let (animated, mut families) = Animated::names(files)?;
        let (mimics, mimic_family) = super::mimic::Mimics::names(files)?;
        for (path, id) in animated.into_iter().chain(mimics) {
            self.creatures.name(path, &id)?;
        }
        self.creatures.name_rows(campaigns, "creature")?;
        families.extend(mimic_family);
        for (family, first) in families {
            if self.creature_id(&family).is_some() {
                return Err(ContentError::new(
                    RULES,
                    format!("family `{family}`: a creature has that id"),
                ));
            }
            if let Some(id) = self.creature_id(&first) {
                self.creatures.alias(&family, id);
            }
        }
        Ok(())
    }
}

/// An animated type's numbers at level L by its tier (the undead roster's formulas, rounded
/// down part by part, Toughness and `base_hp` cut for levels 1 to 5, `starter.rs`): the wiki
/// prints them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    pub stats: BTreeMap<Stat, u8>,
    pub base_hp: u16,
    pub dice: &'static str,
}

impl Numbers {
    pub fn at(level: u8, tier: &Tier) -> Self {
        Self::of(level, &tier.stats, tier.hp_factor, tier.dice_steps)
    }

    /// The numbers at level L of a family that adds `more` to the base stats, has `hp_factor`
    /// on `base_hp`, and moves its dice `dice_steps` along the ladder (the mimics share them,
    /// `content/mimic.rs`).
    pub fn of(level: u8, more: &BTreeMap<Stat, i32>, hp_factor: f64, dice_steps: i32) -> Self {
        let l = i32::from(level);
        let base = [
            (Stat::Strength, 11 + 4 * l / 10),
            (Stat::Toughness, 12 + 4 * l / 10),
            (Stat::Dexterity, 10 + l / 4),
            (Stat::Willpower, 16 + 35 * l / 100),
            (Stat::Intelligence, 2),
            (Stat::Presence, 2),
        ];
        let stats = (base.into_iter())
            .map(|(stat, score)| {
                let mut score = i64::from(score + more.get(&stat).copied().unwrap_or(0));
                // The starters' cut on the hit points' part of the stats.
                if stat == Stat::Toughness {
                    score = starter::cut(score, level);
                }
                (stat, u8::try_from(score.clamp(1, 40)).unwrap_or(1))
            })
            .collect();
        // 2.5 × L × factor, the factor to a thousandth, cut for a starter.
        let factor = (hp_factor * 1000.0).round() as i64;
        let base_hp = starter::cut(25 * i64::from(level) * factor / 10_000, level);
        let base_hp = u16::try_from(base_hp).unwrap_or(u16::MAX);
        // The curve's target, in tenths: 2 + 0.55 L to L20, then 13 + 0.25 (L − 20).
        let target = if level <= 20 {
            20 + 55 * l / 10
        } else {
            130 + 25 * (l - 20) / 10
        };
        let nearest = (0..LADDER.len())
            .min_by_key(|&i| (i32::try_from(LADDER[i].1).unwrap_or(0) - target).abs())
            .unwrap_or(0);
        let last = i32::try_from(LADDER.len()).unwrap_or(1) - 1;
        let at = (i32::try_from(nearest).unwrap_or(0) + dice_steps).clamp(0, last);
        Self {
            stats,
            base_hp,
            dice: LADDER[usize::try_from(at).unwrap_or(0)].0,
        }
    }
}

// Tests: `content/animated_tests.rs`.
