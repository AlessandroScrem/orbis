use orbis_app::editor::{AssetCommand, EditorCommand, SceneCommand, SceneSettingsData};
use std::path::PathBuf;

#[derive(Default)]
pub struct MenuBarUi {
    scene_settings: SceneSettingsData,
}

impl MenuBarUi {
    pub(crate) fn update(&mut self, commands: &super::ui_commands::UiCommands) {
        self.scene_settings = commands.scene_settings().clone();
    }
}

pub enum FileFilter {
    Gltf,
    Json,
    Hdr,
}
impl FileFilter {
    fn as_args(&self) -> (&str, &[&str]) {
        match self {
            Self::Gltf => ("glTF", &["gltf", "glb"]),
            Self::Json => ("json", &["json"]),
            Self::Hdr => ("hdr", &["hdr"]),
        }
    }
}
pub fn file_save(filter: FileFilter) -> Option<PathBuf> {
    let (name, ext) = filter.as_args();
    rfd::FileDialog::new().add_filter(name, ext).save_file()
}
pub fn file_open(filter: FileFilter) -> Option<PathBuf> {
    let (name, ext) = filter.as_args();
    rfd::FileDialog::new().add_filter(name, ext).pick_file()
}

 
impl MenuBarUi {
    pub(crate) fn build_abstract(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        ctx: &mut super::composition::AbstractUiContext<'_>,
    ) {
        use orbis_ui::MenuItemDesc;

        ui.main_menu_bar(&mut |ui| {
            ui.menu("File", &mut |ui| {
                if ui.menu_item(&MenuItemDesc::new("New")) {
                    ctx.commands.send(EditorCommand::Scene(SceneCommand::Clear));
                }
                if ui.menu_item(&MenuItemDesc::new("Open Scene"))
                    && let Some(path) = file_open(FileFilter::Json)
                {
                    ctx.commands.send(EditorCommand::Scene(SceneCommand::Open(path)));
                }
                if ui.menu_item(&MenuItemDesc::new("Save As.."))
                    && let Some(path) = file_save(FileFilter::Json)
                {
                    ctx.commands.send(EditorCommand::Scene(SceneCommand::SaveAs(path)));
                }
                if ui.menu_item(&MenuItemDesc::new("Save")) {
                    ctx.commands.send(EditorCommand::Scene(SceneCommand::Save));
                }
                ui.separator();
                if ui.menu_item(&MenuItemDesc::new("Create Demo Cube")) {
                    ctx.commands.send(EditorCommand::Scene(SceneCommand::CreateDemoCube));
                }
                if ui.menu_item(&MenuItemDesc::new("Load Gltf"))
                    && let Some(path) = file_open(FileFilter::Gltf)
                {
                    ctx.commands.send(EditorCommand::Asset(AssetCommand::LoadGltf(path)));
                }
                if ui.menu_item(&MenuItemDesc::new("Add Ibl"))
                    && let Some(path) = file_open(FileFilter::Hdr)
                {
                    ctx.commands.send(EditorCommand::Asset(AssetCommand::AddIbl(path)));
                }
                if ui.menu_item(&MenuItemDesc::new("Clear Scene")) {
                    ctx.commands.send(EditorCommand::Scene(SceneCommand::Clear));
                }
                ui.separator();
                if ui.menu_item(&MenuItemDesc::new("Exit")) {
                    ctx.commands.send(EditorCommand::Exit);
                }
                ui.separator();
                ui.menu("Recent Files", &mut |ui| {
                    for (name, path) in self.scene_settings.recent.iter() {
                        if ui.menu_item(&MenuItemDesc::new(name.as_str())) {
                            ctx.commands.send(EditorCommand::Scene(SceneCommand::Open(path.into())));
                        }
                    }
                    if self.scene_settings.recent.is_empty() {
                        ui.text_disabled("No recent files");
                    }
                });
            });
            ui.menu("Edit", &mut |ui| {
                let _ = ui.menu_item(&MenuItemDesc::new("Undo"));
                let _ = ui.menu_item(&MenuItemDesc::new("Redo"));
            });
            ui.menu("View", &mut |ui| {
                let _ = ui.menu_item(&MenuItemDesc::new("Show Stats"));
            });
        });
    }
}
