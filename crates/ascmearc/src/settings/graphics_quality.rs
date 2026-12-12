//! The graphics quality (`graphics_quality` in the settings file) and how the game picks it
//! before the player has (`docs/dev/settings.md`, "The graphics quality"; #2539).
//!
//! It is what the graphics may cost the GPU: the particles read it for their budgets (the
//! frame's budgets scaled, `then` chains cut at its depth; `render/particle_budget.rs`), and any
//! other cost may read it too. Until the player chooses one, the game picks it when the host
//! names its GPU ([`on_gpu`]): a discrete GPU gets Max, a software one Low, and any other is
//! measured by the host ([`Frame::measure_fill`](crate::frontend::Frame::measure_fill)), the
//! measure deciding ([`on_measured`]). The pick is kept with the adapter's name and the
//! measure's version (`[quality_detect]`), and made again only when either changes; the
//! player's choice is never overwritten.

use crate::frontend::{FILL_PROBE, GpuInfo, GpuKind};
use crate::ui::text::{UiText, settings_screen as T};
pub use ascmearc_core::content::GraphicsQuality;
use ascmearc_core::content::ParticleLimits;

/// Where the graphics quality came from.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum QualitySource {
    /// Nobody has chosen: the settings file has no `graphics_quality`. The game picks one when
    /// the host names its GPU, and keeps it then.
    #[default]
    Unchosen,
    /// The player chose it in the settings screen: the game never changes it.
    Player,
    /// The game picked it.
    Detected(Detected),
}

/// What the game picked the quality for (`[quality_detect]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Detected {
    /// The adapter's name, as the host said it.
    pub adapter: String,
    /// The version of the host's measure ([`FILL_PROBE`]).
    pub probe: u32,
    /// The measure, in nanoseconds a pixel; `None` for an adapter picked by its kind alone.
    pub ns_per_px: Option<f32>,
}

/// The quality's name in the settings screen.
pub fn label(quality: GraphicsQuality) -> UiText {
    match quality {
        GraphicsQuality::Low => T::GRAPHICS_QUALITY_LOW,
        GraphicsQuality::Medium => T::GRAPHICS_QUALITY_MEDIUM,
        GraphicsQuality::Max => T::GRAPHICS_QUALITY_MAX,
    }
}

/// The quality after `quality` (before it, `back`), wrapping: the settings row's step.
pub fn next(quality: GraphicsQuality, back: bool) -> GraphicsQuality {
    let all = GraphicsQuality::ALL;
    let at = all.iter().position(|q| *q == quality).unwrap_or(0);
    let n = all.len();
    all[if back { (at + n - 1) % n } else { (at + 1) % n }]
}

/// What the game does about the quality when the host names its GPU.
#[derive(Clone, Debug, PartialEq)]
pub enum OnGpu {
    /// Nothing: the player chose, or the game picked it for this adapter already.
    Keep,
    /// This quality, picked by the adapter's kind.
    Set(GraphicsQuality, QualitySource),
    /// Ask the host to measure, with Medium meanwhile.
    Measure,
}

/// What the game does when the host names its GPU (`InputEvent::Gpu`) and the quality came from
/// `source`: nothing if the player chose it or it was picked for this adapter (by a measure of
/// this version, or by the adapter's kind); else a discrete GPU gets Max with no measure (any
/// from the last ten years far exceeds what Max needs), a software one Low, and any other
/// (integrated, every Apple Silicon Mac, a browser's) is measured.
pub fn on_gpu(source: &QualitySource, gpu: &GpuInfo) -> OnGpu {
    match source {
        QualitySource::Player => return OnGpu::Keep,
        QualitySource::Detected(d)
            if d.adapter == gpu.name && (d.ns_per_px.is_none() || d.probe == FILL_PROBE) =>
        {
            return OnGpu::Keep;
        }
        _ => {}
    }
    let picked = |quality| {
        let detected = Detected {
            adapter: gpu.name.clone(),
            probe: FILL_PROBE,
            ns_per_px: None,
        };
        OnGpu::Set(quality, QualitySource::Detected(detected))
    };
    match gpu.kind {
        GpuKind::Discrete => picked(GraphicsQuality::Max),
        GpuKind::Cpu => picked(GraphicsQuality::Low),
        GpuKind::Integrated | GpuKind::Other => OnGpu::Measure,
    }
}

/// The quality, and where it came from, for the host's answer `measured` on the adapter named
/// `adapter`, with a view of `view_px` pixels: a measure picks the highest quality whose fill
/// budget it draws in time ([`ParticleLimits::quality_for`]) and is kept; no measure is Medium,
/// kept as nobody's choice, so the next launch measures again.
pub fn on_measured(
    limits: &ParticleLimits,
    adapter: &str,
    measured: Option<f32>,
    view_px: f32,
) -> (GraphicsQuality, QualitySource) {
    match measured.filter(|ns| ns.is_finite() && *ns > 0.0) {
        Some(ns) => {
            let detected = Detected {
                adapter: adapter.to_string(),
                probe: FILL_PROBE,
                ns_per_px: Some(ns),
            };
            let quality = limits.quality_for(ns, view_px);
            (quality, QualitySource::Detected(detected))
        }
        None => (GraphicsQuality::Medium, QualitySource::Unchosen),
    }
}

/// Reads `[quality_detect]` of the settings file.
pub(super) fn read_detected(value: &toml::Value) -> Option<Detected> {
    let table = value.as_table()?;
    let adapter = table.get("adapter")?.as_str()?.to_string();
    let probe = u32::try_from(table.get("probe")?.as_integer()?).ok()?;
    let ns_per_px = match table.get("ns_per_px") {
        Some(ns) => Some(ns.as_float()? as f32),
        None => None,
    };
    Some(Detected {
        adapter,
        probe,
        ns_per_px,
    })
}

/// `[quality_detect]` as the settings file writes it.
#[derive(serde::Serialize)]
pub(super) struct DetectedOut<'a> {
    adapter: &'a str,
    probe: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    ns_per_px: Option<f32>,
}

impl<'a> DetectedOut<'a> {
    pub(super) fn of(source: &'a QualitySource) -> Option<Self> {
        match source {
            QualitySource::Detected(d) => Some(Self {
                adapter: &d.adapter,
                probe: d.probe,
                ns_per_px: d.ns_per_px,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(name: &str, kind: GpuKind) -> GpuInfo {
        GpuInfo {
            name: name.into(),
            kind,
            ..GpuInfo::default()
        }
    }

    fn detected(adapter: &str, probe: u32, ns_per_px: Option<f32>) -> QualitySource {
        QualitySource::Detected(Detected {
            adapter: adapter.into(),
            probe,
            ns_per_px,
        })
    }

    #[test]
    fn a_discrete_gpu_gets_max_a_software_one_low_and_any_other_is_measured() {
        let unchosen = QualitySource::Unchosen;
        let card = gpu("Radeon", GpuKind::Discrete);
        let picked = |quality, name| OnGpu::Set(quality, detected(name, FILL_PROBE, None));
        assert_eq!(
            on_gpu(&unchosen, &card),
            picked(GraphicsQuality::Max, "Radeon")
        );
        let lavapipe = gpu("llvmpipe", GpuKind::Cpu);
        let low = picked(GraphicsQuality::Low, "llvmpipe");
        assert_eq!(on_gpu(&unchosen, &lavapipe), low);
        for kind in [GpuKind::Integrated, GpuKind::Other] {
            assert_eq!(on_gpu(&unchosen, &gpu("Apple M5", kind)), OnGpu::Measure);
        }
    }

    #[test]
    fn the_players_choice_is_never_changed_and_a_pick_is_made_again_only_for_a_new_adapter_or_measure()
     {
        let mac = gpu("Apple M5", GpuKind::Integrated);
        assert_eq!(on_gpu(&QualitySource::Player, &mac), OnGpu::Keep);
        let card = gpu("Radeon", GpuKind::Discrete);
        assert_eq!(on_gpu(&QualitySource::Player, &card), OnGpu::Keep);
        // Picked for this adapter by this measure: kept.
        let measured = detected("Apple M5", FILL_PROBE, Some(0.02));
        assert_eq!(on_gpu(&measured, &mac), OnGpu::Keep);
        // Another adapter, or an older measure: picked again.
        assert_eq!(
            on_gpu(&measured, &gpu("Apple M6", GpuKind::Integrated)),
            OnGpu::Measure
        );
        let old = detected("Apple M5", FILL_PROBE - 1, Some(0.02));
        assert_eq!(on_gpu(&old, &mac), OnGpu::Measure);
        // A pick by the kind alone needs no measure of any version.
        let by_kind = detected("Radeon", FILL_PROBE - 1, None);
        assert_eq!(on_gpu(&by_kind, &card), OnGpu::Keep);
    }

    #[test]
    fn a_measure_picks_the_amount_and_none_is_medium_measured_again_next_time() {
        let limits = ParticleLimits::default();
        let view = 1920.0 * 1080.0;
        let (quality, source) = on_measured(&limits, "Apple M5", Some(0.02), view);
        assert_eq!(quality, GraphicsQuality::Max);
        assert_eq!(source, detected("Apple M5", FILL_PROBE, Some(0.02)));
        let (quality, _) = on_measured(&limits, "Intel UHD", Some(0.3), view);
        assert_eq!(quality, GraphicsQuality::Medium);
        let (quality, _) = on_measured(&limits, "Slow", Some(5.0), view);
        assert_eq!(quality, GraphicsQuality::Low);
        for none in [None, Some(0.0), Some(f32::NAN)] {
            let failed = on_measured(&limits, "Apple M5", none, view);
            assert_eq!(failed, (GraphicsQuality::Medium, QualitySource::Unchosen));
        }
    }
}
