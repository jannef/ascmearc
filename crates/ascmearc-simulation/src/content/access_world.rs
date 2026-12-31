//! Content's accessors for the world: terrain, light and sight, levels, dungeon branches,
//! scenarios, time and sky, and the places that offer something.

use super::{
    Content, DangerRule, DungeonDef, LevelTemplate, LightPreset, MoonDef, Offer, OutcomeTable,
    OutcomeTables, RoomEffectDef, RoomEffectId, RoomEffects, ScenarioDef, SkyDef, Spawning,
    TerrainId, Vault, VisionProfile, danger, parse_branch_level, parse_instance,
};
use super::{Placement, centred};
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::light::Area;
use crate::temperature::{self, Temperature};
use std::collections::BTreeSet;

impl Content {
    /// The ground terrain `id` stands on where its cell and level say nothing: a feature's own
    /// default (`TerrainDef::ground`), a closed door's the open door's it opens to.
    pub fn default_ground(&self, id: TerrainId) -> Option<TerrainId> {
        let def = self.terrain(id);
        def.ground
            .or_else(|| def.opens_to.and_then(|open| self.terrain(open).ground))
    }

    /// The height of the tallest terrain (sun shadows reach no farther than its shadow).
    pub fn tallest_terrain(&self) -> u8 {
        self.terrain.iter().map(|t| t.height).max().unwrap_or(0)
    }

    /// The terrain ice looks like (thin ice, ice, thick ice), each with the
    /// thinnest ice that looks like it in mm, thinnest first; empty if nothing freezes.
    pub fn ice_terrain(&self) -> &[(u16, TerrainId)] {
        &self.ice
    }

    /// What ice `um` micrometres thick looks like; `None` when it is too thin to be more than
    /// the water beneath (thinner than the thinnest ice terrain).
    pub fn ice_look(&self, um: u32) -> Option<TerrainId> {
        (self.ice.iter().rev())
            .find(|(mm, _)| um >= u32::from(*mm) * 1000)
            .map(|(_, t)| *t)
    }

    /// The terrain of a chest in `state` (the one whose `chest` field says so), if there is one.
    /// The statue a stoned creature leaves, if the terrain has one.
    pub fn statue_terrain(&self) -> Option<TerrainId> {
        (self.terrain.iter())
            .position(|d| d.statue.is_some())
            .map(|i| TerrainId(i as u16))
    }

    /// A shop's glass case, if the terrain has one.
    pub fn case_terrain(&self) -> Option<TerrainId> {
        (self.terrain.iter())
            .position(|d| d.case)
            .map(|i| TerrainId(i as u16))
    }

    /// The open air outside a tower's footprint on a floor above the ground (`air`,
    /// docs/dev/world.md), whose seen cells show the level below; `None` if the content has no
    /// such terrain.
    pub fn air(&self) -> Option<TerrainId> {
        self.terrain_id("air")
    }

    pub fn chest_terrain(&self, state: crate::chest::ChestState) -> Option<TerrainId> {
        (self.terrain.iter())
            .position(|d| d.chest == Some(state))
            .map(|i| TerrainId(i as u16))
    }

    /// The most lights the renderer draws as lights of their own at once (flickering, shaded
    /// by creatures, and in dynamic light per pixel): `slots` at the top of `data/lights.toml`,
    /// 1 to 96. The lights past them are drawn steady, with the cells' other light. They cap the
    /// snapshot's lights only: the client's own (a missile's, a spell effect's) come after them,
    /// up to the renderer's 96. Presentation only: the rules never read it.
    pub fn light_slots(&self) -> usize {
        self.light_slots
    }

    pub fn light_presets(&self) -> &[LightPreset] {
        &self.lights
    }

    /// The vision profile with id `name`.
    pub fn vision(&self, name: &str) -> Option<&VisionProfile> {
        self.vision_index(name).map(|i| self.visions.at(i))
    }

    /// A hand-made level. Generated levels (`depths:3`, `local:12,30`) are not stored here; see
    /// [`Content::has_level`] and [`crate::mapgen`].
    pub fn level(&self, id: &str) -> Option<&LevelTemplate> {
        self.levels.named(id)
    }

    /// The line said as the player arrives on level `id` by stairs: a hand-made level's
    /// `arrival`, or its branch's on a branch's first level. It is said by its key,
    /// [`super::data_line::arrival`].
    pub fn arrival(&self, id: &str) -> Option<&str> {
        if let Some(template) = self.levels.named(id) {
            return template.arrival.as_deref();
        }
        match self.branch_level(id)? {
            (def, depth) if depth == def.first() => def.arrival.as_deref(),
            _ => None,
        }
    }

    /// Whether `id` names a hand-made level, a level of a dungeon branch, or a local area of
    /// campaign `campaign`'s overworld (`""`: of the one outside every campaign).
    pub fn has_level(&self, campaign: &str, id: &str) -> bool {
        self.levels.id(id).is_some()
            || self.branch_level(id).is_some()
            || self.local_area(campaign, id).is_some()
    }

    /// [`Self::level_display_name`] as the game says it: a hand-made level's name, a line of
    /// data, or a branch level's ([`DungeonDef::level_name_arg`]).
    pub fn level_name_arg(&self, id: &str) -> Option<crate::lang::Arg> {
        if self.levels.id(id).is_some() {
            return Some(super::place_word::level(id).into());
        }
        self.branch_level(id)
            .map(|(def, depth)| def.level_name_arg(depth))
    }

    /// What level `id` of campaign `campaign` is called, as its name is said: a hand-made or a
    /// branch level's ([`Self::level_name_arg`]), a local area's its overworld cell's terrain
    /// (`terrain:<id>`, "Road" as a label), or a steading's its location's name; `None` for an
    /// unknown id.
    pub fn said_level_name(&self, campaign: &str, id: &str) -> Option<crate::lang::Arg> {
        (self.level_name_arg(id)).or_else(|| {
            let area = self.local_area(campaign, id)?;
            let at = area.overworld.stairs.iter().find(|s| s.pos == area.pos);
            if let Some(name) = at.and_then(|s| s.name.clone()) {
                return Some(name);
            }
            let terrain = &self.terrain(area.terrain).id;
            Some(crate::lang::Phrase::id(format!("terrain:{terrain}")).into())
        })
    }

    /// The name a player would know a level by: a hand-made level's name or a branch level's
    /// generated name (e.g. "The Depths 3"). `None` for unknown ids and local areas.
    pub fn level_display_name(&self, id: &str) -> Option<String> {
        if let Some(level) = self.levels.named(id) {
            return Some(level.name.clone());
        }
        self.branch_level(id)
            .map(|(def, depth)| def.level_name(depth))
    }

    /// The branch and depth of a generated level id such as `depths:3`, if the branch exists and
    /// has that depth. A portal branch's levels are a Pit's, `hellegeat@7:3`, and only those:
    /// `hellegeat:3` is no level, nor is `depths@7:3`.
    pub fn branch_level(&self, id: &str) -> Option<(&DungeonDef, u32)> {
        let (branch, depth) = parse_branch_level(id)?;
        let (branch, pit) = match parse_instance(branch) {
            Some((branch, _)) => (branch, true),
            None => (branch, false),
        };
        let def = self.dungeons.named(branch)?;
        (def.portal.is_some() == pit).then_some(())?;
        def.plan(depth).map(|_| (def, depth))
    }

    /// How dangerous level `id` is and what lives there: its danger
    /// rule, the depth to read it at (1 on a hand-made level), and its spawning rules. `None`:
    /// danger 0, nothing comes (the overworld, local areas, every level that gives no `danger`).
    pub fn spawning(&self, id: &str) -> Option<(DangerRule, u32, &Spawning)> {
        if let Some(template) = self.levels.named(id) {
            let (rule, spawning) = template.spawning.as_ref()?;
            return Some((*rule, 1, spawning));
        }
        let (branch, depth) = self.branch_level(id)?;
        let plan = branch.plan(depth)?;
        let rule = plan.danger?;
        // Past the roster's top, an endless branch draws as at its top: nothing above a danger is
        // drawn, and nothing far below it.
        let depth = (branch.endless).map_or(depth, |e| depth.min(e.roster_depth));
        // An entrance's danger is read as its first floor's.
        let depth = depth.max(1);
        Some((rule, depth, plan.spawning.as_ref()?))
    }

    /// The odds a random draw on level `id` is made by ([`danger::draw`]): its spawning rules'
    /// with the most specific `dread_one_in`: a branch depth's
    /// own (its `[[dungeon.levels]]` entry, or an endless branch's curve at the floor's true
    /// depth) over the branch's over `[defaults]`'s; a hand-made level's file gives its own.
    /// Read at each draw, never stored. `None` where [`Content::spawning`] is.
    pub fn draw_odds_at(&self, id: &str) -> Option<danger::Odds> {
        let (_, _, spawning) = self.spawning(id)?;
        let mut odds = spawning.odds;
        if let Some((branch, depth)) = self.branch_level(id)
            && let Some(one_in) = branch.dread_one_in(depth)
        {
            odds.dread_one_in = one_in;
        }
        Some(odds)
    }

    /// The danger floor `id` stands at for a player of `player_level`: what [`Content::spawning`]
    /// gives, but on an endless branch the number that keeps rising past what is drawn.
    pub fn floor_danger(&self, id: &str, player_level: u8) -> u32 {
        if let Some((def, depth)) = self.branch_level(id)
            && def.endless.is_some()
            && let Some(rule) = def.plan(depth).and_then(|p| p.danger)
        {
            return rule.rising(depth);
        }
        (self.spawning(id)).map_or(0, |(rule, depth, _)| rule.at(depth, player_level).into())
    }

    /// The weather always on level `id`, whatever the day's: a climbing castle's roof's
    /// `roof_weather`; `None` anywhere else.
    pub fn level_weather(&self, id: &str) -> Option<crate::weather::Weather> {
        let (def, depth) = self.branch_level(id)?;
        def.roof_weather.filter(|_| def.is_roof(depth))
    }

    /// Whether level `id` is a storey above the ground with another right over it: a tower's
    /// floor, below its hand-made top, or a climbing castle's, below its roof. Not the castle's
    /// gate floor, round which the land lies: that one's own floor is under a roof
    /// (`mapgen/castle/gate.rs`).
    pub(crate) fn is_under_a_storey(&self, id: &str) -> bool {
        self.branch_level(id).is_some_and(|(def, depth)| {
            def.tower.is_some() || (def.climbs && depth > 1 && !def.is_roof(depth))
        })
    }

    /// Whether `id` is a branch's entrance, its level 0 on the land ([`DungeonDef::entrance`]).
    pub(crate) fn is_entrance(&self, id: &str) -> bool {
        matches!(self.branch_level(id), Some((_, 0)))
    }

    /// Whether `id` is an entrance that is a cave in the rock, not one drawn by hand.
    pub(crate) fn is_mouth(&self, id: &str) -> bool {
        self.is_entrance(id) && self.drawn(id).is_none()
    }

    /// The hand-made level that level `id` is, if it is a branch's entrance drawn by hand
    /// (`[dungeon.entrance] map`).
    pub(crate) fn drawn(&self, id: &str) -> Option<&LevelTemplate> {
        let (def, depth) = self.branch_level(id)?;
        self.level(def.plan(depth)?.map.as_deref()?)
    }

    /// Whether cell `p` of the land's square of level `id` is one its map paves (its `ground`), if
    /// it is an entrance drawn by hand.
    pub(crate) fn is_paved(&self, id: &str, p: Pos) -> bool {
        self.drawn(id).is_some_and(|map| {
            let size = (map.terrain.width(), map.terrain.height());
            let (o, at) = (Chunk::of(p).origin(), centred((CHUNK, CHUNK), size));
            let own = Pos::new(p.x - o.x - at.x, p.y - o.y - at.y);
            map.floor.is_some() && map.terrain.get(own).copied() == map.floor
        })
    }

    /// The cave of level `id` of a run of `campaign` and the temperature it keeps, if it is a
    /// branch's entrance in the rock, in the cells of the square it lies in, or of the floor alone,
    /// whichever has `size` ([`LevelState::caves`]).
    ///
    /// [`LevelState::caves`]: crate::world::LevelState::caves
    pub(crate) fn cave_of(
        &self,
        (campaign, id): (&str, &str),
        size: (i32, i32),
    ) -> Option<(Area, Temperature)> {
        let (def, depth) = self.branch_level(id)?;
        let place = (self.world_of(campaign)?.place(id)).filter(|_| self.is_mouth(id))?;
        let cells = match size == (place.cells.w, place.cells.h) {
            true => Placement::alone(size).cells,
            false => place.in_chunk().cells,
        };
        let far = Pos::new(cells.x + cells.w - 2, cells.y + cells.h - 2);
        let area = Area {
            min: Pos::new(cells.x + 1, cells.y + 1),
            max: far,
        };
        let own = def.plan(depth)?.temperature;
        let usual = Temperature::degrees(temperature::UNDERGROUND.into());
        Some((area, own.unwrap_or(usual)))
    }

    /// Whether `id` is a floor that is gone when it is left (`world/levels/endless.rs`): an endless
    /// branch's, made anew from a stream of its own on every arrival, or a Pit's, made the same
    /// again from its id.
    pub fn is_endless_floor(&self, id: &str) -> bool {
        self.branch_level(id)
            .is_some_and(|(def, _)| def.endless.is_some() || def.portal.is_some())
    }

    /// Whether `id` is a floor of a Pit, an instance of a portal branch.
    pub fn is_portal_floor(&self, id: &str) -> bool {
        self.branch_level(id)
            .is_some_and(|(def, _)| def.portal.is_some())
    }

    /// The hand-made level whose stairs (or hidden location) lead to level `id`, if one does:
    /// where an endless branch's or a way up's first floor climbs out to, however it was reached.
    pub fn way_into(&self, id: &str) -> Option<&str> {
        let leads = |to: &Option<crate::ident::Ident>| to.as_deref() == Some(id);
        (self.levels.iter())
            .find(|l| {
                l.stairs.iter().any(|s| leads(&s.to)) || l.hidden.values().any(|h| leads(&h.to))
            })
            .map(|from| from.id.as_str())
    }

    /// Whether stairs on level `from` leading to level `to` are a way out: from a floor of
    /// a dungeon branch to a level of none (the overworld, a hand-made level), as a first floor's
    /// `<` climbs out, not on to another floor; a tower's last floor's `<` up to its hand-made
    /// top is its way on, not out.
    pub fn is_way_out(&self, from: &str, to: &str) -> bool {
        (self.branch_level(from))
            .is_some_and(|(def, _)| def.tower.as_ref().is_none_or(|tower| tower.top != to))
            && self.branch_level(to).is_none()
    }

    pub fn dungeon(&self, id: &str) -> Option<&DungeonDef> {
        self.dungeons.named(id)
    }

    pub fn dungeons(&self) -> impl Iterator<Item = &DungeonDef> {
        self.dungeons.iter()
    }

    /// The caves generator's configured parameters, whose lamps light a floor's last attempt of
    /// any generator (`mapgen/caves.rs`).
    pub(crate) fn caves_params(&self) -> &super::CavesParams {
        &self.generators.caves
    }

    pub(crate) fn cave_style(&self, style: super::Ref<super::CaveStyle>) -> &super::CaveStyle {
        self.cave_styles.list.at(style.id())
    }

    #[cfg(test)]
    pub(crate) fn cave_styles(&self) -> impl Iterator<Item = super::Ref<super::CaveStyle>> {
        (self.cave_styles.list.ids()).map(|(id, _)| super::Ref::of(id))
    }

    /// How a branch places its floors' stairs (`mapgen/stairs.rs`).
    pub(crate) fn stairs_params(&self) -> super::StairsParams {
        self.generators.stairs
    }

    /// Vaults, sorted by id.
    pub fn vaults(&self) -> &[Vault] {
        &self.vaults
    }

    /// The vault named `id`.
    pub fn vault(&self, id: &str) -> Option<&Vault> {
        self.vaults.named(id)
    }

    pub fn levels(&self) -> impl Iterator<Item = &LevelTemplate> {
        self.levels.iter()
    }

    pub fn scenario(&self, id: &str) -> Option<&ScenarioDef> {
        self.scenarios.named(id)
    }

    pub fn scenarios(&self) -> impl Iterator<Item = &ScenarioDef> {
        self.scenarios.iter()
    }

    /// The outcome tables (`data/outcomes/`): what a place's ability
    /// draws.
    pub fn outcomes(&self) -> &OutcomeTables {
        &self.outcomes
    }

    /// What a place offers beside a cell of terrain `terrain` (Pray at
    /// an old altar), and the outcome table it draws on: the first effect whose `feature`
    /// it is and that `offers` something. `None` for any other terrain (a spent altar).
    pub fn offer_at(&self, terrain: TerrainId) -> Option<(Offer, &OutcomeTable)> {
        (self.room_effects.defs().iter())
            .filter(|e| e.feature == Some(terrain))
            .find_map(|e| {
                let (offer, table) = e.offers.as_ref()?;
                Some((*offer, self.outcomes.get(table)?))
            })
    }

    /// What a place offers beside a cell of terrain `terrain`, with an outcome table or without
    /// one: the first effect whose `feature` it is, and that `offers` something.
    pub fn offer(&self, terrain: TerrainId) -> Option<Offer> {
        (self.room_effects.defs().iter())
            .filter(|e| e.feature == Some(terrain))
            .find_map(|e| e.offers.as_ref().map(|(offer, _)| *offer))
    }

    /// The moons, in `data/sky.toml` order.
    pub fn moons(&self) -> &[MoonDef] {
        &self.sky.moons
    }

    /// The sky's frame and the moons (`data/sky.toml`).
    pub fn sky(&self) -> &SkyDef {
        &self.sky
    }

    /// The effects of special rooms and how often generated levels get them
    /// (`data/room_effects/`; none without it).
    pub fn room_effects(&self) -> &RoomEffects {
        &self.room_effects
    }

    pub fn room_effect(&self, id: RoomEffectId) -> &RoomEffectDef {
        self.room_effects.get(id)
    }

    /// Every glyph content may display (for building the glyph atlas).
    pub fn glyphs(&self) -> BTreeSet<char> {
        let terrain = (self.terrain.iter())
            .flat_map(|t| std::iter::once(t.glyph).chain(t.variants.iter().copied()));
        let creatures = self.creatures.iter().map(|c| c.glyph);
        let objects = (self.objects.iter()).flat_map(|o| std::iter::once(o.glyph).chain(o.missile));
        let traps = self.traps.iter().map(|t| t.glyph);
        terrain
            .chain(creatures)
            .chain(objects)
            .chain(traps)
            .collect()
    }
}
