//! winit's window events as the client's, for both hosts that have a winit window (the
//! desktop's, [`super::window`], and the page's canvas, [`super::web`]): a pure function of
//! winit's event, so the tests need no window.

use super::keys;
use super::pump::Pump;
use winit::event::WindowEvent;

/// What a window event is to the client: a key, the loss of the keyboard, a request to close.
/// The size is not read from events (a host's tick reads the window), and the presses winit
/// makes up when a window gains the keyboard are dropped, as the Bevy host dropped them.
pub fn translate(pump: &mut Pump, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested => pump.close_requested(),
        WindowEvent::Focused(false) => pump.focus_lost(),
        WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } => pump.key(keys::key_event(event)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{Frame, InputEvent};
    use crate::host::App;
    use std::time::Duration;
    use winit::dpi::PhysicalSize;

    /// What the client is given in one frame after `events` at the window.
    fn translated(events: &[WindowEvent]) -> Vec<InputEvent> {
        struct Seen(Vec<InputEvent>);
        impl App for Seen {
            fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
                self.0 = input.to_vec();
                Frame::default()
            }
        }
        let (mut pump, mut seen) = (Pump::default(), Seen(Vec::new()));
        for event in events {
            translate(&mut pump, event);
        }
        pump.frame(&mut seen, Duration::ZERO);
        seen.0
    }

    #[test]
    fn the_close_button_is_a_request_to_close() {
        let close = WindowEvent::CloseRequested;
        assert_eq!(
            translated(std::slice::from_ref(&close)),
            [InputEvent::CloseRequested]
        );
        // Clicked twice before a frame, it is asked once.
        assert_eq!(
            translated(&[close.clone(), close]),
            [InputEvent::CloseRequested]
        );
    }

    #[test]
    fn losing_the_keyboard_is_told_and_gaining_it_is_not() {
        let lost = translated(&[WindowEvent::Focused(false)]);
        assert_eq!(lost, [InputEvent::FocusLost]);
        assert_eq!(translated(&[WindowEvent::Focused(true)]), []);
    }

    #[test]
    fn what_the_client_does_not_read_is_no_event() {
        let size = PhysicalSize::new(800, 600);
        let events = [
            // The size is read from the window each tick, not from the event.
            WindowEvent::Resized(size),
            WindowEvent::Occluded(true),
            WindowEvent::RedrawRequested,
            WindowEvent::Destroyed,
        ];
        assert_eq!(translated(&events), []);
    }

    #[test]
    fn events_keep_their_order() {
        let events = [
            WindowEvent::Focused(false),
            WindowEvent::Focused(true),
            WindowEvent::CloseRequested,
        ];
        let expected = [InputEvent::FocusLost, InputEvent::CloseRequested];
        assert_eq!(translated(&events), expected);
    }
}
