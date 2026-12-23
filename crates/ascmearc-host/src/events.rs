//! winit's window events as the client's, for both hosts that have a winit window (the
//! desktop's, [`super::window`], and the page's canvas, `web.rs`): a pure function of
//! winit's event, so the tests need no window.

use super::keys;
use super::pump::Pump;
use ascmearc_engine::{InputEvent, PointerButton, WheelDelta};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};

/// What a window event is to the client: a key, the mouse, the loss of the keyboard, a request to
/// close.
/// The size is not read from events (a host's tick reads the window), and the presses winit
/// makes up when a window gains the keyboard are dropped.
pub fn translate(pump: &mut Pump, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested => pump.close_requested(),
        WindowEvent::Focused(gained) => pump.focus(*gained),
        WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } => pump.key(keys::key_event(event)),
        WindowEvent::CursorMoved { position, .. } => {
            pump.event(InputEvent::PointerMoved(position.cast::<f32>().into()));
        }
        WindowEvent::CursorLeft { .. } => pump.event(InputEvent::PointerLeft),
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button,
            ..
        } => match button {
            MouseButton::Left => pump.event(InputEvent::PointerPressed(PointerButton::Primary)),
            MouseButton::Right => pump.event(InputEvent::PointerPressed(PointerButton::Secondary)),
            _ => {}
        },
        WindowEvent::MouseWheel { delta, .. } => pump.event(InputEvent::Wheel(match delta {
            MouseScrollDelta::LineDelta(_, y) => WheelDelta::Lines(*y),
            MouseScrollDelta::PixelDelta(by) => WheelDelta::Pixels(by.y as f32),
        })),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use ascmearc_engine::Frame;
    use std::time::Duration;
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    use winit::event::{DeviceId, TouchPhase};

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

    /// The place and a touchpad's pixels are winit's physical ones, whatever the display's scale;
    /// a button is told as it goes down and never as it comes up.
    #[test]
    fn the_mouse_is_told_in_framebuffer_pixels_and_presses() {
        let device_id = DeviceId::dummy();
        let moved = |x, y| WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        };
        let button = |button, state| WindowEvent::MouseInput {
            device_id,
            state,
            button,
        };
        let wheel = |delta| WindowEvent::MouseWheel {
            device_id,
            delta,
            phase: TouchPhase::Moved,
        };
        let events = [
            moved(1.0, 2.0),
            moved(30.5, 40.0),
            button(MouseButton::Left, ElementState::Pressed),
            button(MouseButton::Left, ElementState::Released),
            button(MouseButton::Middle, ElementState::Pressed),
            button(MouseButton::Right, ElementState::Pressed),
            wheel(MouseScrollDelta::LineDelta(0.0, -1.0)),
            wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                0.0, 12.0,
            ))),
            WindowEvent::CursorLeft { device_id },
        ];
        let expected = [
            // Of the places passed between two frames, the last.
            InputEvent::PointerMoved([30.5, 40.0]),
            InputEvent::PointerPressed(PointerButton::Primary),
            InputEvent::PointerPressed(PointerButton::Secondary),
            InputEvent::Wheel(WheelDelta::Lines(-1.0)),
            InputEvent::Wheel(WheelDelta::Pixels(12.0)),
            InputEvent::PointerLeft,
        ];
        assert_eq!(translated(&events), expected);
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
