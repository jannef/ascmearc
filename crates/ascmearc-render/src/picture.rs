//! The kept picture ([`Frame::keep`](ascmearc_engine::Frame::keep), `picture.wgsl`): the scene
//! copied from the screen under the frosts and the UI, which later frames burn away over their own.
//! There is none until a frame asks for one, and it is freed by the first frame that shows none.

use super::bloom::{texture, view};
use super::bytes;
use super::gpu::Gpu;
use super::pipelines::{HDR_FORMAT, Pipelines};
use super::store::{Texels, Uniform};
use ascmearc_engine::Picture;
use wgpu::{BindGroup, TextureFormat};

#[derive(Debug)]
pub(super) struct Kept {
    /// The picture, its colours linear, its alpha the glyphs' ink.
    pub texture: wgpu::Texture,
    params: Uniform,
    field: Texels,
    /// `None` until a frame shows the picture.
    pub group: Option<BindGroup>,
}

impl Kept {
    /// Room for a picture of `size`, black until it is copied.
    pub(super) fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let packed = bytes::picture(&Default::default());
        let copied = wgpu::TextureUsages::COPY_DST;
        Self {
            texture: texture(gpu, "kept picture", size, HDR_FORMAT, copied),
            params: Uniform::new(&gpu.device, "picture", &packed),
            field: Texels::new(&gpu.device, "picture field", TextureFormat::Rgba32Float),
            group: None,
        }
    }

    pub(super) fn take(
        &mut self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        sampler: &wgpu::Sampler,
        picture: &mut Picture,
    ) {
        self.params.write(gpu, &bytes::picture(&picture.params));
        let field = picture.field.take();
        let made = field.is_some_and(|f| self.field.set(gpu, f.size, &f.texels));
        if made || self.group.is_none() {
            let picture = view(&self.texture);
            let resources = [
                self.params.binding(),
                wgpu::BindingResource::TextureView(&picture),
                wgpu::BindingResource::Sampler(sampler),
                super::view(&self.field),
            ];
            let layout = &pipelines.picture_layout;
            self.group = Some(super::group(&gpu.device, layout, &resources));
        }
    }
}
