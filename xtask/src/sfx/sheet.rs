//! A rendering's sheet: one PNG with its waveform, its spectrogram, and its numbers
//! (docs/design/audio.md §8.4), so the shape of a sound, and of a change to it, can be seen
//! on a PR without leaving the page.

use ascmearc_synth::stats::power_spectrum;
use image::{Rgb, RgbImage};

use super::font;

const WIDTH: u32 = 960;
/// Left of the plots: the axes' labels.
const LEFT: u32 = 56;
const RIGHT: u32 = 16;
const PLOT: u32 = WIDTH - LEFT - RIGHT;
const TITLE_TOP: u32 = 12;
const WAVE_TOP: u32 = 40;
const WAVE_HEIGHT: u32 = 150;
const SPEC_TOP: u32 = 206;
const SPEC_HEIGHT: u32 = 240;
const AXIS_TOP: u32 = SPEC_TOP + SPEC_HEIGHT + 6;
const LINES_TOP: u32 = AXIS_TOP + 24;
const LINE_STEP: u32 = 2 * font::LINE;

const BACK: Rgb<u8> = Rgb([13, 16, 22]);
const PANEL: Rgb<u8> = Rgb([8, 10, 14]);
const GRID: Rgb<u8> = Rgb([44, 52, 64]);
const WAVE: Rgb<u8> = Rgb([94, 214, 196]);
const TEXT: Rgb<u8> = Rgb([214, 220, 228]);
const DIM: Rgb<u8> = Rgb([128, 138, 152]);

/// The top of the spectrogram, in Hz (or half the rate, when that is lower), and its floor, in
/// dB under a full-scale sine.
const TOP_HZ: f64 = 20000.0;
const FLOOR_DB: f64 = 90.0;

/// The spectrogram's colours, from the floor to full scale.
const RAMP: [(f64, [u8; 3]); 5] = [
    (0.0, [8, 10, 14]),
    (0.35, [58, 30, 110]),
    (0.65, [196, 70, 46]),
    (0.85, [246, 186, 62]),
    (1.0, [255, 255, 255]),
];

fn ramp(share: f64) -> Rgb<u8> {
    let share = share.clamp(0.0, 1.0);
    for pair in RAMP.windows(2) {
        let ((from, low), (to, high)) = (pair[0], pair[1]);
        if share <= to {
            let mix = (share - from) / (to - from);
            let channel = |index: usize| {
                (f64::from(low[index]) + mix * (f64::from(high[index]) - f64::from(low[index])))
                    .round() as u8
            };
            return Rgb([channel(0), channel(1), channel(2)]);
        }
    }
    Rgb(RAMP[RAMP.len() - 1].1)
}

fn fill(image: &mut RgbImage, x: u32, y: u32, width: u32, height: u32, colour: Rgb<u8>) {
    for py in y..(y + height).min(image.height()) {
        for px in x..(x + width).min(image.width()) {
            image.put_pixel(px, py, colour);
        }
    }
}

/// The sheet of `samples` at `rate`: `title` above, `lines` of numbers below.
pub(super) fn draw(title: &str, samples: &[f32], rate: u32, lines: &[String]) -> RgbImage {
    draw_channels(title, samples, None, rate, lines)
}

/// The right ear's waveform.
const WAVE_RIGHT: Rgb<u8> = Rgb([236, 168, 96]);

/// [`draw`], and for a stereo sound (a `right` given) the left ear's waveform above the right
/// one's, and the spectrogram of the two ears' mean.
pub(crate) fn draw_channels(
    title: &str,
    samples: &[f32],
    right: Option<&[f32]>,
    rate: u32,
    lines: &[String],
) -> RgbImage {
    let Some(right) = right else {
        return draw_one(title, samples, rate, lines);
    };
    let mid: Vec<f32> = samples
        .iter()
        .zip(right)
        .map(|(&left, &right)| 0.5 * (left + right))
        .collect();
    let mut image = draw_one(title, &mid, rate, lines);
    fill(&mut image, 0, WAVE_TOP - 4, WIDTH, WAVE_HEIGHT + 8, BACK);
    let half = WAVE_HEIGHT / 2 - 2;
    wave_panel(&mut image, samples, WAVE_TOP, half, WAVE, "L");
    wave_panel(
        &mut image,
        right,
        WAVE_TOP + half + 4,
        half,
        WAVE_RIGHT,
        "R",
    );
    image
}

fn wave_panel(
    image: &mut RgbImage,
    samples: &[f32],
    top: u32,
    height: u32,
    colour: Rgb<u8>,
    name: &str,
) {
    fill(image, LEFT, top, PLOT, height, PANEL);
    let middle = top + height / 2;
    let half = f64::from(height / 2 - 1);
    fill(image, LEFT, middle, PLOT, 1, GRID);
    let left = LEFT - 6 - font::width(name, 2);
    font::draw(image, left, middle.saturating_sub(6), 2, DIM, name);
    for x in 0..PLOT {
        let part = column(samples, x);
        if part.is_empty() {
            continue;
        }
        let low = part.iter().fold(f32::INFINITY, |low, &s| low.min(s));
        let high = part.iter().fold(f32::NEG_INFINITY, |high, &s| high.max(s));
        let y = |value: f32| {
            let value = f64::from(value).clamp(-1.0, 1.0);
            (f64::from(middle) - value * half).round() as u32
        };
        let (from, to) = (y(high), y(low));
        fill(image, LEFT + x, from, 1, to - from + 1, colour);
    }
}

fn draw_one(title: &str, samples: &[f32], rate: u32, lines: &[String]) -> RgbImage {
    let height = LINES_TOP + lines.len() as u32 * LINE_STEP + 8;
    let mut image = RgbImage::from_pixel(WIDTH, height, BACK);
    font::draw(&mut image, LEFT, TITLE_TOP, 2, TEXT, title);
    waveform(&mut image, samples);
    spectrogram(&mut image, samples, rate);
    time_axis(&mut image, samples.len() as f64 / f64::from(rate));
    for (index, line) in lines.iter().enumerate() {
        let top = LINES_TOP + index as u32 * LINE_STEP;
        font::draw(&mut image, LEFT, top, 2, TEXT, line);
    }
    image
}

/// The samples between two columns of the plot.
fn column(samples: &[f32], x: u32) -> &[f32] {
    let at = |x: u32| (u64::from(x) * samples.len() as u64 / u64::from(PLOT)) as usize;
    let (from, to) = (at(x), at(x + 1).max(at(x) + 1));
    &samples[from.min(samples.len())..to.min(samples.len())]
}

/// The waveform, against full scale: each column is the span of its samples.
fn waveform(image: &mut RgbImage, samples: &[f32]) {
    fill(image, LEFT, WAVE_TOP, PLOT, WAVE_HEIGHT, PANEL);
    let middle = WAVE_TOP + WAVE_HEIGHT / 2;
    let half = f64::from(WAVE_HEIGHT / 2 - 1);
    for (label, level) in [("+1", 1.0), ("0", 0.0), ("-1", -1.0)] {
        let y = (f64::from(middle) - level * half) as u32;
        fill(image, LEFT, y, PLOT, 1, GRID);
        let left = LEFT - 6 - font::width(label, 1);
        font::draw(image, left, y.saturating_sub(3), 1, DIM, label);
    }
    for x in 0..PLOT {
        let part = column(samples, x);
        if part.is_empty() {
            continue;
        }
        let low = part.iter().fold(f32::INFINITY, |low, &s| low.min(s));
        let high = part.iter().fold(f32::NEG_INFINITY, |high, &s| high.max(s));
        let y = |value: f32| {
            let value = f64::from(value).clamp(-1.0, 1.0);
            (f64::from(middle) - value * half).round() as u32
        };
        let (top, bottom) = (y(high), y(low));
        fill(image, LEFT + x, top, 1, bottom - top + 1, WAVE);
    }
}

/// The spectrogram: a Hann-windowed transform about 21 ms long at each column, its power
/// against a full-scale sine's, from 0 Hz at the bottom to [`TOP_HZ`].
fn spectrogram(image: &mut RgbImage, samples: &[f32], rate: u32) {
    fill(image, LEFT, SPEC_TOP, PLOT, SPEC_HEIGHT, PANEL);
    let size = ((f64::from(rate) * 1024.0 / 48000.0) as usize)
        .max(64)
        .next_power_of_two();
    let window: Vec<f32> = (0..size)
        .map(|index| {
            let turn = std::f64::consts::TAU * index as f64 / size as f64;
            (0.5 - 0.5 * turn.cos()) as f32
        })
        .collect();
    // What a full-scale sine on a bin reads: the scale's zero.
    let tone: Vec<f32> = (0..size)
        .map(|index| {
            let turn = std::f64::consts::TAU * 32.0 * index as f64 / size as f64;
            window[index] * turn.sin() as f32
        })
        .collect();
    let full = power_spectrum(&tone)[32];
    let top = TOP_HZ.min(f64::from(rate) / 2.0);
    let bins = size / 2;
    let bin_of = |freq: f64| ((freq / (f64::from(rate) / 2.0)) * bins as f64) as usize;

    let mut frame = vec![0.0_f32; size];
    for x in 0..PLOT {
        let centre = ((f64::from(x) + 0.5) * samples.len() as f64 / f64::from(PLOT)) as i64;
        for (index, slot) in frame.iter_mut().enumerate() {
            let at = centre - (size / 2) as i64 + index as i64;
            let sample = usize::try_from(at).ok().and_then(|at| samples.get(at));
            *slot = sample.map_or(0.0, |&sample| sample * window[index]);
        }
        let power = power_spectrum(&frame);
        for y in 0..SPEC_HEIGHT {
            let high = top * (1.0 - f64::from(y) / f64::from(SPEC_HEIGHT));
            let low = top * (1.0 - f64::from(y + 1) / f64::from(SPEC_HEIGHT));
            let (from, to) = (bin_of(low), bin_of(high).max(bin_of(low) + 1));
            let loudest = power[from.min(bins)..to.min(bins + 1)]
                .iter()
                .fold(0.0_f64, |loudest, &power| loudest.max(power));
            let decibels = 10.0 * (loudest / full).max(1.0e-30).log10();
            image.put_pixel(LEFT + x, SPEC_TOP + y, ramp(1.0 + decibels / FLOOR_DB));
        }
    }
    let mut mark = 0.0;
    while mark <= top {
        let y = SPEC_TOP + ((1.0 - mark / top) * f64::from(SPEC_HEIGHT - 1)) as u32;
        let label = match mark as u32 {
            0 => "0".to_owned(),
            hertz => format!("{}K", hertz / 1000),
        };
        fill(image, LEFT - 4, y, 4, 1, GRID);
        let left = LEFT - 6 - font::width(&label, 1);
        font::draw(image, left, y.saturating_sub(3), 1, DIM, &label);
        mark += if top > 12000.0 { 5000.0 } else { 1000.0 };
    }
}

/// Marks of time under the spectrogram: four to ten of them, at a round step.
fn time_axis(image: &mut RgbImage, seconds: f64) {
    let steps = [
        0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 30.0, 60.0,
    ];
    let step = steps
        .into_iter()
        .find(|step| seconds / step <= 10.0)
        .unwrap_or(60.0);
    let mut index = 0;
    loop {
        let mark = f64::from(index) * step;
        if mark > seconds {
            break;
        }
        let x = LEFT + (mark / seconds * f64::from(PLOT - 1)) as u32;
        fill(image, x, SPEC_TOP + SPEC_HEIGHT, 1, 4, GRID);
        let label = format!("{mark:.3}");
        let label = label.trim_end_matches('0').trim_end_matches('.');
        let label = if label.is_empty() { "0" } else { label };
        font::draw(image, x, AXIS_TOP, 1, DIM, label);
        index += 1;
    }
    let unit = "S";
    font::draw(
        image,
        WIDTH - RIGHT - font::width(unit, 1),
        AXIS_TOP + 10,
        1,
        DIM,
        unit,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_run_from_the_floor_to_white() {
        assert_eq!(ramp(-1.0), Rgb([8, 10, 14]));
        assert_eq!(ramp(0.0), Rgb([8, 10, 14]));
        assert_eq!(ramp(1.0), Rgb([255, 255, 255]));
        assert_eq!(ramp(7.0), Rgb([255, 255, 255]));
        // Brighter all the way up.
        let light = |share: f64| ramp(share).0.iter().map(|&c| u32::from(c)).sum::<u32>();
        assert!(
            (1..=20).all(|step| light(f64::from(step) / 20.0) > light(f64::from(step - 1) / 20.0))
        );
    }

    #[test]
    fn a_tone_is_a_line_at_its_pitch_and_a_wave_at_its_height() {
        // Half a second of a sine at 5 kHz and half scale, on a 48 kHz device.
        let samples: Vec<f32> = (0..24000)
            .map(|index| 0.5 * (std::f32::consts::TAU * 5000.0 * index as f32 / 48000.0).sin())
            .collect();
        let image = draw("TONE.0", &samples, 48000, &["A LINE".to_owned()]);
        assert_eq!(image.width(), WIDTH);
        // The spectrogram's brightest row in the middle column is at 5 kHz of 20: three
        // quarters of the way down.
        let x = LEFT + PLOT / 2;
        let light = |y: u32| {
            image
                .get_pixel(x, y)
                .0
                .iter()
                .map(|&c| u32::from(c))
                .sum::<u32>()
        };
        let brightest = (SPEC_TOP..SPEC_TOP + SPEC_HEIGHT)
            .max_by_key(|&y| light(y))
            .expect("rows");
        let wanted = SPEC_TOP + SPEC_HEIGHT * 3 / 4;
        assert!(brightest.abs_diff(wanted) <= 3, "{brightest}, not {wanted}");
        // Far from the tone the plot is at its floor.
        assert_eq!(image.get_pixel(x, SPEC_TOP + 10), &ramp(0.0));
        // The waveform reaches half of full scale and no further.
        let middle = WAVE_TOP + WAVE_HEIGHT / 2;
        let reach = WAVE_HEIGHT / 4;
        assert_eq!(image.get_pixel(x, middle - reach + 2), &WAVE);
        assert_ne!(image.get_pixel(x, middle - reach - 3), &WAVE);
        // An empty rendering is still a sheet.
        draw("NONE.0", &[], 48000, &[]);
    }
}
