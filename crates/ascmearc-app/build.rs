//! Building on Windows for Windows, draws the app icon as `OUT_DIR/ascmearc.ico`
//! (`ascmearc-icon`, from `assets/icon.toml`) and embeds it in the game's `.exe` as its
//! icon resource, which Explorer and the taskbar's pins show (`crates/ascmearc-icon/src/lib.rs`).
//! Its dependencies are Windows hosts' alone, so no other build compiles them; a cross build
//! from another system gets no resource (the run-time window icon is there all the same).

fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let var = |name: &str| std::path::PathBuf::from(std::env::var(name).expect("set by cargo"));
        windows_icon(&var("CARGO_MANIFEST_DIR"), &var("OUT_DIR"));
    }
}

/// Draws the icon at an `.ico`'s sizes and makes it the binaries' icon resource. A failure
/// fails the build: a release must not ship without its icon unnoticed.
#[cfg(windows)]
fn windows_icon(manifest: &std::path::Path, out: &std::path::Path) {
    use ascmearc_icon::{Generator, ICO_SIZES, Shape};
    let assets = manifest.join("../../assets");
    let (spec, font) = (
        assets.join("icon.toml"),
        assets.join("fonts/JuliaMono-Medium.ttf"),
    );
    for input in [&spec, &font] {
        println!("cargo:rerun-if-changed={}", input.display());
    }
    let spec = std::fs::read_to_string(&spec).expect("read assets/icon.toml");
    let font = std::fs::read(&font).expect("read the font");
    let icon = Generator::new(&spec, &font).expect("the app icon");
    let ico = ascmearc_icon::ico(&icon.set(&ICO_SIZES, Shape::Rounded)).expect("an .ico");
    let file = out.join("ascmearc.ico");
    std::fs::write(&file, ico).expect("write ascmearc.ico");
    winresource::WindowsResource::new()
        .set_icon(file.to_str().expect("a UTF-8 OUT_DIR"))
        .compile()
        .expect("embed the icon resource");
}
