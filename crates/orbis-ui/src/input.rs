/// Pointer buttons exposed by the toolkit-independent input contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiPointerButton {
    Primary,
    Secondary,
    Middle,
    Other(u16),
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
    PointerMoved { position: [f32; 2] },
    PointerButton { button: UiPointerButton, pressed: bool },
    PointerWheel { delta: [f32; 2] },
    Key { key: UiKey, pressed: bool },
    Text(String),
    ModifiersChanged(UiModifiers),
    Focused(bool),
    Resized { size: [u32; 2], scale_factor: f64 },
}

/// Snapshot of UI-relevant input state after processing platform events.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiInput {
    pub pointer_position: Option<[f32; 2]>,
    pub primary_down: bool,
    pub secondary_down: bool,
    pub middle_down: bool,
    pub modifiers: UiModifiers,
    pub pointer_captured: bool,
    pub keyboard_captured: bool,
    pub focused: bool,
}
