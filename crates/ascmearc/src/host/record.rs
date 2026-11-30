//! Records the frames the client gives, as the host got them, for the parity tool (`cargo
//! xtask parity`; `docs/dev/client.md`, "The parity tool"): the engine's renderer draws the
//! same frames, and the two pictures are compared.
//!
//! A dev tool, compiled only with the `record-frames` feature (no release has it): with the
//! environment variable `ASCMEARC_RECORD_FRAMES` set to a path, every frame is appended to
//! that file (`ascmearc_engine::record`) before the present systems empty it.

use crate::frontend::Frame;
use std::fs::File;
use std::io::{BufWriter, Write};

/// The environment variable that names the recording's file.
const VARIABLE: &str = "ASCMEARC_RECORD_FRAMES";

/// The recording, if one was asked for.
pub(super) struct Recorder(Option<BufWriter<File>>);

impl Default for Recorder {
    fn default() -> Self {
        let file = std::env::var_os(VARIABLE).and_then(|path| match File::create(&path) {
            Ok(file) => Some(BufWriter::new(file)),
            Err(e) => {
                tracing::error!("{VARIABLE}: cannot create {}: {e}", path.display());
                None
            }
        });
        Self(file)
    }
}

impl Recorder {
    /// Appends the frame. The frame that asks for the capture is the last a reader needs, and
    /// the process ends without a word once the picture is saved: the file is flushed then.
    pub(super) fn record(&mut self, frame: &Frame) {
        let Some(file) = self.0.as_mut() else {
            return;
        };
        let written = ascmearc_engine::record::write(frame, file);
        let flushed = if frame.capture.is_some() || frame.quit {
            file.flush()
        } else {
            Ok(())
        };
        if let Err(e) = written.and(flushed) {
            tracing::error!("{VARIABLE}: {e}");
            self.0 = None;
        }
    }
}
