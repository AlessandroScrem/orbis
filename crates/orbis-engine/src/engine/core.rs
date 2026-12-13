use super::Runtime;
use crate::engine::RuntimeApp;
use crate::assets::IblId;
use crate::engine::{PlatformEvent, EngineRequest};
use crate::prelude::*;
use crate::ui::{UiFrontend, UiFrontendFactory};
use winit::event::Event;

pub struct EventBus {
    engine_requests: std::collections::VecDeque<EngineRequest>,
    selected_ibls: std::collections::VecDeque<IblId>,
    statistics: Option<(super::statistics::EngineFrameStatistics, super::statistics::EngineResourceStatistics)>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl super::application::EngineRequestSink for EventBus {
    fn request_engine(&mut self, request: EngineRequest) {
        self.engine_requests.push_back(request);
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            engine_requests: std::collections::VecDeque::new(),
            selected_ibls: std::collections::VecDeque::new(),
            statistics: None,
        }
    }

        pub fn drain_engine_requests(&mut self) -> Vec<EngineRequest> {
        self.engine_requests.drain(..).collect()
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
    ui_frontend: Option<Box<dyn UiFrontend>>,
}

impl<A: RuntimeApp> Engine<A> {
    pub(crate) fn new(app: A, ui_factory: Box<dyn UiFrontendFactory>) -> Self {
        Self { app, runtime: None, bus: EventBus::new(), ui_factory, ui_frontend: None }
    }

    pub(crate) fn resume(&mut self, window: crate::winit_bridge::WindowHandle) {
        if self.runtime.is_some() {
            return;
        }

        debug!("App resumed");
        let Self { app, bus, ui_factory, runtime: runtime_slot, ui_frontend: frontend_slot } = self;
        app.init();
        let (runtime, frontend) = Runtime::new(window, ui_factory.as_mut());
        *runtime_slot = Some(runtime);
        *frontend_slot = Some(frontend);
    }

    /// Dispatches platform lifecycle messages without routing them through the app command bus.
    pub(crate) fn handle_platform_message(&mut self, event: PlatformEvent) {
        let Some(runtime) = self.runtime.as_mut() else { return; };
        match event {
            PlatformEvent::Resized { width, height } => {
                if width == 0 || height == 0 { return; }
                runtime.resize(width, height);
                self.app.on_resize(width, height);
            }
            PlatformEvent::CloseRequested => {
                self.app.on_close();
                runtime.wait_for_exit = true;
            }
            PlatformEvent::DroppedFile(path) => self.app.on_drop(path),
        }
    }

    /// Sends native events to the UI frontend before updating engine input.
    pub(crate) fn handle_platform_event(&mut self, event: &Event<()>) {
        let Some(runtime) = self.runtime.as_mut() else { return; };
        let Some(frontend) = self.ui_frontend.as_mut() else { return; };
        frontend.handle_event(&runtime.window, event);
        let capture_mouse = frontend.want_capture_mouse();
        runtime.handle_platform_event(event, capture_mouse);
    }

    /// Runs one frame in this order:
    /// 1. Collect input and process runtime events.
    /// 2. If minimized, stop before application/GPU work.
    /// 3. Update application state, synchronize GPU assets, update UI, and render.
    ///
    /// Window-system APIs remain in `winit_bridge`; this method only coordinates
    /// the engine and runtime layers.
    pub(crate) fn tick(&mut self, minimized: bool) -> Option<String> {
        let Self { app, bus, runtime, ui_frontend, .. } = self;
        let Some(runtime) = runtime else {
            return None;
        };

        let window_title = Self::process_frame_events(app, bus, runtime);
        if minimized {
            return window_title;
        }

        let frontend = ui_frontend.as_mut().expect("UI frontend must be initialized with the runtime");
        Self::update_and_render_frame(app, bus, runtime, frontend.as_mut());
        window_title
    }

    fn process_frame_events(
        app: &mut A,
        bus: &mut EventBus,
        runtime: &mut Runtime,
    ) -> Option<String> {
        app.on_input(runtime.handle_input());
        runtime.handle_runtime_events(bus, |event, bus| match event {
            super::runtime::RuntimeApplicationEvent::CloseRequested => app.on_close(),
        })
    }

    fn update_and_render_frame(app: &mut A, bus: &mut EventBus, runtime: &mut Runtime, frontend: &mut dyn UiFrontend) {
        app.on_update(bus);
        let selected_ibls = runtime.sync_gpu_assets(app.asset_store_mut(), bus);
        for id in selected_ibls {
            bus.send_ibl_selected(id);
        }
        runtime.update_ui(app.asset_store(), bus);
        app.on_events(bus);
        let textures = runtime.ui_textures();
        let material_preview = frontend.build(&runtime.window, &textures);
        runtime.set_material_preview(material_preview);
        let render_input = app.render_data();
        runtime.render(render_input, app.asset_store(), frontend.draw_data());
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
