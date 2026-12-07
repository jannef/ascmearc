//! Searing: fire leaves char where it burns ([`crate::scorch`]).
//!
//! One hook a place fire burns: the shared area code of `spell.rs` (a burst over its cells,
//! half at its edge, [`World::sear_burst`]; a cone over its cells, [`World::sear_area`]), a fire
//! zone as it is laid (`zone.rs`), and a blow of a charring type on its target's cell
//! (`bleed.rs`, [`World::sear_blow`]). The type's `char` (`data/damage_types.toml`) says whether
//! it chars and in what colours. Where and how much comes from [`crate::scorch::seed`], never the
//! gameplay random stream, and no rule reads char. Not on the overworld, a map of the land.
//!
//! Ground fire chars too: a cell burnt out soots what it stood beside ([`World::sear_burn_out`],
//! from `world/levels/fire.rs`, [`crate::scorch::burn_out`]), in the colours of the fire rules'
//! damage type.
//!
//! The area hook also sets the burnable terrain a fire area reaches alight ([`World::ignite`],
//! `world/levels/fire.rs`): a rule, which reads the cells, never the char.

use crate::content::{CharColors, DamageTypeId, LevelKind};
use crate::fov::radius2;
use crate::geom::{Dir, Pos};
use crate::scorch::{self, Beside};
use crate::time::GameTime;
use crate::world::World;

impl World {
    /// The char colours of damage type `kind`, if it chars.
    fn chars(&self, kind: Option<DamageTypeId>) -> Option<CharColors> {
        kind.and_then(|k| self.content.damage_type(k).char)
    }

    /// A burst of `kind` of `radius` around `center` reached `cells` of the current level: each
    /// takes the char rules' `area`, half beyond radius − 1, as its damage falls.
    pub(in crate::world) fn sear_burst(
        &mut self,
        kind: Option<DamageTypeId>,
        (center, radius): (Pos, i32),
        cells: &[Pos],
    ) {
        let inner = radius2(radius - 1);
        let area = self.content.scorch().map_or(0, |r| r.area);
        let share = |p: Pos| {
            if p.dist2(center) > inner {
                area / 2
            } else {
                area
            }
        };
        let shares: Vec<(Pos, u32)> = cells.iter().map(|&p| (p, share(p))).collect();
        self.sear(kind, center, &shares);
    }

    /// A fire of `kind` centred on `center` reached `cells` of the current level, each taking
    /// `share` char.
    pub(in crate::world) fn sear_area(
        &mut self,
        kind: Option<DamageTypeId>,
        center: Pos,
        (cells, share): (&[Pos], u32),
    ) {
        let shares: Vec<(Pos, u32)> = cells.iter().map(|&p| (p, share)).collect();
        self.sear(kind, center, &shares);
    }

    fn sear(&mut self, kind: Option<DamageTypeId>, center: Pos, shares: &[(Pos, u32)]) {
        // The one place every fire area reaches its cells: what burns there catches fire, a
        // rule of its own (`world/levels/fire.rs`).
        let cells: Vec<Pos> = shares.iter().map(|&(p, _)| p).collect();
        self.ignite(kind, &cells);
        let (Some(colors), Some(rules)) = (self.chars(kind), self.content.scorch()) else {
            return;
        };
        let wall = rules.wall;
        let seed = scorch::seed(self.state.turn, self.state.time, center);
        let now = self.state.time;
        let content = &self.content;
        let level = self.state.current_mut();
        if level.record.kind == LevelKind::Overworld {
            return;
        }
        for burn in scorch::area(shares, wall, |p| level.is_opaque(content, p), seed) {
            // Nothing chars a frozen chunk (`docs/design/continuous-world.md` §5.4).
            if level.in_focus(burn.at) {
                level.char(content, burn, colors, now);
            }
        }
    }

    /// Ground fire burnt out on `p` of the current level at `when` ([`scorch::burn_out`]): the
    /// cells beside it that neither burn nor are char already take soot, the walls on their face
    /// toward it, and its own cell chars when `own` (a feature burnt away to its ground).
    pub(in crate::world) fn sear_burn_out(&mut self, p: Pos, own: bool, when: GameTime) {
        let (Some(rules), Some(char)) = (self.content.fire(), self.content.scorch()) else {
            return;
        };
        let Some(colors) = self.chars(Some(rules.damage_type)) else {
            return;
        };
        let amounts = (rules.soot, rules.burnt, char.wall);
        let seed = scorch::seed(self.state.turn, when, p);
        let content = &self.content;
        let level = self.state.current_mut();
        if level.record.kind == LevelKind::Overworld {
            return;
        }
        let beside = |q: Pos, d: Dir| {
            let Some(t) = level.terrain_at(q) else {
                return Beside::Nothing;
            };
            let def = content.terrain(t);
            if level.is_burning(q) || def.burn.is_some() || def.remains || !def.stains {
                return Beside::Nothing;
            }
            let char = level.scorch.get(&q);
            if !def.transparent {
                match char {
                    Some(stain) if stain.on_face(d.opposite()) => Beside::Nothing,
                    _ => Beside::Wall,
                }
            } else if char.is_some() {
                Beside::Nothing
            } else {
                Beside::Open
            }
        };
        let burns = scorch::burn_out(p, own, beside, amounts, seed);
        for burn in burns {
            if level.in_focus(burn.at) {
                level.char(content, burn, colors, when);
            }
        }
    }

    /// A blow of `kind` struck whoever stands at `at` on level `level`, one that would spill
    /// `volume` blood ([`crate::blood::Wound::volume`]): if the kind chars, the cell does.
    pub(super) fn sear_blow(
        &mut self,
        kind: Option<DamageTypeId>,
        (level, at): (&str, Pos),
        volume: u32,
    ) {
        let (Some(colors), Some(rules)) = (self.chars(kind), self.content.scorch()) else {
            return;
        };
        let seed = scorch::seed(self.state.turn, self.state.time, at);
        let burn = scorch::blow(at, (rules.blow, volume), seed);
        let now = self.state.time;
        let content = &self.content;
        let Some(level) = self.state.levels.get_mut(level) else {
            return;
        };
        if level.record.kind != LevelKind::Overworld {
            level.char(content, burn, colors, now);
        }
    }
}
