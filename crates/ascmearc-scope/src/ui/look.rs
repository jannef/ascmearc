//! The window's colours and its font.

use crate::marks::{Kind, Section};
use eframe::egui::{Color32, Context, FontData, FontDefinitions, FontFamily, Visuals};
use std::sync::Arc;

pub const GROUND: Color32 = Color32::from_rgb(17, 19, 23);
pub const PANEL: Color32 = Color32::from_rgb(26, 29, 35);
pub const LANE: Color32 = Color32::from_rgb(30, 35, 43);
pub const LINE: Color32 = Color32::from_rgb(62, 70, 82);
pub const TEXT: Color32 = Color32::from_rgb(222, 227, 233);
pub const DIM: Color32 = Color32::from_rgb(142, 152, 165);
pub const WAVE: Color32 = Color32::from_rgb(92, 190, 219);
pub const QUIET: Color32 = Color32::from_rgb(74, 97, 110);
pub const CURSOR: Color32 = Color32::from_rgb(255, 122, 89);
/// What is asked: the question, and the section that is chosen.
pub const ASK: Color32 = Color32::from_rgb(240, 214, 150);
/// Where something is marked.
pub const DONE: Color32 = Color32::from_rgb(88, 208, 138);
/// Over what is not in the stretch that is chosen.
pub const SHADE: Color32 = Color32::from_rgba_premultiplied(5, 6, 7, 90);
/// Over what is shown, or being marked.
pub const VEIL: Color32 = Color32::from_rgba_premultiplied(30, 32, 36, 30);
/// Over what is not made yet.
pub const UNMADE: Color32 = Color32::from_rgb(22, 24, 29);

pub fn kind_colour(kind: Kind) -> Color32 {
    match kind {
        Kind::Click => Color32::from_rgb(255, 92, 92),
        Kind::Crackle => Color32::from_rgb(255, 152, 66),
        Kind::Whistle => Color32::from_rgb(250, 208, 70),
        Kind::Hiss => Color32::from_rgb(196, 226, 112),
        Kind::TooStrong => Color32::from_rgb(255, 118, 158),
        Kind::HarshStart => Color32::from_rgb(214, 134, 96),
        Kind::VolumeJump => Color32::from_rgb(232, 122, 200),
        Kind::Hurried => Color32::from_rgb(176, 146, 255),
        Kind::Distant => Color32::from_rgb(122, 162, 255),
        Kind::Good => Color32::from_rgb(88, 208, 138),
        Kind::Other => Color32::from_rgb(190, 196, 205),
    }
}

/// A track's letter; of one with a longer name the key that has it heard.
pub fn short(number: usize, name: &str) -> String {
    match name.chars().count() {
        1 => name.to_string(),
        _ => (number + 1).to_string(),
    }
}

/// A section's number, and its name if it is another.
pub fn titled(number: usize, section: &Section) -> String {
    let number = (number + 1).to_string();
    match number == section.name {
        true => number,
        false => format!("{number} {}", section.name),
    }
}

/// The game's font and dark colours.
pub fn dress(ctx: &Context) {
    let font = include_bytes!("../../../../assets/fonts/JuliaMono-Medium.ttf");
    let mut fonts = FontDefinitions::empty();
    fonts
        .font_data
        .insert("game".into(), Arc::new(FontData::from_static(font)));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec!["game".into()]);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(eframe::egui::Theme::Dark);
    ctx.set_visuals(Visuals {
        panel_fill: PANEL,
        window_fill: PANEL,
        override_text_color: Some(TEXT),
        ..Visuals::dark()
    });
}
