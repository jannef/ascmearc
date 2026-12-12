//! The overworld and its local areas.
//!
//! A campaign's overworld is its one level of kind `overworld`: a map of the land at large in the usual
//! level format, with overworld terrain (each with `travel_minutes`) and locations, which are
//! stairs down to other levels. Every other overworld cell whose terrain names a `local` ground
//! leads into a **local area**, an outdoor level generated on the first visit
//! ([`crate::mapgen`]) whose id is `local:x,y` after its overworld cell. Like a dungeon branch
//! level, it then persists with the run. What the area looks like follows the [`Landscape`] of
//! its cell and of the cells around it (a river or a lake beside it, a road through it).

use super::{Content, EdgeExit, HiddenLocation, LevelKind, LevelTemplate, StairsDir, TerrainId};
use crate::geom::{Dir, Pos};
use serde::Deserialize;
use std::collections::BTreeMap;

const LOCAL_PREFIX: &str = "local:";

/// The level id of the local area of overworld cell `p`, e.g. `local:12,30`.
pub fn local_area_id(p: Pos) -> String {
    format!("{LOCAL_PREFIX}{},{}", p.x, p.y)
}

/// The overworld cell of a local area id such as `local:12,30`. Only the canonical spelling is
/// accepted (no signs, spaces, or leading zeros), so one cell has exactly one id.
pub fn parse_local_area(id: &str) -> Option<Pos> {
    let (x, y) = id.strip_prefix(LOCAL_PREFIX)?.split_once(',')?;
    let coord = |s: &str| -> Option<i32> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    };
    let p = Pos::new(coord(x)?, coord(y)?);
    (local_area_id(p) == id).then_some(p)
}

/// What the land of an overworld terrain is like at the scale of a local area (`landscape` in
/// `data/terrain/`): which generator builds the local areas of its cells, and what it adds
/// to the local areas beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Landscape {
    /// Open dry grass, a lone tree here and there.
    Plains,
    /// Green meadows with flowers and copses.
    Grassland,
    /// Woods with clearings.
    Forest,
    /// Thick woods crossed by game trails.
    DenseForest,
    /// Rocky slopes, crags, and boulders.
    Hills,
    /// Marsh, pools, and reeds.
    Swamp,
    /// Fields in blocks behind hedges, fences, and walls, with lanes between them.
    Farmland,
    /// A road: it runs through the local area towards the neighboring roads and locations; the
    /// land around it is like the neighbors'.
    Road,
    /// Running water: a river along that side of the neighboring local areas.
    River,
    /// Open water: a lake shore along that side of the neighboring local areas.
    Lake,
}

impl Landscape {
    /// Land a local area can be made of (not a road, not water).
    pub const fn is_land(self) -> bool {
        !matches!(self, Landscape::Road | Landscape::River | Landscape::Lake)
    }

    /// Its id in data: `dense_forest`.
    pub const fn id(self) -> &'static str {
        match self {
            Landscape::Plains => "plains",
            Landscape::Grassland => "grassland",
            Landscape::Forest => "forest",
            Landscape::DenseForest => "dense_forest",
            Landscape::Hills => "hills",
            Landscape::Swamp => "swamp",
            Landscape::Farmland => "farmland",
            Landscape::Road => "road",
            Landscape::River => "river",
            Landscape::Lake => "lake",
        }
    }
}

/// A local area: the overworld it belongs to, its cell, and the terrain there.
#[derive(Clone, Copy, Debug)]
pub struct LocalArea<'a> {
    pub overworld: &'a LevelTemplate,
    pub pos: Pos,
    pub terrain: TerrainId,
    /// The ground the local area is made of (the overworld terrain's `local`).
    pub ground: TerrainId,
    /// The landscape of the overworld terrain: land or a road (content validation guarantees
    /// one).
    pub landscape: Landscape,
}

impl LocalArea<'_> {
    /// The overworld terrain next to the area's cell in direction `dir`, if on the map.
    pub fn neighbor(&self, dir: Dir) -> Option<TerrainId> {
        self.overworld.terrain.get(self.pos.step(dir)).copied()
    }
}

/// Gives every hand-made outdoor level that an overworld location leads into (its stairs down,
/// or a hidden location's `to`) that location as its edge exit: walking off its edge, or the quick
/// leave, returns to the location's cell, as from a local area. The first location in the
/// overworld's order wins; a level with stairs of its own keeps them as well.
pub(super) fn link_edge_exits(levels: &mut BTreeMap<String, LevelTemplate>) {
    let mut exits: Vec<(String, EdgeExit)> = Vec::new();
    for overworld in (levels.values()).filter(|l| l.kind == LevelKind::Overworld) {
        let stairs = (overworld.stairs.iter())
            .filter(|s| s.dir == StairsDir::Down)
            .filter_map(|s| Some((s.to?.to_string(), s.pos)));
        let hidden = (overworld.hidden.iter()).filter_map(|(p, h)| Some((h.to?.to_string(), *p)));
        for (to, pos) in stairs.chain(hidden) {
            exits.push((
                to,
                EdgeExit {
                    to: overworld.id.clone(),
                    pos,
                },
            ));
        }
    }
    for (to, exit) in exits {
        if let Some(level) = levels.get_mut(&to)
            && level.kind == LevelKind::Outdoor
            && level.exit.is_none()
        {
            level.exit = Some(exit);
        }
    }
}

/// Leads every location of an overworld whose terrain has a `local` ground (a steading,
/// docs/design/level-generators.md §6.6) into its own square: its stairs' `to` is its cell's
/// `local:x,y`, generated by the local pipeline like any other square. A legend gives such a
/// location no `to` of its own.
pub(super) fn link_steadings(
    levels: &mut BTreeMap<String, LevelTemplate>,
    terrain: &[super::TerrainDef],
) -> Result<(), (String, String)> {
    for overworld in (levels.values_mut()).filter(|l| l.kind == LevelKind::Overworld) {
        for link in &mut overworld.stairs {
            let Some(at) = overworld.terrain.get(link.pos) else {
                continue;
            };
            if terrain[at.0 as usize].local.is_none() {
                continue;
            }
            if let Some(to) = &link.to {
                let why = format!(
                    "the location at {} leads into its own square: give it no `to` (it has `{to}`)",
                    link.pos
                );
                return Err((overworld.id.clone(), why));
            }
            link.to = Some(local_area_id(link.pos).into());
        }
    }
    Ok(())
}

impl Content {
    /// The campaign `campaign`'s hidden location `id` and its cell,
    /// if one of its levels has one by that id ([`Content::hidden_locations`]).
    pub fn hidden_location<'a>(
        &'a self,
        campaign: &'a str,
        id: &str,
    ) -> Option<(Pos, &'a HiddenLocation)> {
        (self.hidden_locations(campaign))
            .find(|(_, _, h)| h.id == id)
            .map(|(_, p, h)| (p, h))
    }

    /// Every hidden location of campaign `campaign` with its level's id and its cell: its
    /// overworld's, then those of its other hand-made levels in level id order (ids are unique
    /// within a campaign, `Content::validate`).
    pub fn hidden_locations<'a>(
        &'a self,
        campaign: &'a str,
    ) -> impl Iterator<Item = (&'a str, Pos, &'a HiddenLocation)> + 'a {
        let overworld = self.overworld_of(campaign);
        let others = (self.levels.values()).filter(move |l| {
            l.kind != LevelKind::Overworld
                && !l.hidden.is_empty()
                && self.level_campaign(&l.id).unwrap_or_default() == campaign
        });
        (overworld.into_iter().chain(others))
            .flat_map(|l| (l.hidden.iter()).map(move |(p, h)| (l.id.as_str(), *p, h)))
    }

    /// Every hidden location the generated levels of campaign `campaign` keep (a
    /// `[[dungeon.levels]]` row's `hidden`, its cell picked as the level is made:
    /// `mapgen/hidden.rs`), with its level's id, by branch id and depth. Each is the far end of
    /// one of [`Content::hidden_locations`] with the same id (`Content::validate`).
    pub fn generated_hidden_locations<'a>(
        &'a self,
        campaign: &'a str,
    ) -> impl Iterator<Item = (String, &'a HiddenLocation)> + 'a {
        (self.dungeons.values())
            .filter(move |d| d.campaign.as_deref().unwrap_or_default() == campaign)
            .flat_map(|d| d.hidden_locations())
    }

    /// The local area with level id `id` (`local:x,y`) of campaign `campaign`'s overworld
    /// ([`Content::overworld_of`]), if it has an explorable cell there: in bounds, walkable,
    /// with a `local` ground. A location has one only where its terrain names a `local` ground
    /// (a steading, whose stairs lead into its own square: [`link_steadings`]).
    pub fn local_area(&self, campaign: &str, id: &str) -> Option<LocalArea<'_>> {
        let pos = parse_local_area(id)?;
        self.local_area_at(self.overworld_of(campaign)?, pos)
    }

    /// The local area of cell `pos` of `overworld`, as [`Content::local_area`].
    pub fn local_area_at<'a>(
        &'a self,
        overworld: &'a LevelTemplate,
        pos: Pos,
    ) -> Option<LocalArea<'a>> {
        let terrain = *overworld.terrain.get(pos)?;
        let def = self.terrain(terrain);
        let ground = def.local.filter(|_| def.walkable)?;
        Some(LocalArea {
            overworld,
            pos,
            terrain,
            ground,
            landscape: def.landscape?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_area_ids_round_trip_and_are_canonical() {
        let p = Pos::new(12, 30);
        assert_eq!(local_area_id(p), "local:12,30");
        assert_eq!(parse_local_area("local:12,30"), Some(p));
        assert_eq!(parse_local_area("local:0,0"), Some(Pos::new(0, 0)));
        for bad in [
            "local:012,30",
            "local:-1,3",
            "local:+1,3",
            "local:1, 3",
            "local:1,",
            "local:1",
            "local:1,2,3",
            "depths:1",
            "local:99999999999,1",
        ] {
            assert_eq!(parse_local_area(bad), None, "{bad}");
        }
    }

    fn load_with(edit: impl FnOnce(&mut super::super::ContentFiles)) -> Result<Content, String> {
        let mut files = super::super::ContentFiles::builtin();
        edit(&mut files);
        Content::load(&files).map_err(|e| e.to_string())
    }

    #[test]
    fn overworlds_are_validated() {
        let overworld = |extra: &str, map: &str| {
            format!(
                "name = \"W\"\nkind = \"overworld\"\n{extra}map = '''\n{map}'''\n[legend]\n\".\" = \"plains\"\n\"#\" = \"floor\"\n"
            )
        };
        let err = load_with(|f| {
            f.insert(
                "campaigns/showcase/levels/overworld.toml",
                &overworld("", "..#\n"),
            )
        });
        assert!(
            err.as_ref()
                .is_err_and(|e| e.contains("`floor` is walkable but has no travel_minutes")),
            "{err:?}"
        );
        let err = load_with(|f| {
            f.insert(
                "campaigns/showcase/levels/second.toml",
                &overworld("", "...\n"),
            )
        });
        assert!(
            err.as_ref()
                .is_err_and(|e| e.contains("can have only one level of kind `overworld`")),
            "{err:?}"
        );
        let region = "[[region]]\nname = \"Far\"\narea = [0, 0, 3, 0]\n";
        let err = load_with(|f| {
            let text = format!("{}{region}", overworld("", "...\n"));
            f.insert("campaigns/showcase/levels/overworld.toml", &text);
        });
        assert!(
            err.as_ref()
                .is_err_and(|e| e.contains("region `Far` area [0, 0, 3, 0]")),
            "{err:?}"
        );
        let terrain = |from: &str, to: &str| {
            load_with(|f| {
                let text = f.table_text("terrain").replacen(from, to, 1);
                f.replace_table("terrain", &text);
            })
        };
        let err = terrain("local = \"grass\"", "local = \"wall\"");
        assert!(err.is_err_and(|e| e.contains("local area ground must be walkable")));
        let err = terrain("local = \"grass\"", "local = \"lawn\"");
        assert!(err.is_err_and(|e| e.contains("unknown terrain `lawn`")));
        for landscape in ["", "landscape = \"lake\""] {
            let err = terrain("landscape = \"plains\"", landscape);
            assert!(
                err.as_ref().is_err_and(
                    |e| e.contains("`plains` has a local area but no land or road `landscape`")
                ),
                "{err:?}"
            );
        }
        let err = terrain("landscape = \"plains\"", "landscape = \"meadow\"");
        assert!(err.is_err_and(|e| e.contains("unknown variant `meadow`")));
    }

    #[test]
    fn builtin_overworld_cells_have_local_areas_but_locations_do_not() {
        let content = crate::test_support::builtin();
        let overworld = content.overworld_of("showcase").expect("an overworld");
        let mut explorable = 0;
        for y in 0..overworld.terrain.height() {
            for x in 0..overworld.terrain.width() {
                let p = Pos::new(x, y);
                let def = content.terrain(overworld.terrain[p]);
                let local = content.local_area("showcase", &local_area_id(p));
                if def.stairs.is_some() || !def.walkable {
                    assert!(local.is_none(), "{p} {}", def.id);
                }
                if let Some(area) = local {
                    assert!(content.terrain(area.ground).walkable);
                    assert!(content.has_level("showcase", &local_area_id(p)));
                    explorable += 1;
                }
            }
        }
        assert!(explorable > 1000, "{explorable} explorable cells");
        let outside = Pos::new(overworld.terrain.width(), 0);
        assert!(!content.has_level("showcase", &local_area_id(outside)));
    }
}
