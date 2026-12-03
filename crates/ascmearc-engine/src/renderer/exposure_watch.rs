//! Whether the exposure eases (#2617): eye adaptation ([`exposure`](super::exposure)) is
//! smoothed on the GPU, frame to frame, so a picture can change with no frame changing what it
//! draws: after a flash, once its light is gone, the exposure eases back to 1 over a second or
//! so. A client that draws a still screen at a slower pace than a moving one needs to know
//! ([`InputEvent::ExposureEasing`](crate::frontend::InputEvent::ExposureEasing)).
//!
//! **Read back, never waited for.** After a frame drawn with bloom, its exposure (one texel) is
//! copied into a small buffer and mapped; a later step reads it once the GPU is done (the
//! desktop's non-waiting poll, the page's own promise) and sends the next. The exposure eases
//! while two readings in a row differ: held at its target, it is exactly that every frame
//! ([`exposure::step`](super::exposure::step) snaps to it), whether 1 or a steady dip under
//! something bright that stays. A reading is a frame or two late, which the flash's own frames
//! cover: they move anyway.

use super::gpu::Gpu;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

/// One texel of the exposure's format (`Rgba32Float`): the exposure is its first channel.
const TEXEL: u64 = 16;

const MAPPED: u8 = 1;
const FAILED: u8 = 2;

/// The exposure's readings, and whether they last said it eased.
#[derive(Debug)]
pub(super) struct ExposureWatch {
    buffer: wgpu::Buffer,
    read: Read,
    /// Set by the map's callback: [`MAPPED`] once the buffer can be read, [`FAILED`] if it
    /// cannot.
    mapped: Arc<AtomicU8>,
    /// The last reading, if the one before it was of a frame with bloom.
    last: Option<f32>,
    /// Whether the exposure eased, as last told.
    easing: bool,
}

/// Where the buffer is in its round.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    /// Free: the next frame drawn with bloom copies its exposure in.
    Free,
    /// A copy is in a frame not yet submitted.
    Copied,
    /// Submitted and asked to be mapped.
    Mapping,
}

impl ExposureWatch {
    pub(super) fn new(gpu: &Gpu) -> Self {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure readback"),
            size: TEXEL,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            read: Read::Free,
            mapped: Arc::default(),
            last: None,
            easing: false,
        }
    }

    /// A frame drawn with bloom: copies `exposure`, its exposure after the frame's step, if no
    /// reading is out. Into the frame's own `encoder`, before it is submitted.
    pub(super) fn copy(&mut self, encoder: &mut wgpu::CommandEncoder, exposure: &wgpu::Texture) {
        if self.read != Read::Free {
            return;
        }
        encoder.copy_texture_to_buffer(
            exposure.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout::default(),
            },
            exposure.size(),
        );
        self.read = Read::Copied;
    }

    /// The frame was submitted: its copy, if it had one, is asked to be mapped.
    pub(super) fn submitted(&mut self) {
        if self.read != Read::Copied {
            return;
        }
        let mapped = self.mapped.clone();
        self.buffer
            .map_async(wgpu::MapMode::Read, .., move |result| {
                let done = if result.is_ok() { MAPPED } else { FAILED };
                mapped.store(done, Ordering::Release);
            });
        self.read = Read::Mapping;
    }

    /// Whether the exposure eases, when that changed since it was last told: a host asks once a
    /// tick, `bloom` whether the last frame taken has it (without, there is no exposure, and
    /// the readings start anew). Nothing waits: a reading not yet done is read in a later step.
    pub(super) fn step(&mut self, gpu: &Gpu, bloom: bool) -> Option<bool> {
        if !bloom {
            self.last = None;
        }
        if self.read != Read::Mapping {
            return self.tell(self.easing && bloom);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        #[cfg(target_arch = "wasm32")]
        let _ = gpu;
        let reading = match self.mapped.swap(0, Ordering::Acquire) {
            MAPPED => {
                let reading = (self.buffer.get_mapped_range(..).ok())
                    .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
                self.buffer.unmap();
                reading
            }
            // Not mapped: nothing to unmap.
            FAILED => None,
            _ => return self.tell(self.easing && bloom),
        };
        self.read = Read::Free;
        let reading = reading.filter(|_| bloom);
        let eased = matches!((self.last, reading), (Some(last), Some(now)) if last != now);
        self.last = reading;
        self.tell(eased)
    }

    fn tell(&mut self, easing: bool) -> Option<bool> {
        (easing != self.easing).then(|| {
            self.easing = easing;
            easing
        })
    }
}
