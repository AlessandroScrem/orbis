/// Pointer buttons exposed by the toolkit-independent input contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiPointerButton {
    Primary,
    Secondary,
    Middle,
    Other(u16),
}

/// Mouse cursor requested by a UI backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiCursor {
    Arrow,
    Hidden,
    Text,
    Hand,
    Move,
    ResizeHorizontal,
    ResizeVertical,
    ResizeNesw,
    ResizeNwse,
    NotAllowed,
}

/// Keyboard keys needed by UI navigation and shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiKey {
    Tab,
    Enter,
    Escape,
    Space,
    Backspace,
    Delete,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    Character(char),
    Other(u32),
}

/// Keyboard modifier state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub super_key: bool,
}

/// Events translated from the windowing/platform layer.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    PointerMoved {
        position: [f32; 2],
    },
    PointerButton {
        button: UiPointerButton,
        pressed: bool,
    },
    PointerWheel {
        delta: [f32; 2],
    },
    Key {
        key: UiKey,
        pressed: bool,
    },
    Text(String),
    ModifiersChanged(UiModifiers),
    Focused(bool),
    Resized {
        size: [u32; 2],
        scale_factor: f64,
    },
}

/// Snapshot of UI-relevant input state after processing platform events.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiInput {
    pub pointer_position: Option<[f32; 2]>,
    pub cursor: Option<UiCursor>,
    /// Scale from logical pointer coordinates to framebuffer pixels.
    pub scale_factor: f32,
    pub primary_down: bool,
    pub secondary_down: bool,
    pub middle_down: bool,
    pub modifiers: UiModifiers,
    pub pointer_captured: bool,
    pub keyboard_captured: bool,
    pub focused: bool,
}

impl Default for UiInput {
    fn default() -> Self {
        Self {
            pointer_position: None,
            cursor: None,
            scale_factor: 1.0,
            primary_down: false,
            secondary_down: false,
            middle_down: false,
            modifiers: UiModifiers::default(),
            pointer_captured: false,
            keyboard_captured: false,
            focused: false,
        }
    }
}
