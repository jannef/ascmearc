//! What the renderer keeps on the GPU between frames: a frame carries a texture's texels or a
//! layer's quads only when they changed (`frontend/layers.rs`), so the last ones given stay
//! here until the next.

use super::gpu::Gpu;
use wgpu::TextureFormat;

/// A texture whose texels a frame replaces whole: one texel of zeros until the first.
#[derive(Debug)]
pub(super) struct Texels {
    label: &'static str,
    format: TextureFormat,
    size: [u32; 2],
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Texels {
    pub(super) fn new(device: &wgpu::Device, label: &'static str, format: TextureFormat) -> Self {
        let (texture, view) = Self::create(device, label, format, [1, 1]);
        Self {
            label,
            format,
            size: [1, 1],
            texture,
            view,
        }
    }

    fn create(
        device: &wgpu::Device,
        label: &str,
        format: TextureFormat,
        [width, height]: [u32; 2],
    ) -> (wgpu::Texture, wgpu::TextureView) {
        // wgpu gives a new texture zeros.
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Replaces the texels. True when the size changed, so the texture is another one and the
    /// bind groups that name it must be made again. Texels of the wrong length for the size are
    /// not taken (the texture stays as it was).
    #[must_use]
    pub(super) fn set(&mut self, gpu: &Gpu, size: [u32; 2], bytes: &[u8]) -> bool {
        let texel = self.format.block_copy_size(None).unwrap_or(4);
        let row = size[0] * texel;
        if size[0] == 0 || size[1] == 0 || bytes.len() != (row * size[1]) as usize {
            debug_assert!(false, "{}: {} bytes for {size:?}", self.label, bytes.len());
            return false;
        }
        let made = size != self.size;
        if made {
            (self.texture, self.view) = Self::create(&gpu.device, self.label, self.format, size);
            self.size = size;
        }
        gpu.queue.write_texture(
            self.texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size[1]),
            },
            self.texture.size(),
        );
        made
    }
}

/// A uniform buffer of a fixed size, with the bytes last written to it: a write of the same
/// bytes again is skipped (most parameters are the same from frame to frame, and each write is
/// a staging copy at the next submit).
#[derive(Debug)]
pub(super) struct Uniform {
    buffer: wgpu::Buffer,
    bytes: Vec<u8>,
}

impl Uniform {
    /// A buffer for values packed as `like` is (`bytes.rs`), holding them.
    pub(super) fn new(device: &wgpu::Device, label: &str, like: &[u8]) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: like.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        if let Ok(mut view) = buffer.get_mapped_range_mut(..) {
            view.copy_from_slice(like);
        }
        buffer.unmap();
        Self {
            buffer,
            bytes: like.to_vec(),
        }
    }

    /// Writes `bytes` unless they are the ones the buffer holds. True when written.
    pub(super) fn write(&mut self, gpu: &Gpu, bytes: &[u8]) -> bool {
        if self.bytes == bytes {
            return false;
        }
        gpu.queue.write_buffer(&self.buffer, 0, bytes);
        self.bytes.clear();
        self.bytes.extend_from_slice(bytes);
        true
    }

    pub(super) fn binding(&self) -> wgpu::BindingResource<'_> {
        self.buffer.as_entire_binding()
    }
}

/// A buffer that grows to hold what it is given (never shrinks): a quad layer's vertices, or
/// the indices the quad layers share.
#[derive(Debug)]
pub(super) struct Growing {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<wgpu::Buffer>,
    /// Bytes in use.
    len: u64,
}

impl Growing {
    pub(super) fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            buffer: None,
            len: 0,
        }
    }

    /// Replaces the contents.
    pub(super) fn set(&mut self, gpu: &Gpu, bytes: &[u8]) {
        self.len = bytes.len() as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < self.len) {
            self.buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                // Room to grow into, in whole words.
                size: self.len.next_power_of_two().max(4),
                usage: self.usage,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = self.buffer.as_ref().filter(|_| self.len > 0) {
            gpu.queue.write_buffer(buffer, 0, bytes);
        }
    }

    pub(super) fn len(&self) -> u64 {
        self.len
    }

    /// The bytes in use; `None` while there are none.
    pub(super) fn slice(&self) -> Option<wgpu::BufferSlice<'_>> {
        let buffer = self.buffer.as_ref().filter(|_| self.len > 0)?;
        Some(buffer.slice(..self.len))
    }
}

/// A table of rows in a storage buffer that grows to hold what it is given (never shrinks).
#[derive(Debug)]
pub(super) struct Rows {
    label: &'static str,
    pub(super) buffer: wgpu::Buffer,
    /// Bytes of one row.
    row: usize,
}

impl Rows {
    /// A table of one row of zeros: a buffer must have something to bind.
    pub(super) fn new(device: &wgpu::Device, label: &'static str, row: usize) -> Self {
        Self {
            label,
            buffer: Self::create(device, label, row as u64),
            row,
        }
    }

    fn create(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The most rows a table may have on this device.
    pub(super) fn most(&self, gpu: &Gpu) -> usize {
        let limit = gpu.device.limits().max_storage_buffer_binding_size;
        (limit / self.row as u64) as usize
    }

    /// Replaces the rows (at most [`Rows::most`] of them). True when the buffer is another
    /// one, so the bind group that names it must be made again.
    #[must_use]
    pub(super) fn set(&mut self, gpu: &Gpu, bytes: &[u8]) -> bool {
        let len = bytes.len() as u64;
        let made = self.buffer.size() < len;
        if made {
            // Room to grow into, in whole rows, and never past what the device binds.
            let rows = (bytes.len() / self.row)
                .next_power_of_two()
                .min(self.most(gpu));
            let size = (rows * self.row) as u64;
            self.buffer = Self::create(&gpu.device, self.label, size.max(len));
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytes);
        }
        made
    }
}
