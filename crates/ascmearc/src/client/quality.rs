//! The graphics quality picked for the machine: a step of [`Client::frame`], on the host's
//! [`InputEvent::Gpu`](crate::frontend::InputEvent::Gpu) and
//! [`InputEvent::FillMeasured`](crate::frontend::InputEvent::FillMeasured)
//! (`settings/graphics_quality.rs` has the rules; `docs/dev/settings.md`, "The graphics quality").

use super::Client;
use crate::frontend::GpuInfo;
use crate::settings::graphics_quality::{self, OnGpu};
use crate::settings::{GraphicsQuality, QualitySource};

/// The view's size the quality is picked for when the host has not said its surface's.
const VIEW_PX: f32 = 1920.0 * 1080.0;

/// What the client knows of the host's GPU, and whether it asked for a measure.
#[derive(Debug, Default)]
pub(super) struct Machine {
    gpu: Option<GpuInfo>,
    /// A measure is asked for in this frame (`Frame::measure_fill`).
    pub(super) ask: bool,
    /// A measure was asked for and has not come back.
    measuring: bool,
}

impl Machine {
    /// A measure was asked for and has not come back: the host steps it once a tick.
    pub(super) fn measuring(&self) -> bool {
        self.measuring
    }
}

impl Client {
    /// Picks the graphics quality for the GPU the host `named` this frame, or by the fill it
    /// `measured`. Only where the settings are kept, and never in a capture or a replay: their
    /// pictures are the settings file's, not the machine's.
    pub(super) fn pick_quality(&mut self, named: Option<&GpuInfo>, measured: Option<Option<f32>>) {
        if !self.settings_store.stores() || self.args.headless() || self.args.replay.is_some() {
            return;
        }
        if let Some(gpu) = named {
            self.machine.gpu = Some(gpu.clone());
            match graphics_quality::on_gpu(&self.settings.quality_source, gpu) {
                OnGpu::Keep => {}
                OnGpu::Set(quality, source) => {
                    let kind = gpu.kind;
                    tracing::info!("graphics quality {}, for a {kind:?} GPU", quality.name());
                    self.set_quality(quality, source);
                }
                OnGpu::Measure => {
                    self.machine.ask = true;
                    self.machine.measuring = true;
                    if self.settings.graphics_quality != GraphicsQuality::Medium {
                        self.settings.graphics_quality = GraphicsQuality::Medium;
                    }
                }
            }
        }
        if let Some(measured) = measured
            && std::mem::take(&mut self.machine.measuring)
            && self.settings.quality_source != QualitySource::Player
        {
            let adapter = self.machine.gpu.as_ref().map_or("", |gpu| &gpu.name);
            let view = self
                .surface
                .map_or(VIEW_PX, |s| (s.size.x * s.size.y) as f32);
            let limits = self.content.0.particles().limits();
            let (quality, source) = graphics_quality::on_measured(limits, adapter, measured, view);
            let ns = measured.map_or("none".to_string(), |ns| format!("{ns} ns a pixel"));
            tracing::info!(
                "graphics quality {}, by the GPU's fill ({ns})",
                quality.name()
            );
            self.set_quality(quality, source);
        }
    }

    fn set_quality(&mut self, quality: GraphicsQuality, source: QualitySource) {
        let settings = &mut self.settings;
        settings.graphics_quality = quality;
        settings.quality_source = source;
    }
}
