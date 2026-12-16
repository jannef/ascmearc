//! The terrain and creatures the outdoor generators build with, looked up by id once.

use crate::content::{Content, CreatureId, TerrainId};

/// Terrain and creature ids for local areas. Content with an overworld must provide them (checked
/// when content loads).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kit {
    /// The open ground of outdoor vaults (it takes the area's own ground).
    pub void: TerrainId,
    pub grass: TerrainId,
    /// Open country's crests.
    pub dry_grass: TerrainId,
    pub tall_grass: TerrainId,
    pub flowers: TerrainId,
    pub buttercups: TerrainId,
    pub bluebells: TerrainId,
    pub bush: TerrainId,
    pub reeds: TerrainId,
    pub tree: TerrainId,
    pub pine: TerrainId,
    pub spruce: TerrainId,
    pub dead_tree: TerrainId,
    pub boulder: TerrainId,
    pub crag: TerrainId,
    /// A mountain's rock face, where it reaches into the land beside it (`borders.rs`).
    pub wall: TerrainId,
    pub standing_stone: TerrainId,
    /// Still water: ponds, pools, lake shores.
    pub water: TerrainId,
    /// Deep water: the middle of a lake, where only a swimmer goes.
    pub deep_water: TerrainId,
    /// Running water: rivers.
    pub running_water: TerrainId,
    /// Shallow water: streams.
    pub shallow_water: TerrainId,
    pub road: TerrainId,
    /// Where a road crosses water.
    pub bridge: TerrainId,
    /// Farmland's fields: ploughed, stubbled, and cropped strips.
    pub plough: TerrainId,
    pub stubble: TerrainId,
    pub crop: TerrainId,
    /// The lines between the fields: fences and walls (and hedges, bushes).
    pub fence: TerrainId,
    pub drystone_wall: TerrainId,
    /// A field's gate, closed: a door.
    pub gate: TerrainId,
    pub deer: CreatureId,
}

impl Kit {
    /// Looks up the ids and checks what the generators rely on.
    pub(crate) fn resolve(content: &Content) -> Result<Self, String> {
        let terrain = |id: &str| {
            content
                .terrain_id(id)
                .ok_or_else(|| format!("local areas need terrain `{id}`"))
        };
        let creature = |id: &str| {
            content
                .creature_id(id)
                .ok_or_else(|| format!("local areas need creature `{id}`"))
        };
        let kit = Kit {
            void: terrain("void")?,
            grass: terrain("grass")?,
            dry_grass: terrain("dry_grass")?,
            tall_grass: terrain("tall_grass")?,
            flowers: terrain("flowers")?,
            buttercups: terrain("buttercups")?,
            bluebells: terrain("bluebells")?,
            bush: terrain("bush")?,
            reeds: terrain("reeds")?,
            tree: terrain("tree")?,
            pine: terrain("pine")?,
            spruce: terrain("spruce")?,
            dead_tree: terrain("dead_tree")?,
            boulder: terrain("boulder")?,
            crag: terrain("crag")?,
            wall: terrain("wall")?,
            standing_stone: terrain("standing_stone")?,
            water: terrain("water")?,
            deep_water: terrain("deep_water")?,
            running_water: terrain("running_water")?,
            shallow_water: terrain("shallow_water")?,
            road: terrain("dirt_road")?,
            bridge: terrain("bridge")?,
            plough: terrain("plough")?,
            stubble: terrain("stubble")?,
            crop: terrain("crop")?,
            fence: terrain("fence")?,
            drystone_wall: terrain("drystone_wall")?,
            gate: terrain("gate_closed")?,
            deer: creature("deer")?,
        };
        let def = |t: TerrainId| content.terrain(t);
        let walkable = [
            kit.grass,
            kit.dry_grass,
            kit.tall_grass,
            kit.flowers,
            kit.buttercups,
            kit.bluebells,
            kit.bush,
            kit.reeds,
            kit.water,
            kit.running_water,
            kit.shallow_water,
            kit.road,
            kit.bridge,
            kit.plough,
            kit.stubble,
            kit.crop,
        ];
        let solid = [
            kit.tree,
            kit.pine,
            kit.spruce,
            kit.dead_tree,
            kit.boulder,
            kit.crag,
            kit.wall,
            kit.standing_stone,
            kit.fence,
            kit.drystone_wall,
        ];
        let checks = [
            (
                walkable.iter().all(|t| def(*t).walkable),
                "ground, plants, fields, water, roads, and bridges must be walkable",
            ),
            (
                solid.iter().all(|t| !def(*t).walkable),
                "trees, boulders, crags, rock, standing stones, fences, and walls must not be walkable",
            ),
            (
                def(kit.gate).is_closed_door(),
                "`gate_closed` must be a closed door",
            ),
            (
                def(kit.running_water).flows() && !def(kit.water).flows(),
                "`running_water` must flow and `water` must be still",
            ),
            (
                !def(kit.bridge).flows() && def(kit.bridge).stairs.is_none(),
                "`bridge` must be plain ground",
            ),
        ];
        match checks.iter().find(|(ok, _)| !ok) {
            Some((_, problem)) => Err(format!("local areas: {problem}")),
            None => Ok(kit),
        }
    }
}
