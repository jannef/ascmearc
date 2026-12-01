//! From the mosaic's canvas to a picture: scaled to the output size, what glows blurred and
//! added back (as the game's bloom does), and cut to the platform's shape.

use crate::color::{add, mix, scale, to_srgb};
use crate::mosaic::Canvas;
use crate::spec::{Rgb, Spec};
use crate::{Image, Shape};

/// The canvas as a `size`-pixel picture in `shape`. `across` is the canvas's grid.
pub fn finish(spec: &Spec, canvas: &Canvas, size: u32, shape: Shape, across: u32) -> Image {
    let size = size as usize;
    // The body: the picture itself, or on macOS the rounded square inside its margin.
    let body = match shape {
        Shape::Mac => ((size as f32 * spec.shape.mac_body).round() as usize).clamp(1, size),
        Shape::Rounded | Shape::Square => size,
    };
    let mut color = resample(&canvas.color, canvas.side, body);
    let mut glow = resample(&canvas.glow, canvas.side, body);
    blur(&mut glow, body, spec.glow.radius * body as f32);
    let coarse = across <= spec.view.coarse_across;
    let strength = spec.glow.strength * if coarse { spec.glow.coarse } else { 1.0 };
    for (pixel, halo) in color.iter_mut().zip(&glow) {
        *pixel = add(*pixel, scale(*halo, strength));
    }

    let offset = (size - body) / 2;
    let mut rgba = vec![0u8; size * size * 4];
    let side = body as f32;
    let radius = match shape {
        Shape::Square => 0.0,
        Shape::Rounded | Shape::Mac => spec.shape.radius * side,
    };
    let rim_width = (spec.shape.rim_width * side).max(1.0);
    for y in 0..body {
        for x in 0..body {
            // How far inside the rounded square's edge this pixel's middle is.
            let inside = -rounded_distance([x as f32 + 0.5, y as f32 + 0.5], side, radius);
            let alpha = (inside + 0.5).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let mut pixel = color[y * body + x];
            if shape != Shape::Square {
                let rim = (1.0 - (inside - rim_width / 2.0).abs() / rim_width).clamp(0.0, 1.0);
                pixel = mix(pixel, spec.shape.rim, rim * spec.shape.rim_alpha);
            }
            let at = ((y + offset) * size + x + offset) * 4;
            rgba[at..at + 3].copy_from_slice(&pixel.map(to_srgb));
            rgba[at + 3] = (alpha * 255.0).round() as u8;
        }
    }
    Image {
        size: size as u32,
        rgba,
    }
}

/// The signed distance from `p` to the edge of a rounded square of `side` at the origin:
/// negative inside.
fn rounded_distance(p: [f32; 2], side: f32, radius: f32) -> f32 {
    let half = side / 2.0;
    let q = p.map(|c| (c - half).abs() - (half - radius));
    let outside = q[0].max(0.0).hypot(q[1].max(0.0));
    outside + q[0].max(q[1]).min(0.0) - radius
}

/// A square picture `from` pixels wide as one `to` wide, each output pixel the mean of the
/// area it covers (or, enlarging, of the pixels it touches).
fn resample(pixels: &[Rgb], from: usize, to: usize) -> Vec<Rgb> {
    if from == to {
        return pixels.to_vec();
    }
    // Along one axis: for each output pixel, the input pixels it covers and how much of each.
    let ratio = from as f32 / to as f32;
    let spans: Vec<Vec<(usize, f32)>> = (0..to)
        .map(|i| {
            let (start, end) = (i as f32 * ratio, (i + 1) as f32 * ratio);
            let last = ((end.ceil() as usize).max(start as usize + 1)).min(from);
            (start as usize..last)
                .map(|j| {
                    (
                        j,
                        (end.min(j as f32 + 1.0) - start.max(j as f32)).max(0.0) / ratio,
                    )
                })
                .collect()
        })
        .collect();
    let mut wide = vec![[0.0; 3]; to * from];
    for y in 0..from {
        for (x, span) in spans.iter().enumerate() {
            let sum = (span.iter()).fold([0.0; 3], |sum, (j, weight)| {
                add(sum, scale(pixels[y * from + j], *weight))
            });
            wide[y * to + x] = sum;
        }
    }
    let mut out = vec![[0.0; 3]; to * to];
    for (y, span) in spans.iter().enumerate() {
        for x in 0..to {
            let sum = (span.iter()).fold([0.0; 3], |sum, (j, weight)| {
                add(sum, scale(wide[j * to + x], *weight))
            });
            out[y * to + x] = sum;
        }
    }
    out
}

/// Blurs a square picture `side` pixels wide by a Gaussian of `sigma` pixels (three box blurs,
/// whose widths give the same spread). The edges repeat.
fn blur(pixels: &mut [Rgb], side: usize, sigma: f32) {
    // Three boxes of width w spread as sigma² = (w² - 1) / 4.
    let ideal = (4.0 * sigma * sigma + 1.0).sqrt();
    let narrow = {
        let w = ideal.floor() as usize;
        if w.is_multiple_of(2) {
            w.saturating_sub(1)
        } else {
            w
        }
        .max(1)
    };
    // Some passes two wider, so that the three together come closest to the ideal.
    let (w, ideal2) = (narrow as f32, ideal * ideal);
    let narrow_passes = ((3.0 * w * w + 12.0 * w + 9.0 - 3.0 * ideal2) / (4.0 * w + 4.0)).round();
    let wider = 3 - narrow_passes.clamp(0.0, 3.0) as usize;
    let mut line = vec![[0.0; 3]; side];
    for pass in 0..3 {
        let reach = (if pass < wider { narrow + 2 } else { narrow }) / 2;
        if reach == 0 {
            continue;
        }
        for vertical in [false, true] {
            for row in 0..side {
                let at = |i: usize| {
                    if vertical {
                        i * side + row
                    } else {
                        row * side + i
                    }
                };
                for (i, slot) in line.iter_mut().enumerate() {
                    *slot = pixels[at(i)];
                }
                let clamped = |i: isize| line[i.clamp(0, side as isize - 1) as usize];
                let mut sum = (-(reach as isize)..=reach as isize)
                    .fold([0.0; 3], |sum, i| add(sum, clamped(i)));
                let width = (2 * reach + 1) as f32;
                for i in 0..side {
                    pixels[at(i)] = scale(sum, 1.0 / width);
                    let (leaving, entering) = (
                        clamped(i as isize - reach as isize),
                        clamped(i as isize + reach as isize + 1),
                    );
                    sum = [0, 1, 2].map(|c| sum[c] - leaving[c] + entering[c]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_keeps_the_light() {
        let pixels: Vec<Rgb> = (0..36).map(|i| [i as f32, 1.0, 0.0]).collect();
        let mean = |p: &[Rgb]| p.iter().map(|c| c[0]).sum::<f32>() / p.len() as f32;
        for to in [1, 2, 3, 4, 5, 6, 9] {
            let scaled = resample(&pixels, 6, to);
            assert_eq!(scaled.len(), to * to);
            assert!((mean(&scaled) - mean(&pixels)).abs() < 1e-3, "{to}");
            assert!(scaled.iter().all(|c| (c[1] - 1.0).abs() < 1e-5), "{to}");
        }
    }

    #[test]
    fn a_blur_spreads_a_point_and_keeps_its_light() {
        let mut pixels = vec![[0.0; 3]; 41 * 41];
        pixels[20 * 41 + 20] = [1.0; 3];
        blur(&mut pixels, 41, 2.0);
        let total: f32 = pixels.iter().map(|c| c[0]).sum();
        assert!((total - 1.0).abs() < 1e-3);
        assert!(pixels[20 * 41 + 20][0] < 0.1);
        assert!(pixels[20 * 41 + 22][0] > 0.0);
        // A blur narrower than a pixel changes nothing.
        let mut point = vec![[0.0; 3]; 9];
        point[4] = [1.0; 3];
        blur(&mut point, 3, 0.2);
        assert_eq!(point[4], [1.0; 3]);
    }

    #[test]
    fn the_corners_are_outside_a_rounded_square() {
        assert!(rounded_distance([0.5, 0.5], 100.0, 22.0) > 0.0);
        assert!(rounded_distance([50.0, 0.5], 100.0, 22.0) < 0.0);
        assert!(rounded_distance([0.5, 0.5], 100.0, 0.0) < 0.0);
        assert!(rounded_distance([50.0, 50.0], 100.0, 22.0) < -40.0);
    }
}
