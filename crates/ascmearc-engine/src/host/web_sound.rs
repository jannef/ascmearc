//! The page's sound (docs/design/audio.md §6.6; `docs/dev/client.md`, "The web's output"):
//! with the `audio-web` feature and a client that makes sound ([`App::sound`]: on a page its
//! maker is not used, the audio module renders with the same code), the page's script
//! `audio.js` (beside the page: `crates/ascmearc-worklet/js/`) makes an `AudioContext`, a
//! worker that renders the set's buffers, and an `AudioWorklet` that mixes them with the
//! engine's mixer compiled to wasm. Here, on the page's thread, the frame's sound is only
//! forwarded: the commands through the same `audio::Feed` as the desktop's, written as words
//! (`audio::wire`), and the sound set's bytes once. **No sample is made or read here.**
//!
//! - The context is made when the client first sends the mixer's numbers (its cache's size
//!   sizes the worklet's region), so a client whose sound is off makes none.
//! - `AudioOpened` (the context's rate) is sent once the context runs with its mixer: after the
//!   player's first gesture. A page has no reopening: a context keeps its rate for its whole
//!   life, and the browser follows a new output device under it. A hidden page suspends it
//!   (the web's "mute when unfocused"), so the hush is never sent.
//! - Until it runs, the feed is refused: the numbers and the levels wait, and plays are dropped
//!   (a late sound is never played late).
//! - No streams yet: [`App::streams`] is not asked here and the frame's stream commands
//!   (`Audio::streams`) are dropped, since the worklet's slots take none (music on the web is
//!   M6, docs/design/music.md).

use super::App;
use super::pump::Pump;
use crate::frontend::Frame;

#[cfg(feature = "audio-web")]
mod page {
    use wasm_bindgen::prelude::wasm_bindgen;
    use web_sys::HtmlCanvasElement;

    #[wasm_bindgen(raw_module = "./audio.js")]
    extern "C" {
        /// The host's handle of the page's sound.
        pub type Page;
        /// Makes the context (suspended) and starts its mixer and worker.
        #[wasm_bindgen(js_name = start)]
        pub fn start(canvas: &HtmlCanvasElement, cache_mb: f32) -> Page;
        /// A frame's commands, as words.
        #[wasm_bindgen(method)]
        pub fn commands(this: &Page, words: &[u32]);
        /// The sound set's bytes.
        #[wasm_bindgen(method)]
        pub fn sounds(this: &Page, bytes: &[u8]);
        /// The context's rate once it runs with its mixer; 0 before.
        #[wasm_bindgen(method)]
        pub fn rate(this: &Page) -> u32;
    }
}

/// The page's sound, if the client makes any.
pub struct Sound {
    #[cfg(feature = "audio-web")]
    on: Option<On>,
}

#[cfg(feature = "audio-web")]
struct On {
    canvas: web_sys::HtmlCanvasElement,
    page: Option<page::Page>,
    feed: crate::audio::Feed,
    opened: bool,
    words: Vec<u32>,
}

impl std::fmt::Debug for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sound").finish_non_exhaustive()
    }
}

impl Sound {
    /// The page's sound for a client that makes sound, on `canvas` (where the gestures that
    /// may start it are heard).
    pub fn start(app: &mut dyn App, canvas: &web_sys::HtmlCanvasElement) -> Sound {
        #[cfg(feature = "audio-web")]
        {
            let on = app.sound().map(|_maker| On {
                canvas: canvas.clone(),
                page: None,
                feed: crate::audio::Feed::new(),
                opened: false,
                words: Vec::new(),
            });
            Sound { on }
        }
        #[cfg(not(feature = "audio-web"))]
        {
            let _ = (app, canvas);
            Sound {}
        }
    }

    /// The page's news into the next frame's input: `AudioOpened` once the context runs.
    pub fn news(&mut self, pump: &mut Pump) {
        #[cfg(feature = "audio-web")]
        if let Some(on) = &mut self.on
            && let Some(page) = &on.page
            && !on.opened
        {
            let rate = page.rate();
            if rate > 0 {
                on.opened = true;
                tracing::info!("audio open: {rate} Hz");
                pump.event(crate::frontend::InputEvent::AudioOpened { rate });
            }
        }
        #[cfg(not(feature = "audio-web"))]
        let _ = pump;
    }

    /// The frame's sound, forwarded.
    pub fn frame(&mut self, frame: &Frame) {
        #[cfg(feature = "audio-web")]
        if let Some(on) = &mut self.on {
            let audio = &frame.audio;
            if let (None, Some(mix)) = (&on.page, audio.mix) {
                on.page = Some(page::start(&on.canvas, mix.cache_mb));
            }
            let Some(page) = &on.page else {
                return;
            };
            if let Some(set) = &audio.sounds {
                page.sounds(&set.bytes);
            }
            let (open, words) = (on.opened, &mut on.words);
            on.feed.frame(audio, true, |command| {
                if open {
                    crate::audio::wire::write(command, words);
                }
                open
            });
            if !on.words.is_empty() {
                page.commands(&on.words);
                on.words.clear();
            }
        }
        #[cfg(not(feature = "audio-web"))]
        let _ = frame;
    }
}
