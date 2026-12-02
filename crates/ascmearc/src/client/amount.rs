//! The particle amount picked for the machine: a step of [`Client::frame`], on the host's
//! [`InputEvent::Gpu`](crate::frontend::InputEvent::Gpu) and
//! [`InputEvent::FillMeasured`](crate::frontend::InputEvent::FillMeasured)
//! (`settings/particle_amount.rs` has the rules; `docs/dev/settings.md`, "The particle amount").

use super::Client;
use crate::frontend::GpuInfo;
use crate::settings::particle_amount::{self, OnGpu};
use crate::settings::{AmountSource, ParticleAmount};

/// The view's size the amount is picked for when the host has not said its surface's.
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
    /// Picks the particle amount for the GPU the host `named` this frame, or by the fill it
    /// `measured`. Only where the settings are kept, and never in a capture or a replay: their
    /// pictures are the settings file's, not the machine's.
    pub(super) fn pick_amount(&mut self, named: Option<&GpuInfo>, measured: Option<Option<f32>>) {
        if !self.settings_store.stores() || self.args.headless() || self.args.replay.is_some() {
            return;
        }
        if let Some(gpu) = named {
            self.machine.gpu = Some(gpu.clone());
            match particle_amount::on_gpu(&self.settings.particle_source, gpu) {
                OnGpu::Keep => {}
                OnGpu::Set(amount, source) => {
                    let kind = gpu.kind;
                    tracing::info!("particle amount {}, for a {kind:?} GPU", amount.name());
                    self.set_amount(amount, source);
                }
                OnGpu::Measure => {
                    self.machine.ask = true;
                    self.machine.measuring = true;
                    if self.settings.particle_amount != ParticleAmount::Medium {
                        self.settings.particle_amount = ParticleAmount::Medium;
                    }
                }
            }
        }
        if let Some(measured) = measured
            && std::mem::take(&mut self.machine.measuring)
            && self.settings.particle_source != AmountSource::Player
        {
            let adapter = self.machine.gpu.as_ref().map_or("", |gpu| &gpu.name);
            let view = self
                .surface
                .map_or(VIEW_PX, |s| (s.size.x * s.size.y) as f32);
            let limits = self.content.0.particles().limits();
            let (amount, source) = particle_amount::on_measured(limits, adapter, measured, view);
            let ns = measured.map_or("none".to_string(), |ns| format!("{ns} ns a pixel"));
            tracing::info!(
                "particle amount {}, by the GPU's fill ({ns})",
                amount.name()
            );
            self.set_amount(amount, source);
        }
    }

    fn set_amount(&mut self, amount: ParticleAmount, source: AmountSource) {
        let settings = &mut self.settings;
        settings.particle_amount = amount;
        settings.particle_source = source;
    }
}
