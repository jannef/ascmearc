//! What a client with no window saves (`docs/dev/cli.md`): `--capture`'s one picture, or
//! `--clip`'s frames, for which it also keeps the visual clock: exactly 1/fps seconds a frame
//! from 0, whatever time the host says passed, so the same clip comes out every run.

use crate::cli::Args;
use crate::frontend::CaptureRequest;
use std::path::PathBuf;

/// What is saved, and when.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Capture {
    /// `--capture`: the file, and the frame (counted from 1) whose picture goes into it.
    Shot { path: PathBuf, after: u32 },
    /// `--clip`.
    Clip(Clip),
}

/// `--clip`: frames `first..first + count` of a clock stepped at `fps`, saved in `dir`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Clip {
    dir: PathBuf,
    fps: u32,
    first: u32,
    count: u32,
}

impl Capture {
    /// What the command line asks to save, if anything.
    pub(crate) fn from_args(args: &Args) -> Option<Self> {
        if let Some(dir) = &args.clip {
            let fps = args.clip_fps.max(1);
            let frames = |seconds: f32| (seconds.max(0.0) * fps as f32).round() as u32;
            let first = frames(args.clip_from);
            let count = frames(args.clip_to).saturating_sub(first).max(1);
            let dir = dir.clone();
            return Some(Self::Clip(Clip {
                dir,
                fps,
                first,
                count,
            }));
        }
        let path = args.capture.clone()?;
        let after = args.capture_after_frames;
        Some(Self::Shot { path, after })
    }

    /// How far visual time steps in frame `frame` (counted from 0) from `seconds`, when the host
    /// says `dt` passed: a clip's frame `n` is at exactly `n / fps`.
    pub(crate) fn step(&self, frame: u32, seconds: f32, dt: f32) -> f32 {
        match self {
            Self::Shot { .. } => dt,
            Self::Clip(clip) => frame as f32 / clip.fps as f32 - seconds,
        }
    }

    /// The picture frame `frame` (counted from 0) asks for, if any.
    pub(crate) fn request(&self, frame: u32) -> Option<CaptureRequest> {
        match self {
            Self::Shot { path, after } => (frame + 1 >= *after).then(|| CaptureRequest {
                path: path.clone(),
                last: true,
            }),
            Self::Clip(clip) => {
                let index = frame.checked_sub(clip.first).filter(|i| *i < clip.count)?;
                Some(CaptureRequest {
                    path: clip.dir.join(format!("frame-{index:04}.png")),
                    last: index + 1 == clip.count,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn capture(flags: &[&str]) -> Capture {
        let args = Args::parse_from(["ascmearc"].iter().chain(flags));
        Capture::from_args(&args).expect("a capture")
    }

    #[test]
    fn a_clip_saves_its_seconds_times_fps_frames_the_last_one_last() {
        let clip = capture(&["--clip", "out", "--clip-from", "0.5", "--clip-to", "1.5"]);
        let asked: Vec<_> = (0..100).filter_map(|n| clip.request(n)).collect();
        assert_eq!(asked.len(), 30, "(1.5 - 0.5) s at 30 frames a second");
        assert_eq!(asked[0].path, PathBuf::from("out/frame-0000.png"));
        assert_eq!(asked[29].path, PathBuf::from("out/frame-0029.png"));
        let last: Vec<bool> = asked.iter().map(|r| r.last).collect();
        assert_eq!(last.iter().filter(|l| **l).count(), 1);
        assert!(last[29]);
        // The first frame saved is the one at 0.5 s.
        assert!(clip.request(14).is_none() && clip.request(15).is_some());
        // An empty window still saves one frame.
        let one = capture(&["--clip", "out", "--clip-from", "1", "--clip-to", "1"]);
        assert_eq!((0..100).filter_map(|n| one.request(n)).count(), 1);
    }

    #[test]
    fn a_clips_clock_is_its_frame_over_fps_whatever_the_host_says() {
        let clip = capture(&["--clip", "out", "--clip-fps", "20"]);
        let mut seconds = 0.0;
        for (frame, dt) in [0.3, 0.0, 1.0, 0.016].into_iter().enumerate() {
            seconds += clip.step(frame as u32, seconds, dt);
            assert!((seconds - frame as f32 / 20.0).abs() < 1e-6);
        }
        let shot = capture(&["--capture", "shot.png"]);
        assert_eq!(shot.step(5, 1.0, 0.25), 0.25);
    }
}
