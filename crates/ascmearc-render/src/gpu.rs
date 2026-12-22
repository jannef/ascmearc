//! The graphics device, with no window: [`Gpu::headless`] asks wgpu for an adapter and a device
//! that draw into textures, and [`Offscreen`] is such a texture, read back as RGBA bytes. No
//! surface, no winit: the windowed host (`ascmearc-host`) finds the adapter for its surface
//! itself and makes its device with [`Gpu::on`].
//!
//! wgpu hands the adapter and the device over as futures. On the native backends they are
//! ready at once or nearly, and the functions here wait for them. In a browser they are the
//! page's promises, which nothing may wait for: the web host awaits [`Gpu::adapter`] and
//! [`Gpu::request`] itself, and the waiting ones are not built for wasm32.

use ascmearc_engine::{GpuInfo, GpuKind, Multisampling};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A wgpu device and its queue.
#[derive(Clone, Debug)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The adapter it is on, as the client is told it ([`InputEvent::Gpu`]).
    ///
    /// [`InputEvent::Gpu`]: ascmearc_engine::InputEvent::Gpu
    pub info: GpuInfo,
    /// The adapter, to ask what its formats can do (`None` for a device a host made itself).
    adapter: Option<wgpu::Adapter>,
    lost: Arc<AtomicBool>,
}

/// The adapter as the seam says it.
fn info(adapter: &wgpu::Adapter) -> GpuInfo {
    let info = adapter.get_info();
    let kind = match info.device_type {
        wgpu::DeviceType::DiscreteGpu => GpuKind::Discrete,
        wgpu::DeviceType::IntegratedGpu => GpuKind::Integrated,
        wgpu::DeviceType::Cpu => GpuKind::Cpu,
        wgpu::DeviceType::VirtualGpu | wgpu::DeviceType::Other => GpuKind::Other,
    };
    GpuInfo {
        name: info.name,
        kind,
        multisampling: Vec::new(),
    }
}

impl Gpu {
    /// A device that needs no window, on whatever adapter the system has (`WGPU_BACKEND` and
    /// wgpu's other environment variables choose). An error when there is none: a machine with
    /// no GPU and no software one.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn headless() -> Result<Self, String> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|e| format!("no graphics adapter: {e}"))?;
        Self::on(&adapter)
    }

    /// The adapter that can draw on a host's surface (a window's, a canvas's).
    pub async fn adapter(
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
    ) -> Result<wgpu::Adapter, String> {
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(surface),
            ..Default::default()
        };
        let adapter = instance.request_adapter(&options).await;
        adapter.map_err(|e| format!("no graphics adapter: {e}"))
    }

    /// A device on an adapter a host chose ([`Gpu::adapter`]).
    pub async fn request(adapter: &wgpu::Adapter) -> Result<Self, String> {
        // The formats' own sample counts where the adapter has them (2 a pixel; a browser's
        // WebGPU offers only what every adapter has: 1 and 4).
        let specific = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        // Smaller memory blocks: less resident and GPU memory on Vulkan; the average frame is
        // unchanged, a resize frame about 1.3 ms slower (Linux, measured). Metal ignores it.
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("ascmearc"),
            required_features: adapter.features() & specific,
            // A window across several displays is wider than the default 8192 pixels.
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
                ..Default::default()
            },
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        };
        let (device, queue) = (adapter.request_device(&descriptor).await)
            .map_err(|e| format!("no graphics device: {e}"))?;
        Ok(Self {
            info: info(adapter),
            adapter: Some(adapter.clone()),
            ..Self::new(device, queue)
        })
    }

    /// [`Gpu::adapter`], waited for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn adapter_for(
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
    ) -> Result<wgpu::Adapter, String> {
        block_on(Self::adapter(instance, surface))
    }

    /// [`Gpu::request`], waited for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on(adapter: &wgpu::Adapter) -> Result<Self, String> {
        block_on(Self::request(adapter))
    }

    /// A device a host made itself (its adapter unknown: [`GpuKind::Other`], no name).
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));
        Self {
            device,
            queue,
            info: GpuInfo::default(),
            adapter: None,
            lost,
        }
    }

    /// The multisampling the device can draw into every one of `formats` with, and resolve:
    /// [`Multisampling::Off`] always, the others as the adapter says when the device has its
    /// formats' own features, else four alone, which every adapter has for the renderer's
    /// formats (WebGPU's guarantee).
    pub(super) fn multisampling(&self, formats: &[wgpu::TextureFormat]) -> Vec<Multisampling> {
        let specific = (self.device.features())
            .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES);
        let can = |samples: u32| match &self.adapter {
            _ if samples == 1 => true,
            Some(adapter) if specific => formats.iter().all(|format| {
                let flags = adapter.get_texture_format_features(*format).flags;
                flags.sample_count_supported(samples)
                    && flags.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)
            }),
            _ => samples == 4,
        };
        (Multisampling::ALL.into_iter())
            .filter(|m| can(m.samples()))
            .collect()
    }

    /// The device was lost, and everything made with it: the host makes a new [`Gpu`] and a new
    /// [`Renderer`](super::Renderer), and sends the client
    /// [`InputEvent::SurfaceLost`](ascmearc_engine::InputEvent::SurfaceLost), so the next frame
    /// carries everything again.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }
}

/// Waits for a future of wgpu's. On the native backends they are ready at once or after a
/// little work on another thread, so this only yields in between.
#[cfg(not(target_arch = "wasm32"))]
fn block_on<F: Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

/// The format of an [`Offscreen`]: sRGB bytes, as a screenshot is saved.
pub const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// A texture to draw a frame into and read back: the renderer's target when there is no window.
#[derive(Debug)]
pub struct Offscreen {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

impl Offscreen {
    /// A target of `size` framebuffer pixels (each side at least 1), in [`OFFSCREEN_FORMAT`].
    pub fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let size = size.map(|side| side.max(1));
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OFFSCREEN_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            size,
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// What was drawn, as `width × height × 4` bytes of sRGB RGBA, rows top to bottom. Waits for
    /// the GPU.
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<u8>, String> {
        read_texture(gpu, &self.texture, 4)
    }
}

/// The texels of `texture`, each `texel` bytes, rows top to bottom. Waits for the GPU.
pub(super) fn read_texture(
    gpu: &Gpu,
    texture: &wgpu::Texture,
    texel: usize,
) -> Result<Vec<u8>, String> {
    let (width, height) = (texture.width(), texture.height());
    // A row in the buffer is padded to wgpu's row alignment.
    let row = width as usize * texel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded = row.next_multiple_of(align);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("offscreen readback"),
        size: (padded * height as usize) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded as u32),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);

    let mapped = Arc::new(AtomicBool::new(false));
    let flag = mapped.clone();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        flag.store(result.is_ok(), Ordering::Relaxed);
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("the GPU did not finish: {e}"))?;
    if !mapped.load(Ordering::Relaxed) {
        return Err("the picture could not be read back".into());
    }
    let data = buffer
        .get_mapped_range(..)
        .map_err(|e| format!("the picture could not be read back: {e}"))?;
    let mut pixels = Vec::with_capacity(row * height as usize);
    for line in data.chunks_exact(padded) {
        pixels.extend_from_slice(&line[..row]);
    }
    Ok(pixels)
}
