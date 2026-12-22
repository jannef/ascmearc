//! The graphics quality and the multisampling picked for the machine: a step of
//! [`Client::frame`], on the host's [`InputEvent::Gpu`](crate::frontend::InputEvent::Gpu) and
//! [`InputEvent::FillMeasured`](crate::frontend::InputEvent::FillMeasured)
//! (`settings/graphics_quality.rs` and `settings/multisampling.rs` have the rules;
//! `docs/dev/settings.md`, "The graphics quality" and "Multisampling").

use super::Client;
use crate::frontend::{GpuInfo, Multisampling};
use crate::settings::graphics_quality::{self, OnGpu};
use crate::settings::multisampling;
use crate::settings::{GraphicsQuality, QualitySource};

/// The view's size the quality is picked for when the host has not said its surface's.
const VIEW_PX: f32 = 1920.0 * 1080.0;

/// What the client knows of the host's GPU, and whether it asked for a measure.
#[derive(Debug, Default)]
pub(super) struct Machine {
    gpu: Option<GpuInfo>,
    /// A measure is asked for in this frame (`Frame::measure_fill`).
    pub(super) ask: bool,
    /// A measure was asked for and has not come back, for the graphics quality, the
    /// multisampling, or both.
    measuring: Waiting,
}

/// The settings a measure is waiting for.
#[derive(Clone, Copy, Debug, Default)]
struct Waiting {
    quality: bool,
    multisampling: bool,
}

impl Machine {
    /// A measure was asked for and has not come back: the host steps it once a tick.
    pub(super) fn measuring(&self) -> bool {
        self.measuring.quality || self.measuring.multisampling
    }

    /// The multisampling the host's adapter offers: every one until it has said.
    fn offered(&self) -> &[Multisampling] {
        multisampling::offered(self.gpu.as_ref().map_or(&[], |gpu| &gpu.multisampling))
    }
}

impl Client {
    /// Picks the graphics quality and the multisampling for the GPU the host `named` this
    /// frame, or by the fill it `measured`, each by the same rules and each kept apart: one
    /// the player chose stays, the other is still picked. Only where the settings are kept,
    /// and never in a capture or a replay: their pictures are the settings file's, not the
    /// machine's.
    pub(super) fn pick_quality(&mut self, named: Option<&GpuInfo>, measured: Option<Option<f32>>) {
        if let Some(gpu) = named {
            self.screens.offer(&gpu.multisampling);
        }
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
                    self.measure();
                    self.machine.measuring.quality = true;
                    if self.settings.graphics_quality != GraphicsQuality::Medium {
                        self.settings.graphics_quality = GraphicsQuality::Medium;
                    }
                }
            }
            match graphics_quality::on_gpu(&self.settings.multisampling_source, gpu) {
                OnGpu::Keep => {}
                OnGpu::Set(quality, source) => self.set_multisampling(quality, source),
                OnGpu::Measure => {
                    // Four meanwhile: the measure is of the particles as drawn at it.
                    self.measure();
                    self.machine.measuring.multisampling = true;
                    let four = Multisampling::Four.within(self.machine.offered());
                    if self.settings.multisampling != four {
                        self.settings.multisampling = four;
                    }
                }
            }
        }
        if let Some(measured) = measured
            && self.machine.measuring()
        {
            let waiting = std::mem::take(&mut self.machine.measuring);
            let adapter = self.machine.gpu.as_ref().map_or("", |gpu| &gpu.name);
            let view = self
                .surface
                .map_or(VIEW_PX, |s| (s.size.x * s.size.y) as f32);
            let limits = self.content.0.particles().limits();
            let (quality, source) = graphics_quality::on_measured(limits, adapter, measured, view);
            let ns = measured.map_or("none".to_string(), |ns| format!("{ns} ns a pixel"));
            if waiting.quality && self.settings.quality_source != QualitySource::Player {
                tracing::info!(
                    "graphics quality {}, by the GPU's fill ({ns})",
                    quality.name()
                );
                self.set_quality(quality, source.clone());
            }
            if waiting.multisampling && self.settings.multisampling_source != QualitySource::Player
            {
                self.set_multisampling(quality, source);
            }
        }
    }

    /// Picks both again once Reset has made them nobody's choice: only that leaves Max unchosen
    /// on a GPU the host has named (`pick_quality` picks at once, or plays Medium meanwhile).
    pub(super) fn pick_after_reset(&mut self) {
        let settings = &self.settings;
        if settings.quality_source == QualitySource::Unchosen
            && settings.graphics_quality == GraphicsQuality::Max
            && let Some(gpu) = self.machine.gpu.clone()
        {
            self.pick_quality(Some(&gpu), None);
        }
    }

    /// Asks the host to measure its GPU in this frame.
    fn measure(&mut self) {
        self.machine.ask = true;
    }

    fn set_quality(&mut self, quality: GraphicsQuality, source: QualitySource) {
        let settings = &mut self.settings;
        settings.graphics_quality = quality;
        settings.quality_source = source;
    }

    /// The multisampling for the graphics quality detected, of what the adapter offers.
    fn set_multisampling(&mut self, quality: GraphicsQuality, source: QualitySource) {
        let picked = multisampling::for_quality(quality).within(self.machine.offered());
        tracing::info!(
            "multisampling {}, with the graphics quality {}",
            multisampling::id(picked),
            quality.name()
        );
        let settings = &mut self.settings;
        settings.multisampling = picked;
        settings.multisampling_source = source;
    }
}
