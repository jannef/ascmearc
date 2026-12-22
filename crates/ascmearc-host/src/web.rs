//! The host in a browser (wasm32): a canvas of the page for a window, WebGPU on it, and the
//! browser's animation frames for a loop. It is winit's web backend, as the desktop's host is
//! winit's desktop ones, so the keys come through the same table ([`super::keys`]) with the
//! same names, and the rules are the same [`Pump`]'s.
//!
//! **The page owns the canvas.** [`run`] is given the id of a `<canvas>` the page has laid
//! out; the host never sizes or styles it. winit watches its size in device pixels (a
//! `ResizeObserver`) and the page's `devicePixelRatio`; each tick reads both, the client hears
//! of them when they are new (`Resized`), and the canvas's drawing buffer is made that size
//! when the frame is drawn. The page also gives the canvas the keyboard (`canvas.focus()`).
//!
//! **A tick is an animation frame.** Each tick asks winit for a redraw, which is the
//! browser's `requestAnimationFrame`: the display's pace, and none at all while the page is
//! hidden (a hidden page's client saves on its own page-hide hook). After a frame that asks
//! the host to wait ([`Frame::wait`](ascmearc_engine::Frame::wait), a still screen) the
//! animation frames make none until its wait is over or something comes for the client
//! ([`Pump::rest`]): the canvas keeps the last picture. Nothing here blocks: [`run`] returns
//! once the loop is set going, and the adapter and the device, which a browser hands over as
//! promises, are awaited by a task of the page's ([`Host::start_graphics`]) while the loop
//! waits, asking for no frame.
//!
//! **Losing the graphics.** A lost device ([`Gpu::lost`]: the browser's `device.lost`) or a
//! lost surface takes the renderer with it: the loop stops asking for frames, the adapter, the
//! device, and the renderer are made anew, and the client's next frame is sent `SurfaceLost`.
//!
//! **Leaving.** A page that is being left for good (`pagehide`, not into the back-forward
//! cache) ends winit's loop with no tick to come: winit still calls
//! [`ApplicationHandler::exiting`], where the client is asked to close and given its last
//! frame, so it saves there. A page put into the back-forward cache may come back as it was,
//! so its client is told nothing. A page that lost the keyboard (`blur`) or was hidden
//! (`visibilitychange`) is a `FocusLost`. A frame that asks for a capture is an error here,
//! as it is with a window.

use super::App;
use super::events::translate;
use super::pump::Pump;
use super::surface::{Drawn, Graphics};
use super::web_sound::Sound;
use ascmearc_render::Gpu;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlCanvasElement};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};
use winit::window::{Window, WindowId};

/// Runs the client on the page's canvas of the id `canvas` until a frame says quit or the
/// page is left. It returns as soon as the loop is set going (the browser calls it from then
/// on), or with an error if there is no such canvas or no loop; what fails later (no WebGPU
/// adapter, no device) is logged, the client is given its last frame, and the canvas gets a
/// `failed` event, for the page to tell the player.
pub fn run(mut app: Box<dyn App>, canvas: &str) -> Result<(), String> {
    let canvas = (web_sys::window().and_then(|window| window.document()))
        .and_then(|document| document.get_element_by_id(canvas))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .ok_or_else(|| format!("the page has no canvas with the id `{canvas}`"))?;
    let event_loop = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
    let sound = Sound::start(app.as_mut(), &canvas);
    event_loop.spawn_app(Host {
        app,
        sound,
        canvas,
        pump: Pump::default(),
        graphics: None,
        arriving: Rc::default(),
        made_before: false,
        window: None,
        last: None,
        failed: false,
    });
    Ok(())
}

/// The loop's state: the client, its canvas, and what draws on it.
struct Host {
    app: Box<dyn App>,
    /// The page's sound: forwarded, never made here.
    sound: Sound,
    canvas: HtmlCanvasElement,
    pump: Pump,
    /// Before `window`, so that it is dropped first: the surface is on the canvas.
    graphics: Option<Graphics>,
    /// The graphics a task of the page's is making, or has made and not yet handed over.
    arriving: Rc<RefCell<Option<Result<Graphics, String>>>>,
    /// Graphics have been handed over once: the next ones replace what the client's frames
    /// gave the lost ones.
    made_before: bool,
    window: Option<Rc<Window>>,
    /// When the last frame was asked for.
    last: Option<Instant>,
    /// The loop was ended for a reason that is not the client's.
    failed: bool,
}

impl Host {
    /// One frame of the client, drawn if it may be, and the next asked for. While the
    /// graphics are being made there is no frame: their arrival asks for the next tick.
    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        if self.pump.quit() || self.failed {
            return;
        }
        let arrived = self.arriving.borrow_mut().take();
        match arrived {
            Some(Ok(graphics)) => {
                self.pump.gpu(graphics.renderer.info());
                self.graphics = Some(graphics);
                if std::mem::replace(&mut self.made_before, true) {
                    self.pump.surface_lost();
                }
            }
            Some(Err(err)) => return self.fail(event_loop, err),
            None => {}
        }
        let (Some(graphics), Some(window)) = (&mut self.graphics, &self.window) else {
            return;
        };
        if graphics.gpu.lost() {
            tracing::warn!("the graphics device was lost; starting it again");
            return self.start_graphics();
        }
        let now = Instant::now();
        let size = window.inner_size();
        let size = [size.width, size.height];
        self.pump.resized(size, window.scale_factor() as f32);
        self.sound.news(&mut self.pump);
        // A still frame's wait not yet over, and nothing for the client: this animation frame
        // makes none.
        if let Some(last) = self.last
            && self.pump.rest(now - last).is_some()
        {
            return window.request_redraw();
        }
        let elapsed = (self.last.replace(now)).map_or(Duration::ZERO, |last| now - last);
        let Some(mut frame) = self.pump.frame(self.app.as_mut(), elapsed) else {
            return;
        };
        self.sound.frame(&frame);
        graphics.renderer.take(&mut frame);
        if frame.capture.is_some() {
            return self.fail(event_loop, "a capture needs the host with no window".into());
        }
        if frame.quit {
            return event_loop.exit();
        }
        // The page runs no frames while it is hidden, and so measures nothing then.
        (self.pump).fill_measured(graphics.renderer.fill_measured(elapsed));
        (self.pump).exposure_easing(graphics.renderer.exposure_easing());
        if self.pump.may_draw() && !size.contains(&0) && graphics.draw(size) == Drawn::Lost {
            tracing::warn!("the surface was lost; starting the graphics again");
            return self.start_graphics();
        }
        window.request_redraw();
    }

    /// Sets a task of the page's to make the graphics for the canvas (anew, if there were
    /// some: the old ones go first, a canvas has one surface), and to ask for a tick when they
    /// are there or could not be made. Until then no tick asks for another.
    fn start_graphics(&mut self) {
        self.graphics = None;
        let Some(window) = self.window.clone() else {
            return;
        };
        let (canvas, arriving) = (self.canvas.clone(), self.arriving.clone());
        wasm_bindgen_futures::spawn_local(async move {
            *arriving.borrow_mut() = Some(graphics(canvas).await);
            window.request_redraw();
        });
    }

    /// Ends the loop for a reason that is not the client's, which is logged and told to the page
    /// ([`run`]). The client still gets its last frame ([`ApplicationHandler::exiting`]).
    fn fail(&mut self, event_loop: &ActiveEventLoop, failure: String) {
        tracing::error!("{failure}");
        self.failed = true;
        event_loop.exit();
        let _ = Event::new("failed").and_then(|event| self.canvas.dispatch_event(&event));
    }
}

impl ApplicationHandler for Host {
    /// The loop has started (the window is made of the page's canvas), or the page came back
    /// from the back-forward cache as it was (nothing to do: the next animation frame goes
    /// on).
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            return window.request_redraw();
        }
        let attributes = Window::default_attributes().with_canvas(Some(self.canvas.clone()));
        match event_loop.create_window(attributes) {
            Ok(window) => {
                self.window = Some(Rc::new(window));
                self.start_graphics();
            }
            Err(err) => self.fail(event_loop, format!("no window on the canvas: {err}")),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        translate(&mut self.pump, &event);
        match event {
            // The page was hidden: no key's release will come, as when the keyboard is lost.
            WindowEvent::Occluded(true) => self.pump.focus_lost(),
            // An animation frame.
            WindowEvent::RedrawRequested => self.tick(event_loop),
            _ => {}
        }
    }

    /// The loop is over: the page is being left, the client quit, or the host failed. If no
    /// frame said quit, the client is asked to close here and given its last frame, so it
    /// saves. The sound stops with it.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.pump.last_frame(self.app.as_mut());
        self.sound.stop();
        self.graphics = None;
        self.window = None;
    }
}

/// The graphics for a canvas: a WebGPU surface on it, an adapter that can draw there, and a
/// device on that adapter, each awaited.
async fn graphics(canvas: HtmlCanvasElement) -> Result<Graphics, String> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(|e| format!("no surface on the canvas: {e}"))?;
    let adapter = Gpu::adapter(&instance, &surface).await?;
    let gpu = Gpu::request(&adapter).await?;
    Graphics::new(surface, &adapter, gpu)
}
