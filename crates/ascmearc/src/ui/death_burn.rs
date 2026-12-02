//! The death scene's burn mask (#2400; `Frame::burn`, docs/dev/rendering.md "The death scene"):
//! once its char has cooled, the sheet's ash crumbles away into the night pixel by pixel, in
//! pieces finer than a cell. The engine's map console draws it (`burn.wgsl`); this module gives
//! it the field: for each cell of the sheet, the moment its ash starts to crumble
//! (`Sheet::crumbles`) and the night shown once it has (the title scene's wash there, as the
//! console shades a night cell: a white cell under it, with no floor), and the scene's time.
//! The ash crumbles over `ash` seconds, in pieces of `pieces` cm (`Sheet::piece`). With
//! `motion` off the scene stands still before the burn, and the mask is off.

use super::death_scene::Cover;
use crate::frontend::{Burn, BurnField, BurnParams};
use crate::render::Effects;
use crate::render::death::Sheet;
use crate::render::lighting::{CellLight, MARGIN, shade};
use ascmearc_core::content::DeathScene;
use glam::{IVec2, Vec3};

/// The light's grid (its first cell's corner, its size) and the wash's moment.
type Key = ([u32; 2], IVec2, Option<u32>);

/// What the mask remembers from frame to frame.
#[derive(Default)]
pub(super) struct Memory {
    params: BurnParams,
    field: Option<BurnField>,
    /// What the field was made for, and whether it was sent since.
    key: Option<Key>,
    sent: bool,
}

impl Memory {
    /// Works out the mask `since` seconds after the death screen opened, under the `cover`
    /// of `sheet` over the title scene, whose `wash` (its moment, and its light on each cell
    /// of the cover's grid) the night is.
    pub(super) fn update(
        &mut self,
        scene: &DeathScene,
        (sheet, cover): (Option<&Sheet>, &Cover),
        (moment, wash): (Option<f32>, &[CellLight]),
        effects: &Effects,
        since: f32,
    ) {
        let Some(sheet) = sheet.filter(|_| effects.motion && wash.len() == cover.cells.len())
        else {
            self.params.on = false;
            return;
        };
        // The sheet's cell (0, 0) on the cover's grid.
        let first = sheet.at + MARGIN;
        let key = (
            cover.first.to_array().map(f32::to_bits),
            cover.size,
            moment.map(f32::to_bits),
        );
        if self.key.replace(key) != Some(key) {
            let width = sheet.size.x;
            let texels = sheet.crumbles().enumerate().map(|(i, at)| {
                let c = first + IVec2::new(i as i32 % width, i as i32 / width);
                let i = (c.y * cover.size.x + c.x) as usize;
                let night = (wash.get(i)).map_or(Vec3::ZERO, |&l| shade(Vec3::ONE, l, 0.0));
                (night.min(Vec3::ONE).to_array(), at)
            });
            self.field = Some(BurnField::new(sheet.size.as_uvec2().to_array(), texels));
            self.sent = false;
        }
        self.params = BurnParams {
            on: true,
            origin: (cover.first + cover.cell * first.as_vec2()).to_array(),
            texel: cover.cell.to_array(),
            time: since.min(sheet.burnt(scene)),
            ragged: scene.ash,
            grain: sheet.piece(scene),
        };
    }

    /// The mask for the frame (`Frame::burn`): off unless the death scene has the map's layers
    /// (`on`); its field when it changed, or the host asked again (`resend`).
    pub(super) fn pack(&mut self, on: bool, resend: bool) -> Burn {
        if !(on && self.params.on) {
            // Sent again once it is on: the host may have lost it meanwhile.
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

#[cfg(test)]
mod tests {
    use super::super::death_scene::{self, cover};
    use super::*;
    use crate::render::death::Brushwork;
    use crate::render::grid::MapGrid;
    use crate::render::lighting::VisualLight;
    use crate::render::title::Easel;
    use crate::render::{ConsoleLayout, Rect};
    use crate::settings::Settings;
    use glam::{UVec2, Vec2};

    fn scene() -> DeathScene {
        let content = ascmearc_assets::content().expect("the content");
        let title = content.title().expect("the title scene");
        title.death.clone().expect("the death scene")
    }

    /// A UI of 4 by 3 cells of 10 by 20 pixels at (5, 7), the map over all of it; the death
    /// scene's memory with the sheet taken and the cover worked out at 12 s; and the wash.
    fn taken(scene: &DeathScene) -> (death_scene::Memory, Vec<CellLight>) {
        let layout = ConsoleLayout {
            origin: Vec2::new(5.0, 7.0),
            cell: UVec2::new(10, 20),
            ..ConsoleLayout::default()
        };
        let cell = layout.cell.as_vec2();
        let mut grid = MapGrid {
            cell,
            origin: layout.origin,
            clip: Rect::from_corners(layout.origin, layout.origin + cell * Vec2::new(4.0, 3.0)),
            ..MapGrid::default()
        };
        grid.console.resize(4, 3);
        let on = (layout.origin - cell, IVec2::new(6, 5));
        let light = VisualLight::default();
        let content = ascmearc_assets::content().expect("the content");
        let title = content.title().expect("the title scene");
        let work = Brushwork {
            easel: Easel::new(&title.canvas, cell * Vec2::new(4.0, 3.0), cell),
            brush: &title.brush,
        };
        let sheet = Sheet::take(scene, 7, &grid, &light, &[], on, IVec2::new(1, 1), work);
        let mut m = death_scene::Memory::default();
        m.keep(sheet, layout.generation);
        let effects = Settings::default().effective_effects(false);
        cover(scene, &layout, UVec2::new(4, 3), 12.0, &effects, &mut m);
        let wash = CellLight {
            rgb: Vec3::new(0.1, 0.2, 0.3),
            saturation: 1.0,
            gain: 1.0,
        };
        let washed = vec![wash; m.cover.cells.len()];
        (m, washed)
    }

    #[test]
    fn the_field_is_the_sheets_crumbling_over_the_night() {
        let scene = scene();
        let (death, wash) = taken(&scene);
        let effects = Settings::default().effective_effects(false);
        let mut m = Memory::default();
        let under = (death.sheet(), &death.cover);
        m.update(&scene, under, (Some(0.0), &wash), &effects, 12.0);
        let burn = m.pack(true, false);
        let sheet = death.sheet().expect("a sheet");
        assert_eq!(
            burn.params,
            BurnParams {
                on: true,
                origin: [-5.0, -13.0],
                texel: [10.0, 20.0],
                time: 12.0,
                ragged: scene.ash,
                grain: sheet.piece(&scene),
            }
        );
        // A texel a cell of the sheet: the night under it (the wash, as a white cell under
        // it is shaded), and when its char has cooled.
        let field = burn.field.expect("the field");
        let first = sheet.crumbles().next().expect("a cell");
        let expected = BurnField::new([1, 1], [([0.1, 0.2, 0.3], first)]);
        assert_eq!(field.size, [6, 5]);
        assert_eq!(field.texels.len(), 6 * 5 * 16);
        assert_eq!(field.texels[..16], expected.texels[..]);
        // Sent once, again when the host asks, and again after the mask was off.
        assert_eq!(m.pack(true, false).field, None);
        assert!(m.pack(true, true).field.is_some());
        assert_eq!(m.pack(false, false), Burn::default());
        assert!(m.pack(true, false).field.is_some());
        // Made again only when the wash moves.
        m.update(&scene, under, (Some(0.0), &wash), &effects, 13.0);
        let next = m.pack(true, false);
        assert_eq!((next.params.time, next.field), (13.0, None));
        m.update(&scene, under, (Some(0.1), &wash), &effects, 13.0);
        assert!(m.pack(true, false).field.is_some());
    }

    #[test]
    fn without_motion_or_a_sheet_there_is_no_mask() {
        let scene = scene();
        let (death, wash) = taken(&scene);
        let reduced = Settings::default().effective_effects(true);
        let mut m = Memory::default();
        let under = (death.sheet(), &death.cover);
        m.update(&scene, under, (Some(0.0), &wash), &reduced, 12.0);
        assert_eq!(m.pack(true, false), Burn::default());
        let on = Settings::default().effective_effects(false);
        m.update(&scene, (None, &death.cover), (Some(0.0), &wash), &on, 12.0);
        assert_eq!(m.pack(true, false), Burn::default());
    }
}
