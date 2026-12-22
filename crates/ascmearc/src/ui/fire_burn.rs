//! Fire on the ground, finer than a cell (docs/dev/rendering.md "Fire transitions"): the
//! engine's burn mask in its map mode
//! (`BurnMode::Map`) plays each turn's fire a little behind the game, so a front creeps through
//! the cells, ragged, instead of whole cells swapping at the turn's end.
//!
//! - **The field** is made from the perception whenever a turn has been applied
//!   ([`Fire::update`]): each burning cell in sight (`PerceptionView::blazes`: what caught and
//!   exactly when) catches and burns out at the game's own moments; a cell in sight waiting
//!   beside it to catch (`PerceptionView::catches`) is the fire's next, caught at its moment
//!   when a burning neighbour in the field lasts until then (only its scorching can show: the
//!   shown clock never passes the game's); a cell in sight beside a burning one that does not
//!   burn and carries no char yet is soot, from its neighbour's `catch` time in clear weather
//!   after that one caught; a cell whose fire went out
//!   in sight stays while its embers cool, or while a cell around it still burns or cools (the
//!   mask reads its burn-out between them). Remembered and unseen cells are never in it.
//! - **The display clock** chases game time: each turn it runs from where it stood to the game's
//!   time over `catch_up` real seconds, then stands; a turn longer than `jump` plays only its
//!   last `replay` seconds (`data/looks/fire_look.toml`).
//! - **The hand-off**: by that clock a burning cell is drawn (`draw_map`, its glow and haze,
//!   the standing flames) as the terrain it was until it has caught all over (its hold), then
//!   as its burning terrain, then from its release as what the fire leaves; the mask paints
//!   only what lies between. The fire's light and its embers' particles follow the game at once.
//! - **The looks** are the data's colours: each burning terrain's background (the paint) and
//!   glyph colour (the heat), the fire damage type's char (the scorching and the soot). The
//!   flames are not painted: they are glyph dabs over the paint (`fire_dabs.rs`), read
//!   from the same field and clock ([`Fire::flaming`], [`Fire::texel`], [`Fire::now`]).
//!
//! Display only, from the perception only. With `motion` off there is no
//! field: cells change whole at the turn's end, as the game has them. With `glow` off nothing
//! glows (the front's heat, the embers); the colours stay.

use super::held::{self, HeldCell};
use crate::client::watch::Tracked;
use crate::frontend::{
    BURN_LOOKS, Burn, BurnField, BurnLook, BurnMode, BurnParams, MAP_SPAN_MOST, MapTexel,
};
use crate::game::Game;
use crate::looks::FireLook;
use crate::render::grid::MapGrid;
use crate::render::particles::linear;
use crate::render::{Effects, VisualTime};
use crate::settings::{Palette, Role};
use ascmearc_core::content::{Content, TerrainId};
use ascmearc_core::perception::{CellView, PerceptionView};
use ascmearc_core::{Dir, Pos};
use glam::{IVec2, UVec2};
use std::collections::BTreeMap;

/// The looks of burning terrains the table holds; the last two are soot's.
const BURNING_LOOKS: usize = BURN_LOOKS - 2;
/// Soot's looks: on a floor, and on a wall's face.
const SOOT: u8 = BURNING_LOOKS as u8;
const SOOT_WALL: u8 = SOOT + 1;

/// What a cell of the field is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Burning, or burnt out in sight and cooling: drawn as `from` until it holds, `burning`
    /// until its release, then `leaves`.
    Burning {
        from: TerrainId,
        burning: TerrainId,
        leaves: TerrainId,
    },
    /// Burnable, beside a fire it will catch from: only its scorching shows.
    Next,
    /// It does not burn: soot at most.
    Soot,
}

/// A cell of the field. Moments in game seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry {
    kind: Kind,
    /// Its look (an index into the mask's table).
    look: u8,
    catch: f64,
    out: f64,
    /// How long after catching it is caught all over (its hold), and how long before burning
    /// out its release comes (never before its hold): in eighths of a second, as the mask
    /// keeps them (`MapTexel::hold`, `MapTexel::release`).
    until_hold: f64,
    before_out: f64,
}

impl Entry {
    fn hold(&self) -> f64 {
        self.catch + self.until_hold
    }

    fn release(&self) -> f64 {
        (self.out - self.before_out).max(self.hold())
    }
}

/// A burning cell of the field (`Fire::flaming`): where, what it burns as, and its moments
/// (game seconds): it catches, holds (has caught all over), is released (shows what the fire
/// leaves), and burns out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Flaming {
    pub(super) p: Pos,
    pub(super) burning: TerrainId,
    pub(super) catch: f64,
    pub(super) out: f64,
    pub(super) hold: f64,
    pub(super) release: f64,
}

/// The display clock (game seconds): from `from` to `to` over `catch_up` real seconds from
/// `started`, then standing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Clock {
    from: f64,
    to: f64,
    started: f32,
}

impl Clock {
    /// Standing at `g`.
    fn still(g: f64) -> Self {
        Self {
            from: g,
            to: g,
            started: 0.0,
        }
    }

    /// The shown time at real time `now`.
    fn at(&self, now: f32, catch_up: f32) -> f64 {
        let k = ((now - self.started) / catch_up).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * f64::from(k)
    }

    /// A turn ended at game time `g`, real time `now`: on from where the clock stands, or from
    /// `replay` before `g` when that is more than `jump` behind.
    fn turn(&mut self, g: f64, now: f32, look: &FireLook) {
        let d = self.at(now, look.catch_up).min(g);
        let from = if g - d > f64::from(look.jump) {
            g - f64::from(look.replay)
        } else {
            d
        };
        *self = Self {
            from,
            to: g,
            started: now,
        };
    }
}

/// The fire's field and its clock, from frame to frame (`Memory::fire` in `presentation.rs`).
#[derive(Default)]
pub(super) struct Fire {
    /// The level, the session's action count, and the count of cells held (`held.rs`) the field
    /// was made for, and the game time.
    made: Option<(String, u64, usize)>,
    g: f64,
    clock: Clock,
    /// The shown time this frame.
    d: f64,
    cells: BTreeMap<Pos, Entry>,
    /// What an effect still on its way lights: no fire yet.
    waiting: Vec<Pos>,
    /// The moments the texels of the cells beside the field hold (outside it).
    beside: BTreeMap<Pos, (f64, f64)>,
    /// The burning terrains, by look.
    looks: Vec<TerrainId>,
    /// How many times the field was made: the texture's key with the view.
    generation: u64,
    /// The cells drawn other than as the game has them now, by the clock: sorted.
    shown: Vec<(Pos, TerrainId)>,
    texture: Option<(u64, IVec2, UVec2)>,
    field: Option<BurnField>,
    sent: bool,
    params: BurnParams,
}

impl Fire {
    /// Follows the run this frame: the field made again when a turn has been applied, the
    /// clock read at visual time, and what the console draws by it.
    pub(super) fn update(
        &mut self,
        game: &Tracked<Game>,
        look: &FireLook,
        visual: &VisualTime,
        effects: &Effects,
        held: &[HeldCell],
    ) {
        let view = game.world.perception();
        if !effects.motion {
            self.stop();
            return;
        }
        let now = visual.seconds;
        let g = view.time().seconds() as f64;
        let key = (view.level_id().to_string(), game.applied, held.len());
        if self.made.as_ref() != Some(&key) {
            let level = self.made.as_ref().map(|(level, ..)| level.as_str());
            if level == Some(key.0.as_str()) {
                self.clock.turn(g, now, look);
            } else {
                self.cells.clear();
                self.clock = Clock::still(g);
            }
            self.made = Some(key);
            self.g = g;
            self.make(&view, look, held);
        }
        self.d = self.clock.at(now, look.catch_up);
        let d = self.d;
        self.shown.clear();
        for (&p, e) in &self.cells {
            if let Kind::Burning {
                from,
                burning,
                leaves,
            } = e.kind
            {
                let t = if d < e.hold() {
                    from
                } else if d < e.release() {
                    burning
                } else {
                    leaves
                };
                if view.cell(p) != CellView::Visible(t) {
                    self.shown.push((p, t));
                }
            }
        }
    }

    /// No field: the console draws the game's terrain.
    fn stop(&mut self) {
        self.made = None;
        self.cells.clear();
        self.beside.clear();
        self.shown.clear();
        self.params.on = false;
    }

    /// The cells drawn other than as the game has them now, sorted by position: the terrain
    /// each is drawn as.
    pub(super) fn shown(&self) -> &[(Pos, TerrainId)] {
        &self.shown
    }

    /// The shown time this frame (game seconds).
    pub(super) fn now(&self) -> f64 {
        self.d
    }

    /// Sets the shown time, as the clock would.
    #[cfg(test)]
    pub(super) fn set_now(&mut self, d: f64) {
        self.d = d;
    }

    /// The burning cells of the field (burnt out and cooling too), for their flames' dabs.
    pub(super) fn flaming(&self) -> impl Iterator<Item = Flaming> + '_ {
        self.cells.iter().filter_map(|(&p, e)| match e.kind {
            Kind::Burning { burning, .. } => Some(Flaming {
                p,
                burning,
                catch: e.catch,
                out: e.out,
                hold: e.hold(),
                release: e.release(),
            }),
            _ => None,
        })
    }

    /// What the mask's texel at `p` holds: when it catches and burns out, and whether it is
    /// fire (a burning cell or its next), not soot or a cell beside the fire (which hold
    /// moments later than the fire's beside them, so the fire never leaks into them).
    pub(super) fn texel(&self, p: Pos) -> (f64, f64, bool) {
        match self.cells.get(&p) {
            Some(e) => (e.catch, e.out, e.kind != Kind::Soot),
            None => {
                let (catch, out) = self.beside.get(&p).copied().unwrap_or((self.g, self.g));
                (catch, out, false)
            }
        }
    }

    /// How much of its standing flames (`flames.rs`) a cell in sight shows, 0 or 1: none on a
    /// cell whose effect has not lit it yet, nor on a burning cell in the field, whose fire the
    /// mask paints (the flames' glyphs, a cell each, would show the cells), all of them elsewhere.
    pub(super) fn flames(&self, p: Pos) -> f32 {
        match self.cells.get(&p) {
            Some(e) if matches!(e.kind, Kind::Burning { .. }) => 0.0,
            None if self.waiting.contains(&p) => 0.0,
            _ => 1.0,
        }
    }

    /// Makes the field from what the player sees at game time `self.g`.
    fn make(&mut self, view: &PerceptionView<'_>, look: &FireLook, held: &[HeldCell]) {
        let content = view.content();
        let g = self.g;
        self.generation += 1;
        self.looks = burning_looks(content);
        let looks = &self.looks;
        let look_of =
            |burning: TerrainId| (looks.iter().position(|&t| t == burning)).map_or(0, |i| i as u8);
        let old = std::mem::take(&mut self.cells);
        let mut cells = BTreeMap::new();
        // The burning cells, and when soot comes beside each.
        let mut sooting = Vec::new();
        self.waiting.clear();
        for (p, blaze) in view.blazes() {
            if held::waits(held, p) && !old.contains_key(&p) {
                self.waiting.push(p);
                continue;
            }
            let def = content.terrain(blaze.from);
            let Some(burn) = &def.burn else {
                continue;
            };
            let catch = blaze.lit.seconds() as f64;
            let leaves = (burn.leaves.or_else(|| view.ground(p)))
                .or(def.ground)
                .unwrap_or(blaze.from);
            let kind = Kind::Burning {
                from: blaze.from,
                burning: burn.burning,
                leaves,
            };
            let out = catch + f64::from(burn.burns);
            let look = look_of(burn.burning);
            let entry = Entry {
                kind,
                look,
                catch,
                out,
                until_hold: 0.0,
                before_out: 0.0,
            };
            cells.insert(p, entry);
            sooting.push((p, catch + f64::from(burn.catch.clear)));
        }
        // Burnt out in sight: kept, as what it left, while its embers may still glow, or while
        // a cell around it still does: a neighbour still burning meets it as fire, its
        // edge read between their moments, never against a cell outside the field along the
        // cells' line.
        let start = self.clock.from;
        let fray = f64::from(look.fray);
        let gone =
            |e: &Entry| e.out.max(e.release()) + fray + f64::from(look.settle + look.cooling);
        let mut cooled = BTreeMap::new();
        for (p, mut e) in old {
            if let (Kind::Burning { from, burning, .. }, CellView::Visible(now)) =
                (e.kind, view.cell(p))
                && !cells.contains_key(&p)
                && e.out <= g
            {
                e.kind = Kind::Burning {
                    from,
                    burning,
                    leaves: now,
                };
                cooled.insert(p, e);
            }
        }
        let warm =
            |p: Pos| (cells.get(&p).or_else(|| cooled.get(&p))).is_some_and(|e| gone(e) > start);
        let kept: Vec<(Pos, Entry)> = (cooled.iter())
            .filter(|&(&p, _)| warm(p) || Dir::ALL.iter().any(|&d| warm(p.step(d))))
            .map(|(&p, &e)| (p, e))
            .collect();
        cells.extend(kept);
        // Beside a fire: its next cells, caught where a burning neighbour lasts until then.
        let mut next: BTreeMap<Pos, Entry> = BTreeMap::new();
        for (q, at) in view.catches() {
            let CellView::Visible(t) = view.cell(q) else {
                continue;
            };
            let (Some(burn), false) = (&content.terrain(t).burn, cells.contains_key(&q)) else {
                continue;
            };
            let catch = at.seconds() as f64;
            let lasts = (Dir::ALL.iter())
                .filter_map(|&d| cells.get(&q.step(d)))
                .any(|e| matches!(e.kind, Kind::Burning { .. }) && e.out >= catch);
            if catch > g && lasts {
                let entry = Entry {
                    kind: Kind::Next,
                    look: look_of(burn.burning),
                    catch,
                    out: catch + f64::from(burn.burns),
                    until_hold: 0.0,
                    before_out: 0.0,
                };
                next.insert(q, entry);
            }
        }
        // And soot on what never burns.
        for &(p, at) in &sooting {
            for dir in Dir::ALL {
                let q = p.step(dir);
                let CellView::Visible(t) = view.cell(q) else {
                    continue;
                };
                let def = content.terrain(t);
                if cells.contains_key(&q) || def.burn.is_some() || view.scorch(q).is_some() {
                    continue;
                }
                let entry = Entry {
                    kind: Kind::Soot,
                    look: if def.transparent { SOOT } else { SOOT_WALL },
                    catch: at,
                    out: at,
                    until_hold: 0.0,
                    before_out: 0.0,
                };
                let soot = next.entry(q).or_insert(entry);
                if entry.catch < soot.catch {
                    *soot = entry;
                }
            }
        }
        cells.extend(next);
        self.cells = cells;
        self.settle(look);
    }

    /// The moments outside the field beside it, soot's burn-out, and each cell's hold and
    /// release.
    fn settle(&mut self, look: &FireLook) {
        let fill = f64::from(look.fill);
        let fray = f64::from(look.fray);
        let cells = &mut self.cells;
        // Soot never burns out: to its burning neighbours it counts as outside the fire.
        let outs: Vec<(Pos, f64)> = (cells.iter())
            .filter(|(_, e)| e.kind == Kind::Soot)
            .map(|(&p, soot)| {
                let latest = (Dir::ALL.iter())
                    .filter_map(|&d| cells.get(&p.step(d)))
                    .filter(|e| e.kind != Kind::Soot)
                    .map(|e| e.out)
                    .fold(soot.catch, f64::max);
                (p, latest + fill)
            })
            .collect();
        for (p, out) in outs {
            if let Some(e) = cells.get_mut(&p) {
                e.out = out;
            }
        }
        // Outside the field: as late as the latest neighbour in it, and `fill` later.
        let mut beside: BTreeMap<Pos, (f64, f64)> = BTreeMap::new();
        for (&p, e) in cells.iter() {
            for d in Dir::ALL {
                let q = p.step(d);
                if cells.contains_key(&q) {
                    continue;
                }
                let at = beside.entry(q).or_insert((f64::MIN, f64::MIN));
                at.0 = at.0.max(e.catch + fill);
                at.1 = at.1.max(e.out + fill);
            }
        }
        // A cell's hold and release: the latest moment a pixel of it catches, and the earliest
        // it burns out, read between the centres as the mask does (frayed either way).
        let settle = f64::from(look.settle);
        let value = |q: Pos| {
            (cells.get(&q).map(|e| (e.catch, e.out)))
                .or_else(|| beside.get(&q).copied())
                .unwrap_or((f64::MIN, f64::MAX))
        };
        let apart = f64::from(look.apart);
        let spans: Vec<(Pos, (f64, f64))> = (cells.iter())
            .filter(|(_, e)| e.kind != Kind::Soot)
            .map(|(&p, e)| {
                let own = (e.catch, e.out);
                // No neighbour's burn-out is read more than `apart` after the cell's own.
                let value = |q: Pos| {
                    let (catch, out) = value(q);
                    (catch, out.min(e.out + apart))
                };
                let (mut latest, mut earliest) = own;
                for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let a = value(Pos::new(p.x + dx, p.y));
                    let b = value(Pos::new(p.x, p.y + dy));
                    let c = value(Pos::new(p.x + dx, p.y + dy));
                    let corners = [
                        ((own.0 + a.0) / 2.0, (own.1 + a.1) / 2.0),
                        ((own.0 + b.0) / 2.0, (own.1 + b.1) / 2.0),
                        (
                            (own.0 + a.0 + b.0 + c.0) / 4.0,
                            (own.1 + a.1 + b.1 + c.1) / 4.0,
                        ),
                    ];
                    for (catch, out) in corners {
                        latest = latest.max(catch);
                        earliest = earliest.min(out);
                    }
                }
                // A cell is released no sooner than `apart` before its own burn-out, however
                // early a neighbour burns out: a tree beside grass burns on as a
                // burning tree, not as what it leaves painted whole in flame; its pixels that
                // burn out before then lie painted, dark, until it.
                let earliest = earliest.max(e.out - apart);
                let most = f64::from(MAP_SPAN_MOST);
                let until_hold = ((latest + fray - e.catch) * 8.0)
                    .ceil()
                    .clamp(0.0, most * 8.0)
                    / 8.0;
                let mut before_out = ((e.out - (earliest - fray)) * 8.0)
                    .floor()
                    .clamp(0.0, most * 8.0)
                    / 8.0;
                // Too short a while between them to show its burning look and flames (they
                // would come and go at once, a cell at a time): it stays painted throughout.
                if (e.out - before_out) - (e.catch + until_hold) < 2.0 * settle {
                    before_out = (e.out - e.catch - until_hold).max(0.0);
                }
                (p, (until_hold, before_out))
            })
            .collect();
        for (p, (until_hold, before_out)) in spans {
            if let Some(e) = cells.get_mut(&p) {
                (e.until_hold, e.before_out) = (until_hold, before_out);
            }
        }
        self.beside = beside;
    }

    /// The mask for this frame over the map grid as placed (`present`): the field laid out on
    /// the grid's cells when it or the view changed, the parameters every frame.
    pub(super) fn place(
        &mut self,
        grid: &MapGrid,
        content: &Content,
        look: &FireLook,
        palette: Palette,
        effects: &Effects,
    ) {
        if !effects.motion || self.cells.is_empty() {
            self.params.on = false;
            return;
        }
        let size = UVec2::new(grid.console.cols(), grid.console.rows());
        let key = (self.generation, grid.level_origin, size);
        if self.texture != Some(key) {
            self.texture = Some(key);
            let g = self.g;
            let at = |t: f64| (t - g) as f32;
            let origin = grid.level_origin;
            let texels = (0..size.y as i32).flat_map(|y| {
                (0..size.x as i32).map(move |x| Pos::new(origin.x + x, origin.y + y))
            });
            let texels = texels.map(|p| match self.cells.get(&p) {
                Some(e) => MapTexel {
                    catch: at(e.catch),
                    out: at(e.out),
                    look: Some(e.look),
                    hold: e.until_hold as f32,
                    release: e.before_out as f32,
                    beside: false,
                },
                None => {
                    let (catch, out) = self.beside.get(&p).copied().unwrap_or((g, g));
                    MapTexel {
                        catch: at(catch),
                        out: at(out),
                        beside: self.beside.contains_key(&p),
                        ..MapTexel::default()
                    }
                }
            });
            self.field = Some(BurnField::map(size.to_array(), texels.collect::<Vec<_>>()));
            self.sent = false;
        }
        let glow = if effects.glow { 1.0 } else { 0.0 };
        self.params = BurnParams {
            on: true,
            mode: BurnMode::Map,
            origin: grid.origin.to_array(),
            texel: grid.cell.to_array(),
            level: grid.level_origin.to_array(),
            edge: look.edge,
            body: look.body,
            apart: look.apart,
            time: (self.d - self.g) as f32,
            fray: look.fray,
            grain: look.grain * grid.cell.x,
            scorch: look.scorch,
            cooling: look.cooling,
            settle: look.settle,
            flare: look.flare,
            warmth: look.warmth * glow,
            embers: look.embers * glow,
            looks: self.table(content, look, palette),
            ..BurnParams::default()
        };
    }

    /// The looks: each burning terrain's paint (its background) and heat (its glyph colour), over
    /// the fire damage type's char, and no flame (its flames are dabs: `fire_dabs.rs`); then
    /// soot's, on a floor and on a wall's face.
    fn table(
        &self,
        content: &Content,
        look: &FireLook,
        palette: Palette,
    ) -> [BurnLook; BURN_LOOKS] {
        let rgb = |c, role| {
            let c = linear(palette.apply(c, role));
            [c.red, c.green, c.blue]
        };
        let char = (content.damage_type(content.fire().damage_type.id()).char).as_ref();
        let (light, heavy) = char.map_or(([0.1; 3], [0.0; 3]), |c| {
            (rgb(c.light, Role::Fg), rgb(c.heavy, Role::Fg))
        });
        let mut table = [BurnLook {
            char_light: light,
            char_heavy: heavy,
            ..BurnLook::default()
        }; BURN_LOOKS];
        for (to, &t) in table.iter_mut().zip(&self.looks) {
            let def = content.terrain(t);
            to.paint = rgb(def.bg, Role::Bg);
            to.hot = rgb(def.fg, Role::Fg);
            to.glow = def.glow;
            // No flame painted: the flames are dabs (`fire_dabs.rs`).
        }
        table[usize::from(SOOT)].soot = look.soot;
        table[usize::from(SOOT_WALL)].soot = look.soot_wall;
        table
    }

    /// The mask for the frame (`Frame::burn`): off unless a run is on the map's layers
    /// (`on`) and the fire is in sight; its field when it changed, or the host asked again
    /// (`resend`).
    pub(super) fn pack(&mut self, on: bool, resend: bool) -> Burn {
        if !(on && self.params.on) {
            self.sent = false;
            return Burn::default();
        }
        let send = resend || !std::mem::replace(&mut self.sent, true);
        Burn {
            params: self.params,
            field: send.then(|| self.field.clone()).flatten(),
        }
    }
}

/// The burning terrains (what every `burn` turns a cell to while it burns), in terrain
/// order, as many as the mask's table holds; the rest take the first's look.
fn burning_looks(content: &Content) -> Vec<TerrainId> {
    let mut looks: Vec<TerrainId> = (content.terrain_defs().iter())
        .filter_map(|d| d.burn.as_ref().map(|b| b.burning))
        .collect();
    looks.sort_unstable();
    looks.dedup();
    looks.truncate(BURNING_LOOKS);
    looks
}

#[cfg(test)]
#[path = "fire_burn_tests.rs"]
mod tests;
