//! Loading creature types and what hangs on them: factions, gear, throws, summons, and drops.

use super::aura::touch_key;
use super::burst::BurstSpec;
use super::parsed::{Parsed, read_rows};
use super::power::PowerSpec;
use super::table::Ref;
use super::{
    COMMON, Combat, Content, ContentError, ContentFiles, CreatureId, Dates, FactionId, Factions,
    PLAYER_FACTION, Trait, animated, aura, campaign, creature, creature_spells, drops, faction,
    gear, layered, mimic, summon, unseen, validate::check_glow, weapon_skill,
};
use crate::dice::Dice;
use crate::lang::{Line, Template};
use crate::noise::MAX_LOUDNESS;
use crate::stats::Stats;
use crate::weapon_skills::WeaponSkills;
use serde::Deserialize;

impl Content {
    /// The creature table: `data/creatures.toml` and `data/creatures/*.toml`, numbered in path
    /// order (the single file first); required, with a `player`.
    pub(super) fn load_creatures(
        &mut self,
        files: &ContentFiles,
        table: Vec<Parsed>,
    ) -> Result<(), ContentError> {
        let Some(first_file) = table.first().map(|f| f.path) else {
            return Err(ContentError::new("data/creatures.toml", "file is missing"));
        };
        // Animated types after the shared files, before every campaign's (docs/dev/creatures.md),
        // each named by its body's file; then the mimics.
        let generated = self.animated.specs(self)?;
        let file = |p: &str| (files.table("animated").map(|(q, _)| q)).find(|q| *q == p);
        let generated =
            (generated.into_iter()).map(|(p, spec)| (file(&p).unwrap_or(animated::RULES), spec));
        let mimics = self.mimics.specs(self)?;
        let generated: Vec<_> = generated
            .chain(mimics.into_iter().map(|spec| (mimic::RULES, spec)))
            .collect();
        // Every type was named in the first pass ([`Content::name_creatures`]).
        let shared = |p: &&str| campaign::of_path(p).is_none();
        let mut specs = Vec::with_capacity(table.len());
        for file in table {
            let path = file.path;
            for entry in file.read::<CreatureFile>()?.creature {
                self.add_with_ranks(path, entry, &mut specs)?;
            }
        }
        let at = (specs.iter().position(|(p, _)| !shared(p))).unwrap_or(specs.len());
        specs.splice(at..at, generated);
        // The templated types after them all, read as they are.
        let own = specs.len();
        let layered =
            (self.layered_specs(&specs)).map_err(|m| ContentError::new("data/templates/", m))?;
        let mut made_of = Vec::new();
        for made in layered {
            let id = CreatureId(layered::FIRST + made_of.len() as u16);
            self.creatures.alias(&made.spec.id, id);
            made_of.push(made.layered);
            specs.push((specs[made.base].0, made.spec));
        }
        let mut made_of = made_of.into_iter();
        for (i, (path, mut spec)) in specs.into_iter().enumerate() {
            let err = |m: String| ContentError::new(path, m);
            let traits = self.traits.whole(&spec.traits);
            if spec.wall_defence != 0 && !traits.has(Trait::Incorporeal) {
                return Err(err(format!(
                    "creature `{}`: `wall_defence` is an `incorporeal` type's",
                    spec.id
                )));
            }
            let (no_corpse, everlasting) =
                (traits.has(Trait::NoCorpse), traits.has(Trait::Everlasting));
            if spec.plural.is_none() {
                spec.plural = Some(self.plural(&spec.name));
            }
            // A lineage (the half-elf) is its race with a template, which its creatures would lack.
            if let Some(race) = &spec.race
                && self.race(race).is_some_and(|r| r.lineage.is_some())
            {
                return Err(err(format!(
                    "creature `{}`: race `{race}` is a lineage, no people",
                    spec.id
                )));
            }
            // A creature of speed 0 never gains the energy to act, and the scheduler would wait
            // on it for ever.
            if spec.speed == 0 {
                return Err(err(format!("creature `{}`: speed 0", spec.id)));
            }
            if !(0.0..=1.0).contains(&spec.shine) {
                return Err(err(format!("creature `{}`: `shine` is 0 to 1", spec.id)));
            }
            if spec.facets == 0 {
                return Err(err(format!(
                    "creature `{}`: `facets` is at least 1",
                    spec.id
                )));
            }
            if let Some(p) = &spec.performs
                && !(1..=MAX_LOUDNESS).contains(&p.loudness)
            {
                return Err(err(format!(
                    "creature `{}`: `performs` has a `loudness` of 1 to {MAX_LOUDNESS}",
                    spec.id
                )));
            }
            check_glow(path, "creature", &spec.id, spec.glow, 0.0)?;
            if let Some(missing) = spec.leavings.iter().find(|l| self.leaving(**l).is_none()) {
                return Err(err(format!(
                    "creature `{}`: leaving `{}` needs its terrain or object",
                    spec.id,
                    missing.id()
                )));
            }
            if spec.weight == 0 {
                let id = &spec.id;
                return Err(err(format!(
                    "creature `{id}`: `weight` must be 1 gram or more"
                )));
            }
            let has_stats = !spec.stats.is_empty() || !spec.potential.is_empty();
            if spec.id == "player" && (has_stats || spec.base_hp != 0 || spec.mana != 0) {
                return Err(err(
                    "creature `player`: the player's stats, hit points, and mana come from the \
                     scenario (`stats`, `potential`, `hp`, and `mana` in scenarios/*.toml)"
                        .into(),
                ));
            }
            if spec.id == "player" && !spec.skills.is_empty() {
                return Err(err(
                    "creature `player`: the player's skills come from their race and class".into(),
                ));
            }
            if spec.id == "player" && !spec.weapon_skills.0.is_empty() {
                return Err(err(
                    "creature `player`: the player's weapon skills come from their race and class"
                        .into(),
                ));
            }
            let values: Vec<_> = (spec.weapon_skills.0.iter())
                .map(|&(id, value)| (id, Dice::fixed(i32::from(value))))
                .collect();
            let skills = (spec.skills.iter())
                .map(|(s, &v)| (self.skill(s.id()).id.as_str(), Dice::fixed(v.into())));
            (self.skill_rolls().check_start(skills))
                .map_err(|m| err(format!("creature `{}`: skills: {m}", spec.id)))?;
            let values = (self.weapon_skills.starting_values(
                &values,
                weapon_skill::Ranked::Any,
                self.skill_rolls(),
            ))
            .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let values = values.iter().map(|&(id, dice)| (id, dice.max() as u16));
            let weapon_skills = WeaponSkills::from_values(values);
            // One natural attack or several, each struck in turn (`[[creature.attack]]`).
            let written = spec.attack.as_ref().map_or(&[][..], |a| a.0.as_slice());
            let mut attacks = Vec::new();
            for a in written {
                let attack = a
                    .clone()
                    .resolve(self)
                    .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
                attacks.push(attack);
            }
            let powers = PowerSpec::all(std::mem::take(&mut spec.powers), &spec.id)
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let mut attacks = attacks.into_iter();
            let mut attack = attacks.next();
            let mut more_attacks: Vec<_> = attacks.collect();
            let mut breath = (spec.breath.as_ref())
                .map(|b| b.resolve(self))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let mut gaze = (spec.gaze.as_ref())
                .map(|g| g.resolve(self))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let burst = spec.burst.as_ref().map(BurstSpec::resolve);
            let steals = (spec.steals.as_ref())
                .map(|t| t.resolve(self))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let blinks = (spec.blinks.as_ref())
                .map(|b| b.resolve(self))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let spins = (spec.spins.as_ref())
                .map(|s| s.resolve(self))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let fades = (spec.fades.map(|f| unseen::fading(self, f.cooldown)))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let mut throw = (spec.throw.clone())
                .map(|t| t.resolve(self))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            if let Some(class) = spec
                .class
                .as_ref()
                .filter(|c| self.callings.named(c).is_none())
            {
                let id = &spec.id;
                return Err(err(format!(
                    "creature `{id}`: `class`: no calling `{class}` in data/callings/"
                )));
            }
            let stats = Stats::from_data(&spec.stats, &spec.potential)
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let size = spec.size.map(Ref::id);
            // `common` is required (`creature_rarity::parse`).
            let rarity = (spec.rarity.map(Ref::id))
                .or_else(|| self.creature_rarities.id(COMMON))
                .unwrap_or_default();
            let blood = creature::blood(spec.blood.as_deref())
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let (mut immune, immune_kinds) = creature::immunities(self, &spec.immune)
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            if traits.has(Trait::Unyielding) {
                let hinder = self.status_defs().iter().filter(|s| s.hinders());
                immune.extend(hinder.filter_map(|s| self.status_id(&s.id)));
            }
            let family = (spec.family.as_deref())
                .map(|family| self.join_family(family, spec.level))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            // A rider with no check of its own takes its status's at this level.
            let riders = (attack.iter_mut().chain(&mut more_attacks))
                .flat_map(|a| &mut a.on_hit)
                .chain(gaze.iter_mut().flat_map(|g| &mut g.riders))
                .chain(breath.iter_mut().flat_map(|b| &mut b.riders))
                .chain(throw.iter_mut().flat_map(|t| &mut t.attack.on_hit));
            super::status::rider_checks(self, spec.level, riders);
            let riders = (attack.iter().chain(&more_attacks))
                .flat_map(|a| &a.on_hit)
                .chain(gaze.iter().flat_map(|g| &g.riders))
                .chain(breath.iter().flat_map(|b| &b.riders))
                .chain(throw.iter().flat_map(|t| &t.attack.on_hit));
            super::status::fear_riders(self, riders)
                .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            let season = (spec.season.as_ref())
                .map(|s| Dates::read(&s.from, &s.until, &self.calendar))
                .transpose()
                .map_err(|m| err(format!("creature `{}`: `season`: {m}", spec.id)))?;
            let resolved = creature::Resolved {
                season,
                family,
                blood,
                rarity,
                size,
                stats,
                attack,
                more_attacks,
                powers,
                breath,
                gaze,
                burst,
                throw,
                presence: aura::resolve(self, &spec).map_err(err)?,
                steals,
                blinks,
                spins,
                traits,
                fades,
                weapon_skills,
                immune,
                immune_kinds,
                spells: creature_spells::resolve(self, &spec).map_err(err)?,
                faction: self.creature_faction(&spec).map_err(err)?,
                factions: self.creature_factions(&spec).map_err(err)?,
                vision: spec.vision.map(Ref::id),
            };
            // An aura's words are lines of data, said by their keys; a rank's are its entry's.
            let worded = i < own && spec.ranked.is_none();
            if let Some(aura) = (resolved.presence.aura.as_ref()).filter(|_| worded) {
                let line = |text: &str| Template::Line(Line::parse(text));
                (self.english).add_data_line(touch_key(&spec.id, false), line(&aura.touch));
                if let Some(unseen) = &aura.unseen {
                    (self.english).add_data_line(touch_key(&spec.id, true), line(unseen));
                }
            }
            check_combat(&spec).map_err(err)?;
            if let Some(summon) = &spec.summon {
                summon
                    .check()
                    .map_err(|m| err(format!("creature `{}`: {m}", spec.id)))?;
            }
            // A creature without a corpse is never eaten: its `on_eat` would be lost.
            if spec.on_eat.is_some() && (no_corpse || spec.id == "player") {
                return Err(err(format!(
                    "creature `{}`: `on_eat` is for creatures that leave a corpse",
                    spec.id
                )));
            }
            // An everlasting corpse is a unique's, and there must be one to keep.
            if everlasting && (no_corpse || !spec.unique || spec.id == "player") {
                return Err(err(format!(
                    "creature `{}`: `everlasting` is for a unique creature that leaves a corpse",
                    spec.id
                )));
            }
            // A profane corpse: its signature and its draws
            // together, everlasting, and it always takes.
            if let Some(on_eat) =
                (spec.on_eat.as_ref()).filter(|e| e.gives.is_some() || e.profane.is_some())
            {
                let err = |m: &str| err(format!("creature `{}`: on_eat: {m}", spec.id));
                if on_eat.gives.is_none() || on_eat.profane.is_none() || !everlasting {
                    return Err(err("`gives`, `profane`, and `everlasting` go together"));
                }
                if on_eat.vomit > 0 {
                    return Err(err("a profane corpse never comes back up (no `vomit`)"));
                }
                if let Some(rolls) = &on_eat.profane {
                    rolls.check().map_err(|m| err(&m))?;
                }
            }
            let mut def = spec.resolve(resolved);
            def.campaign = campaign::of_path(path).map(str::to_string);
            if i < own {
                self.creatures.fill([def]);
            } else {
                def.layered = made_of.next();
                self.layered.push(def);
            }
        }
        let mut heads = self.families.iter().map(|f| self.creature(f.head));
        if let Some(head) = heads.find(|head| head.family.is_none()) {
            return Err(self.creature_err(head, "it stands for a `family`, so it names it too"));
        }
        if self.creature_id("player").is_none() {
            return Err(ContentError::new(
                first_file,
                "a creature with id `player` is required",
            ));
        }
        Ok(())
    }

    /// The faction a creature type names (none: it stands neutral to all). With factions
    /// defined the player belongs to [`PLAYER_FACTION`].
    pub(super) fn creature_faction(
        &self,
        spec: &creature::CreatureSpec,
    ) -> Result<Option<FactionId>, String> {
        let is_player = spec.id == "player";
        if !spec.factions.is_empty() {
            if spec.faction.is_some() || is_player {
                return Err(format!(
                    "creature `{}`: `factions` replaces `faction`, never with it",
                    spec.id
                ));
            }
            // The heaviest; of equal weights the first by id.
            let (_, top) = (self.creature_factions(spec)?.into_iter())
                .map(|(f, w)| (std::cmp::Reverse(w), f))
                .min_by_key(|&(w, f)| (w, f))
                .expect("factions given");
            return Ok(Some(top));
        }
        let player =
            (is_player && !self.factions.is_empty()).then(|| self.factions.id(PLAYER_FACTION));
        match (spec.faction.map(Ref::id), player) {
            (Some(id), Some(player)) if Some(id) != player => Err(format!(
                "the player belongs to the faction `{PLAYER_FACTION}`, not `{}`",
                self.factions.def(id).id
            )),
            (Some(id), _) => Ok(Some(id)),
            (None, Some(player)) => player
                .map(Some)
                .ok_or_else(|| format!("creature `player`: unknown faction `{PLAYER_FACTION}`")),
            (None, None) => Ok(None),
        }
    }

    /// The factions a creature type's creatures each draw one of (`factions = { seelie = 50,
    /// unseelie = 50 }`), in id order: weights 1 or more (a draw over them); empty when it gives
    /// none.
    pub(super) fn creature_factions(
        &self,
        spec: &creature::CreatureSpec,
    ) -> Result<Vec<(FactionId, u32)>, String> {
        let factions: Vec<(FactionId, u32)> =
            (spec.factions.iter()).map(|(f, &w)| (f.id(), w)).collect();
        if let Some((f, _)) = factions.iter().find(|&&(_, w)| w == 0) {
            let name = &self.factions.def(*f).id;
            return Err(format!("creature `{}`: faction `{name}` weighs 0", spec.id));
        }
        // The court's draw is `Rng::weighted` over them: their sum must fit.
        if crate::rng::weight_sum(factions.iter().map(|&(_, w)| w)).is_none() {
            return Err(format!(
                "creature `{}`: {}",
                spec.id,
                crate::rng::WEIGHTS_OVERFLOW
            ));
        }
        Ok(factions)
    }

    /// Every status that something `follows` into must end: it eases, something cures it, or
    /// a resource brings it (Raging ends with Rage), so the one that
    /// follows it begins. Checked once the resources are loaded.
    pub(super) fn check_follows_end(&self) -> Result<(), ContentError> {
        for def in &self.statuses {
            let brought = (self.resources.iter()).any(|r| {
                r.status
                    .is_some_and(|s| self.statuses[usize::from(s.0)].id == def.id)
            });
            if def.follows.is_some() && def.eases.is_none() && def.cured_by.is_empty() && !brought {
                let m = "follows: it never ends (it has no `eases` and no `cured_by`, and no \
                         resource brings it)";
                return Err(self.statuses.err(&def.id, m));
            }
        }
        Ok(())
    }

    /// Factions (optional: none, everyone neutral): a file per faction in `data/factions/`, in
    /// path order (`NNN-<id>.toml`: the number keeps their order).
    pub(super) fn load_factions(&mut self, table: Vec<Parsed>) -> Result<(), ContentError> {
        if table.is_empty() {
            return Ok(());
        }
        let specs = read_rows(table, |f: faction::FactionFile| f.faction)?;
        let specs = specs.into_iter().map(|(_, spec)| spec).collect();
        self.factions = Factions::resolve(specs, std::mem::take(&mut self.factions.defs))?;
        Ok(())
    }

    /// Resolves the creature types' gear once objects are known.
    pub(super) fn load_gear(&mut self) -> Result<(), ContentError> {
        let gear = (self.every_creature())
            .map(|c| {
                let gear = gear::resolve(&c.gear_spec, self);
                let gear = gear.map_err(|m| self.creature_err(c, m))?;
                if c.id == "player" && !gear.is_empty() {
                    let m = "the player's gear is their starting kit";
                    return Err(self.creature_err(c, m));
                }
                creature_spells::check_materials(self, c, &gear)
                    .map_err(|m| self.creature_err(c, m))?;
                Ok(gear)
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (creature, gear) in self.every_creature_mut().zip(gear) {
            creature.gear = gear;
        }
        Ok(())
    }

    /// Resolves the creature types' summonings once every type is known:
    /// their pools and their cooldown status (`content/summon.rs`).
    pub(super) fn load_summons(&mut self) -> Result<(), ContentError> {
        let summons = (self.every_creature())
            .map(|c| {
                let spec = c.summon_spec.as_ref();
                (spec.map(|s| summon::resolve(self, c, s)).transpose())
                    .map_err(|m| self.creature_err(c, m))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (c, summon) in self.every_creature_mut().zip(summons) {
            c.summon = summon;
        }
        Ok(())
    }

    /// Reads `data/drops/` and resolves every creature type's drop rows (`content/drops.rs`).
    pub(super) fn load_drops(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        self.drops = drops::parse(files.table("drops"), self)?;
        let resolved = drops::resolve(self, &self.drops);
        for (def, rows) in self.every_creature_mut().zip(resolved) {
            def.drops = rows;
        }
        Ok(())
    }
}

/// One file of the creature table (`data/creatures.toml` or `data/creatures/*.toml`): any number
/// of entries, none in a file of comments only (`README.toml`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatureFile {
    #[serde(default)]
    creature: Vec<creature::CreatureSpec>,
}

/// Checks the fields a creature type's `combat` would leave unread: only a dragon breathes
/// (`world/creatures/breath.rs`), a burst on touch is struck instead of every melee blow, and only
/// `ranged` and `caster` creatures have a `range`.
fn check_combat(spec: &creature::CreatureSpec) -> Result<(), String> {
    let id = &spec.id;
    if spec.breath.is_some() && spec.combat != Combat::Dragon {
        return Err(format!(
            "creature `{id}`: only a `combat = \"dragon\"` creature has a breath"
        ));
    }
    // A vortex's burst is its whole offence (`world/creatures/creature_burst.rs`): no attack beside it.
    if (spec.burst.as_ref()).is_some_and(|b| b.when == crate::content::BurstWhen::Touches)
        && (spec.attack.is_some() || spec.combat != Combat::Melee)
    {
        return Err(format!(
            "creature `{id}`: a burst on touch is its offence: no attack, and `combat` melee"
        ));
    }
    if spec.range.is_some() && matches!(spec.combat, Combat::Melee | Combat::Dragon) {
        return Err(format!(
            "creature `{id}`: only `ranged` and `caster` creatures have a `range`"
        ));
    }
    Ok(())
}
