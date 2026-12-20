//! The Dock's icon on macOS, set at run time ([`Window::icons`](super::Window::icons)): a
//! binary outside an app bundle (`cargo install`, `cargo run`) has no icon file for the
//! system to find, and a window has no icon there, so the application is told its picture.
//! The Dock and the app switcher show it for as long as the process runs.
//!
//! This is the engine's one `unsafe` block (the crate's lints deny any other): AppKit's
//! setter is marked unsafe because the binding cannot tell whether it takes `nil`.

use super::Icon;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage};
use objc2_foundation::NSData;

/// Makes `icon` the running application's icon. Call it on the main thread once the
/// application has finished launching (from the loop's first `resumed`: set earlier, AppKit's
/// launch puts the generic icon back); off the main thread, and with a picture that cannot be
/// encoded, it does nothing.
#[allow(unsafe_code)]
pub fn set_icon(icon: &Icon) {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    // AppKit reads a picture from a file's bytes: the pixels as a PNG.
    let mut png = std::io::Cursor::new(Vec::new());
    let encoded = image::RgbaImage::from_raw(icon.size, icon.size, icon.rgba.clone())
        .and_then(|pixels| pixels.write_to(&mut png, image::ImageFormat::Png).ok());
    if encoded.is_none() {
        return;
    }
    let data = NSData::with_bytes(png.get_ref());
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    // SAFETY: the setter is unsafe only because it "might not allow `None`"; it is given an
    // image, which the application retains.
    unsafe { app.setApplicationIconImage(Some(&image)) };
}
