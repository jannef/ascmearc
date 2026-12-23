//! The host with a window: a winit event loop, one window, a wgpu surface on it that waits
//! for the display (`Fifo`), and the client's frames drawn there.
//!
//! One tick of the loop ([`Host::tick`], when winit has handed over every event it had) is
//! one frame of the client: the window's size and scale are read (the client hears of them
//! when they are new), the frame is asked for, the renderer takes it, and it is drawn unless
//! the client has not been told the surface yet, the window is hidden, or it has no area.
//! Drawing waits for the display, which paces the loop; a tick that drew nothing waits
//! [`IDLE`] instead, so a hidden window's client still runs (it animates, it autosaves) and
//! burns no CPU. A frame that asks the host to wait ([`Frame::wait`], a still screen) is
//! followed by the next when its wait is over, or at once on input, a resize, or the
//! system's redraw ([`Pump::rest`]): the ticks between make no frame.
//!
//! [`Frame::wait`]: ascmearc_engine::Frame::wait
//!
//! **Losing the graphics.** A lost device ([`Gpu::lost`]) or a lost surface takes the renderer
//! and all it was given with it: the device, the surface, and the renderer are made anew and
//! the client is sent `SurfaceLost`, so its next frame carries everything again. A surface that
//! is merely outdated (the window changed under it) is configured again and loses nothing.
//!
//! **Ending.** Only a frame that says `quit` ends the loop ([`super`]). macOS's Quit menu item
//! (Cmd+Q) ends winit's loop without another tick, and the process inside it: winit still calls
//! [`ApplicationHandler::exiting`], where the client is asked to close and given its last
//! frame, so it saves there too. A capture is an error here, refused before the window opens
//! when the client says it will ask for one ([`App::captures`]) and ended when a frame asks:
//! captures are [`run_headless`](super::run_headless)'s.

use super::events::translate;
use super::interrupt::Interrupt;
use super::pump::Pump;
use super::surface::{Drawn, Graphics};
use super::{App, Exit};
use ascmearc_audio::sound::Sound;
use ascmearc_render::Gpu;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

/// How long a tick that drew nothing waits for the next: a hidden or minimized window's
/// client runs at this pace, and a signal is noticed within it.
pub const IDLE: Duration = Duration::from_millis(33);

/// Why a client that asks for a capture is not run here ([`App::captures`]).
const CAPTURE_REFUSED: &str = "a capture needs the host with no window";

/// The window to open.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub title: String,
    pub size: WindowSize,
    /// The scale factor the client is told in place of the display's (a game's `--scale`), if
    /// any: the client lays out for it whatever the display.
    pub scale: Option<f32>,
    /// The app's icon to show at run time, at the sizes the client has it in (none: no
    /// icon). The largest is the window's on X11 and, on macOS, where a window has none, the
    /// Dock's (`dock.rs`); on Windows the smallest is the title bar's and the largest the
    /// taskbar's. Wayland has no window icon: a desktop shows the one its desktop entry names
    /// for [`Window::app_id`].
    pub icons: Vec<Icon>,
    /// The name the desktop knows the app's windows by, on Linux: Wayland's app id and X11's
    /// `WM_CLASS`, which a desktop entry's `StartupWMClass` (or its file name) matches.
    /// Nothing elsewhere.
    pub app_id: Option<String>,
}

/// A square picture for [`Window::icons`]: `size` pixels a side, RGBA bytes (alpha not
/// multiplied in), row by row.
#[derive(Clone, PartialEq, Eq)]
pub struct Icon {
    pub size: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Icon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Icon({0}x{0})", self.size)
    }
}

/// A window's inner size as it opens. The client is told the size it got, always in
/// framebuffer pixels (`InputEvent::Resized`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowSize {
    /// In the display's own units (points): as large to the eye on every display.
    Logical([u32; 2]),
    /// In framebuffer pixels.
    Physical([u32; 2]),
}

/// Opens the window and runs the client in it until a frame says quit. Call it on the main
/// thread. It returns when the loop has ended and everything it made is dropped; when macOS's
/// Quit ended it, it does not return at all (the system ends the process, after the client's
/// last frame).
pub fn run(app: &mut dyn App, window: Window) -> Result<Exit, String> {
    // Refused before there is an event loop, so that no window opens for it.
    if app.captures() {
        return Err(CAPTURE_REFUSED.into());
    }
    let event_loop = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
    let sound = Sound::start(app.sound(), || app.streams());
    let mut host = Host {
        sound,
        app,
        opening: window,
        pump: Pump::default(),
        interrupt: Interrupt::install(),
        graphics: None,
        window: None,
        hidden: false,
        last: None,
        failed: None,
    };
    let ran = event_loop.run_app(&mut host);
    host.teardown();
    ran.map_err(|e| format!("the event loop failed: {e}"))?;
    match host.failed {
        Some(failure) => Err(failure),
        None => Ok(Exit::ended(&host.interrupt)),
    }
}

/// The loop's state: the client, its window, and what draws on it.
struct Host<'a> {
    app: &'a mut dyn App,
    /// The sound's output, if the client makes sound ([`App::sound`]).
    sound: Sound,
    opening: Window,
    pump: Pump,
    interrupt: Interrupt,
    /// Before `window`, so that it is dropped first: the surface is on the window.
    graphics: Option<Graphics>,
    window: Option<Arc<winit::window::Window>>,
    /// The system says nothing of the window can be seen.
    hidden: bool,
    /// When the last frame was asked for.
    last: Option<Instant>,
    /// Why the loop was ended without the client's quit.
    failed: Option<String>,
}

impl Host<'_> {
    /// One frame of the client, drawn if it may be.
    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        if self.pump.quit() || self.failed.is_some() {
            return;
        }
        let now = Instant::now();
        // A still frame's wait not yet over, and nothing for the client: no frame yet.
        if let Some(last) = self.last
            && let Some(rest) = self.pump.rest(now - last)
        {
            return event_loop.set_control_flow(ControlFlow::WaitUntil(now + rest));
        }
        let elapsed = (self.last.replace(now)).map_or(Duration::ZERO, |last| now - last);
        if self.interrupt.take() {
            self.pump.close_requested();
        }
        if self.graphics.as_ref().is_some_and(|g| g.gpu.lost()) {
            tracing::warn!("the graphics device was lost; starting it again");
            self.restart_graphics(event_loop);
        }
        let size = self.window.as_ref().map(|window| {
            let size = window.inner_size();
            let scale = (self.opening.scale).unwrap_or(window.scale_factor() as f32);
            self.pump.resized([size.width, size.height], scale);
            [size.width, size.height]
        });
        self.sound.news(|event| self.pump.event(event));
        let Some(mut frame) = self.pump.frame(self.app, elapsed) else {
            return;
        };
        self.sound.frame(&frame);
        if let Some(graphics) = &mut self.graphics {
            graphics.renderer.take(&mut frame);
        }
        if frame.capture.is_some() {
            return self.fail(event_loop, CAPTURE_REFUSED.into());
        }
        if frame.quit {
            return event_loop.exit();
        }
        let mut drawn = Drawn::Nothing;
        if let (Some(graphics), Some(size)) = (&mut self.graphics, size)
            && self.pump.may_draw()
            && !self.hidden
            && !size.contains(&0)
        {
            drawn = graphics.draw(size);
        }
        if let Some(graphics) = &mut self.graphics {
            (self.pump).fill_measured(graphics.renderer.fill_measured(elapsed));
        }
        if drawn == Drawn::Lost {
            tracing::warn!("the surface was lost; starting the graphics again");
            self.restart_graphics(event_loop);
        }
        event_loop.set_control_flow(match drawn {
            // Counted from where this tick was due, not from `now` (`Pump::frame`).
            Drawn::Frame if self.pump.wait().is_zero() => ControlFlow::Poll,
            Drawn::Frame => ControlFlow::WaitUntil(now + self.pump.wait()),
            Drawn::Nothing | Drawn::Lost => ControlFlow::WaitUntil(now + IDLE),
        });
    }

    /// The device, the surface, and the renderer anew, and the client asked to send
    /// everything again. The old ones go first: a window has one surface.
    fn restart_graphics(&mut self, event_loop: &ActiveEventLoop) {
        self.graphics = None;
        let Some(window) = self.window.clone() else {
            return;
        };
        match graphics(window, event_loop) {
            Ok(graphics) => {
                self.pump.gpu(graphics.renderer.info());
                self.graphics = Some(graphics);
                self.pump.surface_lost();
            }
            Err(err) => self.fail(event_loop, err),
        }
    }

    /// Ends the loop for a reason that is not the client's: [`run`] returns it as its error.
    /// The client still gets its last frame ([`ApplicationHandler::exiting`]).
    fn fail(&mut self, event_loop: &ActiveEventLoop, failure: String) {
        tracing::error!("{failure}");
        self.failed = Some(failure);
        event_loop.exit();
    }

    /// Drops what the loop made, in order: the renderer, the surface, and the device, then
    /// the window they drew on.
    fn teardown(&mut self) {
        self.graphics = None;
        self.window = None;
        self.sound.stop();
    }
}

impl ApplicationHandler for Host<'_> {
    /// The loop has started (on a desktop, once): the window opens, with the graphics on it.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes =
            winit::window::Window::default_attributes().with_title(&self.opening.title);
        let attributes = match self.opening.size {
            WindowSize::Logical([w, h]) => attributes.with_inner_size(LogicalSize::new(w, h)),
            WindowSize::Physical([w, h]) => attributes.with_inner_size(PhysicalSize::new(w, h)),
        };
        // Windows and X11 show it; the others take the attribute and do nothing with it. A
        // picture winit refuses (not `size` squared pixels) is no icon.
        let icon = |icon: Option<&Icon>| {
            icon.and_then(|i| winit::window::Icon::from_rgba(i.rgba.clone(), i.size, i.size).ok())
        };
        let icons = &self.opening.icons;
        let largest = icons.iter().max_by_key(|i| i.size);
        #[cfg(not(windows))]
        let attributes = attributes.with_window_icon(icon(largest));
        #[cfg(windows)]
        let attributes = winit::platform::windows::WindowAttributesExtWindows::with_taskbar_icon(
            attributes.with_window_icon(icon(icons.iter().min_by_key(|i| i.size))),
            icon(largest),
        );
        // The click that brings the window to the front presses nothing in it (`Pump::event`).
        #[cfg(target_os = "macos")]
        let attributes = winit::platform::macos::WindowAttributesExtMacOS::with_accepts_first_mouse(
            attributes, false,
        );
        // Wayland's app id and X11's WM_CLASS (both of its names) are one attribute.
        #[cfg(target_os = "linux")]
        let attributes = match &self.opening.app_id {
            Some(id) => {
                winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, id, id)
            }
            None => attributes,
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => return self.fail(event_loop, format!("no window: {err}")),
        };
        self.window = Some(window.clone());
        // The Dock icon is set once the application has finished launching (the loop is
        // running, so it has): set before that, AppKit's launch puts the generic icon back.
        #[cfg(target_os = "macos")]
        if let Some(icon) = largest {
            super::dock::set_icon(icon);
        }
        match graphics(window, event_loop) {
            Ok(graphics) => {
                self.pump.gpu(graphics.renderer.info());
                self.graphics = Some(graphics);
            }
            Err(err) => self.fail(event_loop, err),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        translate(&mut self.pump, &event);
        match event {
            WindowEvent::Occluded(hidden) => {
                self.hidden = hidden;
                self.pump.wake();
            }
            WindowEvent::Focused(focused) => self.sound.focus(focused),
            // Read by the next tick, which is not to wait for a still frame's time.
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.pump.wake(),
            // The system wants the window drawn now (it was uncovered; it is being resized,
            // which on some systems holds the loop's own ticks back).
            WindowEvent::RedrawRequested => {
                self.pump.wake();
                self.tick(event_loop);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
    }

    /// The loop is over. If no frame said quit (macOS's Quit menu item; a failure of the
    /// host's own), the client is asked to close here and given its last frame, so it saves.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.pump.last_frame(self.app);
        self.teardown();
    }
}

/// The graphics for a window: a surface on it, an adapter that can draw there, and a device
/// on that adapter, each waited for.
fn graphics(
    window: Arc<winit::window::Window>,
    event_loop: &ActiveEventLoop,
) -> Result<Graphics, String> {
    let display = Box::new(event_loop.owned_display_handle());
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
        display,
    ));
    let surface = instance
        .create_surface(window)
        .map_err(|e| format!("no surface on the window: {e}"))?;
    let adapter = Gpu::adapter_for(&instance, &surface)?;
    let gpu = Gpu::on(&adapter)?;
    Graphics::new(surface, &adapter, gpu)
}
