//! Loading terrain, lights, sight, and dungeon branches.

use super::terrain::{Pieces, PiecesSpec, ShadowShape};
use super::{
    Breakable, Burn, Content, ContentError, ContentFiles, CreatureId, DungeonDef, Landscape,
    LightId, LightPreset, TerrainDef, TerrainId, VisionProfile, campaign, danger, dungeon,
    duplicate_id, level, load_table, terrain, validate::check_effects,
};
use crate::noise::MAX_LOUDNESS;

/// A door's `pieces` as its file wrote them: its terrain, the file, and the table.
pub(super) type PendingPieces = (TerrainId, String, PiecesSpec);
use serde::Deserialize;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

impl Content {
    /// Terrain (required): a file per terrain type in `data/terrain/`, in path order
    /// (`NNN-<id>.toml`: the number keeps their order, and their ids are indices in it). An error
    /// about one type names its file, one about the whole set the directory. Returns the doors'
    /// `pieces`, which name materials: [`Content::resolve_pieces`] reads them once those load.
    pub(super) fn load_terrain(
        &mut self,
        files: &ContentFiles,
    ) -> Result<Vec<PendingPieces>, ContentError> {
        let path = "data/terrain/";
        let err = |m: String| ContentError::new(path, m);
        let specs = load_table(files, "terrain", |f: TerrainFile| f.terrain)?;
        let specs = phase_terrains(files, specs)?;
        if specs.is_empty() {
            return Err(err("no terrain types: the table is missing".into()));
        }
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for (i, (file, spec)) in specs.iter().enumerate() {
            let id = TerrainId(u16::try_from(i).map_err(|_| err("too many terrain types".into()))?);
            if let Some(first) = seen.insert(&spec.id, file) {
                return Err(duplicate_id("terrain", &spec.id, file, first));
            }
            self.terrain_ids.insert(spec.id.clone(), id);
        }
        let resolve =
            |file: &str, name: &Option<String>| -> Result<Option<TerrainId>, ContentError> {
                name.as_ref()
                    .map(|n| {
                        self.terrain_ids.get(n).copied().ok_or_else(|| {
                            ContentError::new(file, format!("unknown terrain `{n}`"))
                        })
                    })
                    .transpose()
            };
        let mut defs = Vec::with_capacity(specs.len());
        for &(file, ref spec) in &specs {
            let err = |m: String| ContentError::new(file, m);
            let light = self.resolve_light(file, spec.light.as_deref())?;
            let height = spec.height.unwrap_or(u8::from(!spec.transparent));
            check_terrain_noise(spec).map_err(|m| err(format!("terrain `{}`: {m}", spec.id)))?;
            check_terrain_ice(spec).map_err(|m| err(format!("terrain `{}`: {m}", spec.id)))?;
            check_kicking(spec).map_err(|m| err(format!("terrain `{}`: {m}", spec.id)))?;
            if spec.holds.is_some() && spec.burial.is_none() {
                return Err(err(format!(
                    "terrain `{}`: `holds` is for a place (`burial`)",
                    spec.id
                )));
            }
            let breaks = match (spec.hardness, &spec.becomes) {
                (None, None) => None,
                (Some(hardness), Some(_)) => Some(Breakable {
                    hardness,
                    becomes: resolve(file, &spec.becomes)?.expect("given"),
                }),
                _ => {
                    return Err(err(format!(
                        "terrain `{}`: `hardness` and `becomes` go together",
                        spec.id
                    )));
                }
            };
            if (spec.walk_percent)
                .is_some_and(|p| !(1..=super::terrain::MOST_WALK_PERCENT).contains(&p))
            {
                return Err(ContentError::new(
                    file,
                    format!(
                        "terrain `{}`: `walk_percent` must be 1 to {}",
                        spec.id,
                        super::terrain::MOST_WALK_PERCENT
                    ),
                ));
            }
            if spec.conducts == Some(0) {
                return Err(err(format!(
                    "terrain `{}`: `conducts` must be above 0",
                    spec.id
                )));
            }
            if !(0.0..=super::terrain::MAX_TINT).contains(&spec.tint) {
                return Err(ContentError::new(
                    file,
                    format!(
                        "terrain `{}`: `tint` must be between 0 and {}",
                        spec.id,
                        super::terrain::MAX_TINT
                    ),
                ));
            }
            if !(0.0..=1.0).contains(&spec.shine) {
                return Err(err(format!(
                    "terrain `{}`: `shine` must be between 0 and 1",
                    spec.id
                )));
            }
            if spec.facets == 0 {
                return Err(err(format!(
                    "terrain `{}`: `facets` is at least 1",
                    spec.id
                )));
            }
            let particles = check_effects(
                file,
                "terrain",
                &spec.id,
                spec.anim.as_ref(),
                spec.glow,
                spec.haze,
                &spec.particles,
                &self.particles,
            )?;
            defs.push(TerrainDef {
                id: spec.id.clone(),
                name: spec.name.clone(),
                description: spec.description.clone(),
                announce: spec.announce,
                noun: spec.noun,
                glyph: spec.glyph,
                variants: spec.variants.chars().collect(),
                tint: spec.tint,
                shine: spec.shine,
                facets: spec.facets,
                fg: spec.fg,
                bg: spec.bg.unwrap_or_default(),
                ground: resolve(file, &spec.ground)?,
                form: spec.form,
                walkable: spec.walkable,
                transparent: spec.transparent,
                move_cost: spec.move_cost,
                walk_percent: spec.walk_percent,
                // Filled in once the tuning loads (`time_map_steps`).
                map_step: None,
                local: resolve(file, &spec.local)?,
                landscape: spec.landscape,
                levels: spec.levels,
                crossing: resolve(file, &spec.crossing)?,
                cut: resolve(file, &spec.cut)?,
                opens_to: resolve(file, &spec.opens_to)?,
                closes_to: resolve(file, &spec.closes_to)?,
                kicked_in: spec.sturdiness.filter(|_| spec.opens_to.is_some()),
                // Filled in after the materials load (`resolve_pieces`).
                pieces: None,
                chest: spec.chest,
                statue: spec.sturdiness.filter(|_| spec.statue),
                grave: spec.grave,
                burial: resolve(file, &spec.burial)?,
                holds: spec.holds.unwrap_or_default(),
                stairs: spec.stairs,
                light,
                height,
                shadow: (spec.shadow).unwrap_or(if spec.ground.is_some() {
                    ShadowShape::Glyph
                } else {
                    ShadowShape::Box
                }),
                roofed: spec.roofed,
                snow: spec
                    .snow
                    .unwrap_or(if spec.walkable { 100 } else { 0 })
                    .min(100),
                snow_hides: spec.snow_hides,
                stains: spec.stains,
                stone: spec.stone,
                works_as: resolve(file, &spec.works_as)?,
                plants: spec.plants,
                // Filled in once every terrain is made (`seasons`).
                leaves: None,
                burn: match &spec.burn {
                    None => None,
                    Some(b) => Some(Burn {
                        burns: b.burns,
                        catch: b.catch,
                        leaves: resolve(file, &b.leaves)?,
                        burning: resolve(file, &Some(b.burning.clone()))?.expect("given"),
                    }),
                },
                remains: false,
                step_noise: spec.step_noise,
                toggle_noise: spec.toggle_noise,
                // Solid terrain, and a fitting in a wall, block sound unless it muffles it;
                // everything else passes it.
                muffle: spec
                    .muffle
                    .or(((spec.walkable || spec.transparent) && !spec.blocks_sound).then_some(0)),
                swim: spec.swim,
                brink: spec.brink,
                freeze: match &spec.freeze {
                    None => None,
                    Some(f) => {
                        let kind = match &f.damage_type {
                            None => None,
                            Some(name) => Some(self.damage_type_id(name).ok_or_else(|| {
                                ContentError::new(
                                    file,
                                    format!(
                                        "terrain `{}`: `freeze`: unknown damage type `{name}`",
                                        spec.id
                                    ),
                                )
                            })?),
                        };
                        Some(f.resolve(kind))
                    }
                },
                ice: spec.ice,
                conducts: spec.conducts,
                breaks,
                face: resolve(file, &spec.face)?,
                anim: spec.anim.clone(),
                glow: spec.glow,
                haze: spec.haze,
                particles,
                flames: spec.flames.clone(),
            });
        }
        check_chests(&defs).map_err(err)?;
        check_door_ground(&defs).map_err(err)?;
        ground_features(&specs, &mut defs)?;
        seasons(&specs, &mut defs, &self.terrain_ids)?;
        check_burning(&defs).map_err(err)?;
        mark_remains(&mut defs);
        super::burial::check_terrain(&defs).map_err(err)?;
        if let Some(def) = (defs.iter()).find(|d| {
            d.works_as
                .is_some_and(|t| defs[usize::from(t.0)].works_as.is_some())
        }) {
            return Err(err(format!(
                "terrain `{}`: `works_as` names a terrain that works as another",
                def.id
            )));
        }
        let statues: Vec<&str> = (defs.iter().filter(|d| d.statue.is_some()))
            .map(|d| d.id.as_str())
            .collect();
        if let [first, second, ..] = statues[..] {
            return Err(err(format!(
                "terrain `{first}` and `{second}` are both a `statue`"
            )));
        }
        if let Some(def) = defs
            .iter()
            .find(|d| d.local.is_some_and(|l| !defs[usize::from(l.0)].walkable))
        {
            return Err(err(format!(
                "terrain `{}`: its local area ground must be walkable",
                def.id
            )));
        }
        if let Some(def) = defs.iter().find(|d| {
            d.levels.is_some_and(|l| {
                [l.canopy, l.age, l.height, l.wetness]
                    .iter()
                    .any(|n| !(0..=1000).contains(n))
            })
        }) {
            return Err(err(format!(
                "terrain `{}`: its `levels` run from 0 to 1000",
                def.id
            )));
        }
        if let Some(def) = defs
            .iter()
            .find(|d| d.levels.is_some() && d.local.is_some())
        {
            return Err(err(format!(
                "terrain `{}` has a local area of its own: its levels are its land's (data/lands.toml)",
                def.id
            )));
        }
        if let Some(def) = defs.iter().find(|d| {
            d.local.is_some()
                && !d
                    .landscape
                    .is_some_and(|l| l.is_land() || l == Landscape::Road)
        }) {
            return Err(err(format!(
                "terrain `{}` has a local area but no land or road `landscape`",
                def.id
            )));
        }
        let mut ice: Vec<(u16, TerrainId)> = (defs.iter().enumerate())
            .filter_map(|(i, d)| d.ice.map(|mm| (mm, TerrainId(i as u16))))
            .collect();
        ice.sort();
        if let Some(pair) = ice.windows(2).find(|w| w[0].0 == w[1].0) {
            return Err(err(format!(
                "terrain `{}` and `{}` both look like ice from {} mm",
                defs[usize::from(pair[0].1.0)].id,
                defs[usize::from(pair[1].1.0)].id,
                pair[0].0
            )));
        }
        if let Some(water) = defs.iter().find(|d| d.freeze.is_some())
            && ice.is_empty()
        {
            return Err(err(format!(
                "terrain `{}` freezes, but no terrain looks like ice (`ice`)",
                water.id
            )));
        }
        self.terrain = defs;
        self.ice = ice;
        Ok(specs
            .iter()
            .enumerate()
            .filter_map(|(i, (file, spec))| {
                let pieces = spec.pieces.clone()?;
                Some((TerrainId(i as u16), file.to_string(), pieces))
            })
            .collect())
    }

    /// Each overworld terrain's [`TerrainDef::map_step`]: its `walk_percent` slowed by the map's
    /// percent (`[map]` of `data/rules/tuning.toml`), once the tuning has loaded.
    pub(super) fn time_map_steps(&mut self) {
        let map_percent = self.tuning.map.percent;
        for t in &mut self.terrain {
            t.map_step = (t.walk_percent).map(|w| super::terrain::map_step(w, map_percent));
        }
    }

    /// The doors' `pieces` (from [`Content::load_terrain`]), after the materials and the stock:
    /// each names a material a piece can be made of (one with a group), and a count that can
    /// come to more than none.
    pub(super) fn resolve_pieces(
        &mut self,
        pending: Vec<PendingPieces>,
    ) -> Result<(), ContentError> {
        for (id, file, spec) in pending {
            let err = |m: &str| {
                let terrain = &self.terrain(id).id;
                ContentError::new(&file, format!("terrain `{terrain}`: `pieces`: {m}"))
            };
            let material = self
                .material_id(&spec.material)
                .ok_or_else(|| err(&format!("unknown material `{}`", spec.material)))?;
            if crate::piece::make(self, material, 1).is_none() {
                return Err(err(&format!(
                    "no piece is made of `{}` (a material with a group)",
                    spec.material
                )));
            }
            if spec.count.max() < 1 {
                return Err(err("its `count` never comes to a piece"));
            }
            self.terrain[usize::from(id.0)].pieces = Some(Pieces {
                material,
                count: spec.count,
            });
        }
        Ok(())
    }

    pub(super) fn load_lights(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let path = "data/lights.toml";
        let Some(text) = files.get_optional(path) else {
            return Ok(());
        };
        let err = |m: String| ContentError::new(path, m);
        let parsed: LightFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if !(1..=MOST_LIGHT_SLOTS).contains(&parsed.slots) {
            let slots = parsed.slots;
            return Err(err(format!(
                "`slots` is {slots}: it must be from 1 to {MOST_LIGHT_SLOTS}"
            )));
        }
        self.light_slots = parsed.slots;
        for (i, preset) in parsed.light.into_iter().enumerate() {
            let id = LightId(u16::try_from(i).map_err(|_| err("too many lights".into()))?);
            preset
                .stability
                .check()
                .map_err(|m| err(format!("light `{}`: stability: {m}", preset.id)))?;
            if self.light_ids.insert(preset.id.clone(), id).is_some() {
                return Err(err(format!("duplicate light id `{}`", preset.id)));
            }
            self.lights.push(preset);
        }
        // A hood names another light, which has no hood of its own.
        for preset in &self.lights {
            let Some(hooded) = &preset.hooded else {
                continue;
            };
            match self.light_id(hooded).map(|id| self.light(id)) {
                None => {
                    return Err(err(format!(
                        "light `{}`: hooded: unknown light `{hooded}`",
                        preset.id
                    )));
                }
                Some(other) if other.hooded.is_some() => {
                    return Err(err(format!(
                        "light `{}`: hooded: `{hooded}` has a hood of its own",
                        preset.id
                    )));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    pub(super) fn load_dungeons(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (path, text) in files.table("dungeons") {
            let parsed: dungeon::DungeonFile =
                toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
            if parsed.defaults.is_some() && path != "data/dungeons.toml" {
                return Err(ContentError::new(
                    path,
                    "`[defaults]` belongs in data/dungeons.toml only",
                ));
            }
            let generators = (self.generators.as_ref()).ok_or_else(|| {
                ContentError::new(path, "dungeon branches need data/generators.toml")
            })?;
            let look = dungeon::Lookups {
                creature_id: |name: &str| {
                    (self.creature_id(name)).map(|c| (c, self.creature(c).level))
                },
                key_id: |name: &str| {
                    self.object_id(name)
                        .filter(|o| self.object(*o).key.is_some())
                },
                trap_id: |name: &str| self.trap_id(name),
                hidden: |spec: &level::HiddenSpec| level::parse_generated_hidden(spec, self),
                rooms: &self.room_effects,
                shops: self.shops.as_ref(),
                defaults: self.draw_odds,
                generators,
                altars: self.altars.weights,
                faiths: &self.faiths,
            };
            let resolved = parsed.resolve(path, &look)?;
            for mut def in resolved {
                if let Some(first) = seen.insert(def.id.clone(), path) {
                    return Err(duplicate_id("dungeon", &def.id, path, first));
                }
                if self.levels.contains_key(&def.id) {
                    return Err(ContentError::new(
                        path,
                        format!("dungeon `{}` has the same id as a level", def.id),
                    ));
                }
                def.campaign = campaign::of_path(path).map(str::to_string);
                def.check_walls(self)
                    .and_then(|()| self.check_cave_dead(&def))
                    .and_then(|()| self.fit_tower(&mut def))
                    .and_then(|()| self.pin_vaults(&def))
                    .and_then(|()| self.check_castle(&def))
                    .and_then(|()| self.pin_lairs(&def))
                    .map_err(|m| ContentError::new(path, format!("dungeon `{}`: {m}", def.id)))?;
                self.dungeons.insert(def.id.clone(), def);
            }
        }
        self.check_lairs()
            .map_err(|m| ContentError::new("data/dungeons.toml", m))?;
        if !self.dungeons.is_empty() {
            crate::mapgen::Palette::resolve(self)
                .map_err(|m| ContentError::new("data/dungeons.toml", m))?;
        }
        Ok(())
    }

    /// Fills every area's generic creature list ([`danger::Spawning::generic`]). The populations'
    /// list of a campaign is every type that lives in some area with a danger (a branch's or a
    /// hand-made level's `population`) of that campaign or of no campaign, uniques and a portal
    /// branch's or a tower's left out. An area's list is that one
    /// ([`danger::StrayPool::Populations`]), or by
    /// default ([`danger::StrayPool::All`]) that one and every type of the campaign or of none that
    /// may stray ([`Content::may_stray`]): hostile to the player, no unique, no animated object
    /// (those come by their own populations), and not marked `stray = false` (people, keepers,
    /// guardians, test types).
    pub(super) fn fill_generic(&mut self) {
        let mut lives: BTreeMap<Option<String>, BTreeSet<CreatureId>> = BTreeMap::new();
        // A Pit's folk stay in it: though shared, its population is in no
        // other area's list. So do a tower's household, its floors' animated things.
        // Every plan's folk count: a row may add a type to some depths alone.
        let branches = (self.dungeons.values())
            .filter(|d| d.portal.is_none() && d.tower.is_none())
            .flat_map(|d| {
                (d.spawning
                    .iter()
                    .chain(d.plans().filter_map(|p| p.spawning.as_ref())))
                .map(move |s| (d.campaign.clone(), s))
            });
        let levels = (self.levels.iter()).filter_map(|(id, l)| {
            let campaign = self.level_campaigns.get(id).cloned().flatten();
            Some((campaign, &l.spawning.as_ref()?.1))
        });
        for (campaign, s) in branches.chain(levels) {
            let kinds = (s.population.iter()).filter(|&&c| !self.creature(c).unique);
            lives.entry(campaign).or_default().extend(kinds);
        }
        let shared = lives.get(&None).cloned().unwrap_or_default();
        let generic = |campaign: &Option<String>, pool: danger::StrayPool| -> Vec<CreatureId> {
            let own = lives.get(campaign).into_iter().flatten();
            let mut all: BTreeSet<CreatureId> = own.chain(&shared).copied().collect();
            if pool == danger::StrayPool::All {
                let strays = (0..self.creatures.len())
                    .map(|i| CreatureId(i as u16))
                    .filter(|&c| {
                        let def = self.creature(c);
                        def.campaign.is_none() || def.campaign == *campaign
                    })
                    .filter(|&c| self.may_stray(c));
                all.extend(strays);
            }
            all.into_iter().collect()
        };
        // A branch's lists: its template's spawning's, then each plan's ([`DungeonDef::plans`]).
        let lists: Vec<Vec<Vec<CreatureId>>> = (self.dungeons.values())
            .map(|d| {
                (d.spawning
                    .iter()
                    .chain(d.plans().filter_map(|p| p.spawning.as_ref())))
                .map(|s| generic(&d.campaign, s.pool))
                .collect()
            })
            .collect();
        let level_lists: Vec<Vec<CreatureId>> = (self.levels.iter())
            .map(|(id, l)| {
                let campaign = self.level_campaigns.get(id).cloned().flatten();
                (l.spawning.as_ref()).map_or_else(Vec::new, |(_, s)| generic(&campaign, s.pool))
            })
            .collect();
        for (d, lists) in self.dungeons.values_mut().zip(lists) {
            let mut lists = lists.into_iter();
            if let Some(s) = d.spawning.as_mut() {
                s.generic = lists.next().unwrap_or_default();
            }
            for s in d.plans_mut().filter_map(|p| p.spawning.as_mut()) {
                s.generic = lists.next().unwrap_or_default();
            }
        }
        for ((_, l), list) in self.levels.iter_mut().zip(level_lists) {
            if let Some((_, s)) = l.spawning.as_mut() {
                s.generic = list;
            }
        }
        self.fill_rosters();
    }

    /// How deep each endless branch's roster reaches: the floor whose danger is the highest level
    /// that may be drawn there (a family's top counts), its population's or its strays'.
    pub(super) fn fill_rosters(&mut self) {
        let none = BTreeSet::new();
        let tops: Vec<Option<u32>> = (self.dungeons.values())
            .map(|d| {
                d.endless?;
                let s = d.spawning.as_ref()?;
                let kinds = s.population.iter().chain(&s.generic).copied();
                let kinds: Vec<CreatureId> = kinds.collect();
                let top = (self.candidates(&kinds, &none).iter())
                    .map(|(_, (_, to), ..)| *to)
                    .max()?;
                Some(d.plan(1)?.danger?.deepest_at(top))
            })
            .collect();
        for (d, top) in self.dungeons.values_mut().zip(tops) {
            if let (Some(e), Some(top)) = (d.endless.as_mut(), top) {
                e.roster_depth = top;
            }
        }
    }

    /// Checks the creatures branch `def`'s hidden caves hold in place of the effect's own
    /// (`hidden_caves.dead`): each a creature type.
    fn check_cave_dead(&self, def: &DungeonDef) -> Result<(), String> {
        let dead = (def.plans())
            .filter_map(|p| p.generator.hidden_caves())
            .flat_map(|h| h.dead.iter());
        for (name, _) in dead {
            if self.creature_id(name).is_none() {
                return Err(format!("`hidden_caves.dead`: unknown creature `{name}`"));
            }
        }
        Ok(())
    }

    /// Checks a castle branch (`mapgen/castle/`): its castle floors of one size (the curtain is
    /// the branch's), each floor's named vaults within the plot side by side, and its roles'
    /// room effects and furniture known.
    fn check_castle(&self, def: &DungeonDef) -> Result<(), String> {
        let mut size = None;
        for depth in 1..=def.depth {
            let Some(plan) = def.plan(depth) else {
                continue;
            };
            let super::Generator::Castle(p) = &plan.generator else {
                continue;
            };
            let here = (plan.width, plan.height);
            if size.is_some_and(|s| s != here) {
                return Err(format!(
                    "floor {depth} is {}x{}: every castle floor of a branch has one size",
                    here.0, here.1
                ));
            }
            size = Some(here);
            let names = (def.vaults(depth).iter()).chain(def.boss_at(depth).map(|b| &b.vault));
            let sizes: Vec<(i32, i32)> = (names
                .filter_map(|n| self.vaults.iter().find(|v| v.id() == n)))
            .map(|v| (v.width(), v.height()))
            .collect();
            let wide = sizes.iter().map(|v| v.0).sum::<i32>() + sizes.len() as i32 - 1;
            let tall = sizes.iter().map(|v| v.1).max().unwrap_or(0);
            if !sizes.is_empty() && !p.plot_holds((wide, tall), here) {
                return Err(format!(
                    "the vaults floor {depth} names are too big for the plot a castle floor of \
                     {}x{} keeps for them (a third of its width; rows left for a range and the \
                     great spaces)",
                    here.0, here.1
                ));
            }
            for role in &p.spec.roles {
                if let Some(e) = &role.effect
                    && self.room_effects.id(e).is_none()
                {
                    return Err(format!(
                        "castle role `{}`: unknown room effect `{e}`",
                        role.id
                    ));
                }
                if let Some(f) = &role.furniture
                    && self.terrain_id(&f.terrain).is_none()
                {
                    return Err(format!(
                        "castle role `{}`: unknown terrain `{}`",
                        role.id, f.terrain
                    ));
                }
            }
        }
        Ok(())
    }

    /// Checks the vaults branch `def`'s levels name (dungeon vaults, shared or of its campaign)
    /// and marks them [`Vault::pinned`].
    pub(super) fn pin_vaults(&mut self, def: &DungeonDef) -> Result<(), String> {
        for depth in 1..=def.depth {
            let names = def.vaults(depth);
            for name in names {
                let vault = (self.vaults.iter_mut())
                    .find(|v| v.id() == name)
                    .ok_or_else(|| format!("unknown vault `{name}`"))?;
                if vault.is_outdoor() {
                    return Err(format!(
                        "vault `{name}` is outdoor: it stamps in no dungeon"
                    ));
                }
                if vault.campaign.is_some() && vault.campaign != def.campaign {
                    let theirs = vault.campaign.as_deref().unwrap_or_default();
                    return Err(format!(
                        "vault `{name}` is {theirs}'s: a branch stamps its own campaign's or shared ones"
                    ));
                }
                if vault.danger.is_given() {
                    return Err(format!(
                        "vault `{name}` has a `danger`: one a level names is stamped there for certain"
                    ));
                }
                // A mines floor stamps its named vaults in its site's plot (`mapgen/site.rs`),
                // which may take only so much of the floor: one no plot holds fits no seed.
                if let Some(plan) = def.plan(depth)
                    && let super::Generator::Mines(p) = &plan.generator
                    && !p.plot_holds((vault.width(), vault.height()), (plan.width, plan.height))
                {
                    return Err(format!(
                        "vault `{name}` is too big for the plot a mines floor of {}x{} keeps for \
                         named vaults (at most {} % of its width and height, its ring of rock counted)",
                        plan.width, plan.height, p.plot
                    ));
                }
                vault.pinned = true;
            }
            // Several stand side by side in the one plot, a ring of rock between them: together
            // they must fit it too.
            if names.len() > 1
                && let Some(plan) = def.plan(depth)
                && let super::Generator::Mines(p) = &plan.generator
            {
                let sizes: Vec<(i32, i32)> = (names.iter())
                    .filter_map(|n| self.vaults.iter().find(|v| v.id() == n))
                    .map(|v| (v.width(), v.height()))
                    .collect();
                let gaps = super::MinesParams::PLOT_RING * (sizes.len() as i32 - 1);
                let wide = sizes.iter().map(|v| v.0).sum::<i32>() + gaps;
                let tall = sizes.iter().map(|v| v.1).max().unwrap_or(0);
                if !p.plot_holds((wide, tall), (plan.width, plan.height)) {
                    return Err(format!(
                        "the vaults floor {depth} names ({}) are too big together for the plot a \
                         mines floor of {}x{} keeps for named vaults (at most {} % of its width \
                         and height, side by side with their rings of rock)",
                        names.join(", "),
                        plan.width,
                        plan.height,
                        p.plot
                    ));
                }
            }
        }
        Ok(())
    }

    pub(super) fn load_vision(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let path = "data/vision.toml";
        let err = |m: String| ContentError::new(path, m);
        let profiles = match files.get_optional(path) {
            Some(text) => {
                let parsed: VisionFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
                parsed.vision
            }
            None => vec![VisionProfile::needs_no_light()],
        };
        if profiles.is_empty() {
            return Err(err("at least one vision profile is required".into()));
        }
        for (i, profile) in profiles.into_iter().enumerate() {
            if self.vision_ids.insert(profile.id.clone(), i).is_some() {
                return Err(err(format!("duplicate vision id `{}`", profile.id)));
            }
            self.visions.push(profile);
        }
        Ok(())
    }

    /// Resolves an optional light preset name used in `file`.
    pub(super) fn resolve_light(
        &self,
        file: &str,
        name: Option<&str>,
    ) -> Result<Option<LightId>, ContentError> {
        name.map(|n| {
            self.light_id(n)
                .ok_or_else(|| ContentError::new(file, format!("unknown light `{n}`")))
        })
        .transpose()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainFile {
    #[serde(default)]
    terrain: Vec<terrain::TerrainSpec>,
}

/// A terrain file's tables as written (`phase_terrains`).
#[derive(Deserialize)]
struct RawTerrainFile {
    #[serde(default)]
    terrain: Vec<toml::Table>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LightFile {
    /// The most lights the renderer draws as lights of their own at once
    /// ([`Content::light_slots`]); a file that names none takes [`LIGHT_SLOTS`].
    #[serde(default = "light_slots")]
    slots: usize,
    light: Vec<LightPreset>,
}

/// The light slots of a lights file that names none.
const LIGHT_SLOTS: usize = 64;
/// The most light slots a file may ask for: a bit each in the renderer's per-cell reach.
const MOST_LIGHT_SLOTS: usize = 96;

fn light_slots() -> usize {
    LIGHT_SLOTS
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisionFile {
    vision: Vec<VisionProfile>,
}

/// Checks a terrain type's noise fields: loudness within
/// [`MAX_LOUDNESS`] (it bounds how far a sound is carried), and a `toggle_noise` only on what
/// opens and shuts.
fn check_terrain_noise(spec: &terrain::TerrainSpec) -> Result<(), String> {
    if spec.toggle_noise > MAX_LOUDNESS || spec.muffle.is_some_and(|m| m > MAX_LOUDNESS) {
        return Err(format!(
            "`toggle_noise` and `muffle` must be at most {MAX_LOUDNESS}"
        ));
    }
    if spec.blocks_sound && spec.muffle.is_some() {
        return Err("`blocks_sound` and `muffle` do not go together".into());
    }
    let shut_chest = spec.chest == Some(crate::chest::ChestState::Shut);
    if spec.toggle_noise > 0 && spec.opens_to.is_none() && spec.closes_to.is_none() && !shut_chest {
        return Err("only doors and shut chests have a `toggle_noise`".into());
    }
    Ok(())
}

/// Checks the terrain that burns (`burn`): it spreads after more than 0 seconds and before it
/// burns out; what it burns as sheds a light, burns no further, and is walkable just when it is
/// (no one is stranded or let through as it catches); what it leaves is walkable if it was, and
/// one that leaves nothing named burns away to its ground, so it is a feature (`ground`).
fn check_burning(defs: &[TerrainDef]) -> Result<(), String> {
    for def in defs {
        let Some(burn) = def.burn else {
            continue;
        };
        let burning = &defs[usize::from(burn.burning.0)];
        let leaves = burn.leaves.map(|l| &defs[usize::from(l.0)]);
        let c = burn.catch;
        let wrong = if burn.burns == 0 || c.clear == 0 {
            Some("`burns` and every `catch` time are above 0".to_string())
        } else if !(c.clear <= c.overcast && c.overcast <= c.rain && c.rain <= c.heavy_rain) {
            Some("`catch` grows no shorter as the weather gets wetter".to_string())
        } else if burning.light.is_none() {
            Some(format!("`{}` must shed a light", burning.id))
        } else if burning.burn.is_some() {
            Some(format!(
                "`{}` burns already: it burns no further",
                burning.id
            ))
        } else if burning.walkable != def.walkable {
            Some(format!("`{}` must be walkable just when it is", burning.id))
        } else if let Some(leaves) = leaves.filter(|l| def.walkable && !l.walkable) {
            Some(format!("`{}` must be walkable, as it is", leaves.id))
        } else if leaves.is_none() && def.ground.is_none() && !def.is_door() {
            Some("without `leaves` it burns away to its ground: it needs a `ground`".into())
        } else {
            None
        };
        if let Some(wrong) = wrong {
            return Err(format!("terrain `{}`: `burn`: {wrong}", def.id));
        }
    }
    Ok(())
}

/// The terrains of the plants' phases written as fields (`[terrain.seasons]`,
/// [`terrain::PhaseSpec::Changed`]), each made from its plant's table with those fields over it
/// and set right after its plant, so a plant's year is one table and not a terrain per phase.
fn phase_terrains<'a>(
    files: &'a ContentFiles,
    specs: Vec<(&'a str, terrain::TerrainSpec)>,
) -> Result<Vec<(&'a str, terrain::TerrainSpec)>, ContentError> {
    let changed = |spec: &terrain::TerrainSpec| {
        (spec.seasons.as_ref()).is_some_and(|s| {
            (s.phases().iter()).any(|p| matches!(p, terrain::PhaseSpec::Changed(_)))
        })
    };
    if !specs.iter().any(|(_, spec)| changed(spec)) {
        return Ok(specs);
    }
    // The tables as written, in the same order, to lay a phase's fields over.
    let tables = load_table(files, "terrain", |f: RawTerrainFile| f.terrain)?;
    let mut all = Vec::with_capacity(specs.len());
    for ((file, spec), (_, table)) in specs.into_iter().zip(tables) {
        let mut made = Vec::new();
        for (phase, look) in crate::leaves::Phase::ALL
            .iter()
            .zip((spec.seasons.iter()).flat_map(|s| s.phases()))
        {
            let terrain::PhaseSpec::Changed(fields) = look else {
                continue;
            };
            let err = |m: &str| {
                ContentError::new(
                    file,
                    format!("terrain `{}`: seasons: `{}`: {m}", spec.id, phase.id()),
                )
            };
            if look.id().is_none() {
                return Err(err("its fields need the `id` of the terrain they make"));
            }
            if fields.contains_key("seasons") {
                return Err(err("a phase's terrain has no `seasons` of its own"));
            }
            let mut table = table.clone();
            table.remove("seasons");
            table.extend(fields.clone());
            made.push(
                toml::Value::Table(table)
                    .try_into()
                    .map_err(|e: toml::de::Error| err(&e.to_string()))?,
            );
        }
        all.push((file, spec));
        all.extend(made.into_iter().map(|m| (file, m)));
    }
    Ok(all)
}

/// Each plant's year (`[terrain.seasons]`), resolved and given to every terrain of it:
/// the plant itself is summer's terrain, `colours` names only phases, and no terrain is in two
/// plants' years.
fn seasons(
    specs: &[(&str, terrain::TerrainSpec)],
    defs: &mut [TerrainDef],
    ids: &BTreeMap<String, TerrainId>,
) -> Result<(), ContentError> {
    use crate::leaves::Phase;
    for (i, (file, spec)) in specs.iter().enumerate() {
        let Some(seasons) = &spec.seasons else {
            continue;
        };
        let err =
            |m: String| ContentError::new(file, format!("terrain `{}`: seasons: {m}", spec.id));
        let own = TerrainId(i as u16);
        let mut phases = [own; 7];
        for (look, phase) in phases.iter_mut().zip(seasons.phases()) {
            let name = phase.id().expect("given (`phase_terrains`)");
            *look = *ids
                .get(name)
                .ok_or_else(|| err(format!("unknown terrain `{name}`")))?;
        }
        if phases[Phase::Summer as usize] != own {
            return Err(err("the plant itself is summer's terrain".into()));
        }
        if let Some(name) =
            (seasons.colours.keys()).find(|k| Phase::ALL.iter().all(|p| p.id() != *k))
        {
            return Err(err(format!("`colours`: no phase `{name}`")));
        }
        let stops = std::array::from_fn(|k| {
            let more = seasons.colours.get(Phase::ALL[k].id());
            std::iter::once(defs[usize::from(phases[k].0)].fg)
                .chain(more.into_iter().flatten().copied())
                .collect()
        });
        let year = std::sync::Arc::new(super::Seasons { own, phases, stops });
        for t in year.phases {
            let def = &mut defs[usize::from(t.0)];
            if def.leaves.as_ref().is_some_and(|y| y.own != own) {
                return Err(err(format!("`{}` is in another plant's year", def.id)));
            }
            def.leaves = Some(year.clone());
        }
    }
    Ok(())
}

/// Marks what a fire leaves ([`TerrainDef::remains`]).
fn mark_remains(defs: &mut [TerrainDef]) {
    let remains: Vec<TerrainId> = (defs.iter())
        .filter_map(|d| d.burn.and_then(|b| b.leaves))
        .collect();
    for t in remains {
        defs[usize::from(t.0)].remains = true;
    }
}

/// A closed door that breaks or burns away leaves the ground it stood on, so it has one to
/// leave where its cell and level name none: the `ground` of the open door it opens to.
fn check_door_ground(defs: &[TerrainDef]) -> Result<(), String> {
    for def in defs.iter().filter(|d| d.is_closed_door()) {
        let open = (def.opens_to).and_then(|t| defs[usize::from(t.0)].ground);
        let leaves = def.burn.is_some_and(|b| b.leaves.is_some());
        if open.is_none() && (def.kicked_in.is_some() || (def.burn.is_some() && !leaves)) {
            return Err(format!(
                "terrain `{}`: it breaks or burns away to the ground it stood on, so the door it \
                 opens to needs a `ground`",
                def.id
            ));
        }
    }
    Ok(())
}

/// Checks a terrain type's ice fields: water that freezes or ice, not both; both
/// are walkable (water that freezes may be deep water instead, `swim`), transparent, give no
/// light, and are neither doors nor stairs (ice and water trade places as it freezes and thaws,
/// under whoever stands there, so nothing else may change with them).
fn check_terrain_ice(spec: &terrain::TerrainSpec) -> Result<(), String> {
    if spec.freeze.is_none() && spec.ice.is_none() {
        return Ok(());
    }
    if spec.freeze.is_some() && spec.ice.is_some() {
        return Err("terrain is water that freezes (`freeze`) or ice (`ice`), not both".into());
    }
    let footing = spec.walkable || (spec.swim && spec.freeze.is_some());
    let plain = footing
        && spec.transparent
        && spec.light.is_none()
        && spec.stairs.is_none()
        && spec.opens_to.is_none()
        && spec.closes_to.is_none()
        && spec.walk_percent.is_none();
    if !plain {
        return Err(
            "water that freezes and ice must be walkable (or deep water that freezes), \
                    transparent, without a light, and neither a door nor stairs nor overworld terrain"
                .into(),
        );
    }
    if spec.ice.is_some() && spec.variants.chars().any(char::is_whitespace) {
        return Err("ice shows a mark on every cell: no blank among its `variants`".into());
    }
    Ok(())
}

/// Checks a terrain type's kicking fields: only a closed door breaks (its `sturdiness`), and
/// only a door that breaks leaves `pieces`; a statue has a `sturdiness` of its own, and no
/// `pieces`, `opens_to`, or `chest` the kick or the chest code would read instead.
fn check_kicking(spec: &terrain::TerrainSpec) -> Result<(), String> {
    if spec.statue {
        return if spec.sturdiness.is_some()
            && spec.pieces.is_none()
            && spec.opens_to.is_none()
            && spec.chest.is_none()
        {
            Ok(())
        } else {
            Err("a `statue` has a `sturdiness`, and no `pieces`, `opens_to`, or `chest`".into())
        };
    }
    if spec.sturdiness.is_some() && spec.opens_to.is_none() {
        return Err("only closed doors (`opens_to`) break when kicked".into());
    }
    if spec.pieces.is_some() && spec.sturdiness.is_none() {
        return Err("only a door that breaks (`sturdiness`) leaves `pieces`".into());
    }
    Ok(())
}

/// The chest terrains: at most one each of shut, open, and smashed (the code
/// finds each by its state); a shut chest is not walkable (it opens as one walks into it), open
/// and smashed ones are; none is a door, stairs, or breakable. Deep water (`swim`) is not
/// walkable: swimming is the way onto it.
fn check_chests(defs: &[TerrainDef]) -> Result<(), String> {
    for state in crate::chest::ChestState::ALL {
        let of: Vec<&TerrainDef> = defs.iter().filter(|d| d.chest == Some(*state)).collect();
        if of.len() > 1 {
            return Err(format!(
                "terrain `{}` and `{}` are both a {} chest",
                of[0].id,
                of[1].id,
                state.id()
            ));
        }
    }
    if let Some(def) = defs.iter().find(|d| d.swim && d.walkable) {
        return Err(format!(
            "terrain `{}`: deep water (`swim`) is not walkable",
            def.id
        ));
    }
    for def in defs.iter().filter(|d| d.chest.is_some()) {
        let shut = def.is_shut_chest();
        if def.walkable == shut {
            return Err(format!(
                "terrain `{}`: a shut chest is not walkable, an open or smashed one is",
                def.id
            ));
        }
        if def.is_door() || def.stairs.is_some() || def.breaks.is_some() || def.kicked_in.is_some()
        {
            return Err(format!(
                "terrain `{}`: a chest is no door, stairs, or wall (its band says how it breaks)",
                def.id
            ));
        }
    }
    Ok(())
}

/// What a cell of each terrain is drawn as (#3626): plain ground, a feature on its `ground`, or
/// a declared `form` that fills the cell, and only one of them. A feature names plain ground, has
/// no `bg` of its own, and takes its default ground's as the colour it has where nothing draws
/// it over its cell's ground. So nothing that stands on a cell can own a background: what is
/// solid, opaque, tall, lit, a door, or stairs is no plain ground, and must say which it is.
fn ground_features(
    specs: &[(&str, terrain::TerrainSpec)],
    defs: &mut [TerrainDef],
) -> Result<(), ContentError> {
    for (i, (file, spec)) in specs.iter().enumerate() {
        let err = |m: &str| ContentError::new(file, format!("terrain `{}`: {m}", spec.id));
        let def = &defs[i];
        let Some(ground) = def.ground else {
            return Err(err(match (def.is_ground(), def.form) {
                (true, Some(_)) => "plain ground has no `form`",
                (true, None) if def.height > 0 && !def.roofed => {
                    "plain ground has no `height`: what stands on a cell names its `ground`"
                }
                (false, None) => {
                    "it is no plain ground (walkable, transparent, no door, stairs, or light): \
                     name the `ground` it stands on, or the `form` that fills its cell"
                }
                _ => continue,
            }));
        };
        if spec.form.is_some() {
            return Err(err(
                "a feature (`ground`) has no `form`: it stands on its ground",
            ));
        }
        if spec.bg.is_some() {
            return Err(err(
                "a feature (`ground`) is drawn over its ground: it has no `bg`",
            ));
        }
        let under = &defs[usize::from(ground.0)];
        if !under.is_ground() {
            return Err(err(
                "`ground` names plain ground: walkable, transparent, and no feature, door, \
                 stairs, or light",
            ));
        }
        defs[i].bg = under.bg;
    }
    Ok(())
}
