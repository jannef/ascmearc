//! The desktop's devices (docs/design/audio.md §6.5): cpal's default host (CoreAudio, WASAPI,
//! ALSA and through it PipeWire and PulseAudio) as a [`System`] for the set-up thread.
//!
//! - **The configuration is the system's default output configuration**: its rate, its
//!   channel count, its sample format (converted in the callback). No rate is asked for, and
//!   there is no resampler, unless the default's rate is outside the mixer's `RATES`: then the
//!   listed configuration nearest inside ([`nearest`]).
//! - **The block is about 5 ms** ([`block_frames`]) where the backend reports a range to choose
//!   from; else the backend's own. If a stream with the chosen block cannot be built, the next
//!   one takes the backend's own.
//! - **Where the speakers are** comes from the system where it says ([`positions`]).
//! - **Noticing a change**: the stream's error callback tells the set-up thread for every error
//!   that leaves the stream unusable or elsewhere (a device lost, a configuration invalidated,
//!   CoreAudio's default output rerouted under the stream); an underrun and a refused real-time
//!   priority are not changes. The default device's name and default configuration are asked
//!   for at each wake ([`System::default_output`]); on ALSA the name alone, since asking for a
//!   configuration opens the device.

pub mod positions;
#[cfg(test)]
mod positions_tests;

use super::callback::Callback;
use super::mix::RATES;
use super::system::{Config, Default, Listed, OnError, System, block_frames, nearest};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig,
    SupportedBufferSize, SupportedStreamConfig,
};

/// cpal's default host as the set-up thread's system.
pub struct Cpal {
    host: cpal::Host,
    /// The device and configuration [`System::config`] chose, for [`System::open`].
    chosen: Option<(cpal::Device, SupportedStreamConfig)>,
    /// A stream with the chosen block could not be built: the backend's own block from now on.
    own_block: bool,
    /// See [`Cpal::telling`].
    delay: Option<Arc<AtomicU64>>,
}

impl std::fmt::Debug for Cpal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cpal")
            .field("host", &self.host.id())
            .field("own_block", &self.own_block)
            .finish_non_exhaustive()
    }
}

impl Cpal {
    pub fn new() -> Cpal {
        Cpal {
            host: cpal::default_host(),
            chosen: None,
            own_block: false,
            delay: None,
        }
    }

    /// One that writes into `delay`, at each block, the nanoseconds until the block is heard as the device
    /// reckons them: for who shows what is heard.
    pub fn telling(delay: Arc<AtomicU64>) -> Cpal {
        Cpal {
            delay: Some(delay),
            ..Cpal::new()
        }
    }
}

impl std::default::Default for Cpal {
    fn default() -> Cpal {
        Cpal::new()
    }
}

/// Whether asking for a configuration opens the device (ALSA's backends).
const CONFIG_OPENS: bool = cfg!(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd"
));

fn name(device: &cpal::Device) -> String {
    match device.id() {
        Ok(id) => id.to_string(),
        Err(_) => device.to_string(),
    }
}

impl System for Cpal {
    type Stream = cpal::Stream;

    fn default_output(&mut self, open: bool) -> Option<Default> {
        let device = self.host.default_output_device()?;
        let config = if open && CONFIG_OPENS {
            None
        } else {
            (device.default_output_config().ok()).map(|config| Config {
                rate: config.sample_rate(),
                channels: config.channels(),
                positions: None,
            })
        };
        Some(Default {
            name: name(&device),
            config,
        })
    }

    fn config(&mut self) -> Result<(String, Config), String> {
        let device = (self.host.default_output_device()).ok_or("no audio output device")?;
        let default = (device.default_output_config())
            .map_err(|error| format!("the default output has no configuration: {error}"))?;
        let (rate, channels) = (default.sample_rate(), default.channels());
        let supported = if (RATES.0..=RATES.1).contains(&rate) {
            default
        } else {
            let ranges: Vec<_> = (device.supported_output_configs())
                .map_err(|error| format!("the output lists no configurations: {error}"))?
                .collect();
            let listed: Vec<Listed> = (ranges.iter())
                .map(|range| Listed {
                    channels: range.channels(),
                    min: range.min_sample_rate(),
                    max: range.max_sample_rate(),
                })
                .collect();
            let (rate, channels) = nearest(rate, channels, &listed).ok_or(format!(
                "the output's rate is {rate} Hz, and it lists none from {} to {} Hz",
                RATES.0, RATES.1
            ))?;
            (ranges.into_iter())
                .filter(|range| range.channels() == channels && range.contains_rate(rate))
                .max_by_key(|range| range.sample_format() == SampleFormat::F32)
                .map(|range| range.with_sample_rate(rate))
                .ok_or("the output's listed configuration went away")?
        };
        let channels = supported.channels();
        let positions = (positions::of_default_output())
            .filter(|positions| positions.len() == usize::from(channels));
        let config = Config {
            rate: supported.sample_rate(),
            channels,
            positions,
        };
        let found = name(&device);
        self.chosen = Some((device, supported));
        Ok((found, config))
    }

    fn open(
        &mut self,
        config: &Config,
        callback: Callback,
        error: OnError,
    ) -> Result<cpal::Stream, String> {
        let (device, supported) = (self.chosen.take()).ok_or("no configuration was chosen")?;
        let buffer_size = match supported.buffer_size() {
            SupportedBufferSize::Range { min, max } if !self.own_block => {
                BufferSize::Fixed(block_frames(config.rate).clamp(*min, *max))
            }
            _ => BufferSize::Default,
        };
        let stream_config = StreamConfig {
            channels: config.channels,
            sample_rate: config.rate,
            buffer_size,
        };
        let delay = self.delay.clone();
        let built = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, stream_config, (callback, delay), error),
            SampleFormat::F64 => build::<f64>(&device, stream_config, (callback, delay), error),
            SampleFormat::I8 => build::<i8>(&device, stream_config, (callback, delay), error),
            SampleFormat::I16 => build::<i16>(&device, stream_config, (callback, delay), error),
            SampleFormat::I24 => {
                build::<cpal::I24>(&device, stream_config, (callback, delay), error)
            }
            SampleFormat::I32 => build::<i32>(&device, stream_config, (callback, delay), error),
            SampleFormat::U8 => build::<u8>(&device, stream_config, (callback, delay), error),
            SampleFormat::U16 => build::<u16>(&device, stream_config, (callback, delay), error),
            SampleFormat::U32 => build::<u32>(&device, stream_config, (callback, delay), error),
            other => return Err(format!("the output's sample format {other} is not played")),
        };
        let stream = built.map_err(|error| {
            if matches!(buffer_size, BufferSize::Fixed(_)) {
                self.own_block = true;
            }
            format!("the output could not be opened: {error}")
        })?;
        stream
            .play()
            .map_err(|error| format!("the output could not be started: {error}"))?;
        Ok(stream)
    }
}

/// A stream of samples `T`, each converted from the mixer's `f32`.
fn build<T: SizedSample + FromSample<f32> + Send + 'static>(
    device: &cpal::Device,
    config: StreamConfig,
    (mut callback, delay): (Callback, Option<Arc<AtomicU64>>),
    mut error: OnError,
) -> Result<cpal::Stream, cpal::Error> {
    let on_error = move |problem: cpal::Error| {
        if !matches!(problem.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
            error();
        }
    };
    let tell = move |info: &cpal::OutputCallbackInfo| {
        if let Some(delay) = &delay {
            let at = info.timestamp();
            let until = at.playback.duration_since(at.callback);
            delay.store(until.as_nanos() as u64, Ordering::Relaxed);
        }
    };
    if T::FORMAT == SampleFormat::F32 {
        // The mixer's own samples: no scratch, no conversion.
        device.build_output_stream::<f32, _, _>(
            config,
            move |data: &mut [f32], info| {
                tell(info);
                callback.fill(data);
            },
            on_error,
            None,
        )
    } else {
        device.build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], info| {
                tell(info);
                callback.fill_with(data, T::from_sample);
            },
            on_error,
            None,
        )
    }
}
