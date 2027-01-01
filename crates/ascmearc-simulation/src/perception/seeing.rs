//! Sight, the first and third steps of [`Perception::compute`](super::Perception::compute): the
//! player's line of sight and the bond's viewpoint ([`line_of_sight`]), then which cells they see
//! by the light found on them ([`Seeing`]: by eye, Blood scent, the bond, wall completion, and
//! walls by the light beside them).

use super::{Sight, VIEW_RADIUS, Viewing};
use crate::content::{Content, Stance, Trait, VisionProfile};
use crate::daylight::{self, SIGHT_NIGHT};
use crate::fov::{compute_fov, radius2};
use crate::geom::{Dir, Pos};
use crate::grid::Window;
use crate::light::{Area, Light, LightCache};
use crate::sight::{self, LineOfSight};
use crate::talent::TalentMods;
use crate::world::{self, Actor, ActorId, ActorKind, WorldState};

/// The second viewpoint of Hunter's bond and a greater familiar's senses (the module docs): the
/// kept beast on the player's level, its line of sight within its type's sight (on the overworld
/// no farther than daylight allows), its eyes, and how far its nose reaches for them.
pub(super) struct BondView<'a> {
    pub(super) beast: &'a Actor,
    pub(super) los: LineOfSight,
    pub(super) eye: VisionProfile,
    pub(super) nose: Option<i32>,
}

/// The [`BondView`] of the beast whose senses the player shares, the companion's by Hunter's
/// bond and a familiar's by its tier's `senses` (a greater familiar's), if it stands on their
/// level (not in the retinue). With both, the lower id's is the viewpoint.
pub(super) fn bond_view<'a>(
    state: &'a WorldState,
    content: &Content,
    talents: &TalentMods,
) -> Option<BondView<'a>> {
    let familiar_senses = world::familiar_powers(state, content).senses;
    if !talents.beast.shared_sight && !familiar_senses {
        return None;
    }
    let level = state.current();
    let here = state.actors.loaded(level);
    let beast = (state.actors.of(&here)).find(|a| {
        a.master() == Some(state.player)
            && ((talents.beast.shared_sight && a.companion().is_some())
                || (familiar_senses && a.familiar().is_some()))
            && !a.in_retinue()
    })?;
    let beast = &state.actors[&beast.id];
    let def = content.creature(beast.creature);
    let radius = sight::sight_radius(state, content, def.sight);
    let stops = level.sight_stops(content, beast.pos, state.time);
    let los = LineOfSight::compute(beast.pos, radius, stops);
    let eye = beast.eyes(content).into_owned();
    let least = beast.familiar().map(|_| content.familiars().nose);
    Some(BondView {
        beast,
        los,
        eye,
        nose: def.nose.max(least),
    })
}

/// The player's line of sight, and the bond's viewpoint beside it.
pub(super) struct Los<'a> {
    /// How far the player sees, however bright the light.
    pub(super) range: i32,
    /// The cells in the player's line of sight.
    pub(super) grid: Window<bool>,
    /// The same cells, in the order they were found.
    pub(super) cells: Vec<Pos>,
    pub(super) bond: Option<BondView<'a>>,
    /// The player's line of sight and the beast's together, as `grid` and `cells` are: where
    /// light is found. `None` without a bond: the player's alone.
    both: Option<(Window<bool>, Vec<Pos>)>,
    /// What is in view and a cell round it (wall completion): the box of the per-turn
    /// grids. A write beyond (a creature smelt out of sight) grows it.
    pub(super) bounds: (Pos, Pos),
}

impl Los<'_> {
    /// The cells light is found on (the player's line of sight, and the beast's).
    pub(super) fn lit_grid(&self) -> &Window<bool> {
        self.both.as_ref().map_or(&self.grid, |(g, _)| g)
    }

    /// [`Los::lit_grid`]'s cells, in the order they were found.
    pub(super) fn lit_cells(&self) -> &[Pos] {
        self.both.as_ref().map_or(&self.cells, |(_, c)| c)
    }

    /// Whether light is found on `p`.
    pub(super) fn lit(&self, p: Pos) -> bool {
        self.lit_grid().get(p) == Some(&true)
    }

    /// How far from the player light is found: their view, or as far as the beast sees beyond
    /// it.
    pub(super) fn light_reach(&self, viewer: Pos) -> i32 {
        self.bond.as_ref().map_or(VIEW_RADIUS, |bond| {
            let apart = bond.beast.pos.dist2(viewer).isqrt() + 1;
            VIEW_RADIUS.max(apart + bond.los.radius())
        })
    }
}

/// How far the player sees, however bright the light: [`VIEW_RADIUS`], but on the overworld as
/// far as daylight (and moonlight, and rain) allows; light does not matter there. The given eye
/// shortens both (`sight_percent`), never below what a night leaves.
fn range(v: &Viewing) -> i32 {
    let (state, content, talents) = (v.state, v.content, v.talents);
    // The blind feel the cells beside them.
    if talents.senses.blind.is_some() {
        return 1;
    }
    let range = match &v.sky {
        Some(sky) if v.overworld => {
            let range = daylight::sight_under(sky, content.climate());
            // Moon-eyed: farther at night; Eyes of the heights: farther by day too.
            // A full moon lengthens a gift's (the flavour).
            let moon = if talents.gift_reach.night_sight {
                content.full_moon_reach(state.time)
            } else {
                0
            };
            let (by_day, by_night) = (talents.senses.day_sight, talents.senses.night_sight + moon);
            (range + daylight::gift_sight(&sky.sun, by_day, by_night)).max(SIGHT_NIGHT)
        }
        _ => VIEW_RADIUS,
    };
    (range * (100 + talents.senses.sight_percent) / 100).max(SIGHT_NIGHT)
}

/// The player's line of sight, and the bond's viewpoint (Hunter's bond, a greater familiar's senses).
pub(super) fn line_of_sight<'a>(v: &Viewing<'a>) -> Los<'a> {
    let (viewer, level) = (v.viewer, v.level);
    let (width, height) = (level.width(), level.height());
    let range = range(v);
    // The per-turn grids store only the box of cells in view (`Window`): on the vast level a
    // whole grid is 120,000 cells.
    let (lo, hi) = (
        Pos::new(viewer.x - range, viewer.y - range),
        Pos::new(viewer.x + range, viewer.y + range),
    );
    let mut grid = Window::new(width, height, lo, hi, false);
    let mut cells = Vec::new();
    // Smoke stops sight as a wall does, but is no wall (`world/magic/zone.rs`).
    let stops = level.sight_stops(v.content, viewer, v.state.time);
    compute_fov(viewer, range, stops, |p| {
        if let Some(seen) = grid.get_mut(p)
            && !*seen
        {
            *seen = true;
            cells.push(p);
        }
    });
    // Hunter's bond, a greater familiar's senses: the beast's line of sight is lit as the player's is
    // (without either the same as the player's).
    let bond = bond_view(v.state, v.content, v.talents);
    let both = bond.as_ref().map(|bond| {
        let (mut lit_grid, mut lit_cells) = (grid.clone(), cells.clone());
        let (r, at) = (bond.los.radius(), bond.beast.pos);
        lit_grid.cover(Pos::new(at.x - r, at.y - r), Pos::new(at.x + r, at.y + r));
        for p in bond.los.cells() {
            if let Some(seen) = lit_grid.get_mut(p)
                && !*seen
            {
                *seen = true;
                lit_cells.push(p);
            }
        }
        (lit_grid, lit_cells)
    });
    let lit_cells = both.as_ref().map_or(&cells, |(_, c)| c);
    let bounds = Area::around(lit_cells.iter().copied(), 1, width, height)
        .map_or((viewer, viewer), |a| (a.min, a.max));
    Los {
        range,
        grid,
        cells,
        bond,
        both,
        bounds,
    }
}

/// Which cells the player sees this turn, and how.
pub(super) struct Seeing {
    pub(super) sight: Window<Sight>,
    /// Visible cells in the order they were found.
    pub(super) visible_cells: Vec<Pos>,
    /// How far the player sees now, squared: their range, or less dazzled.
    reach2: i32,
    /// Whether strong light dazzles the player's light-blind eyes.
    pub(super) dazzled: bool,
    /// The creatures Blood scent finds, then those a blind prophet senses, each in actor id order.
    pub(super) scented: Vec<ActorId>,
    /// The open cells the player's own eyes see (not Blood scent's, not the bond's), and their
    /// own: where their look reaches (`world/combat/notice.rs`).
    pub(super) by_eye: Window<bool>,
    /// Whom the bond's beast shows the player though they have not noticed them: those its eyes
    /// see that it has noticed itself or are no foes, and the hostiles its nose finds (noticed or not).
    pub(super) bond_known: Vec<ActorId>,
}

/// What the creatures step reads of [`Seeing`] besides the cells seen: kept from a snapshot's
/// first pass for its second (`Perception::see_actors_again`).
pub(crate) struct Found {
    pub(super) scented: Vec<ActorId>,
    pub(super) by_eye: Window<bool>,
    pub(super) bond_known: Vec<ActorId>,
}

impl Seeing {
    /// Which cells the player sees by `light` (the light step's): transparent cells with enough
    /// light or within darkvision, those Blood scent and the bond find, and the walls around
    /// them (wall completion). Walls seen by the light beside them come next
    /// ([`Seeing::see_walls`]).
    pub(super) fn see(
        v: &Viewing,
        los: &Los,
        light: &Window<Light>,
        lights: &mut LightCache,
    ) -> Self {
        let (state, content, level, viewer) = (v.state, v.content, v.level, v.viewer);
        let (width, height) = (level.width(), level.height());
        // Light-blind eyes in glare: strong light on the viewer's own cell dazzles them, and
        // they see nothing farther than their race says.
        // Never with a Nightside unique on (`world/combat/nightside.rs`).
        let dazzled =
            (state.player().light_blind(content)).filter(|blind| blind.dazzled_by(light[viewer]));
        let range = los.range;
        let mut seeing = Seeing {
            sight: Window::new(width, height, los.bounds.0, los.bounds.1, Sight::Hidden),
            visible_cells: Vec::new(),
            reach2: radius2(dazzled.map_or(range, |blind| range.min(blind.sight))),
            dazzled: dazzled.is_some(),
            scented: Vec::new(),
            by_eye: Window::new(width, height, los.bounds.0, los.bounds.1, false),
            bond_known: Vec::new(),
        };

        // Transparent cells: visible with enough light or within darkvision; the viewer's own
        // cell always.
        let mut seen = Vec::new();
        let smoke_hides = |p: Pos| level.smoke_hides(viewer, p, state.time);
        for &p in los.cells.iter().filter(|p| !v.is_opaque(**p)) {
            let by_eye = seeing.sees(v, light[p], p.dist2(viewer)) && !smoke_hides(p);
            if by_eye || p == viewer {
                seeing.show(p);
                seeing.by_eye[p] = true;
            }
            if by_eye {
                seen.push(p);
            }
        }
        // Blood scent: creatures suffering a status, in line of sight within
        // its radius, however dark their cells.
        for (id, p) in scented(v, los) {
            seeing.scented.push(id);
            if seeing.sight[p] == Sight::Hidden {
                seeing.show(p);
            }
        }
        // The beast's viewpoint: what it sees by its eyes, and the hostiles its nose finds.
        let bond_seen = match &los.bond {
            Some(bond) => seeing.see_by_bond(v, bond, lights),
            None => Vec::new(),
        };
        // Blind prophet, Hound's blood: the living, through any wall, noticed as what the eye reaches is.
        for (id, p) in quick(v) {
            seeing.scented.push(id);
            seeing.by_eye[p] = true;
            if seeing.sight[p] == Sight::Hidden {
                seeing.sight[p] = Sight::Sensed;
                seeing.visible_cells.push(p);
            }
        }

        // Wall completion: opaque cells bounding a transparent cell seen by eye (the companion's
        // too, within its own sight).
        for (open, reach2, grid) in [
            (seen, seeing.reach2, &los.grid),
            (bond_seen, i32::MAX, los.lit_grid()),
        ] {
            for w in (open.iter()).flat_map(|q| Dir::ALL.map(|d| q.step(d))) {
                if seeing.sight.get(w) == Some(&Sight::Hidden)
                    && v.is_opaque(w)
                    && w.dist2(viewer) <= reach2
                {
                    seeing.sight[w] = if grid[w] { Sight::Seen } else { Sight::Edge };
                    seeing.visible_cells.push(w);
                }
            }
        }
        seeing.hide_unloaded(v);
        seeing
    }

    /// Other opaque cells in line of sight: visible by the brightest light of the open cells
    /// seen beside them, by the `ambient` light, or by darkvision.
    pub(super) fn see_walls(
        &mut self,
        v: &Viewing,
        los: &Los,
        light: &Window<Light>,
        ambient: Light,
    ) {
        for &p in &los.cells {
            if self.sight[p] != Sight::Hidden || !v.is_opaque(p) {
                continue;
            }
            let face = (Dir::ALL.map(|d| p.step(d)).into_iter())
                .filter(|&q| self.sight.get(q) == Some(&Sight::Seen) && !v.is_opaque(q))
                .fold(v.shade(p, ambient), |face, q| face.max(light[q]));
            if self.sees(v, face, p.dist2(v.viewer)) {
                self.show(p);
            }
        }
        self.hide_unloaded(v);
    }

    /// On a chunked level, hides again the cells of chunks not loaded: line of sight stops at them
    /// as at a wall, and wall completion and the light beside a wall would show them, but there
    /// is nothing there to see or remember (`docs/design/continuous-world.md` §6.2). A dense level has every
    /// cell loaded and is left as it is, at no cost.
    fn hide_unloaded(&mut self, v: &Viewing) {
        let terrain = &v.level.terrain;
        if terrain.dense().is_some() {
            return;
        }
        let sight = &mut self.sight;
        self.visible_cells.retain(|&p| {
            let loaded = terrain.get(p).is_some();
            if !loaded {
                sight[p] = Sight::Hidden;
            }
            loaded
        });
    }

    /// Whether the player's eyes see a cell `dist2` away lit by `light` (on the overworld, any
    /// within their range).
    pub(super) fn sees(&self, v: &Viewing, light: Light, dist2: i32) -> bool {
        dist2 <= self.reach2 && (v.overworld || v.eye.sees(light, dist2))
    }

    /// Shows `p` as seen.
    fn show(&mut self, p: Pos) {
        self.sight[p] = Sight::Seen;
        self.visible_cells.push(p);
    }

    /// Whether `p` is visible (seen, or a completed wall).
    pub(super) fn is_visible(&self, p: Pos) -> bool {
        self.sight.get(p).is_some_and(|s| *s != Sight::Hidden)
    }

    /// Shows what the bond's beast sees by its eyes and the hostiles its nose finds. Returns the
    /// open cells it sees, for wall completion.
    fn see_by_bond(&mut self, v: &Viewing, bond: &BondView, lights: &mut LightCache) -> Vec<Pos> {
        let (state, content) = (v.state, v.content);
        let mut bond_seen = Vec::new();
        for p in bond.los.cells().filter(|p| !v.is_opaque(*p)) {
            if self.sight.get(p) != Some(&Sight::Hidden) {
                continue;
            }
            if sight::sees(state, content, lights, &bond.los, &bond.eye, p) {
                self.show(p);
                bond_seen.push(p);
            }
        }
        let hostile = |s: &WorldState, c: &Content, _: &Actor, a: &Actor| {
            world::stance_between(s, c, s.player(), a) == Stance::Hostile
        };
        let smelt = bond.nose.map_or_else(Vec::new, |nose| {
            world::smelt_within(state, content, bond.beast, nose, &hostile)
        });
        for &(id, p) in &smelt {
            self.bond_known.push(id);
            if self.sight.get(p) == Some(&Sight::Hidden) {
                self.show(p);
            }
        }
        // Through its eyes the player sees the hostiles it has noticed, not more (noticing,
        // `world/combat/notice.rs`), and whoever is no foe.
        let beast = bond.beast;
        let there = state.loaded(&beast.level);
        let noticed = (state.actors.of(&there))
            .filter(|a| beast.noticed.contains_key(&a.key) || !hostile(state, content, beast, a))
            .filter(|a| !world::invisible_to(beast, a))
            .filter(|a| bond.los.contains(a.pos))
            .filter(|a| sight::sees(state, content, lights, &bond.los, &bond.eye, a.pos))
            .map(|a| a.id)
            .collect::<Vec<_>>();
        self.bond_known.extend(noticed);
        self.bond_known.sort_unstable();
        self.bond_known.dedup();
        bond_seen
    }
}

/// The living the player senses, whatever stands between, in actor id order: those not lifeless
/// within a blind prophet's reach (`SensesEffect::Blind`), or anywhere loaded
/// (`SensesEffect::SensesLiving`). None on the overworld's map scale.
fn quick(v: &Viewing) -> Vec<(ActorId, Pos)> {
    let senses = &v.talents.senses;
    if v.overworld || (senses.blind.is_none() && !senses.living) {
        return Vec::new();
    }
    let here = v.state.actors.loaded(v.level);
    (v.state.actors.of(&here))
        .filter(|a| a.kind == ActorKind::Creature && !a.in_retinue() && !a.is(Trait::Lifeless))
        .filter(|a| {
            let near = |reach| a.pos.dist2(v.viewer) <= radius2(reach);
            senses.living || senses.blind.is_some_and(near)
        })
        .map(|a| (a.id, a.pos))
        .collect()
}

/// The creatures Blood scent finds: those suffering a status of the talent's,
/// in line of sight within its radius, in actor id order.
fn scented(v: &Viewing, los: &Los) -> Vec<(ActorId, Pos)> {
    let (state, content, talents, viewer) = (v.state, v.content, v.talents, v.viewer);
    if v.overworld || talents.senses.scent.is_empty() {
        return Vec::new();
    }
    // A full moon lengthens a gift's (Hound's nose).
    let moon = if talents.gift_reach.scent.is_empty() {
        0
    } else {
        content.full_moon_reach(state.time)
    };
    let reach = |status, radius: i32| {
        radius
            + if talents.gift_reach.scent.contains(&status) {
                moon
            } else {
                0
            }
    };
    let here = state.actors.loaded(v.level);
    (state.actors.of(&here))
        .filter(|a| a.kind == ActorKind::Creature)
        .filter(|a| los.grid.get(a.pos) == Some(&true) && !v.is_opaque(a.pos))
        .filter(|a| {
            (talents.senses.scent.iter()).any(|&(status, radius)| {
                a.effects.has(status) && a.pos.dist2(viewer) <= radius2(reach(status, radius))
            })
        })
        .map(|a| (a.id, a.pos))
        .collect()
}
