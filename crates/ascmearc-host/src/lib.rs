// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The engine's host (`docs/dev/client.md`, "The engine's host"): the window, the keyboard,
//! and the way out, around a client it knows only as an [`App`]. Each frame it tells the
//! client what happened at the window ([`InputEvent`](ascmearc_engine::InputEvent)s) and how
//! much time passed, and puts the [`Frame`](ascmearc_engine::Frame) it gets back on the screen
//! with the renderer (`ascmearc-render`).
//!
//! - [`run_window`]: a winit window and a wgpu surface on it ([`window`]);
//! - [`run_headless`]: no window at all, for a capture ([`headless`]);
//! - `run_web` (wasm32 only): a canvas of the page, WebGPU, and the browser's frames (`web`);
//! - [`log::install`]: where the log lines go, for the binary to call first.
//!
//! What the loops share has no platform in it and is tested with none: [`pump`] (the input
//! waiting for a frame, the frame's time, when a frame may be drawn, when it is over) and,
//! off the web, [`interrupt`] (Ctrl+C and SIGTERM), both `ascmearc-pump`'s and re-exported
//! here; [`keys`] and [`events`] (winit's keys and window events as the seam's). The window's
//! loop and the page's draw alike (`surface`).
//!
//! **The one way out is the client's.** A window asked to close, the system's quit, Ctrl+C,
//! SIGTERM, and a page being left are each an `InputEvent::CloseRequested`; the loop ends when
//! a frame says `Frame::quit`, and then everything is dropped in order, on the thread that
//! made it: the renderer, the surface, the device, the window. The host starts no thread of
//! its own but the sound's set-up thread (`ascmearc_audio::sound`: only with a client that
//! gives a maker, [`App::sound`]), which is waited for one wake at the most. On a page the
//! sound is the page's script's (`web_sound`): a worker and an AudioWorklet, no thread of the
//! host's.

#[cfg(target_os = "macos")]
mod dock;
pub mod events;
#[cfg(not(target_arch = "wasm32"))]
pub mod headless;
pub mod keys;
pub mod log;
mod surface;
#[cfg(target_arch = "wasm32")]
pub mod web;
#[cfg(target_arch = "wasm32")]
mod web_sound;
#[cfg(not(target_arch = "wasm32"))]
pub mod window;

#[cfg(not(target_arch = "wasm32"))]
pub use ascmearc_pump::interrupt;
pub use ascmearc_pump::{App, Exit, pump};
#[cfg(not(target_arch = "wasm32"))]
pub use headless::{Draw, run as run_headless};
#[cfg(target_arch = "wasm32")]
pub use web::run as run_web;
#[cfg(not(target_arch = "wasm32"))]
pub use window::{Icon, Window, WindowSize, run as run_window};
