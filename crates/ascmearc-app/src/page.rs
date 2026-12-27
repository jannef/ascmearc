//! The game on a page (wasm32; `docs/dev/client.md`, "The crates"): the
//! client on the engine's web host. There is no command line, no file, and no process to
//! exit: the flags are their defaults, the log is the browser's console, and the saves and
//! the settings are in the browser's storage, which is the client's own business. The client
//! is shared between the host and the page-hide listener (`Client::on_page_hidden`): a hidden
//! page runs no frames, so the listener saves the run itself, between frames.
//!
//! The page is `web/index.html`: it lays out the canvas and gives it the
//! keyboard, and tells the player that the game could not start when [`start`] panics (the
//! module's `init()` then rejects).

use ascmearc::frontend::{Frame, InputEvent};
use ascmearc::{Args, Client};
use ascmearc_host as host;
use std::cell::RefCell;
use std::rc::Rc;

/// The page's canvas (`web/index.html`).
const CANVAS: &str = "ascmearc-canvas";

/// Starts the game on the page and returns: the browser calls the host from then on
/// ([`host::run_web`]). The log comes first, so that a panic of the start is told in the
/// console; a start that fails logs why there and panics, which is how its page learns of it.
pub fn start() {
    // An error is a log already installed, which serves as well.
    let _ = host::log::install();
    let args = Args::on_a_page();
    ascmearc::locate(&args);
    let Ok(prepared) = ascmearc::prepare(&args) else {
        panic!("the game's settings or content could not be loaded");
    };
    let client = Rc::new(RefCell::new(prepared.start(&args)));
    let hidden = client.clone();
    ascmearc::hook_page_hide(move || match hidden.try_borrow() {
        Ok(client) => client.on_page_hidden(),
        // Never: the page's events come between frames, never inside one.
        Err(_) => tracing::warn!("could not save on page hide: a frame was running"),
    });
    if let Err(err) = host::run_web(Box::new(Page(client)), CANVAS) {
        panic!("{err}");
    }
}

/// The client as the page's host runs it, shared with the page-hide listener.
struct Page(Rc<RefCell<Client>>);

impl host::App for Page {
    fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame {
        self.0.borrow_mut().frame(input, dt)
    }

    fn captures(&self) -> bool {
        self.0.borrow().captures()
    }

    fn sound(&mut self) -> Option<Box<dyn ascmearc::frontend::BufferMaker>> {
        self.0.borrow_mut().sound()
    }

    fn streams(&mut self) -> Vec<(u16, Box<dyn ascmearc::frontend::StreamMaker>)> {
        self.0.borrow_mut().streams(0)
    }
}
