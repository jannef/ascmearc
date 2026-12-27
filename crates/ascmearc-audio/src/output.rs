//! The host's handle on the desktop's output (docs/design/audio.md §2.3): what the game's
//! thread does for a sound, and nothing more. Each frame it forwards the frame's
//! [`Audio`]: the mixer's numbers, the sound set, and the stream
//! commands to the set-up thread's channel (which never blocks), and the levels and the plays
//! to the audio thread's command ring through the [`Feed`]. It reads the set-up thread's news
//! with `try_recv`: a device opened (a new mixer's ring, so the feed sends everything again) or
//! closed, and lines for the log. It renders nothing, holds no buffer, and frees none.
//!
//! A panic on the set-up thread is caught around its run: the thread ends with
//! [`News::Stopped`], as it does when the mixer panicked, and the host is told
//! [`InputEvent::AudioStopped`]; nothing starts again.
//!
//! At exit it asks the set-up thread to stop and waits for it one wake at the most; a set-up
//! thread that has not answered by then (a call into the system's audio that hangs) is left
//! behind, and the process ends without it.

use super::feed::Feed;
use super::mix::Command;
use super::setup::{Made, News, Setup, ToSetup, WAKE};
use super::system::System;
use ascmearc_engine::{Audio, BufferMaker, InputEvent, StreamMaker};
use rtrb::Producer;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A line for the host's log, and its level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Info(String),
    /// The sound has failed: the set-up thread's or the mixer's panic, and the sound stopped
    /// for the rest of the run. The panic's message is the panic hook's line, logged
    /// just before.
    Error(String),
}

/// The desktop's output, as the host holds it.
#[derive(Debug)]
pub struct Output {
    to_setup: Sender<ToSetup>,
    news: Receiver<News>,
    /// The open mixer's command ring; none while no device is open.
    commands: Option<Producer<Command>>,
    feed: Feed,
    thread: Option<JoinHandle<Made>>,
    /// How long the host waits for the set-up thread at exit: its wake.
    wake: Duration,
}

impl Output {
    /// Starts the set-up thread, `audio-setup`, on `system` with the game's buffer `maker` and
    /// its stream makers (each with the kind of piece it builds). It opens nothing until the
    /// first frame with the mixer's numbers.
    pub fn start<S: System>(
        system: S,
        maker: Box<dyn BufferMaker>,
        streams: Vec<(u16, Box<dyn StreamMaker>)>,
    ) -> Result<Output, String> {
        let (to_setup, inbox) = mpsc::channel();
        let (news_out, news) = mpsc::channel();
        let me = to_setup.clone();
        let stopped = news_out.clone();
        let run = move || Setup::new(system, maker, streams, inbox, me, news_out).run();
        let thread = std::thread::Builder::new()
            .name("audio-setup".into())
            .spawn(move || {
                // The panic's message and backtrace are the panic hook's (the client's log).
                catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
                    let line = "the audio set-up thread panicked".to_string();
                    let _ = stopped.send(News::Error(line));
                    let _ = stopped.send(News::Stopped);
                    Made::default()
                })
            })
            .map_err(|error| format!("no audio set-up thread: {error}"))?;
        Ok(Output {
            to_setup,
            news,
            commands: None,
            feed: Feed::new(),
            thread: Some(thread),
            wake: Duration::from_secs_f32(WAKE.1),
        })
    }

    /// Forwards a frame's sound. `focused` is whether the host's window has the focus.
    pub fn frame(&mut self, audio: &Audio, focused: bool) {
        if let Some(mix) = audio.mix {
            if mix.wake.is_finite() {
                self.wake = Duration::from_secs_f32(mix.wake.clamp(WAKE.0, WAKE.1));
            }
            let _ = self.to_setup.send(ToSetup::Mix(mix));
        }
        if let Some(sounds) = &audio.sounds {
            let _ = self.to_setup.send(ToSetup::Sounds(sounds.clone()));
        }
        // The stream commands go by the set-up thread, in order (docs/design/music.md §11.2):
        // forwarded, nothing more.
        if !audio.streams.is_empty() {
            let _ = self.to_setup.send(ToSetup::Streams(audio.streams.clone()));
        }
        match &mut self.commands {
            Some(commands) => self
                .feed
                .frame(audio, focused, |command| commands.push(command).is_ok()),
            // No mixer: the feed keeps the numbers for the next one, and the plays are dropped.
            None => self.feed.frame(audio, focused, |_| false),
        }
    }

    /// The set-up thread's news since the last call: a device opened or closed, or the sound
    /// stopped, as the client's input events; `log` gets each line for the log.
    pub fn news(&mut self, events: &mut Vec<InputEvent>, mut log: impl FnMut(Line)) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Opened {
                    rate,
                    channels,
                    commands,
                } => {
                    self.commands = Some(commands);
                    self.feed.reopened();
                    log(Line::Info(format!(
                        "audio device open: {rate} Hz, {channels} channel(s)"
                    )));
                    events.push(InputEvent::AudioOpened { rate });
                }
                News::Closed => {
                    self.commands = None;
                    log(Line::Info("audio device closed".into()));
                    events.push(InputEvent::AudioClosed);
                }
                News::Started { slot, piece, late } => {
                    events.push(InputEvent::AudioStarted { slot, piece, late });
                }
                News::Stopped => {
                    self.commands = None;
                    log(Line::Error(
                        "the sound has stopped for the rest of the run".into(),
                    ));
                    events.push(InputEvent::AudioStopped);
                }
                News::Log(line) => log(Line::Info(line)),
                News::Error(line) => log(Line::Error(line)),
            }
        }
    }

    /// Asks the set-up thread to stop and waits for it one wake at the most. `Some`: it
    /// stopped, and what its maker was asked for; `None`: it was left behind.
    pub fn stop(mut self) -> Option<Made> {
        self.stop_now()
    }

    fn stop_now(&mut self) -> Option<Made> {
        let thread = self.thread.take()?;
        let _ = self.to_setup.send(ToSetup::Stop);
        let until = Instant::now() + self.wake;
        while !thread.is_finished() {
            if Instant::now() >= until {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        thread.join().ok()
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.stop_now();
    }
}
