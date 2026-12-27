//! The page's sound (docs/design/audio.md §6.6; `docs/dev/client.md`, "The web's output"):
//! with a client that makes sound ([`App::sound`]: on a page its maker is not used, the audio
//! module renders with the same code), the page's script `audio.js` (beside the page:
//! `crates/ascmearc-worklet/js/`) makes an `AudioContext`, a worker that renders the set's
//! buffers, and an `AudioWorklet` that mixes them with the engine's mixer compiled to wasm.
//! Here, on the page's thread, the frame's sound is only forwarded: the commands through the
//! same `ascmearc_audio::Feed` as the desktop's, written as words (`ascmearc_audio::wire`), and
//! the sound set's bytes once. **No sample is made or read here.**
//!
//! - The context is made when the client first sends the mixer's numbers (its cache's size
//!   sizes the worklet's region), so a client whose sound is off makes none.
//! - `AudioOpened` (the context's rate) is sent once the context runs with its mixer: after the
//!   player's first gesture. A page has no reopening: a context keeps its rate for its whole
//!   life, and the browser follows a new output device under it. A hidden page suspends it
//!   (the web's "mute when unfocused"), so the hush is never sent.
//! - Until it runs, the feed is refused: the numbers and the levels wait, and plays are dropped
//!   (a late sound is never played late).
//! - **The streams** (music; docs/design/music.md §11.4): with the client's stream makers
//!   ([`App::streams`], whose kinds alone are kept: on a page the audio module builds with the
//!   same code), each `Load` of a kind it gave goes to the page with its bytes, and the other
//!   stream commands as words (`ascmearc_audio::wire::write_stream`), in the frame's order.
//!   The page posts both to the worker, which builds each piece, renders it ahead, and passes the
//!   commands on to the worklet; `AudioStarted` says when a stream began. They are forwarded once the context runs (the
//!   client sends none before `AudioOpened`), and dropped before.
use super::App;
use super::pump::Pump;
use ascmearc_engine::Frame;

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
        /// A piece's bytes, for the worker to build.
        #[wasm_bindgen(method)]
        pub fn load(this: &Page, piece: u32, kind: u16, bytes: &[u8]);
        /// A frame's stream commands but the loads, as words.
        #[wasm_bindgen(method)]
        pub fn streams(this: &Page, words: &[u32]);
        /// The streams that began since the last call: a slot, a piece, and seconds late, of each.
        #[wasm_bindgen(method)]
        pub fn started(this: &Page) -> Vec<f32>;
        /// The context's rate once it runs with its mixer; 0 before.
        #[wasm_bindgen(method)]
        pub fn rate(this: &Page) -> u32;
        /// Closes the context: silence for good.
        #[wasm_bindgen(method)]
        pub fn stop(this: &Page);
    }
}

/// The page's sound, if the client makes any.
pub struct Sound {
    on: Option<On>,
}

struct On {
    canvas: web_sys::HtmlCanvasElement,
    page: Option<page::Page>,
    feed: ascmearc_audio::Feed,
    opened: bool,
    words: Vec<u32>,
    /// The kinds of the client's stream makers.
    kinds: Vec<u16>,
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
        let on = app.sound().map(|_maker| On {
            canvas: canvas.clone(),
            page: None,
            feed: ascmearc_audio::Feed::new(),
            opened: false,
            words: Vec::new(),
            kinds: (app.streams().into_iter()).map(|(kind, _)| kind).collect(),
        });
        Sound { on }
    }

    /// The page's news into the next frame's input: `AudioOpened` once the context runs, and
    /// `AudioStarted` for each stream that began.
    pub fn news(&mut self, pump: &mut Pump) {
        let Some(on) = &mut self.on else {
            return;
        };
        let Some(page) = &on.page else {
            return;
        };
        for &[slot, piece, late] in page.started().as_chunks::<3>().0 {
            pump.event(ascmearc_engine::InputEvent::AudioStarted {
                slot: slot as u8,
                piece: piece as u32,
                late,
            });
        }
        if !on.opened {
            let rate = page.rate();
            if rate > 0 {
                on.opened = true;
                tracing::info!("audio open: {rate} Hz");
                pump.event(ascmearc_engine::InputEvent::AudioOpened { rate });
            }
        }
    }

    /// The loop is over: the context plays on by itself, so it is closed.
    pub fn stop(&mut self) {
        if let Some(page) = self.on.take().and_then(|on| on.page) {
            page.stop();
        }
    }

    /// The frame's sound, forwarded.
    pub fn frame(&mut self, frame: &Frame) {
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
                    ascmearc_audio::wire::write(command, words);
                }
                open
            });
            if !on.words.is_empty() {
                page.commands(&on.words);
                on.words.clear();
            }
            if on.opened {
                streams(page, &on.kinds, &audio.streams, &mut on.words);
            }
        }
    }
}

/// The frame's stream commands to the page, in order: a load of a kind the client gave with its
/// bytes, the rest as words, each batch of words sent before the load after it.
fn streams(
    page: &page::Page,
    kinds: &[u16],
    commands: &[ascmearc_engine::StreamCommand],
    words: &mut Vec<u32>,
) {
    use ascmearc_engine::StreamCommand;
    for command in commands {
        match command {
            StreamCommand::Load { piece, kind, bytes } => {
                if !words.is_empty() {
                    page.streams(words);
                    words.clear();
                }
                if kinds.contains(kind) {
                    page.load(*piece, *kind, bytes);
                }
            }
            command => {
                ascmearc_audio::wire::write_stream(command, words);
            }
        }
    }
    if !words.is_empty() {
        page.streams(words);
        words.clear();
    }
}
