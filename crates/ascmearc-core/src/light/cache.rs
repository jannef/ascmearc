//! Light sources per level and their cached shadow masks.
//!
//! A mask depends only on the source's position, its preset, and opacity within its radius, so
//! it is computed once and reused until the source moves or a cell within its radius changes
//! ([`LightCache::terrain_changed`]). The cache is derived data: it is never saved, and a cold
//! cache gives exactly the same light as a warm one.

use super::{Light, falloff};
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, LightId, LightPreset, Trait};
use crate::fov::compute_fov;
use crate::geom::Pos;
use crate::world::{ActorId, LevelState, WorldState};
use std::collections::BTreeMap;

/// How many chunks out from the anchor light gathers its sources on a world-sized level: the
/// anchor's 3 × 3 (focus) and the 16 around it (the ring; `docs/design/continuous-world.md`
/// §5.1, §6.1). On such a level with no anchor yet, around the chunk of the cell asked about.
pub(crate) const RING: i32 = 2;

/// Key tag for lights carried by actors (creature lights).
const CARRIED: u64 = 1 << 63;
/// Extra key tag for the light the player has ready (a lantern in the Tool slot).
const OWN_LIGHT: u64 = 1 << 62;
/// Extra key tag for the light of a glowing magic item an actor wears or wields.
const GLOW: u64 = 1 << 61;
/// Extra key tag for the light an actor always sheds (Inner light).
const INNER: u64 = 1 << 59;
/// Extra key tag for the light of a status that sheds one (Lit, the Light spell's).
const LIT: u64 = 1 << 58;
/// Extra key tag for a spell's flash on a cell (`world/magic/flash.rs`): with the carried tag
/// and the cell in the low bits, which no actor's id (below 2³²) sets, so a flash's key is
/// never another source's and the client tells one by it ([`is_flash`]).
const FLASH: u64 = 1 << 57;
/// The sun's key: the own-light tag without the carried tag, which no other source has (static
/// keys have both tags clear).
pub(crate) const SUN_KEY: u64 = OWN_LIGHT;

/// The key of the moon with index `index`: the sun's tag and one more than the index.
pub(crate) fn moon_key(index: u8) -> u64 {
    SUN_KEY | (u64::from(index) + 1)
}

/// Whether `key` is a spell's flash ([`FLASH`]).
pub(crate) fn is_flash(key: u64) -> bool {
    key & (CARRIED | FLASH) == CARRIED | FLASH
}

/// Whether the source of `key` is a light actor `id` carries or sheds (its type's, its ready
/// lantern, glowing gear, a status's, a talent's): never a flash, which shares the carried tag.
pub(crate) fn carried_by(key: u64, id: ActorId) -> bool {
    key & CARRIED != 0 && key & FLASH == 0 && key as u32 == id.0
}

/// A light source active on a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Source {
    /// Stable across turns: level + position for static lights, the actor for carried ones.
    pub key: u64,
    pub pos: Pos,
    pub preset: LightId,
}

/// The transparent cells a source lights, each with the light it receives there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mask {
    origin: Pos,
    preset: LightId,
    radius: i32,
    /// Row-major; cells that receive no light are left out.
    pub cells: Vec<(Pos, Light)>,
}

impl Mask {
    /// Shadowcasts `preset` from `origin`. An opaque origin (a wall torch set in its wall) lights
    /// only what its open neighbors open onto, and is itself left out, as every opaque cell is:
    /// its faces take its light by the wall-face rule.
    pub fn compute(
        origin: Pos,
        id: LightId,
        preset: &LightPreset,
        is_opaque: impl Fn(Pos) -> bool,
    ) -> Self {
        let r = preset.radius.max(0);
        let side = 2 * r + 1;
        let offset = |p: Pos| {
            let (dx, dy) = (p.x - origin.x + r, p.y - origin.y + r);
            ((0..side).contains(&dx) && (0..side).contains(&dy))
                .then_some((dy * side + dx) as usize)
        };
        let mut lit = vec![false; (side * side) as usize];
        compute_fov(origin, r, &is_opaque, |p| {
            if let Some(i) = offset(p) {
                lit[i] = true;
            }
        });
        let mut cells = Vec::new();
        for (i, _) in lit.iter().enumerate().filter(|(_, lit)| **lit) {
            let i = i as i32;
            let p = Pos::new(origin.x + i % side - r, origin.y + i / side - r);
            // A hollow light (a hooded lantern) leaves its own cell dark.
            if is_opaque(p) || (preset.hollow && p == origin) {
                continue;
            }
            let light = falloff(preset.color, r, p.dist2(origin));
            if !light.is_dark() {
                cells.push((p, light));
            }
        }
        Self {
            origin,
            preset: id,
            radius: r,
            cells,
        }
    }

    /// Whether any lit cell can lie within `min..=max` (corners included): the mask's square of
    /// side `2 · radius + 1` overlaps it.
    pub fn overlaps(&self, min: Pos, max: Pos) -> bool {
        let r = self.radius;
        self.origin.x + r >= min.x
            && self.origin.x - r <= max.x
            && self.origin.y + r >= min.y
            && self.origin.y - r <= max.y
    }

    /// The light the source adds at `p`; `None` where it adds none (the cells are row-major, so
    /// this is a binary search).
    pub fn at(&self, p: Pos) -> Option<Light> {
        self.cells
            .binary_search_by(|(q, _)| (q.y, q.x).cmp(&(p.y, p.x)))
            .ok()
            .map(|i| self.cells[i].1)
    }

    fn is_for(&self, source: &Source) -> bool {
        self.origin == source.pos && self.preset == source.preset
    }
}

/// Cached sources and masks for every level visited this session.
#[derive(Clone, Debug, Default)]
pub(crate) struct LightCache {
    levels: BTreeMap<String, LevelLights>,
}

#[derive(Clone, Debug)]
struct LevelLights {
    /// A dense level's static lights: placed by the level legend, or emitted by terrain. Empty on
    /// a world-sized level, whose chunks keep theirs on their records
    /// ([`crate::world::ChunkRecord::statics`]).
    statics: BTreeMap<Pos, LightId>,
    /// Shadow masks by source key.
    masks: BTreeMap<u64, Mask>,
    /// A world-sized level's chunks loaded when its sources were last gathered
    /// ([`LevelLights::track`]); empty on a dense level.
    loaded: Vec<Chunk>,
}

impl LightCache {
    /// Sources on the player's level whose light can reach a cell within `reach` of `center`, in a
    /// stable order (static lights by position, fires by position, then carried lights by actor
    /// id), each with its shadow mask. Masks are computed only for these sources, and only when missing or stale.
    pub fn near(
        &mut self,
        state: &WorldState,
        content: &Content,
        center: Pos,
        reach: i32,
    ) -> Vec<(Source, &Mask)> {
        let level = state.current();
        let lights = self
            .levels
            .entry(level.record.id.to_string())
            .or_insert_with(|| LevelLights::new(level, content));
        // A dense level is all one place; a world-sized one gathers around its anchor (focus and
        // the ring), or with none around the cell asked about, whose 5 × 5 of chunks holds every
        // source that can light it.
        let gathered = match level.terrain.dense() {
            Some(_) => lights.sources_near(state, content, center, reach),
            None => lights.around(state, content, level.anchor.unwrap_or(Chunk::of(center))),
        };
        let sources: Vec<Source> = gathered
            .into_iter()
            .filter(|s| {
                let max = reach + content.light(s.preset).radius;
                s.pos.dist2(center) <= max * max
            })
            .collect();
        for source in &sources {
            let fresh = lights
                .masks
                .get(&source.key)
                .is_some_and(|m| m.is_for(source));
            if !fresh {
                let preset = content.light(source.preset);
                let mask = Mask::compute(source.pos, source.preset, preset, |p| {
                    level.is_opaque(content, p)
                });
                lights.masks.insert(source.key, mask);
            }
        }
        let lights = &*lights;
        sources
            .into_iter()
            .map(|s| (s, &lights.masks[&s.key]))
            .collect()
    }

    /// The presets of the lights actor `id` gives off on the player's level now ([`carried_by`]),
    /// in source order: none while it sheds none (an invisible creature's own, a doused one).
    pub fn carried(&mut self, state: &WorldState, content: &Content, id: ActorId) -> Vec<LightId> {
        let level = state.current();
        let lights = self
            .levels
            .entry(level.record.id.to_string())
            .or_insert_with(|| LevelLights::new(level, content));
        let gathered = match (level.terrain.dense(), state.actors.get(&id)) {
            (Some(_), _) => lights.sources(state, content),
            (None, Some(actor)) => {
                let anchor = level.anchor.unwrap_or(Chunk::of(actor.pos));
                lights.around(state, content, anchor)
            }
            (None, None) => Vec::new(),
        };
        (gathered.into_iter())
            .filter(|s| carried_by(s.key, id))
            .map(|s| s.preset)
            .collect()
    }

    /// Call after the terrain at `p` on `level` changed: drops masks whose radius covers `p` (its
    /// opacity may have changed) and re-derives the static light at `p`, on a world-sized level
    /// onto the record of its chunk.
    pub fn terrain_changed(&mut self, level: &mut LevelState, content: &Content, p: Pos) {
        let light = static_light(level, content, p);
        let dense = level.terrain.dense().is_some();
        if !dense && let Some(record) = level.chunks.get_mut(&Chunk::of(p)) {
            set_static(&mut record.statics, p, light);
        }
        let Some(lights) = self.levels.get_mut(level.record.id.as_str()) else {
            return;
        };
        lights.masks.retain(|_, m| m.origin.chebyshev(p) > m.radius);
        if dense {
            set_static(&mut lights.statics, p, light);
        }
    }

    /// Drops everything cached of `level`, which is gone: a later level of the same id is another
    /// (`world/levels/endless.rs`).
    pub fn forget(&mut self, level: &str) {
        self.levels.remove(level);
    }

    /// Number of cached masks on `level` (for tests and diagnostics).
    #[cfg(test)]
    pub fn cached_masks(&self, level: &str) -> usize {
        self.levels.get(level).map_or(0, |l| l.masks.len())
    }
}

impl LevelLights {
    fn new(level: &LevelState, content: &Content) -> Self {
        let mut statics = BTreeMap::new();
        // A world-sized level's chunks count theirs onto their records.
        if level.terrain.dense().is_some() {
            statics = statics_of(level, content);
        }
        Self {
            statics,
            masks: BTreeMap::new(),
            loaded: Vec::new(),
        }
    }

    /// Every source currently shining on the player's dense level ([`LevelLights::gather`]).
    fn sources(&self, state: &WorldState, content: &Content) -> Vec<Source> {
        let statics = self.statics.iter().map(|(&p, &id)| (p, id));
        self.gather(state, content, statics, |_| true)
    }

    /// [`LevelLights::sources`] cut to those within `reach` of `center` and the widest light's
    /// radius: no fewer than [`LightCache::near`] keeps (its cut is by each source's own radius),
    /// in the same order, and the far actors' gear is never looked at.
    fn sources_near(
        &self,
        state: &WorldState,
        content: &Content,
        center: Pos,
        reach: i32,
    ) -> Vec<Source> {
        let widest = (content.light_presets().iter()).map(|l| l.radius).max();
        let max = reach + widest.unwrap_or(0);
        let within = |p: Pos| p.dist2(center) <= max * max;
        let statics = (self.statics.iter())
            .filter(|(p, _)| within(**p))
            .map(|(&p, &id)| (p, id));
        self.gather(state, content, statics, within)
    }

    /// The sources shining on the player's world-sized level from the loaded chunks of the 5 × 5
    /// around `anchor` (its focus and ring, [`RING`]): only those chunks' records are read, and a
    /// chunk's masks are dropped once it is unloaded ([`LevelLights::track`]). Out of line, so
    /// that a dense level's gathering is as before chunks.
    #[inline(never)]
    fn around(&mut self, state: &WorldState, content: &Content, anchor: Chunk) -> Vec<Source> {
        let level = state.current();
        self.track(level);
        let (xs, ys) = (
            anchor.x - RING..=anchor.x + RING,
            anchor.y - RING..=anchor.y + RING,
        );
        let gathered =
            |c: Chunk| xs.contains(&c.x) && ys.contains(&c.y) && level.terrain.is_loaded(c);
        let rows = ys.clone().flat_map(|y| {
            let (from, to) = (Chunk::new(*xs.start(), y), Chunk::new(*xs.end(), y));
            level.chunks.range(from..=to)
        });
        let statics = (rows.filter(|(c, _)| level.terrain.is_loaded(**c)))
            .flat_map(|(_, record)| record.statics.iter().map(|(&p, &id)| (p, id)));
        self.gather(state, content, statics, |p| gathered(Chunk::of(p)))
    }

    /// Drops the masks over every chunk of the player's world-sized `level` loaded or unloaded
    /// since this was last called: a chunk's masks go when it leaves the ring, and one computed
    /// while a chunk it reaches was unloaded is stale once that chunk loads.
    fn track(&mut self, level: &LevelState) {
        if level.terrain.loaded().eq(self.loaded.iter().copied()) {
            return;
        }
        let now: Vec<Chunk> = level.terrain.loaded().collect();
        let changed: Vec<Chunk> = (now.iter().filter(|c| !self.loaded.contains(c)))
            .chain(self.loaded.iter().filter(|c| !now.contains(c)))
            .copied()
            .collect();
        self.masks.retain(|_, mask| {
            let over = |c: &Chunk| {
                let o = c.origin();
                mask.overlaps(o, Pos::new(o.x + CHUNK - 1, o.y + CHUNK - 1))
            };
            !changed.iter().any(over)
        });
        self.loaded = now;
    }

    /// Every source currently shining on the player's level at a cell `within` allows: the
    /// `statics` (static lights by position), then fires (burning objects on the floor that have
    /// not burned out yet) by position, fire zones' cells, spells' flashes by position, then
    /// carried lights by actor id. A source in an opaque cell (e.g. a light placed on a door that
    /// was then closed) gives no light, unless it is the cell's terrain's own: a wall torch set in
    /// its wall shines out of it.
    fn gather(
        &self,
        state: &WorldState,
        content: &Content,
        statics: impl Iterator<Item = (Pos, LightId)>,
        within: impl Fn(Pos) -> bool,
    ) -> Vec<Source> {
        let level = state.current();
        let mut sources: Vec<Source> = statics
            .map(|(pos, preset)| Source {
                key: static_key(&level.record.id, pos),
                pos,
                preset,
            })
            .collect();
        let burning =
            (level.fires.iter()).filter(|(pos, fire)| fire.until > state.time && within(**pos));
        sources.extend(burning.map(|(&pos, fire)| Source {
            key: fire_key(&level.record.id, pos),
            pos,
            preset: fire.light,
        }));
        // A fire zone's cells, each a fire of light (`world/magic/zone.rs`).
        let zones = (level.zones.iter()).filter(|zone| zone.until > state.time);
        for zone in zones {
            if let Some(preset) = zone.light {
                sources.extend(
                    zone.cells
                        .iter()
                        .filter(|pos| within(**pos))
                        .map(|&pos| Source {
                            key: zone_key(&level.record.id, pos),
                            pos,
                            preset,
                        }),
                );
            }
        }
        // A spell's flash, cell by cell (`world/magic/flash.rs`).
        let flashes = level.flashes.iter().filter(|(pos, _)| within(**pos));
        sources.extend(flashes.map(|(&pos, &preset)| Source {
            key: flash_key(pos),
            pos,
            preset,
        }));
        let own_light = state.carried_light(content);
        // An invisible actor (by a status, its type, or a unique it wears) sheds no light of
        // its own from any source while it lasts (`world/creatures/unseen.rs`).
        // The actors of the loaded chunks: none of a stored one lights anything.
        let here = state.actors.loaded(level);
        let shining = (state.actors.of(&here)).filter(|a| within(a.pos) && !a.is(Trait::Invisible));
        for actor in shining {
            let id = u64::from(actor.id.0);
            if let Some(preset) = content.creature(actor.creature).light {
                sources.push(Source {
                    key: CARRIED | id,
                    pos: actor.pos,
                    preset,
                });
            }
            if actor.id == state.player
                && let Some(preset) = own_light
            {
                sources.push(Source {
                    key: CARRIED | OWN_LIGHT | id,
                    pos: actor.pos,
                    preset,
                });
            }
            // A glowing magic item it wears or wields: the brightest.
            if !actor.equipment().is_empty()
                && let Some(preset) = actor.mods().light
            {
                sources.push(Source {
                    key: CARRIED | GLOW | id,
                    pos: actor.pos,
                    preset,
                });
            }
            // The light it always sheds (Inner light).
            if !actor.rare().talents.is_empty() {
                let talents = actor.talent_mods(content);
                if let Some(preset) = talents.senses.inner_light {
                    // A full moon brightens it (the flavour).
                    let moon = (content.flavour())
                        .and_then(|f| f.inner_light_at(state.time, content.sky()));
                    let preset = moon.unwrap_or(preset);
                    sources.push(Source {
                        key: CARRIED | INNER | id,
                        pos: actor.pos,
                        preset,
                    });
                }
            }
            // The light of a status that sheds one (Lit, a fire cloak's flames): the widest, the first in status order on a tie. A disguised mimic sheds
            // none: its disguise would glow.
            let radius = |id: LightId| content.light(id).radius;
            let lit = (actor.effects.iter())
                .filter_map(|e| content.status(e.status).light.map(|r| r.id()))
                .reduce(|best, id| if radius(id) > radius(best) { id } else { best })
                .filter(|_| !actor.effects.hides(content));
            if let Some(preset) = lit {
                sources.push(Source {
                    key: CARRIED | LIT | id,
                    pos: actor.pos,
                    preset,
                });
            }
        }
        if sources.is_empty() {
            return sources;
        }
        // Nor does one in a darkness (`world/magic/zone.rs`), nor one a unique worn near it
        // douses (Deep Night's, #2097).
        let dousers: Vec<(Pos, i32)> = (state.actors.of(&here))
            .filter(|a| !a.equipment().is_empty())
            .filter_map(|a| {
                let most = a.worn_uniques(content).map(|u| u.douse).max()?;
                (most > 0).then_some((a.pos, i32::from(most)))
            })
            .collect();
        let doused = |p: Pos| dousers.iter().any(|&(at, r)| at.chebyshev(p) <= r);
        // Nor does one on an opaque cell (a ghost's in a wall, a lamp on a shut door), unless it
        // is the cell's terrain's own: a wall torch set in its wall shines out of it.
        let set_in_wall = |s: &Source| {
            s.key == static_key(&level.record.id, s.pos)
                && (level.terrain.get(s.pos)).and_then(|t| content.terrain(*t).light)
                    == Some(s.preset)
        };
        sources.retain(|s| {
            (!level.is_opaque(content, s.pos) || set_in_wall(s))
                && !level.darkened(s.pos, state.time)
                && !doused(s.pos)
        });
        sources
    }
}

/// The static light at `p`: a light placed there by the level legend, else the terrain's own.
fn static_light(level: &LevelState, content: &Content, p: Pos) -> Option<LightId> {
    let placed = level.lights.get(&p).copied();
    placed.or_else(|| level.terrain.get(p).and_then(|t| content.terrain(*t).light))
}

/// The static lights of `level` by cell: its terrain's own, and the lights placed on it, which
/// override a terrain's on the same cell. A dense level's light cache holds them; a chunk made
/// from a level made apart has them on its record ([`crate::world::ChunkRecord::statics`]).
pub(crate) fn statics_of(level: &LevelState, content: &Content) -> BTreeMap<Pos, LightId> {
    let mut statics: BTreeMap<Pos, LightId> = (level.terrain.iter())
        .filter_map(|(p, t)| content.terrain(*t).light.map(|id| (p, id)))
        .collect();
    statics.extend(level.lights.iter().map(|(p, id)| (*p, *id)));
    statics
}

/// Sets the static light at `p` in `statics`: `light`, or none.
fn set_static(statics: &mut BTreeMap<Pos, LightId>, p: Pos, light: Option<LightId>) {
    match light {
        Some(id) => statics.insert(p, id),
        None => statics.remove(&p),
    };
}

/// FNV-1a over the level id and position, with the carried-light tag bits cleared.
fn static_key(level: &str, p: Pos) -> u64 {
    cell_key(level, 0xff, p)
}

/// The key of a fire on cell `p` of `level`: like a static light's, from another separator, so
/// a fire never shares a key with a light placed on its cell.
fn fire_key(level: &str, p: Pos) -> u64 {
    cell_key(level, 0xfe, p)
}

/// The key of a fire zone's cell of `level`: a separator of its own, so a zone's fire never shares
/// a key with a fire on its cell.
fn zone_key(level: &str, p: Pos) -> u64 {
    cell_key(level, 0xfd, p)
}

/// The key of a spell's flash on cell `p` ([`FLASH`]): the cell's coordinates, 16 bits each.
fn flash_key(p: Pos) -> u64 {
    let (x, y) = (u64::from(p.x as u16), u64::from(p.y as u16));
    CARRIED | FLASH | y << 16 | x
}

fn cell_key(level: &str, separator: u8, p: Pos) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let bytes = level
        .bytes()
        .chain([separator])
        .chain(p.x.to_le_bytes())
        .chain(p.y.to_le_bytes());
    for byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash & !(CARRIED | OWN_LIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::BTreeSet;

    const SIZE: i32 = 16;

    fn preset(radius: i32) -> LightPreset {
        LightPreset {
            id: "test".into(),
            color: Light::new(255, 255, 255, 255),
            radius,
            hooded: None,
            hollow: false,
            beacon: None,
            stability: Default::default(),
            fade: 0.0,
        }
    }

    fn arb_map() -> impl Strategy<Value = Vec<Vec<bool>>> {
        let row = prop::collection::vec(prop::bool::weighted(0.3), SIZE as usize);
        prop::collection::vec(row, SIZE as usize)
    }

    fn opaque_fn(map: &[Vec<bool>]) -> impl Fn(Pos) -> bool + '_ {
        move |p: Pos| {
            !(0..SIZE).contains(&p.x)
                || !(0..SIZE).contains(&p.y)
                || map[p.y as usize][p.x as usize]
        }
    }

    proptest! {
        #[test]
        fn light_never_crosses_walls(
            map in arb_map(), ox in 2i32..SIZE - 2, oy in 2i32..SIZE - 2, radius in 0i32..12,
        ) {
            // A ring of wall around the source's 3×3 neighborhood: no light gets past it.
            let mut map = map;
            let origin = Pos::new(ox, oy);
            for (y, row) in map.iter_mut().enumerate() {
                for (x, cell) in row.iter_mut().enumerate() {
                    match Pos::new(x as i32, y as i32).chebyshev(origin) {
                        0 | 1 => *cell = false,
                        2 => *cell = true,
                        _ => {}
                    }
                }
            }
            let mask = Mask::compute(origin, LightId(0), &preset(radius), opaque_fn(&map));
            for (p, _) in &mask.cells {
                prop_assert!(p.chebyshev(origin) <= 1, "light reached {p} through the ring");
            }
        }

        #[test]
        fn masks_light_the_transparent_cells_in_sight_with_falloff(
            map in arb_map(), ox in 0i32..SIZE, oy in 0i32..SIZE, radius in 0i32..12,
        ) {
            let origin = Pos::new(ox, oy);
            let opaque = opaque_fn(&map);
            let mut in_sight = BTreeSet::new();
            compute_fov(origin, radius, &opaque, |p| {
                in_sight.insert(p);
            });
            let expected: BTreeSet<Pos> = in_sight
                .into_iter()
                .filter(|p| !opaque(*p) && !falloff(preset(radius).color, radius, p.dist2(origin)).is_dark())
                .collect();
            let mask = Mask::compute(origin, LightId(0), &preset(radius), &opaque);
            let lit: BTreeSet<Pos> = mask.cells.iter().map(|(p, _)| *p).collect();
            prop_assert_eq!(lit, expected);
            for (p, light) in &mask.cells {
                prop_assert_eq!(*light, falloff(preset(radius).color, radius, p.dist2(origin)));
            }
        }
    }

    #[test]
    fn static_keys_are_stable_and_distinct_from_carried_keys() {
        let a = static_key("hub", Pos::new(3, 4));
        assert_eq!(a, static_key("hub", Pos::new(3, 4)));
        assert_ne!(a, static_key("hub", Pos::new(4, 3)));
        assert_ne!(a, static_key("vast", Pos::new(3, 4)));
        assert_eq!(a & (CARRIED | OWN_LIGHT), 0, "never the sun's key either");
        let fire = fire_key("hub", Pos::new(3, 4));
        assert_ne!(fire, a, "a fire on a lit cell is a source of its own");
        assert_eq!(fire & (CARRIED | OWN_LIGHT), 0);
        assert_ne!(SUN_KEY & OWN_LIGHT, 0);
        assert_eq!(SUN_KEY & CARRIED, 0);
        let moons: BTreeSet<u64> = (0..8).map(moon_key).collect();
        assert_eq!(moons.len(), 8);
        assert!(!moons.contains(&SUN_KEY));
        assert!(moons.iter().all(|k| k & (CARRIED | OWN_LIGHT) == OWN_LIGHT));
        let flash = flash_key(Pos::new(3, 4));
        assert!(is_flash(flash));
        assert_ne!(flash, flash_key(Pos::new(4, 3)));
        assert!(!is_flash(a) && !is_flash(fire) && !is_flash(SUN_KEY));
        let carried = [OWN_LIGHT, GLOW, INNER, LIT].map(|tag| CARRIED | tag | 0xffff_ffff);
        assert!(
            carried.iter().all(|&k| !is_flash(k)),
            "no actor's light is a flash"
        );
    }
}
