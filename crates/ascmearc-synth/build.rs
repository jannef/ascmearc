//! The synthesiser's tables, written out by their bits so they are the same whatever the target:
//! the sine's quarter wave (`src/osc.rs`, `sine`), 1025 points of `libm::sin` from 0 to a quarter
//! turn; and the envelope's exponential fall (`src/control.rs`, `fall`).

use std::fmt::Write;

/// `values` as an array of their bits.
fn bits(values: impl Iterator<Item = f64>) -> String {
    let mut table = String::from("[");
    for value in values {
        let _ = write!(table, "f64::from_bits({:#x}),", value.to_bits());
    }
    table + "]"
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR"));
    const STEPS: u32 = 1024;
    let quarter = (0..=STEPS)
        .map(|k| libm::sin(core::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(STEPS)));
    std::fs::write(out.join("quarter.rs"), bits(quarter)).expect("write the sine's table");

    // The fall is 60 dB, ln(1000), brought to zero at its end: `e^(−FALL u)` at every 256th of
    // `u`, scaled by `1 / (1 − e^−FALL)`, and `FLOOR`, its end scaled the same, which is the scale
    // less 1, so that the fall starts at exactly 1.
    const FALL: f64 = 6.907_755_278_982_137;
    let scale = 1.0 / (1.0 - libm::exp(-FALL));
    let falls = (0..256).map(|k| libm::exp(-FALL * f64::from(k) / 256.0) * scale);
    let fall = format!(
        "const FALL: f64 = {FALL:?};\nconst FALLS: [f64; 256] = {};\n\
         const FLOOR: f64 = f64::from_bits({:#x});\n",
        bits(falls),
        (scale - 1.0).to_bits(),
    );
    std::fs::write(out.join("fall.rs"), fall).expect("write the fall's table");
}
