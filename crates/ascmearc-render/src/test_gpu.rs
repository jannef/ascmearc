//! The one device the engine's tests draw on (this crate's, and the capture tests of
//! `ascmearc-host`), shared and taken in turn. Mesa's software Vulkan (lavapipe) crashed the
//! test binary with devices made, used, and dropped on several test threads at once, so every
//! test that touches a GPU takes [`shared`]: one device for the whole run, never dropped, and a
//! lock that lets one test use it at a time. A test that needs a device of its own (to lose
//! it: `ascmearc-host`'s `headless.rs`) makes it while it holds the lock.
//!
//! The tests that draw are `#[ignore]`d: CI runs none of them (the owner, 2026-12-05), and
//! `cargo test -p ascmearc-render -p ascmearc-host --lib -- --ignored --skip particle_stress`
//! runs them on the machine's GPU (`docs/dev/golden.md` "Renderer tests"). Where the machine
//! has no graphics adapter at all they have nothing to run on and pass, saying so on stderr
//! past the test harness's capture; with `ASCMEARC_GPU_TESTS=required` a missing adapter fails
//! them instead.

use super::Gpu;
use std::io::Write;
use std::sync::{Mutex, MutexGuard, OnceLock};

/// The shared device, held by one test until it is dropped.
#[derive(Debug)]
pub struct SharedGpu {
    gpu: Gpu,
    _turn: MutexGuard<'static, ()>,
}

impl std::ops::Deref for SharedGpu {
    type Target = Gpu;

    fn deref(&self) -> &Gpu {
        &self.gpu
    }
}

/// The device, once it is this test's turn; `None` with no adapter (a panic when
/// `ASCMEARC_GPU_TESTS=required`).
pub fn shared() -> Option<SharedGpu> {
    static TURN: Mutex<()> = Mutex::new(());
    static GPU: OnceLock<Result<Gpu, String>> = OnceLock::new();
    static SKIPPED: std::sync::Once = std::sync::Once::new();
    // A test that failed holding the lock leaves nothing half done for the next.
    let turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match GPU.get_or_init(Gpu::headless) {
        Ok(gpu) => {
            assert!(!gpu.lost(), "the shared graphics device was lost");
            Some(SharedGpu {
                gpu: gpu.clone(),
                _turn: turn,
            })
        }
        Err(e) if std::env::var("ASCMEARC_GPU_TESTS").as_deref() == Ok("required") => {
            panic!("ASCMEARC_GPU_TESTS=required, and {e}")
        }
        Err(e) => {
            // Not `eprintln!`, which the harness hides from a passing test.
            SKIPPED.call_once(|| {
                let _ = writeln!(std::io::stderr(), "GPU tests not run: {e}");
            });
            None
        }
    }
}
