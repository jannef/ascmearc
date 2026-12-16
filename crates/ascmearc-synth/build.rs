//! The sine's quarter-wave table (`src/osc.rs`, `sine`): 1025 points of `libm::sin` from 0 to a
//! quarter turn, written out by their bits, so the table is the same whatever the target.

use std::fmt::Write;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    const STEPS: u32 = 1024;
    let mut table = String::from("[");
    for k in 0..=STEPS {
        let point = libm::sin(core::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(STEPS));
        let _ = write!(table, "f64::from_bits({:#x}),", point.to_bits());
    }
    table.push(']');
    let out = std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR");
    std::fs::write(std::path::Path::new(&out).join("quarter.rs"), table)
        .expect("write the sine's table");
}
