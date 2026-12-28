use orbis_app::editor::{AssetCommand, EditorCommand, SceneCommand, SceneSettingsData};
use orbis_ui::{UiActionId, UiInteraction, UiNode, UiNodeKind, UiTree};
use std::path::PathBuf;

#[derive(Default)]
pub struct MenuBarUi {
    scene_settings: SceneSettingsData,
}

impl MenuBarUi {
    pub(crate) fn update(&mut self, commands: &super::ui_commands::UiCommands) {
        self.scene_settings = commands.scene_settings().clone();
    }

    pub(crate) fn build_ir(&self) -> UiTree {
        let mut file = vec![
            menu_item("file.new", "New", "file.new"),
            menu_item("file.open", "Open Scene", "file.open"),
            menu_item("file.save_as", "Save As..", "file.save_as"),
            menu_item("file.save", "Save", "file.save"),
            UiNode::new("file.separator.1", UiNodeKind::Separator),
            menu_item("file.demo_cube", "Create Demo Cube", "file.demo_cube"),
            menu_item(
                "file.import_external_file",
                "Import glTF",
                "file.import_external_file",
            ),
            menu_item("file.add_ibl", "Add Ibl", "file.add_ibl"),
            menu_item("file.clear", "Clear Scene", "file.clear"),
            UiNode::new("file.separator.2", UiNodeKind::Separator),
            menu_item("file.exit", "Exit", "file.exit"),
            UiNode::new("file.separator.3", UiNodeKind::Separator),
        ];

        let recent = self
            .scene_settings
            .recent
            .iter()
            .enumerate()
            .map(|(index, (name, _))| {
                menu_item(
                    format!("file.recent.{index}"),
                    name,
                    format!("file.recent.{index}"),
                )
            })
            .collect::<Vec<_>>();
        let recent = if recent.is_empty() {
            vec![UiNode::new(
                "file.recent.empty",
                UiNodeKind::MenuItem {
                    label: "No recent files".into(),
                    action: UiActionId::new("file.recent.empty"),
                    enabled: false,
                },
            )]
        } else {
            recent
        };
        file.push(
            UiNode::new(
                "file.recent",
                UiNodeKind::Menu {
                    label: "Recent Files".into(),
                },
            )
            .with_children(recent),
        );

        let edit = vec![
            disabled_menu_item("edit.undo", "Undo", "edit.undo"),
            disabled_menu_item("edit.redo", "Redo", "edit.redo"),
        ];
        let view = vec![disabled_menu_item("view.stats", "Show Stats", "view.stats")];

        UiTree::new(vec![
            UiNode::new("editor.menu_bar", UiNodeKind::MenuBar).with_children(vec![
                UiNode::new(
                    "menu.file",
                    UiNodeKind::Menu {
                        label: "File".into(),
                    },
                )
                .with_children(file),
                UiNode::new(
                    "menu.edit",
                    UiNodeKind::Menu {
                        label: "Edit".into(),
                    },
                )
                .with_children(edit),
                UiNode::new(
                    "menu.view",
                    UiNodeKind::Menu {
                        label: "View".into(),
                    },
                )
                .with_children(view),
            ]),
        ])
    }

    pub(crate) fn handle_interactions(
        &self,
        interactions: &[UiInteraction],
        commands: &orbis_app::editor::EditorCommandClient,
    ) {
        for interaction in interactions {
            let UiInteraction::Action { action, .. } = interaction else {
                continue;
            };
            match action.as_str() {
                "file.new" | "file.clear" => {
                    commands.send(EditorCommand::Scene(SceneCommand::Clear));
                }
                "file.open" => {
                    if let Some(path) = file_open_in_directory(
                        FileFilter::Scene,
                        Some(&self.scene_settings.scene_directory),
                    ) {
                        commands.send(EditorCommand::Scene(SceneCommand::Open(path)));
                    }
                }
                "file.save_as" => {
                    if let Some(path) = file_save_scene(Some(&self.scene_settings.scene_directory))
                    {
                        commands.send(EditorCommand::Scene(SceneCommand::SaveAs(path)));
                    }
                }
                "file.save" => {
                    if self.scene_settings.current_file.is_some() {
                        commands.send(EditorCommand::Scene(SceneCommand::Save));
                    } else if let Some(path) =
                        file_save_scene(Some(&self.scene_settings.scene_directory))
                    {
                        commands.send(EditorCommand::Scene(SceneCommand::SaveAs(path)));
                    }
                }
                "file.demo_cube" => {
                    commands.send(EditorCommand::Scene(SceneCommand::CreateDemoCube));
                }
                "file.import_external_file" => {
                    if let Some(path) = file_open(FileFilter::Gltf) {
                        commands.send(EditorCommand::Asset(AssetCommand::ImportExternalFile(path)));
                    }
                }
                "file.add_ibl" => {
                    if let Some(path) = file_open(FileFilter::Hdr) {
                        commands.send(EditorCommand::Asset(AssetCommand::AddIbl(path)));
                    }
                }
                "file.exit" => commands.send(EditorCommand::Exit),
                action if action.starts_with("file.recent.") => {
                    if let Some(index) = action
                        .strip_prefix("file.recent.")
                        .and_then(|value| value.parse::<usize>().ok())
                        && let Some((_, path)) = self.scene_settings.recent.get(index)
                    {
                        commands.send(EditorCommand::Scene(SceneCommand::Open(path.into())));
                    }
                }
                _ => {}
            }
        }
    }
}

fn disabled_menu_item(
    id: impl Into<String>,
    label: impl Into<String>,
    action: impl Into<String>,
) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::MenuItem {
            label: label.into(),
            action: UiActionId::new(action),
            enabled: false,
        },
    )
}

fn menu_item(id: impl Into<String>, label: impl Into<String>, action: impl Into<String>) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::MenuItem {
            label: label.into(),
            action: UiActionId::new(action),
            enabled: true,
        },
    )
}

pub enum FileFilter {
    Gltf,
    Scene,
    SceneSave,
    Hdr,
}

impl FileFilter {
    fn as_args(&self) -> (&str, &[&str]) {
        match self {
            Self::Gltf => ("glTF", &["gltf", "glb"]),
            Self::Scene => ("ORBIS scene", &["json"]),
            Self::SceneSave => ("ORBIS scene", &["json"]),
            Self::Hdr => ("hdr", &["hdr"]),
        }
    }
}

fn file_save_scene(directory: Option<&PathBuf>) -> Option<PathBuf> {
    let path = file_save_in_directory(FileFilter::SceneSave, directory)?;
    Some(with_scene_extension(path))
}

fn with_scene_extension(mut path: PathBuf) -> PathBuf {
    if !path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
    {
        path.set_extension("json");
    }
    path
}

fn file_save_in_directory(filter: FileFilter, directory: Option<&PathBuf>) -> Option<PathBuf> {
    let (name, ext) = filter.as_args();
    let mut dialog = rfd::FileDialog::new().add_filter(name, ext);
    if let Some(directory) = directory.filter(|path| path.is_dir()) {
        dialog = dialog.set_directory(directory);
    }
    dialog.save_file()
}

pub fn file_open(filter: FileFilter) -> Option<PathBuf> {
    file_open_in_directory(filter, None)
}

fn file_open_in_directory(filter: FileFilter, directory: Option<&PathBuf>) -> Option<PathBuf> {
    let (name, ext) = filter.as_args();
    let mut dialog = rfd::FileDialog::new().add_filter(name, ext);
    if let Some(directory) = directory.filter(|path| path.is_dir())
        && let Ok(directory) = std::fs::canonicalize(directory)
    {
        dialog = dialog.set_directory(directory);
    }

    dialog.pick_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_save_path_uses_json_extension() {
        assert_eq!(
            with_scene_extension(PathBuf::from("scene.ron")),
            PathBuf::from("scene.json")
        );
        assert_eq!(
            with_scene_extension(PathBuf::from("scene.json")),
            PathBuf::from("scene.json")
        );
        assert_eq!(
            with_scene_extension(PathBuf::from("scene")),
            PathBuf::from("scene.json")
        );
    }

    #[test]
    fn scene_file_dialogs_only_accept_json() {
        assert_eq!(FileFilter::Scene.as_args().1, &["json"]);
        assert_eq!(FileFilter::SceneSave.as_args().1, &["json"]);
    }

    #[test]
    fn clear_action_routes_to_scene_clear_command() {
        let (connection, channels) = orbis_app::editor::EditorConnection::new();
        let menu = MenuBarUi::default();
        menu.handle_interactions(
            &[UiInteraction::Action {
                widget: orbis_ui::WidgetId::new("file.clear"),
                action: UiActionId::new("file.clear"),
            }],
            &connection.commands,
        );

        assert!(matches!(
            channels.command_rx.try_recv(),
            Ok(orbis_app::editor::EditorCommand::Scene(
                orbis_app::editor::SceneCommand::Clear
            ))
        ));
    }

    #[test]
    fn recent_file_action_routes_the_selected_path() {
        let (connection, channels) = orbis_app::editor::EditorConnection::new();
        let mut menu = MenuBarUi::default();
        menu.scene_settings.recent = vec![
            ("scene.json".into(), "/tmp/scene.json".into()),
            ("other.json".into(), "/tmp/other.json".into()),
        ];
        menu.handle_interactions(
            &[UiInteraction::Action {
                widget: orbis_ui::WidgetId::new("file.recent.1"),
                action: UiActionId::new("file.recent.1"),
            }],
            &connection.commands,
        );

        assert!(matches!(
            channels.command_rx.try_recv(),
            Ok(orbis_app::editor::EditorCommand::Scene(
                orbis_app::editor::SceneCommand::Open(path)
            )) if path == std::path::PathBuf::from("/tmp/other.json")
        ));
    }

    #[test]
    fn unavailable_or_unknown_menu_actions_do_not_emit_commands() {
        let (connection, channels) = orbis_app::editor::EditorConnection::new();
        let menu = MenuBarUi::default();
        menu.handle_interactions(
            &[
                UiInteraction::Action {
                    widget: orbis_ui::WidgetId::new("edit.undo"),
                    action: UiActionId::new("edit.undo"),
                },
                UiInteraction::Action {
                    widget: orbis_ui::WidgetId::new("unknown"),
                    action: UiActionId::new("unknown"),
                },
            ],
            &connection.commands,
        );

        assert!(channels.command_rx.try_recv().is_err());
    }

    #[test]
    fn menu_bar_is_described_as_nested_semantic_menus() {
        let mut menu = MenuBarUi::default();
        menu.scene_settings.recent = vec![("scene.json".into(), "/tmp/scene.json".into())];

        let tree = menu.build_ir();
        let file = &tree.roots[0].children[0];
        assert!(matches!(&file.kind, UiNodeKind::Menu { label } if label == "File"));
        let recent = file
            .children
            .iter()
            .find(|node| node.id.as_str() == "file.recent")
            .unwrap();
        assert_eq!(recent.children[0].id.as_str(), "file.recent.0");
        assert!(
            matches!(&recent.children[0].kind, UiNodeKind::MenuItem { label, .. } if label == "scene.json")
        );
    }

    #[test]
    fn unavailable_edit_and_stats_actions_are_disabled() {
        let tree = MenuBarUi::default().build_ir();
        let nodes = &tree.roots[0].children;
        for (menu_id, action_id) in [
            ("menu.edit", "edit.undo"),
            ("menu.edit", "edit.redo"),
            ("menu.view", "view.stats"),
        ] {
            let menu = nodes
                .iter()
                .find(|node| node.id.as_str() == menu_id)
                .unwrap();
            let item = menu
                .children
                .iter()
                .find(|node| match &node.kind {
                    UiNodeKind::MenuItem { action, .. } => action.as_str() == action_id,
                    _ => false,
                })
                .unwrap();
            assert!(matches!(
                &item.kind,
                UiNodeKind::MenuItem { enabled: false, .. }
            ));
        }
    }

    #[test]
    fn empty_recent_menu_is_disabled_instead_of_emitting_an_action() {
        let tree = MenuBarUi::default().build_ir();
        let file = &tree.roots[0].children[0];
        let recent = file
            .children
            .iter()
            .find(|node| node.id.as_str() == "file.recent")
            .unwrap();
        assert!(matches!(
            &recent.children[0].kind,
            UiNodeKind::MenuItem { enabled: false, .. }
        ));
    }
}
