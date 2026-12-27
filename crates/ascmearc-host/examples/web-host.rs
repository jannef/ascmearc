//! The engine's web host (`ascmearc_host::web`) on a page, with a stand-in for the
//! client: four cells over the whole canvas (red and green above blue and white), laid out
//! anew whenever the canvas changes size. It logs every input event it is given to the
//! browser's console, turns the colours one cell on with every key pressed, and quits when
//! asked to close: what `cargo xtask engine-web-smoke` loads in headless Chromium.
//!
//! ```sh
//! cargo xtask engine-web          # builds it into target/engine-web/
//! cargo xtask engine-web-smoke    # loads it there, presses a key, reads the picture
//! ```
//!
//! Its page is `web-host.html`, beside this file. Built for anything but wasm32 it is an
//! empty program (the workspace's `clippy --all-targets` builds it).

#[cfg(target_arch = "wasm32")]
mod page {
    use ascmearc_engine::{
        Atlas, Bitmap, ButtonState, Cells, Console, ConsoleParams, Frame, InputEvent,
    };
    use ascmearc_host::{self as host, App};

    /// The cells' backgrounds as sRGB bytes, row by row from the top left, before any key.
    const COLORS: [[u8; 4]; 4] = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 255],
    ];

    #[derive(Default)]
    struct Quadrants {
        /// The canvas, in framebuffer pixels, as last told.
        size: [u32; 2],
        /// How many keys have been pressed: the colours are turned that many cells on.
        turned: usize,
        /// The host has nothing of ours: the next frame carries the atlas and the cells.
        send_all: bool,
        send_cells: bool,
    }

    impl App for Quadrants {
        fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
            let mut quit = false;
            for event in input {
                tracing::info!("input: {event:?}");
                match event {
                    InputEvent::Resized { size, .. } => (self.size, self.send_all) = (*size, true),
                    InputEvent::SurfaceLost => self.send_all = true,
                    InputEvent::Key(key) if key.state == ButtonState::Pressed => {
                        self.turned += 1;
                        self.send_cells = true;
                    }
                    InputEvent::Key(_)
                    | InputEvent::PointerMoved(_)
                    | InputEvent::PointerLeft
                    | InputEvent::PointerPressed(_)
                    | InputEvent::Wheel(_)
                    | InputEvent::FocusLost
                    | InputEvent::Gpu(_)
                    | InputEvent::FillMeasured(_)
                    | InputEvent::AudioOpened { .. }
                    | InputEvent::AudioClosed
                    | InputEvent::AudioStarted { .. }
                    | InputEvent::AudioStopped => {}
                    InputEvent::CloseRequested => quit = true,
                }
            }
            let all = std::mem::take(&mut self.send_all);
            let cells = std::mem::take(&mut self.send_cells) || all;
            // An atlas with no ink in it: the cells show their backgrounds alone.
            let bitmap = Bitmap {
                size: [4, 2],
                pixels: vec![0; 8],
            };
            let (crisp, smooth) = (bitmap.clone(), bitmap);
            let sdf = Bitmap {
                size: [1, 1],
                pixels: vec![0],
            };
            let [width, height] = self.size.map(|side| side as f32);
            let mut colors = COLORS;
            colors.rotate_right(self.turned % 4);
            Frame {
                atlas: all.then_some(Atlas {
                    crisp,
                    smooth,
                    sdf,
                    chars: Vec::new(),
                }),
                ui: Console {
                    params: ConsoleParams {
                        cell_size: [width / 2.0, height / 2.0],
                        clip_max: [width, height],
                        grid_size: [2, 2],
                        atlas_columns: 2,
                        supersample: 1,
                        ..ConsoleParams::default()
                    },
                    cells: cells.then(|| Cells {
                        size: [2, 2],
                        glyphs: vec![0; 16],
                        fg: vec![0; 16],
                        bg: colors.concat(),
                        anims: vec![0; 16],
                        ground: Vec::new(),
                        shiny: Vec::new(),
                    }),
                },
                quit,
                // A still picture, changed only by input: no frame sooner than the host must
                // make one (software rendering draws each slowly).
                wait: std::time::Duration::from_secs(1),
                ..Frame::default()
            }
        }
    }

    /// The page's canvas (`web-host.html`).
    const CANVAS: &str = "engine-canvas";

    pub fn start() {
        let started = host::log::install()
            .and_then(|()| host::run_web(Box::new(Quadrants::default()), CANVAS));
        match started {
            Ok(()) => tracing::info!("the host is running"),
            Err(message) => tracing::error!("{message}"),
        }
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    page::start();
}
