//! The menu's window, and every screen the title opens, as frosted glass over the
//! title scene (`assets/data/looks/title.toml`'s
//! `[frost]`, docs/dev/rendering.md "The title scene"), and the death screen's over the world
//! where the run ended: the UI's glass panels
//! ([`Console::glaze`]) are packed with clear backgrounds, and under each the engine blurs the
//! painting and lays the frost's tint over it (`Post::frosts`). The panel's text and frame are
//! the UI's, drawn over the frost unblurred.
//!
//! Only over the title scene or under the death screen, never over a run still being played,
//! and only with the `distortion` effect on (the blur shares it with the heat haze and the depth
//! blur): reduced effects keep the opaque window.

use crate::frontend;
use crate::game::GameContent;
use crate::looks::{TitleFrost, TitleHaze};
use crate::render::color::LinearRgba;
use crate::render::console::Console;
use crate::render::{ConsoleLayout, Effects};
use crate::settings::{GraphicsQuality, Palette, Role};

/// The frost of the glass panels, if there is one this frame: the title scene's `[frost]`,
/// while no run is being played (`playing`: a run without the death screen over it), the
/// `distortion` effect is on, and the graphics quality draws the frost. Its haze only with
/// `motion` on.
pub(crate) fn frost(
    content: &GameContent,
    effects: &Effects,
    quality: GraphicsQuality,
    playing: bool,
) -> Option<TitleFrost> {
    let mut frost = content.3.title.frost?;
    if !effects.motion {
        frost.haze = TitleHaze::default();
    }
    let drawn = content.3.particles.limits().quality(quality).frost;
    (!playing && effects.distortion && drawn).then_some(frost)
}

/// The frosts under `console`'s glass panels, in the order they were drawn: each over its
/// panel's cells in framebuffer pixels, `frost`'s tint in `palette` (as the panel's
/// background would be).
pub(crate) fn frosts(
    frost: TitleFrost,
    console: &Console,
    layout: &ConsoleLayout,
    palette: Palette,
) -> Vec<frontend::Frost> {
    let tint = palette.apply(frost.tint, Role::Bg);
    let tint = LinearRgba::from_srgb_u8(tint.r, tint.g, tint.b);
    let cell = layout.cell.as_vec2();
    let haze = frost.haze;
    (console.glass())
        .map(|(x, y, w, h)| {
            let min = layout.origin + glam::Vec2::new(x as f32, y as f32) * cell;
            let max = min + glam::Vec2::new(w as f32, h as f32) * cell;
            frontend::Frost {
                clip: frontend::Rect {
                    min: min.to_array(),
                    max: max.to_array(),
                },
                sigma: frost.sigma,
                tint: [tint.red, tint.green, tint.blue, frost.opacity],
                haze: frontend::Haze {
                    bend: haze.bend,
                    wave: haze.wave,
                    pace: haze.pace,
                    split: haze.split,
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::test_support::{CONTENT, GAME};
    use ascmearc_simulation::color::Rgb;
    use glam::{UVec2, Vec2};

    #[test]
    fn the_title_and_the_death_screen_have_a_frost_with_distortion_on() {
        let content = GAME.clone();
        let on = Settings::default().effective_effects(false);
        let reduced = Settings::default().effective_effects(true);
        assert!(on.distortion && !reduced.distortion);
        let shipped =
            frost(&content, &on, GraphicsQuality::Max, false).expect("the shipped scene's frost");
        assert_eq!(Some(shipped), content.3.title.frost);
        assert_eq!(
            frost(&content, &on, GraphicsQuality::Max, true),
            None,
            "over a run being played"
        );
        assert_eq!(
            frost(&content, &reduced, GraphicsQuality::Max, false),
            None,
            "reduced effects"
        );
        // Still glass without motion.
        let mut still = on;
        still.motion = false;
        let glass = frost(&content, &still, GraphicsQuality::Max, false).expect("the frost");
        assert_eq!(glass.haze, TitleHaze::default());
        assert!(shipped.haze.bend > 0.0 && glass.sigma == shipped.sigma);
        // Only at a graphics quality that draws it.
        for quality in GraphicsQuality::ALL {
            let drawn = content.3.particles.limits().quality(quality);
            let shown = frost(&content, &on.within(&drawn), quality, false);
            assert_eq!(
                shown.is_some(),
                drawn.frost && drawn.distortion,
                "{quality:?}"
            );
        }
    }

    #[test]
    fn each_glass_panel_is_a_frost_over_its_cells() {
        let mut console = Console::default();
        console.resize(20, 10);
        let bg = Rgb::new(0x12, 0x12, 0x18);
        console.frame(1, 1, 4, 3, Rgb::WHITE, bg);
        console.frame(6, 2, 5, 4, Rgb::WHITE, bg);
        console.glaze(bg);
        let layout = ConsoleLayout {
            origin: Vec2::new(3.0, 1.0),
            cell: UVec2::new(10, 20),
            ..ConsoleLayout::default()
        };
        let frost = TitleFrost {
            sigma: 0.5,
            tint: Rgb::WHITE,
            opacity: 0.25,
            haze: TitleHaze::default(),
        };
        let frosts = frosts(frost, &console, &layout, Palette::default());
        assert_eq!(frosts.len(), 1, "only the glazed panel");
        let f = frosts[0];
        assert_eq!(f.clip.min, [63.0, 41.0]);
        assert_eq!(f.clip.max, [113.0, 121.0]);
        assert_eq!((f.sigma, f.tint), (0.5, [1.0, 1.0, 1.0, 0.25]));
    }

    /// Every screen the title opens is glass over its scene: the menu, the screens it
    /// opens and theirs, and the one dialog (Quit's, the menu's last row).
    #[test]
    fn every_screen_the_title_opens_is_glass() {
        use crate::ui::screen_snapshots::{BASE, Case, press_keys, start, text};
        let content = CONTENT.clone();
        let screens = [
            "main",
            "characters",
            "graveyard",
            "credits",
            "mods",
            "new-run",
            "race",
            "sign",
            "class",
            "chargen-talents",
            "name",
            "summary",
            "settings",
            "files",
            "controls",
        ];
        for screen in screens {
            let case = Case {
                screen: Some(screen),
                ..BASE
            };
            let app = start(&case, content.clone());
            assert_eq!(app.console().glass().count(), 1, "{screen}");
        }
        let mut app = start(&BASE, content);
        press_keys(&mut app, "Up Enter");
        let drawn = text(app.console());
        assert!(drawn.contains("Quit"), "the quit dialog: {drawn}");
        assert_eq!(app.console().glass().count(), 1, "the quit dialog: {drawn}");
    }
}
