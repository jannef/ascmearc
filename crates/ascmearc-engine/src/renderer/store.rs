//! What the renderer keeps on the GPU between frames: a frame carries a texture's texels or a
//! layer's quads only when they changed (`frontend/layers.rs`), so the last ones given stay
//! here until the next.

use super::gpu::Gpu;
use std::ops::Range;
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

/// A uniform buffer of a fixed size.
#[derive(Debug)]
pub(super) struct Uniform(wgpu::Buffer);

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
        Self(buffer)
    }

    pub(super) fn write(&self, gpu: &Gpu, bytes: &[u8]) {
        gpu.queue.write_buffer(&self.0, 0, bytes);
    }

    pub(super) fn binding(&self) -> wgpu::BindingResource<'_> {
        self.0.as_entire_binding()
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
        self.resize(gpu, bytes.len());
        self.write(gpu, 0, bytes);
    }

    /// Makes `len` bytes the ones in use, the buffer made anew when it is too small: then what
    /// it held is gone, and it says so (true).
    fn resize(&mut self, gpu: &Gpu, len: usize) -> bool {
        self.len = len as u64;
        let small = self.buffer.as_ref().is_none_or(|b| b.size() < self.len);
        if small {
            self.buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                // Room to grow into, in whole words.
                size: self.len.next_power_of_two().max(4),
                usage: self.usage,
                mapped_at_creation: false,
            }));
        }
        small
    }

    /// Writes `bytes` from byte `at` on.
    fn write(&self, gpu: &Gpu, at: usize, bytes: &[u8]) {
        if let Some(buffer) = self.buffer.as_ref().filter(|_| !bytes.is_empty()) {
            gpu.queue.write_buffer(buffer, at as u64, bytes);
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

/// A [`Growing`] buffer of records of one size, with the bytes it holds kept beside it (#2536):
/// a new list is compared with what the buffer holds record by record, and only the span from
/// the first record that differs to the last is written; nothing when none does. The free
/// glyphs: a run's are packed anew every frame, mostly the same.
///
/// One span, not each run of changed records: a write has a cost of its own, and on the title
/// and the death scene, whose repaints change most of their thousands of dabs here and there,
/// the runs' writes cost three times the whole one's (#2536's measurements).
#[derive(Debug)]
pub(super) struct Records {
    buffer: Growing,
    /// Bytes a record.
    record: usize,
    /// What the buffer holds, and the next list's bytes, swapped once written.
    held: Vec<u8>,
    next: Vec<u8>,
}

impl Records {
    pub(super) fn new(label: &'static str, usage: wgpu::BufferUsages, record: usize) -> Self {
        Self {
            buffer: Growing::new(label, usage),
            record,
            held: Vec::new(),
            next: Vec::new(),
        }
    }

    /// Replaces the records with those `fill` writes into the bytes it is given, writing to the
    /// buffer only the span of them that differs from what it holds. Returns the bytes written.
    pub(super) fn set(&mut self, gpu: &Gpu, fill: impl FnOnce(&mut Vec<u8>)) -> usize {
        fill(&mut self.next);
        let made = self.buffer.resize(gpu, self.next.len());
        // A buffer made anew holds nothing.
        let held = if made { &[][..] } else { &self.held[..] };
        let span = changed(held, &self.next, self.record);
        let written = span.len();
        self.buffer.write(gpu, span.start, &self.next[span]);
        std::mem::swap(&mut self.held, &mut self.next);
        written
    }

    pub(super) fn buffer(&self) -> &Growing {
        &self.buffer
    }
}

/// The bytes of `next` from the first record that differs from `held`'s to the end of the last
/// (`record` bytes a record; every record past the end of `held` differs); empty when none does.
pub(super) fn changed(held: &[u8], next: &[u8], record: usize) -> Range<usize> {
    let differs =
        |(i, new): (usize, &[u8])| held.get(i * record..i * record + new.len()) != Some(new);
    let mut records = next.chunks(record).enumerate();
    let Some((first, _)) = records.find(|&r| differs(r)) else {
        return 0..0;
    };
    let last = records.rfind(|&r| differs(r)).map_or(first, |(i, _)| i);
    first * record..((last + 1) * record).min(next.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` records of four bytes, record `i` all `i`.
    fn records(count: u8) -> Vec<u8> {
        (0..count).flat_map(|i| [i; 4]).collect()
    }

    #[test]
    fn the_same_records_write_nothing() {
        assert!(changed(&records(40), &records(40), 4).is_empty());
        assert!(changed(&[], &[], 4).is_empty());
    }

    #[test]
    fn one_changed_record_writes_that_record() {
        let mut next = records(40);
        next[4 * 17 + 2] = 99;
        assert_eq!(changed(&records(40), &next, 4), 68..72);
    }

    #[test]
    fn the_span_runs_from_the_first_changed_record_to_the_last() {
        let mut next = records(60);
        for i in [3, 9, 40] {
            next[4 * i + 3] = 200;
        }
        assert_eq!(changed(&records(60), &next, 4), 12..164);
    }

    #[test]
    fn records_past_the_held_ones_are_written_and_fewer_write_nothing_more() {
        assert_eq!(changed(&records(10), &records(14), 4), 40..56);
        assert!(changed(&records(14), &records(10), 4).is_empty());
        assert_eq!(changed(&[], &records(3), 4), 0..12);
    }
}
