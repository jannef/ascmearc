//! `--picture`: the window as a PNG, with no window, no GPU, and no sound: egui's own triangles, filled here.

use crate::ui::{App, dress};
use eframe::egui::epaint::{ImageData, Primitive, Vertex};
use eframe::egui::{
    Color32, Context, Event, Key, Modifiers, Pos2, RawInput, Rect, TextureId, vec2,
};
use image::{Rgba, RgbaImage};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Its size, in points, and the pixels of one.
const SIZE: [f32; 2] = [1440.0, 810.0];
const SCALE: f32 = 2.0;

type Textures = HashMap<TextureId, RgbaImage>;

/// Runs the window until all is open, with `keys` pressed in turn, and draws it.
pub fn draw(mut app: App, keys: &[(Key, Modifiers)], to: &Path) -> Result<(), String> {
    let ctx = Context::default();
    dress(&ctx);
    let mut textures = Textures::new();
    let mut time = 0.0;
    let mut frame = |app: &mut App, events: Vec<Event>| {
        time += 0.1;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))),
            time: Some(time),
            events,
            ..RawInput::default()
        };
        let own = input.viewports.entry(input.viewport_id).or_default();
        own.native_pixels_per_point = Some(SCALE);
        app.keys(&ctx, &mut input);
        let mut output = ctx.run_ui(input, |ui| app.show(ui));
        let set = &output.textures_delta.set;
        for (id, delta) in set
            .iter()
            .flat_map(|(id, all)| all.iter().map(move |one| (id, one)))
        {
            let ImageData::Color(image) = &delta.image;
            let [wide, high] = image.resolution();
            let part = RgbaImage::from_fn(wide as u32, high as u32, |x, y| {
                Rgba(image.pixels()[y as usize * wide + x as usize].to_array())
            });
            match (delta.pos, textures.get_mut(id)) {
                (Some([x, y]), Some(whole)) => {
                    image::imageops::replace(whole, &part, x as i64, y as i64);
                }
                _ => {
                    textures.insert(*id, part);
                }
            }
        }
        output.textures_delta.clear();
        ctx.tessellate(output.shapes, output.pixels_per_point)
    };
    while app.waits() {
        frame(&mut app, Vec::new());
        std::thread::sleep(Duration::from_millis(20));
    }
    for &(key, modifiers) in keys {
        for pressed in [true, false] {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            frame(&mut app, vec![event]);
        }
    }
    while app.waits() {
        frame(&mut app, Vec::new());
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut shapes = Vec::new();
    for _ in 0..4 {
        shapes = frame(&mut app, Vec::new());
    }
    let [wide, high] = SIZE.map(|points| (points * SCALE) as u32);
    let mut out = RgbaImage::from_pixel(wide, high, Rgba([0, 0, 0, 255]));
    for shape in shapes {
        if let Primitive::Mesh(mesh) = shape.primitive
            && let Some(texture) = textures.get(&mesh.texture_id)
        {
            for corners in mesh.indices.as_chunks::<3>().0 {
                let corners = [0, 1, 2].map(|n| mesh.vertices[corners[n] as usize]);
                triangle(&mut out, texture, shape.clip_rect, corners);
            }
        }
    }
    out.save(to).map_err(|e| format!("{}: {e}", to.display()))
}

/// Fills one triangle, its colour and its place in the texture blended between its corners.
fn triangle(out: &mut RgbaImage, texture: &RgbaImage, clip: Rect, corners: [Vertex; 3]) {
    let [a, b, c] = corners.map(|corner| corner.pos * SCALE);
    let area = (b - a).rot90().dot(c - a);
    if area == 0.0 {
        return;
    }
    let clip = clip * SCALE;
    let bounds = Rect::from_points(&[a, b, c]).intersect(clip);
    let (wide, high) = out.dimensions();
    let rows = (bounds.top().max(0.0) as u32)..(bounds.bottom().ceil().max(0.0) as u32).min(high);
    for y in rows {
        for x in (bounds.left().max(0.0) as u32)..(bounds.right().ceil().max(0.0) as u32).min(wide)
        {
            let at = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            if !clip.contains(at) {
                continue;
            }
            let part = |from: Pos2, to: Pos2| (to - from).rot90().dot(at - from) / area;
            let parts = [part(b, c), part(c, a), part(a, b)];
            if parts.iter().any(|&part| part < 0.0) {
                continue;
            }
            let mix = |of: &dyn Fn(&Vertex) -> f32| -> f32 {
                corners
                    .iter()
                    .zip(parts)
                    .map(|(corner, part)| of(corner) * part)
                    .sum()
            };
            let place = |at: f32, size: u32| ((at * size as f32) as u32).min(size - 1);
            let [u, v] = [mix(&|corner| corner.uv.x), mix(&|corner| corner.uv.y)];
            let texel = texture.get_pixel(place(u, texture.width()), place(v, texture.height()));
            let side = |n: usize| {
                let own = mix(&|corner| f32::from(Color32::to_array(&corner.color)[n]));
                own * f32::from(texel[n]) / 255.0
            };
            let clear = 1.0 - side(3) / 255.0;
            let under = out.get_pixel_mut(x, y);
            for n in 0..3 {
                under[n] = (side(n) + f32::from(under[n]) * clear).round().min(255.0) as u8;
            }
        }
    }
}
