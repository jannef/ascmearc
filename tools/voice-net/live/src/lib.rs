//! The voice network sung live, block by block: a trial (`README.md`).

pub mod fft;
pub mod lanes;
pub mod math;
pub mod net;
pub mod performer;
pub mod sound;
pub mod voice;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
