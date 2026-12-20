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
    pub size: [u32; 2],
    /// Drawn into too (the compose pass's targets), and read back by the tests.
    target: bool,
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Texels {
    pub(super) fn new(device: &wgpu::Device, label: &'static str, format: TextureFormat) -> Self {
        Self::make(device, label, format, false)
    }

    /// A texture a pass draws into ([`Texels::resize`] sizes it), read as the others are.
    pub(super) fn target(
        device: &wgpu::Device,
        label: &'static str,
        format: TextureFormat,
    ) -> Self {
        Self::make(device, label, format, true)
    }

    fn make(
        device: &wgpu::Device,
        label: &'static str,
        format: TextureFormat,
        target: bool,
    ) -> Self {
        let (texture, view) = Self::create(device, label, format, [1, 1], target);
        Self {
            label,
            format,
            size: [1, 1],
            target,
            texture,
            view,
        }
    }

    fn create(
        device: &wgpu::Device,
        label: &str,
        format: TextureFormat,
        [width, height]: [u32; 2],
        target: bool,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        if target {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        }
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
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Replaces the texels. True when the size changed, so the texture is another one and the
    /// bind groups that name it must be made again. Texels of the wrong length for the size are
    /// not taken (the texture stays as it was).
    #[must_use]
    pub(super) fn set(&mut self, gpu: &Gpu, size: [u32; 2], bytes: &[u8]) -> bool {
        self.set_rows(gpu, size, bytes, &[])
    }

    /// [`Texels::set`], writing only the runs of `rows` (each `[first, end)`) unless the texture
    /// is made anew or `rows` is empty: the other rows are as they were.
    #[must_use]
    pub(super) fn set_rows(
        &mut self,
        gpu: &Gpu,
        size: [u32; 2],
        bytes: &[u8],
        rows: &[[u32; 2]],
    ) -> bool {
        let texel = self.format.block_copy_size(None).unwrap_or(4);
        let row = size[0] * texel;
        if size[0] == 0 || size[1] == 0 || bytes.len() != (row * size[1]) as usize {
            debug_assert!(false, "{}: {} bytes for {size:?}", self.label, bytes.len());
            return false;
        }
        let made = size != self.size;
        if made {
            self.resize(&gpu.device, size);
        }
        let all = [[0, size[1]]];
        for &[first, end] in if made || rows.is_empty() { &all } else { rows } {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: first,
                        z: 0,
                    },
                    ..self.texture.as_image_copy()
                },
                &bytes[(first * row) as usize..(end * row) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(end - first),
                },
                wgpu::Extent3d {
                    width: size[0],
                    height: end - first,
                    depth_or_array_layers: 1,
                },
            );
        }
        made
    }
}

impl Texels {
    /// Makes the texture anew at `size` (zeros) unless it has it. True when made, so the bind
    /// groups that name it must be made again.
    pub(super) fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        let made = size != self.size && size[0] > 0 && size[1] > 0;
        if made {
            (self.texture, self.view) =
                Self::create(device, self.label, self.format, size, self.target);
            self.size = size;
        }
        made
    }

    /// The texels as the GPU has them (the tests read a target back).
    #[cfg(test)]
    pub(super) fn read(&self, gpu: &Gpu) -> Vec<u8> {
        let texel = self.format.block_copy_size(None).unwrap_or(4) as usize;
        super::gpu::read_texture(gpu, &self.texture, texel).expect("read back")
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

/// How many frames in a row a [`Growing`] buffer's use stays at most a quarter of its size before
/// it shrinks to fit: some seconds at the frame pace, so a list that is small for a moment (the
/// title's dabs before they rise) keeps its room, and one that stays small (a run's free glyphs
/// after the title's dabs) gives the rest back.
const SHRINK_AFTER: u32 = 300;

/// A buffer that grows to hold what it is given, and shrinks to fit when its use stays at most a
/// quarter of its size for [`SHRINK_AFTER`] frames: a quad layer's vertices, the free glyphs, or
/// the indices the quad layers share.
#[derive(Debug)]
pub(super) struct Growing {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<wgpu::Buffer>,
    /// Bytes in use.
    len: u64,
    /// Frames in a row the use has been at most a quarter of the size.
    low: u32,
}

impl Growing {
    pub(super) fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            // The source of the copy when it shrinks.
            usage: usage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            buffer: None,
            len: 0,
            low: 0,
        }
    }

    /// The size of a buffer for `len` bytes: room to grow into, in whole words.
    fn fit(len: u64) -> u64 {
        len.next_power_of_two().max(4)
    }

    fn create(&self, gpu: &Gpu, size: u64) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(self.label),
            size,
            usage: self.usage,
            mapped_at_creation: false,
        })
    }

    /// Replaces the contents.
    pub(super) fn set(&mut self, gpu: &Gpu, bytes: &[u8]) {
        self.len = bytes.len() as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < self.len) {
            self.buffer = Some(self.create(gpu, Self::fit(self.len)));
        }
        if let Some(buffer) = self.buffer.as_ref().filter(|_| self.len > 0) {
            gpu.queue.write_buffer(buffer, 0, bytes);
        }
    }

    /// Once a frame, after the frame's [`set`](Self::set): counts the frames the use has stayed
    /// low, and after [`SHRINK_AFTER`] of them moves the bytes in use to a buffer that fits them
    /// (a copy on the GPU, so it works on a frame that sent nothing new).
    pub(super) fn settle(&mut self, gpu: &Gpu) {
        let Some(old) = self.buffer.as_ref() else {
            return;
        };
        let fit = Self::fit(self.len);
        if fit * 4 > old.size() {
            self.low = 0;
            return;
        }
        self.low += 1;
        if self.low < SHRINK_AFTER {
            return;
        }
        self.low = 0;
        let new = self.create(gpu, fit);
        if self.len > 0 {
            let mut encoder =
                (gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            encoder.copy_buffer_to_buffer(old, 0, &new, 0, self.len);
            gpu.queue.submit([encoder.finish()]);
        }
        // wgpu keeps the old buffer until the copy is done.
        self.buffer = Some(new);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The title's list, and a run's.
    const BIG: usize = 1 << 14;
    const SMALL: usize = 64;

    fn bytes(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    fn size(growing: &Growing) -> u64 {
        growing.buffer.as_ref().map_or(0, wgpu::Buffer::size)
    }

    /// `frames` frames in which the list stays as it is.
    fn settle(gpu: &Gpu, growing: &mut Growing, frames: u32) {
        for _ in 0..frames {
            growing.settle(gpu);
        }
    }

    #[test]
    #[ignore = "draws on the GPU: cargo test -p ascmearc-render --lib -- --ignored"]
    fn shrinks_after_its_use_stays_low() {
        let Some(gpu) = super::super::test_gpu::shared() else {
            return;
        };
        let mut growing = Growing::new("test", wgpu::BufferUsages::VERTEX);
        growing.set(&gpu, &bytes(BIG));
        growing.set(&gpu, &bytes(SMALL));
        settle(&gpu, &mut growing, SHRINK_AFTER);
        assert_eq!(size(&growing), SMALL as u64);
    }

    #[test]
    #[ignore = "draws on the GPU: cargo test -p ascmearc-render --lib -- --ignored"]
    fn keeps_its_size_through_a_brief_dip() {
        let Some(gpu) = super::super::test_gpu::shared() else {
            return;
        };
        let mut growing = Growing::new("test", wgpu::BufferUsages::VERTEX);
        // A frame each: the big list for one, the small one for all but the last frame it
        // would take to shrink, the big list again, and as many small frames again.
        for _ in 0..2 {
            growing.set(&gpu, &bytes(BIG));
            settle(&gpu, &mut growing, 1);
            growing.set(&gpu, &bytes(SMALL));
            settle(&gpu, &mut growing, SHRINK_AFTER - 1);
        }
        assert_eq!(size(&growing), BIG as u64);
    }

    #[test]
    #[ignore = "draws on the GPU: cargo test -p ascmearc-render --lib -- --ignored"]
    fn keeps_its_bytes_when_it_shrinks() {
        let Some(gpu) = super::super::test_gpu::shared() else {
            return;
        };
        let mut growing = Growing::new("test", wgpu::BufferUsages::VERTEX);
        growing.set(&gpu, &bytes(BIG));
        growing.set(&gpu, &bytes(SMALL));
        settle(&gpu, &mut growing, SHRINK_AFTER);
        let buffer = growing.buffer.as_ref().expect("a buffer");
        let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: SMALL as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            (gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_buffer_to_buffer(buffer, 0, &read, 0, SMALL as u64);
        gpu.queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        assert_eq!(*read.get_mapped_range(..).unwrap(), bytes(SMALL)[..]);
    }
}
