use super::Runtime;
use crate::engine::RuntimeApp;
use crate::assets::IblId;
use crate::engine::RuntimeEvent;
use crate::prelude::*;
use crate::ui::UiFrontendFactory;

pub struct EventBus {
    runtime: std::collections::VecDeque<RuntimeEvent>,
    selected_ibls: std::collections::VecDeque<IblId>,
    statistics: Option<(super::statistics::EngineFrameStatistics, super::statistics::EngineResourceStatistics)>,
    input_frames: std::collections::VecDeque<crate::input::InputFrame>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            runtime: std::collections::VecDeque::new(),
            selected_ibls: std::collections::VecDeque::new(),
            statistics: None,
            input_frames: std::collections::VecDeque::new(),
        }
    }

    pub fn send_runtime(&mut self, event: RuntimeEvent) {
        self.runtime.push_back(event);
    }

    pub fn drain_runtime(&mut self) -> Vec<RuntimeEvent> {
        self.runtime.drain(..).collect()
    }

    pub fn send_input_frame(&mut self, input: crate::input::InputFrame) {
        self.input_frames.push_back(input);
    }

    pub fn drain_input_frames(&mut self) -> Vec<crate::input::InputFrame> {
        self.input_frames.drain(..).collect()
    }

    pub fn send_ibl_selected(&mut self, id: IblId) {
        self.selected_ibls.push_back(id);
    }

    pub fn drain_selected_ibls(&mut self) -> Vec<IblId> {
        self.selected_ibls.drain(..).collect()
    }

    pub fn send_statistics(&mut self, frame: super::statistics::EngineFrameStatistics, resources: super::statistics::EngineResourceStatistics) {
        self.statistics = Some((frame, resources));
    }

    pub fn drain_statistics(&mut self) -> Option<(super::statistics::EngineFrameStatistics, super::statistics::EngineResourceStatistics)> {
        self.statistics.take()
    }
}

pub(crate) struct Engine<A: RuntimeApp> {
    pub app: A,
    pub runtime: Option<Runtime>,
    pub bus: EventBus,
    ui_factory: Box<dyn UiFrontendFactory>,
}

impl<A: RuntimeApp> Engine<A> {
    pub(crate) fn new(app: A, ui_factory: Box<dyn UiFrontendFactory>) -> Self {
        Self { app, runtime: None, bus: EventBus::new(), ui_factory }
    }

    pub(crate) fn resume(&mut self, window: crate::winit_bridge::WindowHandle) {
        if self.runtime.is_some() {
            return;
        }

        debug!("App resumed");
        let Self { app, bus, ui_factory, .. } = self;
        app.init(bus);
        let runtime = Runtime::new(window, ui_factory.as_mut());
        self.runtime = Some(runtime);
    }

    /// Runs one frame in this order:
    /// 1. Collect input and process runtime events.
    /// 2. If minimized, stop before application/GPU work.
    /// 3. Update application state, synchronize GPU assets, update UI, and render.
    ///
    /// Window-system APIs remain in `winit_bridge`; this method only coordinates
    /// the engine and runtime layers.
    pub(crate) fn tick(&mut self, minimized: bool) -> Option<String> {
        let Self { app, bus, runtime, .. } = self;
        let Some(runtime) = runtime else {
            return None;
        };

        let window_title = Self::process_frame_events(app, bus, runtime);
        if minimized {
            return window_title;
        }

        Self::update_and_render_frame(app, bus, runtime);
        window_title
    }

    fn process_frame_events(
        app: &mut A,
        bus: &mut EventBus,
        runtime: &mut Runtime,
    ) -> Option<String> {
        runtime.handle_input(bus);
        runtime.handle_runtime_events(bus, |event, bus| match event {
            super::runtime::RuntimeApplicationEvent::Resized { width, height } => {
                app.on_resize(width, height);
            }
            super::runtime::RuntimeApplicationEvent::CloseRequested => app.on_close(),
            super::runtime::RuntimeApplicationEvent::DroppedFile(path) => app.on_drop(path, bus),
        })
    }

    fn update_and_render_frame(app: &mut A, bus: &mut EventBus, runtime: &mut Runtime) {
        app.on_update(bus);
        let selected_ibls = runtime.sync_gpu_assets(app.asset_store_mut(), bus);
        for id in selected_ibls {
            bus.send_ibl_selected(id);
        }
        runtime.update_ui(app.asset_store(), bus);
        app.on_events(bus);
        runtime.build_ui();
        let render_input = app.render_data();
        runtime.render(render_input, app.asset_store());
    }
}


#[cfg(test)]
mod tests {
    use super::EventBus;
    use crate::assets::IblId;

    #[test]
    fn statistics_snapshot_is_drained_once() {
        let mut bus = EventBus::new();
        let frame = super::super::statistics::EngineFrameStatistics {
            fps: 60.0,
            ..Default::default()
        };
        let resources = super::super::statistics::EngineResourceStatistics::default();

        bus.send_statistics(frame.clone(), resources.clone());

        assert_eq!(bus.drain_statistics(), Some((frame, resources)));
        assert!(bus.drain_statistics().is_none());
    }

    #[test]
    fn input_frames_are_drained_once_in_order() {
        let mut bus = EventBus::new();
        let first = crate::input::InputFrame {
            mouse_wheel_delta: Some(1.0),
            ..Default::default()
        };
        let second = crate::input::InputFrame {
            mouse_wheel_delta: Some(2.0),
            ..Default::default()
        };

        bus.send_input_frame(first.clone());
        bus.send_input_frame(second.clone());

        assert_eq!(bus.drain_input_frames().len(), 2);
        assert!(bus.drain_input_frames().is_empty());

        bus.send_input_frame(first.clone());
        bus.send_input_frame(second.clone());
        let drained = bus.drain_input_frames();
        assert_eq!(drained[0].mouse_wheel_delta, first.mouse_wheel_delta);
        assert_eq!(drained[1].mouse_wheel_delta, second.mouse_wheel_delta);
    }

    #[test]
    fn selected_ibl_notifications_are_drained_once() {
        let mut bus = EventBus::new();
        let first = IblId::new(1);
        let second = IblId::new(2);

        bus.send_ibl_selected(first);
        bus.send_ibl_selected(second);

        assert_eq!(bus.drain_selected_ibls(), vec![first, second]);
        assert!(bus.drain_selected_ibls().is_empty());
    }
}
