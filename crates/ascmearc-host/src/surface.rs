//! What draws on a host's surface, a window's ([`super::window`]) or a canvas's
//! (`web.rs`): the device, the surface, and the renderer, and one frame put on the
//! screen. The two hosts differ in how they come by the surface and the device (a page must
//! await them); from there on they are this.

use ascmearc_render::{Gpu, Renderer};
use wgpu::CurrentSurfaceTexture;

/// What a tick put on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drawn {
    /// A frame, after waiting for the display.
    Frame,
    /// Nothing, this time.
    Nothing,
    /// Nothing, and the surface is gone.
    Lost,
}

/// The device, the host's surface, and the renderer that draws on it.
pub(super) struct Graphics {
    // In the order they are dropped: what was made with the device, the surface, the device.
    pub(super) renderer: Renderer,
    surface: wgpu::Surface<'static>,
    pub(super) gpu: Gpu,
    config: wgpu::SurfaceConfiguration,
    /// The format the renderer draws in: the surface's, as sRGB.
    format: wgpu::TextureFormat,
}

impl Graphics {
    /// The graphics for a surface, with the adapter that can draw on it and a device on that
    /// adapter: a renderer for the surface's format. The surface is configured by the first
    /// draw.
    pub(super) fn new(
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        gpu: Gpu,
    ) -> Result<Self, String> {
        let capabilities = surface.get_capabilities(adapter);
        // The frame's colours are linear, and the shaders write them so: the target is sRGB,
        // the surface's own format if it is, or else an sRGB view of it (a canvas's formats
        // are never sRGB themselves).
        let formats = &capabilities.formats;
        let surface_format = (formats.iter().find(|format| format.has_srgb_suffix()))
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

    /// Draws what the renderer last took onto the surface, of `size` framebuffer pixels (no
    /// side zero), and shows it, waiting for the display. A side longer than the adapter's
    /// textures is cut to theirs: wgpu panics on a larger surface.
    pub(super) fn draw(&mut self, size: [u32; 2]) -> Drawn {
        let longest = self.gpu.device.limits().max_texture_dimension_2d;
        let size = size.map(|side| side.min(longest));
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
