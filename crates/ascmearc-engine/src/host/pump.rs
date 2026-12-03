//! The host's rules with no window and no GPU in them: what has happened since the last frame,
//! the frame's time, when the next frame is due, when the client may be drawn, and when it is
//! over. Every loop (the window's, the one with no window, and the page's, `super::web`) is
//! this and its platform.

use super::App;
use crate::frontend::{Frame, GpuInfo, InputEvent, KeyInput};
use std::time::Duration;

/// The longest time one frame is given, in seconds: a stall (a debugger, a dragged window, a
/// sleeping laptop) is at most this long to the client, or its animations would skip. The
/// client was written against that.
pub const MAX_DT: f32 = 0.25;

/// The time since the last frame as the client is told it.
pub fn frame_dt(elapsed: Duration) -> f32 {
    elapsed.as_secs_f32().min(MAX_DT)
}

/// The longest a frame may have the host wait for the next ([`Frame::wait`]): a signal's
/// flag, which wakes no loop, is read within it.
pub const MAX_WAIT: Duration = Duration::from_millis(100);

/// A frame due within this is made now. A page's animation frames come a display refresh
/// apart, give or take a little, so a [`Frame::wait`] of one refresh would otherwise skip
/// every other one that came a few microseconds early (#2574). Under half of a 240 Hz
/// refresh.
pub const EARLY: Duration = Duration::from_millis(2);

/// The input waiting for the next frame, and what the frames so far have settled.
#[derive(Debug, Default)]
pub struct Pump {
    pending: Vec<InputEvent>,
    /// The surface the client was last told of (or is about to be: it is in `pending`).
    told: Option<([u32; 2], f32)>,
    /// A frame has been given a `Resized`: from then on there is something laid out to draw.
    laid_out: bool,
    quit: bool,
    /// The last frame's [`Frame::wait`] (at most [`MAX_WAIT`]), zero once something woke it.
    wait: Duration,
}

impl Pump {
    /// The surface has this size, in framebuffer pixels, and this scale factor. The client
    /// hears of it when it is new; a surface with no area (a minimized window) is none, and
    /// the client keeps the last.
    pub fn resized(&mut self, size: [u32; 2], scale: f32) {
        if size.contains(&0) || self.told == Some((size, scale)) {
            return;
        }
        self.told = Some((size, scale));
        self.pending.push(InputEvent::Resized { size, scale });
    }

    pub fn key(&mut self, key: KeyInput) {
        self.pending.push(InputEvent::Key(key));
    }

    /// Another happening for the client: the sound's news (`AudioOpened`, `AudioClosed`).
    pub fn event(&mut self, event: InputEvent) {
        self.pending.push(event);
    }

    /// The window lost the keyboard.
    pub fn focus_lost(&mut self) {
        self.pending.push(InputEvent::FocusLost);
    }

    /// The renderer lost what the frames gave it: the next frame carries everything again.
    pub fn surface_lost(&mut self) {
        self.pending.push(InputEvent::SurfaceLost);
    }

    /// The host has its graphics (anew, after a loss): the adapter they are on.
    pub fn gpu(&mut self, info: GpuInfo) {
        self.pending.push(InputEvent::Gpu(info));
    }

    /// The renderer's answer to a frame's [`Frame::measure_fill`], if it has one now
    /// (`Renderer::fill_measured`).
    pub fn fill_measured(&mut self, answer: Option<Option<f32>>) {
        if let Some(answer) = answer {
            self.pending.push(InputEvent::FillMeasured(answer));
        }
    }

    /// Someone asked the host to close (the window's button, the system's quit, a signal).
    /// Nothing closes here: the client answers with [`Frame::quit`]. Asked twice before a
    /// frame, it is told once.
    pub fn close_requested(&mut self) {
        if !self.pending.contains(&InputEvent::CloseRequested) {
            self.pending.push(InputEvent::CloseRequested);
        }
    }

    /// One frame of the client, with what happened since the last and the time since it
    /// ([`frame_dt`]). `None` once a frame has said [`Frame::quit`]: the client is done, and
    /// is never called again.
    pub fn frame(&mut self, app: &mut dyn App, elapsed: Duration) -> Option<Frame> {
        if self.quit {
            return None;
        }
        let input = std::mem::take(&mut self.pending);
        let frame = app.frame(&input, frame_dt(elapsed));
        self.laid_out |= input
            .iter()
            .any(|event| matches!(event, InputEvent::Resized { .. }));
        self.quit = frame.quit;
        self.wait = frame.wait.min(MAX_WAIT);
        // The list's allocation is kept for the next frame's input.
        self.pending = input;
        self.pending.clear();
        Some(frame)
    }

    /// How much longer the host may wait for the next frame, `since` the last was asked for:
    /// the rest of the last frame's [`Frame::wait`]. None once it has passed or is [`EARLY`]
    /// from it, or when anything waits for the client (input, a new size, an event, a request
    /// to close).
    pub fn rest(&self, since: Duration) -> Option<Duration> {
        if !self.pending.is_empty() || self.quit {
            return None;
        }
        self.wait.checked_sub(since).filter(|rest| *rest > EARLY)
    }

    /// Something the client should show at once reaches it by no event of the pump's (the
    /// window was resized, uncovered, or asked to be drawn): the next tick makes a frame.
    pub fn wake(&mut self) {
        self.wait = Duration::ZERO;
    }

    /// For an exit that waits for no frame (macOS's Quit menu item ends the loop at once): the
    /// client is asked to close and given its last frame here and now, so it saves. Nothing
    /// happens if it has already quit. The frame is not drawn.
    pub fn last_frame(&mut self, app: &mut dyn App) {
        self.close_requested();
        self.frame(app, Duration::ZERO);
    }

    /// Whether the last frame may be drawn: the seam's contract (`frontend/layers.rs`) is that
    /// a host draws nothing before the client has been given the first `Resized`, since until
    /// then it has laid nothing out. A frame that says `quit` is not drawn either.
    pub fn may_draw(&self) -> bool {
        self.laid_out && !self.quit
    }

    /// A frame has said [`Frame::quit`]: the loop ends, and on nothing else.
    pub fn quit(&self) -> bool {
        self.quit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{ButtonState, Key, KeyCode};

    /// A client that remembers what it was given, and quits when asked to close.
    #[derive(Default)]
    struct Recorder {
        frames: Vec<(Vec<InputEvent>, f32)>,
    }

    impl App for Recorder {
        fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame {
            self.frames.push((input.to_vec(), dt));
            Frame {
                quit: input.contains(&InputEvent::CloseRequested),
                ..Frame::default()
            }
        }
    }

    const TICK: Duration = Duration::from_millis(16);

    fn press(key_code: KeyCode) -> KeyInput {
        KeyInput {
            key_code,
            logical_key: Key::Unidentified,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
        }
    }

    #[test]
    fn a_stall_is_a_quarter_of_a_second_at_most() {
        assert_eq!(frame_dt(Duration::ZERO), 0.0);
        assert_eq!(frame_dt(Duration::from_millis(16)), 0.016);
        assert_eq!(frame_dt(Duration::from_millis(250)), 0.25);
        assert_eq!(frame_dt(Duration::from_secs(3)), MAX_DT);
        assert_eq!(frame_dt(Duration::MAX), MAX_DT);

        let (mut pump, mut app) = (Pump::default(), Recorder::default());
        pump.frame(&mut app, Duration::from_millis(100));
        pump.frame(&mut app, Duration::from_secs(60));
        let given: Vec<f32> = app.frames.iter().map(|(_, dt)| *dt).collect();
        assert_eq!(given, [0.1, 0.25]);
    }

    #[test]
    fn nothing_is_drawn_before_the_first_resized_was_delivered() {
        let (mut pump, mut app) = (Pump::default(), Recorder::default());
        // No surface yet: the client runs, and its frames are not for drawing.
        pump.frame(&mut app, TICK);
        assert!(!pump.may_draw());
        pump.key(press(KeyCode::KeyA));
        pump.frame(&mut app, TICK);
        assert!(!pump.may_draw());
        // Known to the host is not yet told to the client.
        pump.resized([1280, 720], 2.0);
        assert!(!pump.may_draw());
        pump.frame(&mut app, TICK);
        assert!(pump.may_draw());
        let (size, scale) = ([1280, 720], 2.0);
        assert_eq!(app.frames[2].0, [InputEvent::Resized { size, scale }]);
        // And from then on.
        pump.frame(&mut app, TICK);
        assert!(pump.may_draw());
    }

    #[test]
    fn the_surface_is_told_when_it_is_new() {
        let (mut pump, mut app) = (Pump::default(), Recorder::default());
        pump.resized([800, 600], 1.0);
        pump.resized([800, 600], 1.0);
        pump.frame(&mut app, TICK);
        // The same again says nothing; a new size or a new scale does.
        pump.resized([800, 600], 1.0);
        pump.frame(&mut app, TICK);
        pump.resized([1600, 1200], 1.0);
        pump.resized([1600, 1200], 2.0);
        pump.frame(&mut app, TICK);
        // A minimized window has no size: the client keeps the last.
        pump.resized([0, 0], 2.0);
        pump.resized([1600, 0], 2.0);
        pump.frame(&mut app, TICK);
        let resized = |size, scale| InputEvent::Resized { size, scale };
        let given: Vec<&[InputEvent]> = app.frames.iter().map(|(input, _)| &input[..]).collect();
        assert_eq!(given[0], [resized([800, 600], 1.0)]);
        assert_eq!(given[1], []);
        let both = [resized([1600, 1200], 1.0), resized([1600, 1200], 2.0)];
        assert_eq!(given[2], both);
        assert_eq!(given[3], []);
    }

    #[test]
    fn events_reach_the_next_frame_in_order_and_once() {
        let (mut pump, mut app) = (Pump::default(), Recorder::default());
        pump.resized([640, 480], 1.0);
        pump.key(press(KeyCode::KeyJ));
        pump.focus_lost();
        pump.surface_lost();
        pump.key(press(KeyCode::KeyK));
        pump.frame(&mut app, TICK);
        pump.frame(&mut app, TICK);
        let expected = [
            InputEvent::Resized {
                size: [640, 480],
                scale: 1.0,
            },
            InputEvent::Key(press(KeyCode::KeyJ)),
            InputEvent::FocusLost,
            InputEvent::SurfaceLost,
            InputEvent::Key(press(KeyCode::KeyK)),
        ];
        assert_eq!(app.frames[0].0, expected);
        assert_eq!(app.frames[1].0, []);
    }

    #[test]
    fn a_request_to_close_ends_nothing_until_the_client_says_quit() {
        /// A client that takes its time: it quits in the frame after the one that asked.
        #[derive(Default)]
        struct Slow {
            asked: bool,
            frames: u32,
        }
        impl App for Slow {
            fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
                self.frames += 1;
                let quit = self.asked;
                self.asked |= input.contains(&InputEvent::CloseRequested);
                Frame {
                    quit,
                    ..Frame::default()
                }
            }
        }
        let (mut pump, mut app) = (Pump::default(), Slow::default());
        pump.resized([640, 480], 1.0);
        pump.close_requested();
        assert!(!pump.quit(), "asking is not quitting");
        assert!(pump.frame(&mut app, TICK).is_some_and(|frame| !frame.quit));
        assert!(!pump.quit() && pump.may_draw());
        assert!(pump.frame(&mut app, TICK).is_some_and(|frame| frame.quit));
        assert!(pump.quit());
        assert!(!pump.may_draw(), "the frame that quits is not drawn");
    }

    #[test]
    fn a_frame_that_asks_to_wait_is_followed_by_none_until_its_time_or_input() {
        /// A client that asks to wait the same every frame.
        struct Still(Duration);
        impl App for Still {
            fn frame(&mut self, _: &[InputEvent], _: f32) -> Frame {
                Frame {
                    wait: self.0,
                    ..Frame::default()
                }
            }
        }
        let ms = Duration::from_millis;
        let mut pump = Pump::default();
        assert_eq!(pump.rest(Duration::ZERO), None, "no frame yet");
        pump.frame(&mut Still(ms(50)), TICK);
        assert_eq!(pump.rest(ms(0)), Some(ms(50)));
        assert_eq!(pump.rest(ms(20)), Some(ms(30)));
        assert_eq!(pump.rest(ms(47)), Some(ms(3)));
        // Due within `EARLY`: now (an animation frame a refresh after the last may come a
        // little short of it).
        assert_eq!(pump.rest(ms(49)), None);
        assert_eq!(pump.rest(ms(50)), None);
        assert_eq!(pump.rest(ms(80)), None);
        // A key, a new size, a request to close: at once.
        pump.key(press(KeyCode::KeyA));
        assert_eq!(pump.rest(ms(20)), None);
        pump.frame(&mut Still(ms(50)), TICK);
        pump.resized([640, 480], 1.0);
        assert_eq!(pump.rest(ms(20)), None);
        pump.frame(&mut Still(ms(50)), TICK);
        pump.close_requested();
        assert_eq!(pump.rest(ms(20)), None);
        // Woken by the host (a resize it saw, the system's redraw).
        pump.frame(&mut Still(ms(50)), TICK);
        pump.wake();
        assert_eq!(pump.rest(ms(20)), None);
        // At most `MAX_WAIT`; after a frame that asks none, the next at once.
        pump.frame(&mut Still(Duration::from_secs(5)), TICK);
        assert_eq!(pump.rest(Duration::ZERO), Some(MAX_WAIT));
        pump.frame(&mut Still(Duration::ZERO), TICK);
        assert_eq!(pump.rest(Duration::ZERO), None);
    }

    #[test]
    fn after_quit_the_client_is_never_called_again() {
        let (mut pump, mut app) = (Pump::default(), Recorder::default());
        pump.close_requested();
        pump.close_requested();
        assert!(pump.frame(&mut app, TICK).is_some());
        assert_eq!(app.frames[0].0, [InputEvent::CloseRequested], "told once");
        assert!(pump.quit());
        pump.key(press(KeyCode::KeyA));
        pump.close_requested();
        assert!(pump.frame(&mut app, TICK).is_none());
        pump.last_frame(&mut app);
        assert_eq!(app.frames.len(), 1);
    }

    // macOS's Quit menu item ends the loop with no frame to come: the host gives one itself.
    #[test]
    fn an_exit_that_waits_for_no_frame_still_asks_the_client_to_close() {
        let (mut pump, mut app) = (Pump::default(), Recorder::default());
        pump.resized([640, 480], 1.0);
        pump.frame(&mut app, TICK);
        pump.key(press(KeyCode::KeyQ));
        pump.last_frame(&mut app);
        assert!(pump.quit());
        let last = &app.frames[1];
        let expected = [
            InputEvent::Key(press(KeyCode::KeyQ)),
            InputEvent::CloseRequested,
        ];
        assert_eq!(last.0, expected);
        assert_eq!(last.1, 0.0);
    }
}
