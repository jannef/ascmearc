//! [`InputEvent`]: what a host tells the client happened since the last frame.
//!
//! The key types follow the W3C UI Events names, as winit does, so a host translates
//! one to one ([`key_codes!`] is the list). **The names of [`KeyCode`] are in the players'
//! settings files** (`"ArrowUp"`, `"Numpad8"`: `KeyBinding::to_text` writes the `Debug` name),
//! so a variant is never renamed.
//!
//! The mouse is told in framebuffer pixels, as the frame is drawn: what is under it is the
//! client's to say.

/// One thing that happened at the window, in the order it happened.
#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    /// The surface the frames are drawn on has this size from now on: sent with the first
    /// frame's input, and again whenever the size or the scale changes. **A host draws no frame
    /// it got before it sent the first one**: until then the client has laid nothing out.
    Resized {
        /// Width and height in framebuffer (physical) pixels.
        size: [u32; 2],
        /// The display's scale factor: physical pixels per logical one.
        scale: f32,
    },
    /// The host lost what the frames gave it (its textures and buffers: a lost graphics device
    /// or context, a surface made anew): the next frame carries everything again, as the first
    /// one did, whether or not it changed.
    SurfaceLost,
    /// A key went down (or repeats, held) or up.
    Key(KeyInput),
    /// The pointer moved to this place on the surface, in framebuffer pixels from its top left.
    PointerMoved([f32; 2]),
    /// The pointer left the surface.
    PointerLeft,
    /// A button went down where the pointer is.
    PointerPressed(PointerButton),
    /// The wheel turned, or fingers scrolled.
    Wheel(WheelDelta),
    /// The window lost the keyboard: every key held counts as let go (the system may never
    /// send their releases).
    FocusLost,
    /// The host was asked to close (the window's close button, the system's quit). It closes
    /// nothing by itself: the client saves what it has to and answers in this frame with
    /// [`Frame::quit`](super::Frame::quit), and the host ends on that.
    CloseRequested,
    /// A sound device is open, at `rate` frames a second: the client sends its sound set, if
    /// it has not (docs/design/audio.md §2.4). News, not a request: the host renders, keeps,
    /// and reopens everything itself, and the client sends nothing again when a device changes.
    AudioOpened { rate: u32 },
    /// There is no sound device (now): plays are dropped until the next
    /// [`InputEvent::AudioOpened`].
    AudioClosed,
    /// A stream that was asked for ([`StreamCommand::Play`](super::StreamCommand::Play)), or taken up on
    /// a new device, begins `late` seconds after that. A host that makes no stream ahead says nothing.
    AudioStarted { slot: u8, piece: u32, late: f32 },
    /// The sound has stopped for the rest of the run: the desktop's set-up thread or its mixer
    /// panicked (the panic is caught and logged; docs/dev/client.md "The desktop's output").
    /// Nothing opens again: plays are dropped from now on, and the client tells the player once.
    AudioStopped,
    /// The graphics adapter the frames are drawn with: sent once the host has its graphics,
    /// and again whenever it made them anew (a lost device).
    Gpu(GpuInfo),
    /// The answer to [`Frame::measure_fill`](super::Frame::measure_fill): nanoseconds the GPU
    /// takes to blend one pixel of particle as the renderer draws particles (the scene's
    /// samples a pixel, [`Frame::multisampling`](super::Frame::multisampling), and its format),
    /// measured by [`FILL_PROBE`]; `None` when it could not be
    /// measured (no GPU timer, an error, or no answer in time).
    FillMeasured(Option<f32>),
}

/// The version of the host's fill measure: a client that kept a measurement of an older one
/// measures again.
pub const FILL_PROBE: u32 = 1;

/// A graphics adapter, as the host's graphics API names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuInfo {
    /// The adapter's name (empty where it is hidden, as in a browser).
    pub name: String,
    pub kind: GpuKind,
    /// The multisampling the renderer can draw the scene with on this adapter, fewest samples
    /// first, [`Multisampling::Off`](super::Multisampling) always among them: what a client
    /// offers. Empty when nobody asked the adapter (a host's own device).
    pub multisampling: Vec<super::Multisampling>,
}

/// What sort of adapter it is. A browser says [`GpuKind::Other`] (or [`GpuKind::Cpu`] for a
/// software fallback) whatever it runs on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuKind {
    /// A graphics card of its own.
    Discrete,
    /// A GPU that shares the system's memory (every Apple Silicon Mac's).
    Integrated,
    /// Drawn on the CPU (lavapipe, SwiftShader, WARP).
    Cpu,
    /// A virtual machine's, or unknown.
    #[default]
    Other,
}

/// The pointer's buttons a client reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Secondary,
}

/// How far a wheel turned: positive shows what is above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelDelta {
    /// In lines: a wheel's notches.
    Lines(f32),
    /// In framebuffer pixels: a touchpad's, and a browser's.
    Pixels(f32),
}

/// A key going down or up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    /// The physical key, whatever the layout.
    pub key_code: KeyCode,
    /// What the key means on the keyboard's layout, with the modifiers held.
    pub logical_key: Key,
    pub state: ButtonState,
    /// The text the press types, if it types any (text fields read it).
    pub text: Option<String>,
    /// The press is the system's repeat of a key held down.
    pub repeat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ButtonState {
    Pressed,
    Released,
}

/// What a key means on the layout: the character it types, or the named keys the client reads
/// or tells apart. A host maps every other named key to [`Key::Unidentified`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// The character or characters the key types (`"k"`, `"K"`, `"?"`).
    Character(String),
    /// A dead key (an accent waiting for its letter), with its character where known.
    Dead(Option<char>),
    Unidentified,
    Alt,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Backspace,
    Clear,
    Control,
    Delete,
    End,
    Enter,
    Escape,
    Home,
    Insert,
    PageDown,
    PageUp,
    Shift,
    Space,
    Super,
    Tab,
}

/// Calls the macro `$with` with every [`KeyCode`] name but `Unidentified`: the one list, for
/// the enum here and for a host's table from its own key codes (`host/keys.rs`).
#[macro_export]
macro_rules! key_codes {
    ($with:ident) => {
        $with! {
            Backquote, Backslash, BracketLeft, BracketRight, Comma, Digit0, Digit1, Digit2,
            Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Equal, IntlBackslash, IntlRo,
            IntlYen, KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM,
            KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Minus,
            Period, Quote, Semicolon, Slash, AltLeft, AltRight, Backspace, CapsLock, ContextMenu,
            ControlLeft, ControlRight, Enter, SuperLeft, SuperRight, ShiftLeft, ShiftRight, Space,
            Tab, Convert, KanaMode, Lang1, Lang2, Lang3, Lang4, Lang5, NonConvert, Delete, End,
            Help, Home, Insert, PageDown, PageUp, ArrowDown, ArrowLeft, ArrowRight, ArrowUp,
            NumLock, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7,
            Numpad8, Numpad9, NumpadAdd, NumpadBackspace, NumpadClear, NumpadClearEntry,
            NumpadComma, NumpadDecimal, NumpadDivide, NumpadEnter, NumpadEqual, NumpadHash,
            NumpadMemoryAdd, NumpadMemoryClear, NumpadMemoryRecall, NumpadMemoryStore,
            NumpadMemorySubtract, NumpadMultiply, NumpadParenLeft, NumpadParenRight, NumpadStar,
            NumpadSubtract, Escape, Fn, FnLock, PrintScreen, ScrollLock, Pause, BrowserBack,
            BrowserFavorites, BrowserForward, BrowserHome, BrowserRefresh, BrowserSearch,
            BrowserStop, Eject, LaunchApp1, LaunchApp2, LaunchMail, MediaPlayPause, MediaSelect,
            MediaStop, MediaTrackNext, MediaTrackPrevious, Power, Sleep, AudioVolumeDown,
            AudioVolumeMute, AudioVolumeUp, WakeUp, Meta, Hyper, Turbo, Abort, Resume, Suspend,
            Again, Copy, Cut, Find, Open, Paste, Props, Select, Undo, Hiragana, Katakana, F1, F2,
            F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20,
            F21, F22, F23, F24, F25, F26, F27, F28, F29, F30, F31, F32, F33, F34, F35
        }
    };
}
pub use key_codes;

macro_rules! key_code_enum {
    ($($name:ident),* $(,)?) => {
        /// A physical key, named by where it is on the keyboard (the W3C `code` values).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum KeyCode {
            /// A key the host has no name for.
            Unidentified,
            $($name),*
        }
    };
}
key_codes!(key_code_enum);
