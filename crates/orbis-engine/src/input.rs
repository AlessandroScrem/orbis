use std::collections::HashSet;

use crate::math::{Vec2, Zero};

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Extra1,
    Extra2,
    X1,
    X2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyButton {
    Alt,
    Control,
}

/// Platform-neutral input facts produced by the platform adapter.
#[derive(Debug, Clone, Copy)]
pub enum InputEvent {
    Key { key: KeyButton, pressed: bool },
    MouseButton { button: MouseButton, pressed: bool },
    MouseWheel(Vec2),
    CursorMoved(Vec2),
    MouseMotion(Vec2),
}

/// Platform-neutral input facts collected for one application update.
#[derive(Debug, Clone, Default)]
pub struct InputFrame {
    pub mouse_delta: [f64; 2],
    pub keys_down: Vec<KeyButton>,
    pub mouse_buttons_down: Vec<MouseButton>,
    pub cursor_moved: bool,
    pub mouse_wheel_delta: Option<f32>,
    pub hovered: Option<Option<u64>>,
    pub selection: Option<Vec<u64>>,
}

#[derive(Debug, Clone)]
pub struct Input {
    keys_down: HashSet<KeyButton>,
    keys_released: HashSet<KeyButton>,
    keys_pressed: HashSet<KeyButton>,

    mouse_buttons_down: HashSet<MouseButton>,
    mouse_buttons_pressed: HashSet<MouseButton>,
    mouse_buttons_released: HashSet<MouseButton>,
    cursor_moved: bool,
    pub mouse_position: Vec2,
    pub mouse_delta: Vec2,
    pub mouse_wheel_movement: Option<Vec2>,
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}

impl Input {
    pub fn new() -> Self {
        Self {
            keys_down: HashSet::new(),
            keys_released: HashSet::new(),
            keys_pressed: HashSet::new(),
            mouse_buttons_down: HashSet::new(),
            mouse_buttons_pressed: HashSet::new(),
            mouse_buttons_released: HashSet::new(),
            mouse_position: Vec2::zero(),
            mouse_delta: Vec2::zero(),
            mouse_wheel_movement: None,
            cursor_moved: false,
        }
    }

    pub fn frame(&self) -> InputFrame {
        InputFrame {
            mouse_delta: [self.mouse_delta.x as f64, self.mouse_delta.y as f64],
            keys_down: self.keys_down.iter().copied().collect(),
            mouse_buttons_down: self.mouse_buttons_down.iter().copied().collect(),
            cursor_moved: self.cursor_moved,
            mouse_wheel_delta: self.mouse_wheel_movement.map(|movement| movement.y),
            hovered: None,
            selection: None,
        }
    }

    pub(crate) fn update_event(&mut self, event: InputEvent) {
        match event {
            InputEvent::Key { key, pressed } => {
                if pressed {
                    self.keys_down.insert(key);
                    self.keys_pressed.insert(key);
                } else {
                    self.keys_released.insert(key);
                    self.keys_down.remove(&key);
                }
            }
            InputEvent::MouseButton { button, pressed } => {
                if pressed {
                    self.mouse_buttons_down.insert(button);
                    self.mouse_buttons_pressed.insert(button);
                } else {
                    self.mouse_buttons_released.insert(button);
                    self.mouse_buttons_pressed.clear();
                    self.mouse_buttons_down.remove(&button);
                }
            }
            InputEvent::MouseWheel(delta) => self.mouse_wheel_movement = Some(delta),
            InputEvent::CursorMoved(position) => {
                self.mouse_position = position;
                self.cursor_moved = true;
            }
            InputEvent::MouseMotion(delta) => self.mouse_delta = delta,
        }
    }

    #[allow(unused)]
    pub fn is_key_down(&self, key: KeyButton) -> bool {
        self.keys_down.contains(&key)
    }

    #[allow(unused)]
    pub fn is_key_released(&self, key: KeyButton) -> bool {
        self.keys_released.contains(&key)
    }

    #[allow(unused)]
    pub fn is_mouse_button_down(&self, button: MouseButton) -> bool {
        self.mouse_buttons_down.contains(&button)
    }

    #[allow(unused)]
    pub fn is_mouse_button_pressed(&self, button: MouseButton) -> bool {
        self.mouse_buttons_pressed.contains(&button)
    }

    #[allow(unused)]
    pub fn is_mouse_button_released(&self, button: MouseButton) -> bool {
        self.mouse_buttons_released.contains(&button)
    }

    pub fn is_cursor_moved(&self) -> bool {
        self.cursor_moved
    }

    pub fn clear(&mut self) {
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.mouse_buttons_pressed.clear();
        self.mouse_buttons_released.clear();
        self.mouse_delta = Vec2::zero();
        self.mouse_wheel_movement = None;
        self.cursor_moved = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{Input, InputEvent, KeyButton, MouseButton};
    use crate::math::Vec2;

    #[test]
    fn platform_neutral_events_update_input_state() {
        let mut input = Input::new();
        input.update_event(InputEvent::Key {
            key: KeyButton::Alt,
            pressed: true,
        });
        input.update_event(InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        });
        input.update_event(InputEvent::MouseMotion(Vec2::new(2.0, -3.0)));
        input.update_event(InputEvent::MouseWheel(Vec2::new(0.0, 1.5)));
        input.update_event(InputEvent::CursorMoved(Vec2::new(10.0, 20.0)));

        let frame = input.frame();
        assert!(frame.keys_down.contains(&KeyButton::Alt));
        assert!(frame.mouse_buttons_down.contains(&MouseButton::Left));
        assert_eq!(frame.mouse_delta, [2.0, -3.0]);
        assert_eq!(frame.mouse_wheel_delta, Some(1.5));
        assert!(frame.cursor_moved);
        assert_eq!(input.mouse_position, Vec2::new(10.0, 20.0));
    }

    #[test]
    fn released_buttons_are_removed_from_down_state() {
        let mut input = Input::new();
        input.update_event(InputEvent::MouseButton {
            button: MouseButton::Right,
            pressed: true,
        });
        input.update_event(InputEvent::MouseButton {
            button: MouseButton::Right,
            pressed: false,
        });

        assert!(!input.is_mouse_button_down(MouseButton::Right));
        assert!(input.is_mouse_button_released(MouseButton::Right));
    }
}
