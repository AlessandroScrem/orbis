use orbis_engine::engine::PlatformEvent;
use orbis_engine::input::{InputEvent, KeyButton, MouseButton};
use orbis_engine::math::Vec2;
use orbis_engine::{Application, Engine, UiFrameInfo};
use orbis_engine::{UiCursor, UiEvent, UiInteraction, UiKey, UiModifiers, UiPointerButton, UiTree};
use std::sync::Arc;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{
        DeviceEvent, ElementState, Event, MouseButton as WinitMouseButton, MouseScrollDelta,
        WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key as WinitKey, NamedKey},
    window::{Window, WindowAttributes, WindowId},
};

/// Application-owned UI composition built through the toolkit-independent UI contract.
pub trait PlatformUi {
    fn build(&mut self, snapshot: &orbis_engine::EngineUiSnapshot) -> (Option<u32>, UiTree);

    fn handle_interactions(&mut self, _interactions: &[UiInteraction]) {}
}

/// Creates the application UI without exposing a toolkit context to Platform.
pub trait PlatformUiFactory {
    fn create(&mut self, adapter_string: String) -> Box<dyn PlatformUi>;
}

struct PlatformApplication<A: Application> {
    engine: Engine<A>,
    ui_factory: Box<dyn PlatformUiFactory>,
    ui_frontend: Option<Box<dyn PlatformUi>>,
    size: PhysicalSize<u32>,
    window: Option<Arc<Window>>,
    last_frame: Instant,
    last_ui_cursor: Option<UiCursor>,
    #[cfg(target_os = "linux")]
    last_cursor_position: Option<PhysicalPosition<f64>>,
}

impl<A: Application> PlatformApplication<A> {
    fn new(
        engine: Engine<A>,
        ui_factory: Box<dyn PlatformUiFactory>,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            engine,
            ui_factory,
            ui_frontend: None,
            size: PhysicalSize::new(width, height),
            window: None,
            last_frame: Instant::now(),
            last_ui_cursor: None,
            #[cfg(target_os = "linux")]
            last_cursor_position: None,
        }
    }

    fn run(mut self) -> Result<(), Box<dyn std::error::Error>> {
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.run_app(&mut self)?;
        Ok(())
    }
}

trait CenterWindow {
    fn try_fit_center_to_monitor(self) -> Self;
}

impl CenterWindow for Arc<Window> {
    fn try_fit_center_to_monitor(self) -> Self {
        if let Some(monitor) = self.current_monitor() {
            let screen_size = monitor.size();
            let window_size = self.inner_size();
            let safe_width = screen_size.width.min(window_size.width);
            let safe_height = screen_size.height.min(window_size.height);
            let x = (screen_size.width.saturating_sub(safe_width)) as f32 / 2.0;
            let y = (screen_size.height.saturating_sub(safe_height)) as f32 / 2.0;
            self.set_outer_position(PhysicalPosition::new(x, y));
        }
        self
    }
}

fn load_icon(bytes: &[u8]) -> Option<winit::window::Icon> {
    let image = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    winit::window::Icon::from_rgba(image.into_raw(), width, height).ok()
}

fn create_window(event_loop: &ActiveEventLoop, size: PhysicalSize<u32>) -> Arc<Window> {
    let icon = load_icon(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/icon.ico"
    )));

    let attrs = WindowAttributes::default()
        .with_inner_size(size)
        .with_window_icon(icon)
        .with_title("Orbis");

    Arc::new(
        event_loop
            .create_window(attrs)
            .expect("Failed to create window"),
    )
    .try_fit_center_to_monitor()
}

fn translate_input_event(event: &Event<()>) -> Option<InputEvent> {
    match event {
        Event::WindowEvent {
            event: WindowEvent::KeyboardInput { event, .. },
            ..
        } => {
            let key = match &event.logical_key {
                WinitKey::Named(NamedKey::Alt) => KeyButton::Alt,
                WinitKey::Named(NamedKey::Control) => KeyButton::Control,
                _ => return None,
            };
            Some(InputEvent::Key {
                key,
                pressed: event.state == ElementState::Pressed,
            })
        }
        Event::WindowEvent {
            event: WindowEvent::MouseInput { state, button, .. },
            ..
        } => {
            let button = match button {
                WinitMouseButton::Left | WinitMouseButton::Other(0) => MouseButton::Left,
                WinitMouseButton::Right | WinitMouseButton::Other(1) => MouseButton::Right,
                WinitMouseButton::Middle | WinitMouseButton::Other(2) => MouseButton::Middle,
                WinitMouseButton::Other(3) => MouseButton::Extra1,
                WinitMouseButton::Other(4) => MouseButton::Extra2,
                WinitMouseButton::Other(8) => MouseButton::X1,
                WinitMouseButton::Other(9) => MouseButton::X2,
                _ => return None,
            };
            Some(InputEvent::MouseButton {
                button,
                pressed: *state == ElementState::Pressed,
            })
        }
        Event::WindowEvent {
            event: WindowEvent::MouseWheel { delta, .. },
            ..
        } => {
            match delta {
                MouseScrollDelta::PixelDelta(_position) => None,
                MouseScrollDelta::LineDelta(x, y) => {
                    let d = Vec2::new(*x , *y );
                    Some(InputEvent::MouseWheel(d))
                }
            }
        }
        Event::WindowEvent {
            event: WindowEvent::CursorMoved { position, .. },
            ..
        } => Some(InputEvent::CursorMoved(Vec2::new(
            position.x as f32,
            position.y as f32,
        ))),

        #[cfg(not(target_os = "linux"))]
        Event::DeviceEvent {
            event: DeviceEvent::MouseMotion { delta },
            ..
        } => Some(InputEvent::MouseMotion(Vec2::new(
            delta.0 as f32,
            delta.1 as f32,
        ))),
        _ => None,
    }
}

fn translate_ui_events(event: &Event<()>, window: &Window) -> Vec<UiEvent> {
    let scale_factor = window.scale_factor() as f32;
    let logical_size = || {
        let size = window.inner_size();
        [
            size.width as f32 / scale_factor,
            size.height as f32 / scale_factor,
        ]
    };

    match event {
        Event::WindowEvent { event, .. } => match event {
            WindowEvent::CursorMoved { position, .. } => vec![UiEvent::PointerMoved {
                position: [
                    position.x as f32 / scale_factor,
                    position.y as f32 / scale_factor,
                ],
            }],
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    WinitMouseButton::Left => UiPointerButton::Primary,
                    WinitMouseButton::Right => UiPointerButton::Secondary,
                    WinitMouseButton::Middle => UiPointerButton::Middle,
                    WinitMouseButton::Other(button) => UiPointerButton::Other(*button),
                    _ => return Vec::new(),
                };
                vec![UiEvent::PointerButton {
                    button,
                    pressed: *state == ElementState::Pressed,
                }]
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(x, y) => [*x, *y],
                    MouseScrollDelta::PixelDelta(position) => [
                        position.x as f32 / scale_factor,
                        position.y as f32 / scale_factor,
                    ],
                };
                vec![UiEvent::PointerWheel { delta }]
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let mut events = Vec::new();
                if let Some(key) = translate_ui_key(&event.logical_key) {
                    events.push(UiEvent::Key {
                        key,
                        pressed: event.state == ElementState::Pressed,
                    });
                }
                if event.state == ElementState::Pressed
                    && let Some(text) = event.text.as_ref()
                    && !text.is_empty()
                {
                    events.push(UiEvent::Text(text.to_string()));
                }
                events
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                vec![UiEvent::ModifiersChanged(UiModifiers {
                    shift: state.shift_key(),
                    control: state.control_key(),
                    alt: state.alt_key(),
                    super_key: state.super_key(),
                })]
            }
            WindowEvent::Focused(focused) => vec![UiEvent::Focused(*focused)],
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                vec![UiEvent::Resized {
                    size: logical_size().map(|value| value.max(0.0) as u32),
                    scale_factor: window.scale_factor(),
                }]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn translate_ui_key(key: &WinitKey) -> Option<UiKey> {
    match key {
        WinitKey::Named(NamedKey::Tab) => Some(UiKey::Tab),
        WinitKey::Named(NamedKey::Enter) => Some(UiKey::Enter),
        WinitKey::Named(NamedKey::Escape) => Some(UiKey::Escape),
        WinitKey::Named(NamedKey::Space) => Some(UiKey::Space),
        WinitKey::Named(NamedKey::Backspace) => Some(UiKey::Backspace),
        WinitKey::Named(NamedKey::Delete) => Some(UiKey::Delete),
        WinitKey::Named(NamedKey::ArrowLeft) => Some(UiKey::ArrowLeft),
        WinitKey::Named(NamedKey::ArrowRight) => Some(UiKey::ArrowRight),
        WinitKey::Named(NamedKey::ArrowUp) => Some(UiKey::ArrowUp),
        WinitKey::Named(NamedKey::ArrowDown) => Some(UiKey::ArrowDown),
        WinitKey::Named(NamedKey::Home) => Some(UiKey::Home),
        WinitKey::Named(NamedKey::End) => Some(UiKey::End),
        WinitKey::Named(NamedKey::PageUp) => Some(UiKey::PageUp),
        WinitKey::Named(NamedKey::PageDown) => Some(UiKey::PageDown),
        WinitKey::Character(value) => value.chars().next().map(UiKey::Character),
        _ => None,
    }
}

fn is_minimized(window: &Window) -> bool {
    window.is_minimized().unwrap_or(false)
}

fn set_window_title(window: &Window, title: &str) {
    window.set_title(title);
}

impl<A: Application> ApplicationHandler for PlatformApplication<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let window = create_window(event_loop, self.size);

        let size = window.inner_size();
        let Some(adapter_string) = self
            .engine
            .resume(window.clone(), (size.width, size.height))
        else {
            return;
        };
        self.ui_frontend = Some(self.ui_factory.create(adapter_string));
        self.window = Some(window.clone());
        self.last_frame = Instant::now();
        let scale_factor = window.scale_factor();
        self.engine.handle_ui_event(UiEvent::Resized {
            size: [
                (size.width as f64 / scale_factor).round() as u32,
                (size.height as f64 / scale_factor).round() as u32,
            ],
            scale_factor,
        });
        window.request_redraw();
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let event: Event<()> = Event::DeviceEvent { device_id, event };
        for ui_event in translate_ui_events(&event, window.as_ref()) {
            self.engine.handle_ui_event(ui_event);
        }
        let capture_mouse = self
            .engine
            .ui_input()
            .is_some_and(|input| input.pointer_captured);
        if let Some(input_event) = translate_input_event(&event) {
            self.engine.handle_input_event(input_event, capture_mouse);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.engine.should_exit() {
            event_loop.exit();
            return;
        }

        let Some(window) = self.window.as_ref() else {
            return;
        };

        if is_minimized(window.as_ref()) {
            return;
        }

        window.request_redraw();
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_ref() else {
            return;
        };

        let evt: Event<()> = Event::WindowEvent {
            window_id,
            event: event.clone(),
        };
        for ui_event in translate_ui_events(&evt, window.as_ref()) {
            self.engine.handle_ui_event(ui_event);
        }
        let capture_mouse = self
            .engine
            .ui_input()
            .is_some_and(|input| input.pointer_captured);

        #[cfg(target_os = "linux")]
        if let WindowEvent::CursorMoved { position, .. } = &event {
            if let Some(previous) = self.last_cursor_position {
                let delta = Vec2::new(
                    (position.x - previous.x) as f32,
                    (position.y - previous.y) as f32,
                );

                self.engine
                    .handle_input_event(InputEvent::MouseMotion(delta), capture_mouse);
            }

            self.last_cursor_position = Some(*position);
        }

        if let Some(input_event) = translate_input_event(&evt) {
            self.engine.handle_input_event(input_event, capture_mouse);
        }

        match event {
            WindowEvent::CloseRequested => {
                self.engine
                    .handle_platform_message(PlatformEvent::CloseRequested);
            }
            WindowEvent::Resized(size) => {
                self.engine.handle_platform_message(PlatformEvent::Resized {
                    width: size.width,
                    height: size.height,
                });
            }
            WindowEvent::RedrawRequested => {
                if is_minimized(window.as_ref()) {
                    return;
                }

                let scale_factor = window.scale_factor() as f32;
                let size = window.inner_size();
                let frame = UiFrameInfo {
                    delta_seconds: self.last_frame.elapsed().as_secs_f32(),
                    logical_size: [
                        size.width as f32 / scale_factor,
                        size.height as f32 / scale_factor,
                    ],
                    scale_factor,
                };
                self.last_frame = Instant::now();

                let mut interactions = Vec::new();
                let title = self.ui_frontend.as_mut().and_then(|ui| {
                    let (title, received) = self
                        .engine
                        .tick_ui_tree(false, frame, |snapshot| ui.build(snapshot));
                    interactions = received;
                    title
                });

                if let Some(input) = self.engine.ui_input() {
                    apply_ui_cursor(window.as_ref(), input.cursor, &mut self.last_ui_cursor);
                }

                if let Some(ui) = self.ui_frontend.as_mut() {
                    ui.handle_interactions(&interactions);
                }
                if let Some(title) = title {
                    set_window_title(window.as_ref(), &title);
                }
            }
            WindowEvent::DroppedFile(path) => {
                self.engine
                    .handle_platform_message(PlatformEvent::DroppedFile(path));
            }
            _ => {}
        }
    }
}

/// Creates the native event loop and runs the supplied engine.
pub fn run<A: Application>(
    engine: Engine<A>,
    ui_factory: Box<dyn PlatformUiFactory>,
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    PlatformApplication::new(engine, ui_factory, width, height).run()
}

fn winit_cursor(cursor: UiCursor) -> winit::window::CursorIcon {
    use UiCursor::*;
    use winit::window::CursorIcon;

    match cursor {
        Arrow => CursorIcon::Default,
        Text => CursorIcon::Text,
        Hand => CursorIcon::Pointer,
        Move => CursorIcon::Move,
        ResizeHorizontal => CursorIcon::EwResize,
        ResizeVertical => CursorIcon::NsResize,
        ResizeNesw => CursorIcon::NeswResize,
        ResizeNwse => CursorIcon::NwseResize,
        NotAllowed => CursorIcon::NotAllowed,
        Hidden => CursorIcon::Default,
    }
}

fn apply_ui_cursor(window: &Window, cursor: Option<UiCursor>, last_cursor: &mut Option<UiCursor>) {
    let Some(cursor) = cursor else {
        return;
    };

    if *last_cursor == Some(cursor) {
        return;
    }

    if cursor == UiCursor::Hidden {
        window.set_cursor_visible(false);
    } else {
        window.set_cursor_visible(true);
        window.set_cursor(winit_cursor(cursor));
    }

    *last_cursor = Some(cursor);
}
