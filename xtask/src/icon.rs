//! `cargo xtask icon [--out DIR]` and `cargo xtask mac-app [--version V] [--out DIR]`: the app
//! icon's files (`docs/dev/icon.md`, #2294), each drawn by the one generator
//! (`crates/ascmearc-icon`) from `assets/icon.toml`. Nothing here is committed.
//!
//! `icon` writes into `target/icon/` (or DIR): `icon-<size>.png` for every size, `sheet.png`
//! (all of them on one picture, the small ones also enlarged, for a look), `AppIcon.icns`,
//! `ascmearc.ico`, `web/` (what [`write_web`] puts into the site), and `linux/share/` (the
//! desktop entry and the `hicolor` icons, as the release tarball ships them). `mac-app` assembles
//! `Ascmearc.app` around the release build's binary as the Release workflow ships it.

use ascmearc_icon::{APP_ID, APP_NAME, Generator, ICNS_SIZES, ICO_SIZES, Image, Shape, linux};
use std::path::{Path, PathBuf};

/// The sizes `icon` writes as PNGs and shows on the sheet.
const SIZES: [u32; 9] = [1024, 512, 256, 128, 64, 48, 32, 24, 16];

/// The web's `apple-touch-icon`, in pixels.
const TOUCH: u32 = 180;

/// The sizes of the page's PNG favicons (`web/index.html` names them).
const FAVICONS: [u32; 2] = [32, 192];

fn generator() -> Result<Generator<'static>, String> {
    Generator::built_in(ascmearc_assets::FULL_FONT)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// The value after `flag` in `args`, if it is there.
fn value<'a>(args: &'a [String], flag: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| a == flag) {
        None => Ok(None),
        Some(i) => (args.get(i + 1).map(String::as_str))
            .map(Some)
            .ok_or(format!("{flag} takes a value")),
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let out = match value(args, "--out")? {
        Some(dir) => PathBuf::from(dir),
        None => crate::target_dir()?.join("icon"),
    };
    let icon = generator()?;
    let started = std::time::Instant::now();
    let images = icon.set(&SIZES, Shape::Rounded);
    for image in &images {
        write(&out.join(format!("icon-{}.png", image.size)), &image.png())?;
    }
    let sheet_file = out.join("sheet.png");
    (sheet(&images).save(&sheet_file))
        .map_err(|e| format!("cannot write {}: {e}", sheet_file.display()))?;
    write(&out.join("AppIcon.icns"), &icns(&icon)?)?;
    write(&out.join("ascmearc.ico"), &ico(&icon)?)?;
    write_web(&out.join("web"))?;
    // A Linux data directory's part, as the release tarball ships it: the entry starts the
    // `ascmearc` on the `PATH`.
    for (path, bytes) in linux::data_files(&icon, APP_ID, APP_NAME, APP_ID) {
        write(&out.join("linux/share").join(path), &bytes)?;
    }
    println!(
        "icon ok: {} ({} sizes, sheet.png, AppIcon.icns, ascmearc.ico, web/, linux/share/; {} ms)",
        out.display(),
        SIZES.len(),
        started.elapsed().as_millis()
    );
    Ok(())
}

fn icns(icon: &Generator) -> Result<Vec<u8>, String> {
    ascmearc_icon::icns(&icon.set(&ICNS_SIZES, Shape::Mac))
}

fn ico(icon: &Generator) -> Result<Vec<u8>, String> {
    ascmearc_icon::ico(&icon.set(&ICO_SIZES, Shape::Rounded))
}

/// The page's icons into `site`: `favicon.ico`, `favicon-<size>.png`, and
/// `apple-touch-icon.png` (a full square: iOS rounds it). `cargo xtask web` calls it.
pub fn write_web(site: &Path) -> Result<(), String> {
    let icon = generator()?;
    write(&site.join("favicon.ico"), &ico(&icon)?)?;
    for size in FAVICONS {
        let image = icon.render(size, Shape::Rounded);
        write(&site.join(format!("favicon-{size}.png")), &image.png())?;
    }
    let touch = icon.render(TOUCH, Shape::Square);
    write(&site.join("apple-touch-icon.png"), &touch.png())
}

/// Every size on one picture: the largest at half size, the rest as they are, and the small
/// ones enlarged below them (64 px twice, 32 and 24 px four times, 16 px six times).
fn sheet(images: &[Image]) -> image::RgbaImage {
    const GAP: u32 = 24;
    let find = |size: u32| images.iter().find(|i| i.size == size);
    let mut placed: Vec<(u32, u32, Image)> = Vec::new();
    if let Some(large) = find(1024) {
        placed.push((GAP, GAP, scaled(large, 1, 2)));
    }
    let left = GAP * 2 + 512;
    let mut x = left;
    for size in [256, 128, 64, 48, 32, 24, 16] {
        if let Some(image) = find(size) {
            placed.push((x, GAP, image.clone()));
            x += size + GAP;
        }
    }
    let width = x;
    let mut x = left;
    for (size, times) in [(64, 2), (32, 4), (24, 4), (16, 6)] {
        if let Some(image) = find(size) {
            placed.push((x, GAP * 2 + 256, scaled(image, times, 1)));
            x += size * times + GAP;
        }
    }
    let ground = image::Rgba([26, 28, 34, 255]);
    let mut sheet = image::RgbaImage::from_pixel(width.max(x), GAP * 2 + 512, ground);
    for (left, top, image) in &placed {
        for (i, pixel) in image.rgba.as_chunks::<4>().0.iter().enumerate() {
            let (px, py) = (left + i as u32 % image.size, top + i as u32 / image.size);
            let alpha = u32::from(pixel[3]);
            let under = sheet.get_pixel_mut(px, py);
            for c in 0..3 {
                under[c] = ((u32::from(pixel[c]) * alpha + u32::from(under[c]) * (255 - alpha))
                    / 255) as u8;
            }
        }
    }
    sheet
}

/// `image` enlarged `up` times and then reduced `down` times, pixel for pixel (no smoothing:
/// the sheet shows what is there).
fn scaled(image: &Image, up: u32, down: u32) -> Image {
    let size = image.size * up / down;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let at = (((y * down / up) * image.size + x * down / up) * 4) as usize;
            rgba.extend(&image.rgba[at..at + 4]);
        }
    }
    Image { size, rgba }
}

/// `cargo xtask mac-app`: `Ascmearc.app` in `--out DIR` (default `target/mac-app`), around
/// `target/release/ascmearc` (build it first), with `release/Info.plist.in` stamped
/// `--version V` (default: the workspace's) and the icon in `Contents/Resources`.
pub fn mac_app(args: &[String]) -> Result<(), String> {
    let root = crate::workspace_root();
    let target = crate::target_dir()?;
    let out = match value(args, "--out")? {
        Some(dir) => PathBuf::from(dir),
        None => target.join("mac-app"),
    };
    let version = value(args, "--version")?.unwrap_or(env!("CARGO_PKG_VERSION"));
    let binary = target.join("release/ascmearc");
    if !binary.is_file() {
        return Err(format!(
            "{} is missing: run `cargo build --release -p ascmearc-app` first",
            binary.display()
        ));
    }
    let contents = out.join("Ascmearc.app/Contents");
    let _ = std::fs::remove_dir_all(out.join("Ascmearc.app"));
    let plist = std::fs::read_to_string(root.join("release/Info.plist.in"))
        .map_err(|e| format!("cannot read release/Info.plist.in: {e}"))?;
    write(
        &contents.join("Info.plist"),
        plist.replace("@VERSION@", version).as_bytes(),
    )?;
    write(
        &contents.join("Resources/AppIcon.icns"),
        &icns(&generator()?)?,
    )?;
    let exe = contents.join("MacOS/ascmearc");
    std::fs::create_dir_all(contents.join("MacOS"))
        .and_then(|()| std::fs::copy(&binary, &exe))
        .map_err(|e| format!("cannot copy the game to {}: {e}", exe.display()))?;
    println!("mac-app ok: {}", out.join("Ascmearc.app").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_gets_every_icon_its_head_names() {
        let site = std::env::temp_dir().join(format!("ascmearc-icon-web-{}", std::process::id()));
        write_web(&site).expect("the icons are written");
        let page = std::fs::read_to_string(crate::workspace_root().join("web/index.html"))
            .expect("the page");
        let mut names: Vec<String> = std::fs::read_dir(&site)
            .expect("the site")
            .map(|e| {
                e.expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "apple-touch-icon.png",
                "favicon-192.png",
                "favicon-32.png",
                "favicon.ico"
            ]
        );
        for name in &names {
            assert!(page.contains(&format!("href=\"{name}\"")), "{name}");
        }
        let touch = image::open(site.join("apple-touch-icon.png"))
            .expect("a PNG")
            .to_rgba8();
        assert_eq!(touch.dimensions(), (TOUCH, TOUCH));
        assert!(
            touch.pixels().all(|p| p[3] == 255),
            "no transparency: iOS shows it black"
        );
        let _ = std::fs::remove_dir_all(&site);
    }

    #[test]
    fn an_enlarged_picture_repeats_its_pixels() {
        let image = Image {
            size: 2,
            rgba: vec![1, 1, 1, 255, 2, 2, 2, 255, 3, 3, 3, 255, 4, 4, 4, 255],
        };
        let twice = scaled(&image, 2, 1);
        assert_eq!(twice.size, 4);
        let reds: Vec<u8> = twice.rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
        assert_eq!(reds, [1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4]);
        assert_eq!(scaled(&twice, 1, 2), image);
    }
}
