//! Creatures made of a creature and templates (`data/templates/`, their `[template.creature]`):
//! "ogre" and "zombie" make `ogre+zombie`, a creature type as any other, with an id data, a dev
//! action, and an actor name it by.
//!
//! Every pair that fits is made once as the content loads, from the base's entry as written, by
//! the template's changes ([`Changes::lay`]), and is then read by the one loader every entry goes
//! through: a templated creature is checked as a written one is. Each creature made of such a type
//! holds its templates' talents too (`Actor::hold_for_life`), so what a template does to its
//! bearer's numbers it does as it does to a player's. A
//! creature has at most one template of each [`Layer`], laid in the layers' order, so there is
//! one type for a creature and its templates however it came by them ([`Content::with_template`]).
//!
//! They are numbered from [`FIRST`], after no other type, so one more creature file moves none of
//! them, and lists of the creature types ([`Content::creature_defs`]) do not hold them: no draw
//! brings one that no place names.

use super::animated::Numbers;
use super::creature::{BodyKind, Budge, CreatureSpec, NaturalAttackSpec, NaturalAttacks};
use super::gaze::GazeSpec;
use super::gear::GearLineSpec;
use super::object::kinds;
use super::status::OnHitSpec;
use super::summon::SummonSpec;
use super::table::Ref;
use super::throw::ThrowSpec;
use super::{
    ClassDef, Combat, Content, ContentError, CreatureDef, CreatureId, CreatureRarity, DamageTypeId,
    FactionDef, ObjectDef, SpellData, TalentDef, TalentId, Trait, TraitDef, VisionProfile,
};
use crate::alignment::Alignment;
use crate::color::Rgb;
use crate::damage::Kinds;
use crate::dice::Dice;
use crate::lang::MessageId;
use crate::object::Stack;
use crate::skills::MAX_VALUE;
use crate::stats::{AVERAGE, Stat, Stats};
use crate::talent::TalentMods;
use crate::time::GameTime;
use crate::{msg, rot};
use serde::Deserialize;
use serde::de::Error as _;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;

/// The number of the first templated creature type.
pub(super) const FIRST: u16 = 0x8000;

/// Joins the ids of a creature and its templates.
const JOIN: char = '+';

/// A template's layer; in the order they are laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// What it does among its people: the archer, the captain.
    Calling,
    /// What its forebears were: the half-elf, the infernal.
    Blood,
    /// How it is dead: the skeleton, the zombie, the wight.
    Undeath,
}

/// What is left of a body, which says how it rises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Remains {
    Flesh,
    /// The flesh has rotted.
    Bones,
}

/// What a templated creature type is made of.
#[derive(Clone, Debug)]
pub struct Layered {
    pub base: CreatureId,
    /// Its templates, in the layers' order.
    pub templates: Vec<TalentId>,
    /// The calling it rises by ([`Content::calling_of`]): its calling template's, or its people's
    /// own in place of that.
    pub(super) calling: Option<String>,
    /// Whose words its body is told with: the base's id.
    words: String,
    /// Whose words its natural attack is told with: the base's id, or `template.<id>` for one the
    /// template gave.
    attack_words: String,
    /// Whose first-sight line it has: the base's id, or `template.<id>` for one the template gave.
    sight_words: String,
    /// Whose words its throw is told with, likewise.
    throw_words: String,
    /// Whose words its summoning is told with, likewise.
    summon_words: String,
}

/// What a template makes of a creature's entry (`[template.creature]`,
/// `data/templates/README.toml`): what its kind is. What it does to its bearer (scores, eyes, what
/// it resists) are its talent effects, held by each creature of the type as by a player.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    pub name: String,
    /// The calling it gives, one of `data/callings/`: a class's shape, which the creature rises
    /// by ([`Content::calling_of`]). It, `levels`, and what follows to `gear` are the calling
    /// layer's.
    pub class: Option<String>,
    /// How many levels above its people's it stands.
    #[serde(default)]
    pub levels: u8,
    pub combat: Option<Combat>,
    pub range: Option<i32>,
    #[serde(default)]
    pub spells: Vec<Ref<SpellData>>,
    /// Added to the base's.
    #[serde(default)]
    pub mana: u16,
    pub loot: Option<u8>,
    pub racial_weapon: Option<Ref<ObjectDef>>,
    pub(super) throw: Option<ThrowSpec>,
    pub(super) summon: Option<SummonSpec>,
    /// Its gear, in place of the base's.
    #[serde(default)]
    pub(super) gear: Vec<GearLineSpec>,
    /// A corpse with this left of it rises with the template ([`Content::raised`]).
    pub raised_from: Option<Remains>,
    pub glyph: Option<char>,
    pub fg: Option<Rgb>,
    pub shine: Option<f32>,
    pub facets: Option<u8>,
    #[serde(default = "super::de::n_u32::<100>")]
    pub speed_percent: u32,
    pub speed_most: Option<u32>,
    #[serde(default = "super::de::n_u32::<100>")]
    pub weight_percent: u32,
    pub faction: Option<Ref<FactionDef>>,
    #[serde(default, deserialize_with = "Ref::<TraitDef>::names")]
    pub traits: Vec<String>,
    #[serde(default, deserialize_with = "Ref::<TraitDef>::names")]
    pub sheds: Vec<String>,
    /// The bodies whose natural armour it takes from the base ([`BodyKind`]).
    #[serde(default)]
    pub sheds_armour: Vec<BodyKind>,
    pub alignment: Option<Alignment>,
    pub sight: Option<i32>,
    #[serde(default)]
    pub scores: BTreeMap<Stat, u8>,
    pub blood: Option<String>,
    pub bare_attack: Option<BareAttack>,
    #[serde(default)]
    pub(super) on_hit: Vec<OnHitSpec>,
    pub(super) gaze: Option<GazeSpec>,
    pub rarity: Option<Ref<CreatureRarity>>,
    /// Whether it may be drawn where the base may not ([`CreatureDef::stray`]).
    pub stray: Option<bool>,
    #[serde(default)]
    pub dread: bool,
    pub first_sight: Option<String>,
}

/// The natural attack of a body that has none of its own; its damage is its level's, the undead
/// roster's ([`Numbers`]).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BareAttack {
    #[serde(deserialize_with = "kinds")]
    pub damage_type: Kinds,
    pub name: String,
    pub verb: String,
    /// Struck beside a wielded weapon too ([`NaturalAttackSpec`]).
    #[serde(default)]
    pub armed: bool,
}

/// A calling a people takes: a template of the `calling` layer by its id, or a table of its `id`
/// and what is this people's own in place of the template's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CallingSpec {
    #[serde(deserialize_with = "Ref::<TalentDef>::name")]
    id: String,
    class: Option<String>,
    levels: Option<NonZeroU8>,
    weight_percent: Option<u32>,
    #[serde(default)]
    scores: BTreeMap<Stat, u8>,
    spells: Option<Vec<Ref<SpellData>>>,
    racial_weapon: Option<Ref<ObjectDef>>,
    gear: Option<Vec<GearLineSpec>>,
}

impl CallingSpec {
    /// Reads a list of them, each by its shape.
    pub(super) fn list<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Self>, D::Error> {
        let read = |value| match value {
            toml::Value::String(id) => {
                toml::Value::Table([("id".to_string(), id.into())].into_iter().collect())
            }
            table => table,
        };
        (Vec::<toml::Value>::deserialize(d)?.into_iter())
            .map(|value| read(value).try_into().map_err(D::Error::custom))
            .collect()
    }

    /// `changes`, its template's, as they are for this people.
    fn over(&self, changes: &Changes) -> Changes {
        let mut own = changes.clone();
        own.class = self.class.clone().or(own.class);
        own.levels = self.levels.map_or(own.levels, NonZeroU8::get);
        own.weight_percent = self.weight_percent.unwrap_or(own.weight_percent);
        own.scores.extend(&self.scores);
        if let Some(spells) = &self.spells {
            own.spells.clone_from(spells);
        }
        own.racial_weapon = self.racial_weapon.or(own.racial_weapon);
        if let Some(gear) = &self.gear {
            own.gear.clone_from(gear);
        }
        own
    }
}

impl Changes {
    /// What the changes refuse to be, beyond what their fields' types do.
    pub(super) fn check(&self, layer: Layer, content: &Content) -> Result<(), String> {
        if self.name.matches("{}").count() != 1 {
            return Err("creature: `name` holds the creature's own name once, as `{}`".into());
        }
        // What a calling gives comes with the levels above its people's.
        if self.class.is_some() != (layer == Layer::Calling)
            || self.class.is_some() != (self.levels > 0)
        {
            return Err("creature: a `calling` has a `class` and `levels`, no other layer".into());
        }
        match &self.class {
            Some(class) if content.callings.named(class).is_none() => Err(format!(
                "creature: `class`: no calling `{class}` in data/callings/"
            )),
            _ => Ok(()),
        }
    }

    /// Lays the changes over `spec`, a creature's entry.
    fn lay(&self, spec: &mut CreatureSpec, content: &Content) -> Result<(), String> {
        spec.name = self.name.replace("{}", &spec.name);
        spec.plural = None;
        spec.glyph = self.glyph.unwrap_or(spec.glyph);
        spec.fg = self.fg.unwrap_or(spec.fg);
        spec.shine = self.shine.unwrap_or(spec.shine);
        spec.facets = self.facets.unwrap_or(spec.facets);
        spec.speed =
            (spec.speed * self.speed_percent / 100).min(self.speed_most.unwrap_or(u32::MAX));
        spec.weight = (spec.weight * self.weight_percent / 100).max(1);
        if let Some(faction) = self.faction {
            spec.faction = Some(faction);
            spec.factions.clear();
        }
        spec.alignment = self.alignment.unwrap_or(spec.alignment);
        spec.sight = self.sight.unwrap_or(spec.sight);
        spec.blood = self.blood.clone().or(spec.blood.take());
        if let (None, Some(bare)) = (&spec.attack, &self.bare_attack) {
            spec.attack = Some(NaturalAttacks(vec![bare.at(spec.level)?]));
        }
        if let Some(first) = spec.attack.as_mut().and_then(|a| a.0.first_mut()) {
            first.on_hit.extend(self.on_hit.iter().cloned());
        }
        spec.gaze = self.gaze.clone().or(spec.gaze.take());
        spec.rarity = self.rarity.or(spec.rarity);
        spec.stray = self.stray.unwrap_or(spec.stray);
        spec.dread |= self.dread;
        spec.first_sight = self.first_sight.clone().or(spec.first_sight.take());
        spec.traits.retain(|t| !self.sheds.contains(t));
        (spec.natural).take_if(|h| self.sheds_armour.contains(&h.body));
        for t in &self.traits {
            if !spec.traits.contains(t) {
                spec.traits.push(t.clone());
            }
        }
        if let Some(class) = self.class.as_ref().and_then(|c| content.callings.named(c)) {
            self.call(class, spec, content)?;
        }
        spec.stats.extend(&self.scores);
        // What the body is now decides what it can still do.
        let now = content.traits.whole(&spec.traits);
        if now.has(Trait::Mindless) {
            spec.forget();
        }
        if !now.has(Trait::Breathing) {
            spec.breath = None;
            spec.combat = match spec.combat {
                Combat::Dragon => Combat::Melee,
                other => other,
            };
        }
        if now.has(Trait::Lifeless) {
            // Its wounds close no faster, it is worded as the dead are, no living thing comes of
            // it, and what it leaves is the base's corpse, long rotten ([`Content::corpse_of`]).
            (spec.regen, spec.grade_words, spec.on_eat) = (100, None, None);
            (spec.splits, spec.dies_into) = (None, None);
        }
        if now.has(Trait::NoCorpse) {
            spec.drops.clear();
        }
        Ok(())
    }
}

impl Changes {
    /// Gives `spec` calling `class` as a new character is given their class: its dice at their
    /// average, added to what the people have. The levels it stands higher come to each creature
    /// of the type as it is made ([`Content::born_level`]).
    fn call(
        &self,
        class: &ClassDef,
        spec: &mut CreatureSpec,
        content: &Content,
    ) -> Result<(), String> {
        let guideline = content.experience().guideline();
        let level = spec.level.saturating_add(self.levels);
        spec.xp += guideline.xp(level).saturating_sub(guideline.xp(spec.level));
        spec.level = level;
        let average = |dice: Dice| (dice.min() + dice.max()) / 2;
        let known =
            |value: u16, dice| (i32::from(value) + average(dice)).clamp(0, MAX_VALUE.into()) as u16;
        for stat in Stat::ALL {
            let score = spec.stats.entry(stat).or_insert(AVERAGE);
            *score = crate::stats::adjusted(*score, average(class.stats[stat]));
        }
        for &(id, dice) in &class.skills {
            let value = spec.skills.entry(Ref::of(id)).or_insert(0);
            *value = known(*value, dice);
        }
        spec.racial_weapon = self.racial_weapon.or(spec.racial_weapon);
        let own = spec
            .racial_weapon
            .and_then(|w| content.object(w.id()).skill);
        let attack = match (class.attack_skill, own) {
            (Some(_), None) => return Err("its calling's `attack` needs a `racial_weapon`".into()),
            (dice, own) => own.zip(dice),
        };
        let weapons = &mut spec.weapon_skills.0;
        for &(id, dice) in (class.weapon_skills.iter().chain(&class.styles)).chain(&attack) {
            match weapons.iter_mut().find(|(known, _)| *known == id) {
                Some((_, value)) => *value = known(*value, dice),
                None => weapons.push((id, known(0, dice))),
            }
        }
        spec.combat = self.combat.unwrap_or(spec.combat);
        spec.range = self.range.or(spec.range);
        spec.spells.extend(&self.spells);
        spec.mana += self.mana;
        spec.loot = self.loot.unwrap_or(spec.loot);
        spec.throw = self.throw.clone().or(spec.throw.take());
        spec.summon = self.summon.clone().or(spec.summon.take());
        spec.gear.clone_from(&self.gear);
        // Its people's torch goes with their arms.
        spec.light.take_if(|_| spec.torch.take().is_some());
        Ok(())
    }
}

impl BareAttack {
    fn at(&self, level: u8) -> Result<NaturalAttackSpec, String> {
        Ok(NaturalAttackSpec {
            damage: Numbers::of(level, &BTreeMap::new(), 1.0, 0).dice.parse()?,
            share: 0,
            armed: self.armed,
            damage_type: self.damage_type,
            name: self.name.clone(),
            verb: self.verb.clone(),
            threat: None,
            crit: None,
            to_hit: 0,
            on_hit: Vec::new(),
        })
    }
}

impl CreatureSpec {
    /// Takes away all a mindless body cannot do: skills, spells, arms and how to use them, every
    /// trick and habit of a mind. What the body itself does (its natural attacks, its hide) stays.
    /// It names every field, so that a new one does not compile until it is put with the body's or
    /// the mind's (or taken by [`Changes::lay`] from what does not breathe or live).
    fn forget(&mut self) {
        #[rustfmt::skip] // One name a line would be eighty lines.
        let Self {
            // The body's.
            id: _, name: _, plural: _, glyph: _, fg: _, glow: _, shine: _, facets: _, blood: _,
            size: _, weight: _, speed: _, footsteps: _, sight: _, vision: _, ears: _, natural: _,
            wall_defence: _, unburdened: _, faction: _, factions: _, traits: _,
            alignment: _, stats: _, potential: _, base_hp: _, regen: _, level: _, xp: _,
            xp_percent: _, callings: _, unique: _, stray: _, rarity: _, dread: _, grades: _, grade_words: _,
            attack: _, attack_cost: _, breath: _, burst: _, innate: _, splits: _, dies_into: _,
            corrodes: _, resist: _, immune: _, drops: _, drops_from_tags: _, on_eat: _,
            training: _, animated: _, mimic: _, family: _, rank: _, ranked: _, race: _, music: _,
            // The mind's.
            combat, range, mana, loot, sneak, skills, spells, powers, weapon_skills, gear,
            leavings, area_cooldown, racial_weapon, throw, summon, steals, blinks, fades,
            spins, gaze, aura, cry, performs, nose, first_sight, depart, dies, budge, torch, light,
        } = self;
        if matches!(combat, Combat::Ranged | Combat::Caster) {
            *combat = Combat::Melee;
        }
        if torch.take().is_some() {
            *light = None;
        }
        (*range, *mana, *loot, *sneak) = (None, 0, 0, 0);
        skills.clear();
        spells.clear();
        powers.clear();
        weapon_skills.0.clear();
        gear.clear();
        leavings.clear();
        (*area_cooldown, *racial_weapon) = (None, None);
        (*throw, *summon, *steals) = (None, None, None);
        (*blinks, *fades, *spins) = (None, None, None);
        (*gaze, *aura, *cry) = (None, None, None);
        (*performs, *nose) = (None, None);
        (*first_sight, *depart, *dies) = (None, None, None);
        // It keeps no post.
        *budge = Budge::default();
    }
}

/// A templated creature's entry, with what it is made of.
pub(super) struct Made {
    /// The place of its base's entry.
    pub base: usize,
    pub spec: CreatureSpec,
    pub layered: Layered,
}

impl Content {
    /// The entries of `specs`, the creature types as written, with every template that fits, in
    /// the base's order: one after another for each layer, over what the layers below made.
    /// A unique character is one of its kind, a named one (the player's follower) and a target
    /// dummy too: none is made of them.
    pub(super) fn layered_specs(
        &self,
        specs: &[(&str, CreatureSpec)],
    ) -> Result<Vec<Made>, String> {
        let mut templates: Vec<_> = (self.templates.iter())
            .filter_map(|t| Some((t, t.creature.as_ref()?)))
            .collect();
        templates.sort_by_key(|(t, _)| t.layer);
        let mut all = Vec::new();
        for (i, (_, spec)) in specs.iter().enumerate() {
            if spec.unique
                || spec.id == "player"
                || spec.training.is_some()
                || super::is_proper(&spec.name)
            {
                continue;
            }
            let words = spec.ranked.as_ref().map_or(&spec.id, |r| &r.of);
            let mut made: Vec<Made> = Vec::new();
            for (template, changes) in &templates {
                let mut more = Vec::new();
                let below = (made.iter())
                    .filter(|m| {
                        let last = m.layered.templates.last();
                        last.is_none_or(|&t| self.templates.layer(t) < Some(template.layer))
                    })
                    .map(|m| (&m.spec, Some(&m.layered)));
                for (under, layered) in [(spec, None)].into_iter().chain(below) {
                    // An attack struck beside a weapon is a body's only one of its own.
                    let bites = under.attack.is_some()
                        && changes.bare_attack.as_ref().is_some_and(|b| b.armed);
                    let called = under.callings.iter().find(|c| c.id == template.id);
                    let takes = match template.layer {
                        Layer::Calling => called.is_some(),
                        _ => {
                            let traits = self.traits.whole(&under.traits);
                            template.fits(|t| traits.has(t))
                        }
                    };
                    if bites || !takes {
                        continue;
                    }
                    let mut layered = layered.cloned().unwrap_or_else(|| Layered {
                        base: CreatureId(i as u16),
                        templates: Vec::new(),
                        calling: None,
                        words: words.clone(),
                        attack_words: words.clone(),
                        sight_words: words.clone(),
                        throw_words: words.clone(),
                        summon_words: words.clone(),
                    });
                    if under.attack.is_none() && changes.bare_attack.is_some() {
                        layered.attack_words = format!("template.{}", template.id);
                    }
                    if changes.first_sight.is_some() {
                        layered.sight_words = format!("template.{}", template.id);
                    }
                    if changes.throw.is_some() {
                        layered.throw_words = format!("template.{}", template.id);
                    }
                    if changes.summon.is_some() {
                        layered.summon_words = format!("template.{}", template.id);
                    }
                    layered.templates.push(template.talent);
                    let mut spec = under.clone();
                    // Kills of the dead and the living are told apart.
                    spec.family = None;
                    spec.id = format!("{}{JOIN}{}", spec.id, template.id);
                    let own = called.map(|c| c.over(changes));
                    let changes = own.as_ref().unwrap_or(changes);
                    layered.calling = changes.class.clone().or(layered.calling);
                    (changes.check(template.layer, self))
                        .and_then(|()| changes.lay(&mut spec, self))
                        .map_err(|m| format!("creature `{}`: {m}", spec.id))?;
                    more.push(Made {
                        base: i,
                        spec,
                        layered,
                    });
                }
                made.extend(more);
            }
            all.extend(made);
        }
        Ok(all)
    }

    /// Creature type `id`.
    #[inline]
    pub fn creature(&self, id: CreatureId) -> &CreatureDef {
        match id.0.checked_sub(FIRST) {
            Some(i) => &self.layered[usize::from(i)],
            None => self.creatures.at(id),
        }
    }

    /// Whether creature type `id` is in this content (a guard for loaded saves).
    pub(crate) fn has_creature(&self, id: CreatureId) -> bool {
        match id.0.checked_sub(FIRST) {
            Some(i) => usize::from(i) < self.layered.len(),
            None => usize::from(id.0) < self.creatures.len(),
        }
    }

    /// The templated creature types, each with its id.
    pub fn layered_creatures(&self) -> impl Iterator<Item = (CreatureId, &CreatureDef)> {
        (FIRST..).map(CreatureId).zip(&self.layered)
    }

    /// Creature type `creature` given template `template` (a template's id) as well: the type it
    /// becomes, the same whichever of its templates it was given first. `None` where the template
    /// does not fit it, or it has one of that layer already.
    pub fn with_template(&self, creature: CreatureId, template: &str) -> Option<CreatureId> {
        let new = self.templates.template(self.talents.id(template)?)?;
        let mut templates = vec![new];
        let layered = self.creature(creature).layered.as_ref();
        templates.extend(
            (layered.iter())
                .flat_map(|l| &l.templates)
                .filter_map(|&t| self.templates.template(t)),
        );
        templates.sort_by_key(|t| t.layer);
        let base = self.creature(layered.map_or(creature, |l| l.base));
        let ids = templates.iter().map(|t| t.id.as_str());
        let name = std::iter::once(base.id.as_str()).chain(ids);
        self.creature_id(&name.collect::<Vec<_>>().join(&JOIN.to_string()))
    }

    /// What `corpse` rises as at `now`, whatever raises it: the creature it was the corpse of,
    /// with the template for what is left of it. The corpse alone decides: what a zombie leaves
    /// is long rotten, so its bones rise in their turn, and bones leave nothing. `Err`: what the
    /// player is told of a body the template does not fit.
    pub fn raised(&self, corpse: &Stack, now: GameTime) -> Result<CreatureId, MessageId> {
        let body = self
            .object(corpse.object)
            .corpse
            .ok_or(msg::magic::IT_WILL_NOT_RISE)?;
        let left = match rot::stage(self, corpse, now) {
            Some(stage) if stage.is_rotten() => Remains::Bones,
            _ => Remains::Flesh,
        };
        (self.templates.iter())
            .find(|t| {
                t.creature
                    .as_ref()
                    .is_some_and(|c| c.raised_from == Some(left))
            })
            .and_then(|t| self.with_template(body, &t.id))
            .ok_or(if !self.kind_has(body, Trait::Breathing) {
                msg::magic::IT_DREW_NO_BREATH
            } else if left == Remains::Bones && self.kind_has(body, Trait::Boneless) {
                msg::magic::IT_HAS_NO_BONES
            } else {
                msg::magic::IT_WILL_NOT_RISE
            })
    }

    /// What the templates type `def` is made of give each creature of it, summed: what a rule adds
    /// that asks a type, not an actor holding them.
    pub fn given(&self, def: &CreatureDef) -> TalentMods {
        let templates = def.layered.iter().flat_map(|l| &l.templates);
        let effects = templates.flat_map(|&t| self.talents.get(t).effects.iter().cloned());
        TalentMods::of(self, effects)
    }

    /// The scores a creature of type `def` is made with.
    pub fn born_stats(&self, def: &CreatureDef) -> Stats {
        let mut stats = def.stats;
        for (stat, by) in self.given(def).vigour.stats.iter() {
            stats.gift(stat, by);
        }
        stats
    }

    /// What a creature of type `def` is made resisting, in percent per kind: its own, its people's,
    /// and its talents' added up.
    pub fn born_resist(&self, def: &CreatureDef) -> Vec<(DamageTypeId, i32)> {
        let given = self.given(def).defence.resist;
        let given = given
            .iter()
            .filter_map(|(k, by)| Some((self.damage_type_id(k)?, *by)));
        let race = def.race.as_deref().and_then(|race| self.race(race));
        let people = race.map_or(&[][..], |r| &r.resist[..]);
        let mut total: Vec<(DamageTypeId, i32)> = Vec::new();
        for (kind, percent) in def.resist.iter().chain(people).copied().chain(given) {
            match total.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, sum)) => *sum += percent,
                None => total.push((kind, percent)),
            }
        }
        total
    }

    /// The damage kinds that never hurt a creature of type `def` as it is made.
    pub fn born_immune(&self, def: &CreatureDef) -> Vec<DamageTypeId> {
        let given = self.given(def).vigour.immune_kinds;
        def.immune_kinds.iter().copied().chain(given).collect()
    }

    /// The eyes a creature of type `def` is made with.
    pub fn born_vision(&self, def: &CreatureDef) -> &VisionProfile {
        &self.vision_profiles()[(self.given(def).senses.vision).unwrap_or(self.vision_of(def))]
    }

    /// The types that are their base with a calling and no more, which its people's entry names
    /// (`callings`): met wherever a written type of its traits is.
    pub fn called(&self) -> impl Iterator<Item = CreatureId> + '_ {
        let calling = |t| (self.templates.template(t)).is_some_and(|t| t.layer == Layer::Calling);
        (self.layered_creatures())
            .filter(move |(_, c)| {
                (c.layered.as_ref()).is_some_and(|l| l.templates.iter().all(|&t| calling(t)))
            })
            .map(|(id, _)| id)
    }

    /// The templated types that live in a branch of campaign `campaign`'s runs, and those of
    /// [`Content::called`], in id order.
    pub(super) fn layered_in(&self, campaign: Option<&str>) -> BTreeSet<CreatureId> {
        (self.branches_of(campaign))
            .filter_map(|b| self.dungeon(b))
            .flat_map(|d| d.plans().filter_map(|p| p.spawning.as_ref()))
            .flat_map(|s| s.population.iter().copied())
            .filter(|&c| self.creature(c).layered.is_some())
            .chain(self.called())
            .collect()
    }

    /// Every creature type, the templated too, for a step of the load that resolves them.
    pub(super) fn every_creature(&self) -> impl Iterator<Item = &CreatureDef> {
        self.creatures.iter().chain(&self.layered)
    }

    pub(super) fn every_creature_mut(&mut self) -> impl Iterator<Item = &mut CreatureDef> {
        self.creatures.iter_mut().chain(&mut self.layered)
    }

    /// An error about `c`, in the file it came from: a templated one's, its base's.
    pub(super) fn creature_err(&self, c: &CreatureDef, m: impl std::fmt::Display) -> ContentError {
        let written = c.layered.as_ref().map(|l| l.base);
        let id = written.or_else(|| self.creatures.id(&c.id));
        let file = self.creatures.file(id.expect("a row of the table"));
        ContentError::new(file, format!("creature `{}`: {m}", c.id))
    }
}

impl CreatureDef {
    /// The id its body's words are found by: its own, its base's, or that of the entry whose rank
    /// it is.
    pub fn words(&self) -> &str {
        let own = self.ranked.as_ref().map_or(&self.id, |r| &r.of);
        self.layered.as_ref().map_or(own, |l| &l.words)
    }

    /// The id its natural attacks' words are found by ([`CreatureDef::words`]), or the
    /// template's that gave it one.
    pub fn attack_words(&self) -> &str {
        (self.layered.as_ref()).map_or(self.words(), |l| &l.attack_words)
    }

    /// The id its first-sight line is found by, as [`CreatureDef::attack_words`].
    pub fn sight_words(&self) -> &str {
        (self.layered.as_ref()).map_or(self.words(), |l| &l.sight_words)
    }

    /// The id its throw's words are found by, as [`CreatureDef::attack_words`].
    pub fn throw_words(&self) -> &str {
        (self.layered.as_ref()).map_or(self.words(), |l| &l.throw_words)
    }

    /// The id its summoning's words are found by, as [`CreatureDef::attack_words`].
    pub fn summon_words(&self) -> &str {
        (self.layered.as_ref()).map_or(self.words(), |l| &l.summon_words)
    }
}

#[cfg(test)]
#[path = "layered_tests.rs"]
mod tests;
