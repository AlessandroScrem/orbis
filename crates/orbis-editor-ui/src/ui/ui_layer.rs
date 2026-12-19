use super::ui_commands::UiCommands;
use super::{EntityListUi, MenuBarUi, PropertyUi, SettingsUi, ViewportUi};
use crate::ui::tools;
use orbis_app::editor::EditorCommandClient;
use orbis_engine::{UiFrontend, UiTextures};
use orbis_platform::{PlatformUi, PlatformUiFactory};

use imgui::Ui;
use imgui_winit_support::WinitPlatform;
use std::sync::Arc;
use winit::event::Event;
use winit::window::Window;

pub struct UiContext<'a> {
    pub commands: &'a EditorCommandClient,
    pub textures: &'a UiTextures,
    pub material_preview: &'a mut Option<orbis_engine::MaterialId>,
}

pub struct UiOutput {
    pub material_preview: Option<orbis_engine::MaterialId>,
}

struct UiStack {
    layers: Vec<Box<dyn Layer>>,
}

impl UiStack {
    fn new() -> Self {
        Self { layers: Vec::new() }
    }

    fn push<L: Layer + 'static>(&mut self, layer: L) {
        self.layers.push(Box::new(layer));
    }
}

pub trait Layer {
    fn build(&mut self, ui: &Ui, ctx: &mut UiContext);
    fn update(&mut self, commands: &UiCommands);
}

impl Layer for UiStack {
    fn build(&mut self, ui: &Ui, ctx: &mut UiContext) {
        for layer in self.layers.iter_mut() {
            layer.build(ui, ctx);
        }
    }

    fn update(&mut self, commands: &UiCommands) {
        for layer in self.layers.iter_mut() {
            layer.update(commands);
        }
    }
}

pub struct UiLayer {
    window: Arc<Window>,
    context: imgui::Context,
    pub platform: WinitPlatform,
    ini_loaded: bool,
    timestep: crate::timestep::Timestep,
    stack: UiStack,
    commands: UiCommands,
    abstract_composition: super::EditorUiComposition,
}

impl UiLayer {
    fn new(
        window: Arc<Window>,
        mut context: imgui::Context,
        adapter_string: String,
        connection: orbis_app::editor::EditorConnection,
    ) -> Self {
        tools::set_dark_theme_colors(context.style_mut());
        let io = context.io_mut();
        io.config_flags.insert(imgui::ConfigFlags::DOCKING_ENABLE);
        io.config_flags.insert(imgui::ConfigFlags::VIEWPORTS_ENABLE);
        context.set_ini_filename(None);

        let mut platform = WinitPlatform::new(&mut context);
        platform.attach_window(
            context.io_mut(),
            window.as_ref(),
            imgui_winit_support::HiDpiMode::Default,
        );

        let mut ui = UiStack::new();
        ui.push(ViewportUi::default());
        ui.push(MenuBarUi::default());
        ui.push(EntityListUi::default());
        ui.push(PropertyUi::default());
        ui.push(SettingsUi::new(adapter_string));

        Self {
            window,
            context,
            platform,
            ini_loaded: false,
            timestep: crate::timestep::Timestep::new(),
            stack: ui,
            commands: UiCommands::new(connection),
            abstract_composition: super::EditorUiComposition::new(),
        }
    }

    fn want_capture_mouse(&self) -> bool {
        self.context.io().want_capture_mouse
    }

    fn handle_event(&mut self, window: &Window, event: &Event<()>) {
        self.platform
            .handle_event::<()>(self.context.io_mut(), window, event);
    }

    fn get_draw_data(&mut self) -> &imgui::DrawData {
        self.context.render()
    }

    fn begin_frame(&mut self) {
        self.timestep.update();
        self.context
            .io_mut()
            .update_delta_time(self.timestep.delta());
        self.platform
            .prepare_frame(self.context.io_mut(), self.window.as_ref())
            .expect("failed to prepare frame");
    }

    fn end_frame(&mut self) {
        if !self.ini_loaded {
            self.context.set_ini_filename(Some("imgui.ini".into()));
            if let Ok(content) = std::fs::read_to_string("imgui.ini") {
                self.context.load_ini_settings(&content);
            }
            self.ini_loaded = true;
        }
    }

    fn build(&mut self, textures: &UiTextures) -> UiOutput {
        self.commands.process();
        self.begin_frame();
        self.stack.update(&self.commands);

        let ui = self.context.frame();
        ui.dockspace_over_main_viewport();

        let command_client = self.commands.command_client();
        let mut output = UiOutput {
            material_preview: None,
        };
        let mut ctx = UiContext {
            commands: command_client,
            textures,
            material_preview: &mut output.material_preview,
        };

        self.stack.build(ui, &mut ctx);
        self.platform.prepare_render(ui, self.window.as_ref());
        self.end_frame();

        output
    }
}

pub struct EditorUiFactory {
    connection: Option<orbis_app::editor::EditorConnection>,
}

impl EditorUiFactory {
    pub fn new(connection: orbis_app::editor::EditorConnection) -> Self {
        Self {
            connection: Some(connection),
        }
    }
}

struct AbstractUiLayer {
    commands: UiCommands,
    composition: super::EditorUiComposition,
}

impl AbstractUiLayer {
    fn new(connection: orbis_app::editor::EditorConnection) -> Self {
        Self {
            commands: UiCommands::new(connection),
            composition: super::EditorUiComposition::new(),
        }
    }
}

impl PlatformUiFactory for EditorUiFactory {
    fn create(
        &mut self,
        _window: Arc<Window>,
        _adapter_string: String,
    ) -> Box<dyn PlatformUi> {
        let connection = self
            .connection
            .take()
            .expect("editor UI factory can only create one frontend");
        Box::new(AbstractUiLayer::new(connection))
    }
}

impl PlatformUi for AbstractUiLayer {
    fn build(
        &mut self,
        ui: &mut dyn orbis_engine::Ui,
        snapshot: &orbis_engine::EngineUiSnapshot,
    ) -> Option<orbis_engine::MaterialId> {
        self.commands
            .update_statistics(snapshot.frame.clone(), snapshot.resources.clone());
        self.commands.process();
        self.composition.update(&self.commands);
        self.composition.build(
            ui,
            self.commands.command_client(),
            snapshot,
            self.commands.textures(),
        )
    }
}

impl UiFrontend for UiLayer {
    fn update_statistics(
        &mut self,
        frame: orbis_engine::engine::statistics::EngineFrameStatistics,
        resources: orbis_engine::engine::statistics::EngineResourceStatistics,
    ) {
        self.commands.update_statistics(frame, resources);
    }
    fn build(&mut self, textures: &UiTextures) -> Option<orbis_engine::MaterialId> {
        UiLayer::build(self, textures).material_preview
    }
    fn draw_data(&mut self) -> &imgui::DrawData {
        UiLayer::get_draw_data(self)
    }
}

impl PlatformUi for UiLayer {
    fn build_abstract(
        &mut self,
        ui: &mut dyn orbis_engine::Ui,
        snapshot: &orbis_engine::EngineUiSnapshot,
    ) -> Option<orbis_engine::MaterialId> {
        self.commands
            .update_statistics(snapshot.frame.clone(), snapshot.resources.clone());
        self.commands.process();
        self.abstract_composition.update(&self.commands);
        self.abstract_composition
            .build(
                ui,
                self.commands.command_client(),
                snapshot,
                self.commands.textures(),
            )
    }

    fn want_capture_mouse(&self) -> bool {
        UiLayer::want_capture_mouse(self)
    }
    fn handle_event(&mut self, window: &Window, event: &Event<()>) {
        UiLayer::handle_event(self, window, event);
    }
}
