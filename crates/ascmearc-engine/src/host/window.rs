//! The host with a window: a winit event loop, one window, a wgpu surface on it that waits
//! for the display (`Fifo`), and the client's frames drawn there.
//!
//! One tick of the loop ([`Host::tick`], when winit has handed over every event it had) is
//! one frame of the client: the window's size and scale are read (the client hears of them
//! when they are new), the frame is asked for, the renderer takes it, and it is drawn unless
//! the client has not been told the surface yet, the window is hidden, or it has no area.
//! Drawing waits for the display, which paces the loop; a tick that drew nothing waits
//! [`IDLE`] instead, so a hidden window's client still runs (it animates, it autosaves) and
//! burns no CPU.
//!
//! **Losing the graphics.** A lost device ([`Gpu::lost`]) or a lost surface takes the renderer
//! and all it was given with it: the device, the surface, and the renderer are made anew and
//! the client is sent `SurfaceLost`, so its next frame carries everything again. A surface that
//! is merely outdated (the window changed under it) is configured again and loses nothing.
//!
//! **Ending.** Only a frame that says `quit` ends the loop ([`super`]). macOS's Quit menu item
//! (Cmd+Q) ends winit's loop without another tick, and the process inside it: winit still calls
//! [`ApplicationHandler::exiting`], where the client is asked to close and given its last
//! frame, so it saves there too. A frame that asks for a capture is an error here: captures
//! are [`run_headless`](super::run_headless)'s.

use super::interrupt::Interrupt;
use super::pump::Pump;
use super::{App, Exit, keys};
use crate::renderer::{Gpu, Renderer};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wgpu::CurrentSurfaceTexture;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

/// How long a tick that drew nothing waits for the next: a hidden or minimized window's
/// client runs at this pace, and a signal is noticed within it.
pub const IDLE: Duration = Duration::from_millis(33);

/// The window to open.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub title: String,
    pub size: WindowSize,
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
    let event_loop = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
    let mut host = Host {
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

/// What a window event is to the client: a key, the loss of the keyboard, a request to close.
/// The size is not read from events ([`Host::tick`] reads the window), and the presses winit
/// makes up when a window gains the keyboard are dropped, as the Bevy host dropped them.
pub fn translate(pump: &mut Pump, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested => pump.close_requested(),
        WindowEvent::Focused(false) => pump.focus_lost(),
        WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } => pump.key(keys::key_event(event)),
        _ => {}
    }
}

/// The loop's state: the client, its window, and what draws on it.
struct Host<'a> {
    app: &'a mut dyn App,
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
            self.pump
                .resized([size.width, size.height], window.scale_factor() as f32);
            [size.width, size.height]
        });
        let Some(mut frame) = self.pump.frame(self.app, elapsed) else {
            return;
        };
        if let Some(graphics) = &mut self.graphics {
            graphics.renderer.take(&mut frame);
        }
        if frame.capture.is_some() {
            return self.fail(event_loop, "a capture needs the host with no window".into());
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
        if drawn == Drawn::Lost {
            tracing::warn!("the surface was lost; starting the graphics again");
            self.restart_graphics(event_loop);
        }
        event_loop.set_control_flow(match drawn {
            Drawn::Frame => ControlFlow::Poll,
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
        match Graphics::new(window, event_loop) {
            Ok(graphics) => {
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
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => return self.fail(event_loop, format!("no window: {err}")),
        };
        self.window = Some(window.clone());
        match Graphics::new(window, event_loop) {
            Ok(graphics) => self.graphics = Some(graphics),
            Err(err) => self.fail(event_loop, err),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        translate(&mut self.pump, &event);
        match event {
            WindowEvent::Occluded(hidden) => self.hidden = hidden,
            // The system wants the window drawn now (it was uncovered; it is being resized,
            // which on some systems holds the loop's own ticks back).
            WindowEvent::RedrawRequested => self.tick(event_loop),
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

/// What a tick put on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    /// A frame, after waiting for the display.
    Frame,
    /// Nothing, this time.
    Nothing,
    /// Nothing, and the surface is gone.
    Lost,
}

/// The device, the window's surface, and the renderer that draws on it.
struct Graphics {
    // In the order they are dropped: what was made with the device, the surface, the device.
    renderer: Renderer,
    surface: wgpu::Surface<'static>,
    gpu: Gpu,
    config: wgpu::SurfaceConfiguration,
    /// The format the renderer draws in: the surface's, as sRGB.
    format: wgpu::TextureFormat,
}

impl Graphics {
    /// The graphics for a window: an adapter that can draw on its surface, a device on it,
    /// and a renderer for the surface's format. The surface is configured by the first draw.
    fn new(
        window: Arc<winit::window::Window>,
        event_loop: &ActiveEventLoop,
    ) -> Result<Self, String> {
        let display = Box::new(event_loop.owned_display_handle());
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(display),
        );
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("no surface on the window: {e}"))?;
        let adapter = Gpu::adapter_for(&instance, &surface)?;
        let gpu = Gpu::on(&adapter)?;
        let capabilities = surface.get_capabilities(&adapter);
        // The frame's colours are linear, and the shaders write them so: the target is sRGB,
        // the surface's own format if it is, or else an sRGB view of it.
        let formats = &capabilities.formats;
        let surface_format = (formats.iter().find(|format| format.is_srgb()))
            .or(formats.first())
            .copied()
            .ok_or("the surface has no format the adapter can draw")?;
        let format = surface_format.add_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            // Unset: `draw` configures the surface for the size it is given.
            width: 0,
            height: 0,
            // Wait for the display: no tearing, and the loop's pace.
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: if format == surface_format {
                Vec::new()
            } else {
                vec![format]
            },
        };
        let renderer = Renderer::new(&gpu, format);
        Ok(Self {
            renderer,
            surface,
            gpu,
            config,
            format,
        })
    }

    /// Draws what the renderer last took onto the window, of `size` framebuffer pixels (no
    /// side zero), and shows it, waiting for the display.
    fn draw(&mut self, size: [u32; 2]) -> Drawn {
        if [self.config.width, self.config.height] != size {
            [self.config.width, self.config.height] = size;
            self.surface.configure(&self.gpu.device, &self.config);
        }
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(texture) => {
                self.present(texture, size);
                Drawn::Frame
            }
            // Shown as it is, and the surface made to fit for the next.
            CurrentSurfaceTexture::Suboptimal(texture) => {
                self.present(texture, size);
                self.surface.configure(&self.gpu.device, &self.config);
                Drawn::Frame
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => Drawn::Nothing,
            CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.gpu.device, &self.config);
                Drawn::Nothing
            }
            CurrentSurfaceTexture::Lost => Drawn::Lost,
            CurrentSurfaceTexture::Validation => {
                tracing::error!("the surface gave no texture to draw on");
                Drawn::Nothing
            }
        }
    }

    fn present(&mut self, texture: wgpu::SurfaceTexture, size: [u32; 2]) {
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        });
        self.renderer.draw(&view, size);
        self.gpu.queue.present(texture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{Frame, InputEvent};

    /// What the client is given in one frame after `events` at the window.
    fn translated(events: &[WindowEvent]) -> Vec<InputEvent> {
        struct Seen(Vec<InputEvent>);
        impl App for Seen {
            fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
                self.0 = input.to_vec();
                Frame::default()
            }
        }
        let (mut pump, mut seen) = (Pump::default(), Seen(Vec::new()));
        for event in events {
            translate(&mut pump, event);
        }
        pump.frame(&mut seen, Duration::ZERO);
        seen.0
    }

    #[test]
    fn the_close_button_is_a_request_to_close() {
        let close = WindowEvent::CloseRequested;
        assert_eq!(
            translated(std::slice::from_ref(&close)),
            [InputEvent::CloseRequested]
        );
        // Clicked twice before a frame, it is asked once.
        assert_eq!(
            translated(&[close.clone(), close]),
            [InputEvent::CloseRequested]
        );
    }

    #[test]
    fn losing_the_keyboard_is_told_and_gaining_it_is_not() {
        let lost = translated(&[WindowEvent::Focused(false)]);
        assert_eq!(lost, [InputEvent::FocusLost]);
        assert_eq!(translated(&[WindowEvent::Focused(true)]), []);
    }

    #[test]
    fn what_the_client_does_not_read_is_no_event() {
        let size = PhysicalSize::new(800, 600);
        let events = [
            // The size is read from the window each tick, not from the event.
            WindowEvent::Resized(size),
            WindowEvent::Occluded(true),
            WindowEvent::RedrawRequested,
            WindowEvent::Destroyed,
        ];
        assert_eq!(translated(&events), []);
    }

    #[test]
    fn events_keep_their_order() {
        let events = [
            WindowEvent::Focused(false),
            WindowEvent::Focused(true),
            WindowEvent::CloseRequested,
        ];
        let expected = [InputEvent::FocusLost, InputEvent::CloseRequested];
        assert_eq!(translated(&events), expected);
    }
}
