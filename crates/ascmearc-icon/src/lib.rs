// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc's app icon, "the ember" (#2294): Fyrbeorg's crater up close, drawn as a dense
//! mosaic of the game's own glyphs. This crate is the one generator of it, and everything that
//! shows the icon calls [`Generator::render`]: no PNG, `.ico`, or `.icns` of it is committed.
//!
//! - [`spec`]: the icon's numbers, read from `assets/icon.toml` ([`SPEC`]). The file is not
//!   game content: it sits outside `assets/data/`, this crate embeds it, and no mod reaches it;
//! - `paint`: the painting, a function of a place in the square;
//! - `mosaic`: the painting as a glyph grid chosen for the output size; what changes as the
//!   icon shrinks changes by rule (`[view]`), never by hand;
//! - `finish`: scaled to the size, the glow added, cut to the platform's [`Shape`];
//! - `files`: the pictures as PNG, [`ico`], and [`icns`];
//! - [`linux`]: a Linux desktop's entry and icon files.
//!
//! Where each platform gets it:
//! - at run time the window's (`ascmearc_host::Window::icons`: X11's, Windows' title bar and
//!   taskbar), and on macOS the Dock's (`ascmearc-host`'s `dock.rs`; an app bundle's own
//!   `.icns` wins);
//! - Wayland shows the desktop entry's icon for [`APP_ID`]: `ascmearc --install-desktop-entry`
//!   writes it, and the release tarball ships the same tree;
//! - Windows' `.exe` resource, drawn by `ascmearc-app`'s build script on a Windows host only;
//! - the macOS bundle by `cargo xtask mac-app`, the web's favicons by `cargo xtask web`.
//!
//! `cargo xtask icon` writes every file into `target/icon/`, with `sheet.png`, every size on one
//! picture. After changing `assets/icon.toml` or this crate, read `sheet.png`: the small sizes
//! are where a change goes wrong first.
//!
//! It knows nothing of the game: the font arrives as bytes or as a parsed `fontdue::Font` (the
//! game's own, so that it is not parsed twice), the numbers as text.

mod color;
mod files;
mod finish;
pub mod linux;
mod mosaic;
mod paint;
pub mod spec;

pub use files::{icns, ico};
pub use spec::Spec;

use std::borrow::Cow;

/// The name a desktop knows the game's windows by, and so its icon's: Wayland's app id, X11's
/// `WM_CLASS`, the Linux desktop entry's file.
pub const APP_ID: &str = "ascmearc";

/// The game's name, as a desktop entry shows it.
pub const APP_NAME: &str = "Ascmearc";

/// The icon's numbers as the game ships them: `assets/icon.toml`.
pub const SPEC: &str = include_str!("../../../assets/icon.toml");

/// The sizes of a Windows `.ico` and of the web's `favicon.ico`.
pub const ICO_SIZES: [u32; 5] = [16, 24, 32, 48, 256];

/// The sizes of a macOS `.icns` ([`icns`]).
pub const ICNS_SIZES: [u32; 7] = [16, 32, 64, 128, 256, 512, 1024];

/// The sizes of a Linux icon theme's `hicolor/<size>x<size>/apps`.
pub const HICOLOR_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

/// The shape a platform wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A rounded square to the picture's edges, transparent corners: Windows, Linux, a
    /// favicon.
    Rounded,
    /// The rounded square inside a transparent margin: macOS, which does not mask an app's
    /// icon.
    Mac,
    /// The full square, opaque: an `apple-touch-icon`, which iOS rounds itself.
    Square,
}

/// A square picture: `size` pixels a side, RGBA bytes (alpha not multiplied in), row by row.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub size: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({0}x{0})", self.size)
    }
}

/// The icon, ready to be drawn at any size: in a font of its own, or in one borrowed from its
/// caller.
#[derive(Clone, Debug)]
pub struct Generator<'font> {
    spec: Spec,
    font: Cow<'font, fontdue::Font>,
}

impl Generator<'static> {
    /// The icon `spec` (an `icon.toml`'s text) describes, in `font` (JuliaMono's bytes).
    pub fn new(spec: &str, font: &[u8]) -> Result<Self, String> {
        // Without the substitution table's glyphs (GSUB): the icon draws by character (#3330).
        let settings = fontdue::FontSettings {
            load_substitutions: false,
            ..fontdue::FontSettings::default()
        };
        let font = fontdue::Font::from_bytes(font, settings)
            .map_err(|e| format!("the icon's font: {e}"))?;
        Ok(Self {
            spec: Spec::parse(spec)?,
            font: Cow::Owned(font),
        })
    }

    /// The game's icon ([`SPEC`]) in `font`.
    pub fn built_in(font: &[u8]) -> Result<Self, String> {
        Self::new(SPEC, font)
    }
}

impl<'font> Generator<'font> {
    /// The icon `spec` describes, in a font already parsed: the game's, which it parsed at
    /// its start, so that the icon costs only its drawing before the window opens.
    pub fn with_font(spec: &str, font: &'font fontdue::Font) -> Result<Self, String> {
        Ok(Self {
            spec: Spec::parse(spec)?,
            font: Cow::Borrowed(font),
        })
    }

    /// The game's icon ([`SPEC`]) in a font already parsed.
    pub fn built_in_with(font: &'font fontdue::Font) -> Result<Self, String> {
        Self::with_font(SPEC, font)
    }

    /// The icon `size` pixels wide (at least 1) in `shape`. The same bytes every time.
    pub fn render(&self, size: u32, shape: Shape) -> Image {
        let size = size.max(1);
        let canvas = mosaic::draw(&self.spec, &self.font, size);
        finish::finish(&self.spec, &canvas, size, shape, self.spec.across(size))
    }

    /// [`Generator::render`] at each of `sizes`.
    pub fn set(&self, sizes: &[u32], shape: Shape) -> Vec<Image> {
        sizes.iter().map(|size| self.render(*size, shape)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generator() -> Generator<'static> {
        let font = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/JuliaMono-Medium.ttf"
        ))
        .expect("the game's font");
        Generator::built_in(&font).expect("the built-in icon")
    }

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * image.size + x) * 4) as usize;
        image.rgba[at..at + 4].try_into().expect("four bytes")
    }

    #[test]
    fn each_shape_has_its_corners_and_its_margin() {
        let icon = generator();
        let rounded = icon.render(64, Shape::Rounded);
        assert_eq!(rounded.rgba.len(), 64 * 64 * 4);
        assert_eq!(pixel(&rounded, 0, 0)[3], 0, "a rounded corner is clear");
        assert_eq!(pixel(&rounded, 32, 0)[3], 255, "the body reaches the edge");
        let mac = icon.render(64, Shape::Mac);
        assert_eq!(pixel(&mac, 32, 2)[3], 0, "the margin is clear");
        assert_eq!(pixel(&mac, 32, 32)[3], 255);
        let square = icon.render(64, Shape::Square);
        assert!(square.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }

    /// The mark at every size: a bright warm crater in the middle of the upper half, darker
    /// sky in the top right corner, rock at the bottom.
    #[test]
    fn every_size_shows_the_crater_over_the_cone() {
        let icon = generator();
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let image = icon.render(size, Shape::Square);
            let light = |x: f32, y: f32| {
                let [r, g, b, _] =
                    pixel(&image, (x * size as f32) as u32, (y * size as f32) as u32);
                u32::from(r) + u32::from(g) + u32::from(b)
            };
            // The crater's colour, the mean over a few pixels: a single one of a large size
            // can fall between a glyph's strokes.
            let reach = size / 32;
            let [x, y] = [0.525, 0.46].map(|at| (at * size as f32) as u32);
            let mut sum = [0u32; 3];
            for dy in 0..=2 * reach {
                for dx in 0..=2 * reach {
                    let p = pixel(&image, x + dx - reach, y + dy - reach);
                    (0..3).for_each(|c| sum[c] += u32::from(p[c]));
                }
            }
            let crater = sum.map(|c| c / (2 * reach + 1).pow(2));
            assert!(
                crater[0] > 200 && crater[0] > crater[2],
                "{size}: {crater:?}"
            );
            assert!(light(0.525, 0.46) > 3 * light(0.9, 0.1), "{size}");
            assert!(light(0.3, 0.95) > light(0.9, 0.1), "{size}");
        }
    }

    #[test]
    #[ignore = "a measurement: cargo test --release -p ascmearc-icon -- --ignored --nocapture"]
    fn how_long_a_picture_takes() {
        let font = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/JuliaMono-Medium.ttf"
        ))
        .expect("the game's font");
        let started = std::time::Instant::now();
        let parsed = fontdue::Font::from_bytes(font.as_slice(), fontdue::FontSettings::default())
            .expect("the font");
        println!("the font: {:?}", started.elapsed());
        let started = std::time::Instant::now();
        let icon = Generator::built_in_with(&parsed).expect("the built-in icon");
        println!("the numbers, in a parsed font: {:?}", started.elapsed());
        for size in [16, 32, 48, 256, 512, 1024] {
            let started = std::time::Instant::now();
            let image = icon.render(size, Shape::Mac);
            println!("{size} px: {:?}", started.elapsed());
            assert_eq!(image.size, size);
        }
    }

    #[test]
    fn the_same_picture_every_time() {
        let icon = generator();
        assert_eq!(
            icon.render(48, Shape::Rounded),
            icon.render(48, Shape::Rounded)
        );
        assert_eq!(icon.set(&[16, 32], Shape::Mac).len(), 2);
    }

    #[test]
    fn a_borrowed_font_draws_the_same_picture() {
        let icon = generator();
        let borrowed = Generator::built_in_with(&icon.font).expect("the built-in icon");
        assert_eq!(
            borrowed.render(32, Shape::Rounded),
            icon.render(32, Shape::Rounded)
        );
    }
}
