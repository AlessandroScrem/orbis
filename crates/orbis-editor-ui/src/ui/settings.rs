use orbis_app::editor::{
    EditorResourceStatsData, EditorSettingsData, EditorStatisticsData, IblData,
};
use orbis_ui::{UiActionId, UiInteraction, UiNode, UiNodeKind, UiTree, UiValue};

#[derive(Default)]
pub struct SettingsUi {
    settings: Option<EditorSettingsData>,
    statistics: Option<EditorStatisticsData>,
    resource_stats: Option<EditorResourceStatsData>,
    ibls: Vec<IblData>,
    adapter_string: String,
}

impl SettingsUi {
    pub(crate) fn new(adapter_string: String) -> Self {
        Self {
            adapter_string,
            settings: None,
            statistics: None,
            resource_stats: None,
            ibls: Vec::new(),
        }
    }

    pub(crate) fn update(&mut self, commands: &super::ui_commands::UiCommands) {
        self.settings = commands.settings().cloned();
        self.statistics = commands.statistics().cloned();
        self.resource_stats = commands.resource_stats().cloned();
        self.ibls = commands.ibls().to_vec();
    }

    pub(crate) fn build_ir(&self, snapshot: &super::composition::EditorUiSnapshot) -> UiTree {
        let Some(settings) = self.settings.as_ref() else {
            return UiTree::new(vec![panel(vec![label(
                "settings.loading",
                "Loading settings...",
            )])]);
        };

        let mut sections = Vec::new();
        let mut resource_nodes = Vec::new();
        if let Some(stats) = self.resource_stats.as_ref() {
            resource_nodes.extend([
                resource_stat("settings.resources.textures", "Textures", &stats.textures),
                resource_stat(
                    "settings.resources.materials",
                    "Materials",
                    &stats.materials,
                ),
                resource_stat("settings.resources.meshes", "Meshes", &stats.meshes),
                resource_stat("settings.resources.ibl", "IBL", &stats.ibl),
                UiNode::new("settings.resources.separator", UiNodeKind::Separator),
                resource_stat(
                    "settings.resources.gpu_textures",
                    "GPU Textures",
                    &stats.gpu_textures,
                ),
                resource_stat(
                    "settings.resources.gpu_materials",
                    "GPU Materials",
                    &stats.gpu_materials,
                ),
                resource_stat(
                    "settings.resources.gpu_meshes",
                    "GPU Meshes",
                    &stats.gpu_meshes,
                ),
                resource_stat(
                    "settings.resources.gpu_shadows",
                    "GPU Shadows",
                    &stats.gpu_shadows,
                ),
                resource_stat("settings.resources.gpu_ibl", "GPU IBL", &stats.gpu_ibl),
            ]);
        }
        sections.push(section(
            "settings.resources",
            "Resource Stats",
            resource_nodes,
        ));

        let mut statistics = Vec::new();
        if let Some(stats) = self.statistics.as_ref() {
            statistics.extend([
                label("settings.stats.fps", format!("FPS: {:.1}", stats.fps)),
                label(
                    "settings.stats.frametime",
                    format!("Frametime: {:.2} ms", stats.frametime * 1000.0),
                ),
                label(
                    "settings.stats.opaque",
                    format!(
                        "Opaque: {} calls | {} instances",
                        stats.opaque_draw_calls, stats.opaque_instances
                    ),
                ),
                label(
                    "settings.stats.transmission",
                    format!(
                        "Transmission: {} calls | {} instances",
                        stats.transmission_draw_calls, stats.transmission_instances
                    ),
                ),
                label(
                    "settings.stats.adapter",
                    format!("Adapter: {}", self.adapter_string),
                ),
            ]);
        } else {
            statistics.push(label("settings.stats.loading", "Collecting statistics..."));
        }
        sections.push(section("settings.statistics", "Statistics", statistics));

        let toggles = vec![
            checkbox("settings.toggle.mips", "Mips with CS", settings.mips_cp),
            checkbox("settings.toggle.light", "Light", settings.light_enable),
            checkbox("settings.toggle.ibl", "IBL", settings.ibl_enable),
            checkbox("settings.toggle.skybox", "Skybox", settings.skybox_enable),
            checkbox(
                "settings.toggle.skybox_blur",
                "Skybox blur",
                settings.skybox_enable_blur,
            ),
            checkbox("settings.toggle.axis", "Axis", settings.axis_enable),
            checkbox("settings.toggle.bbox", "Bounding box", settings.bbox_enable),
        ];
        let mut toggles = toggles;
        if settings.bbox_enable {
            toggles.push(checkbox(
                "settings.toggle.bbox_aligned",
                "Box aligned",
                settings.bbox_axis_aligned,
            ));
        }
        toggles.extend([
            slider(
                "settings.exposure",
                "Scene Exposure",
                settings.exposure,
                0.001,
                64.0,
                true,
            ),
            slider(
                "settings.ibl_intensity",
                "IBL Intensity",
                settings.ibl_intensity,
                0.01,
                10_000.0,
                true,
            ),
            slider(
                "settings.env_rotation",
                "Env rotation",
                settings.env_rotation,
                0.0,
                360.0,
                false,
            ),
        ]);
        const DEBUG: [&str; 18] = [
            "None",
            "TextureCoords0",
            "TextureCoords1",
            "Base Color",
            "Normal Texture",
            "Geometry Normal",
            "Geometry Tangent",
            "Geometry Bitangent",
            "Geometry Tangent W",
            "ShadingNormal",
            "Metallic",
            "Roughness",
            "Emissive",
            "Occlusion",
            "Transmission",
            "VolumeThickness",
            "SheenColor",
            "SheenRoughness",
        ];
        toggles.push(combo(
            "settings.debug",
            "Debug Mode",
            &DEBUG,
            settings.debug_code as usize,
        ));
        const TONEMAP: [&str; 9] = [
            "Khronos PBR Neutral",
            "ACES",
            "Filmic",
            "Lottes",
            "Reinhard",
            "Reinhard2",
            "Uchimura",
            "Uncharted2",
            "Exponential",
        ];
        toggles.push(combo(
            "settings.tonemap",
            "Tonemap",
            &TONEMAP,
            settings.tonemap_filter as usize,
        ));
        sections.push(section("settings.toggles", "Toggles", toggles));

        let mut ibl_nodes = Vec::new();
        for ibl in &self.ibls {
            let mut row = vec![UiNode::new(
                format!("settings.ibl.select.{}", ibl.id.raw()),
                UiNodeKind::Selectable {
                    label: format!("IBL #{}", ibl.id.raw()),
                    icon: None,
                    selected: false,
                    action: UiActionId::new(format!("settings.ibl.select:{}", ibl.id.raw())),
                    tooltip: None,
                },
            )];
            if let Some(texture) = snapshot.textures.get(&ibl.texture.raw()) {
                row.push(UiNode::new(
                    format!("settings.ibl.image.{}", ibl.id.raw()),
                    UiNodeKind::Image {
                        texture: *texture,
                        size: [60.0, 60.0],
                    },
                ));
            }
            ibl_nodes.push(
                UiNode::new(
                    format!("settings.ibl.row.{}", ibl.id.raw()),
                    UiNodeKind::Row,
                )
                .with_children(row),
            );
        }
        if ibl_nodes.is_empty() {
            ibl_nodes.push(label("settings.ibl.empty", "No IBL loaded"));
        }
        ibl_nodes.push(button("settings.ibl.add", "Add IBL", "settings.ibl.add"));
        sections.push(section("settings.ibl", "IBL", ibl_nodes));

        sections.push(section(
            "settings.camera",
            "Camera",
            vec![
                label(
                    "settings.camera.fov_value",
                    format!("FOV: {:.1}", settings.camera_fov),
                ),
                button(
                    "settings.camera.recenter",
                    "Recenter",
                    "settings.camera.recenter",
                ),
                drag(
                    "settings.camera.fov",
                    "FOV",
                    settings.camera_fov,
                    1.0,
                    Some(1.0),
                    Some(179.0),
                ),
                drag(
                    "settings.camera.distance",
                    "Distance",
                    settings.camera_distance,
                    1.0,
                    Some(0.0),
                    None,
                ),
                drag(
                    "settings.camera.near",
                    "Near",
                    settings.camera_near,
                    0.1,
                    Some(0.01),
                    None,
                ),
                drag(
                    "settings.camera.far",
                    "Far",
                    settings.camera_far,
                    1.0,
                    Some(0.1),
                    None,
                ),
            ],
        ));

        UiTree::new(vec![panel(sections)])
    }

    pub(crate) fn handle_interactions(
        &mut self,
        interactions: &[UiInteraction],
        commands: &orbis_app::editor::EditorCommandClient,
    ) {
        use orbis_app::editor::{AssetCommand, CameraCommand, GlobalCommand, SelectionCommand};

        for interaction in interactions {
            match interaction {
                UiInteraction::ValueChanged { widget, value } => {
                    let command = match (widget.as_str(), value) {
                        ("settings.toggle.mips", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetMipsWithCompute(*v))
                        }
                        ("settings.toggle.light", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetLightEnable(*v))
                        }
                        ("settings.toggle.ibl", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetIblEnable(*v))
                        }
                        ("settings.toggle.skybox", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetSkyboxEnable(*v))
                        }
                        ("settings.toggle.skybox_blur", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetSkyboxBlur(*v))
                        }
                        ("settings.toggle.axis", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetAxisEnable(*v))
                        }
                        ("settings.toggle.bbox", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetBoundingBoxEnable(*v))
                        }
                        ("settings.toggle.bbox_aligned", UiValue::Bool(v)) => {
                            Some(GlobalCommand::SetBoundingBoxAxisAligned(*v))
                        }
                        ("settings.exposure", UiValue::F32(v)) => {
                            Some(GlobalCommand::SetExposure(*v))
                        }
                        ("settings.ibl_intensity", UiValue::F32(v)) => {
                            Some(GlobalCommand::SetIblIntensity(*v))
                        }
                        ("settings.env_rotation", UiValue::F32(v)) => {
                            Some(GlobalCommand::SetEnvironmentRotation(*v))
                        }
                        ("settings.debug", UiValue::Index(v)) => {
                            Some(GlobalCommand::SetDebugCode(*v as u32))
                        }
                        ("settings.tonemap", UiValue::Index(v)) => {
                            Some(GlobalCommand::SetTonemap(*v as u32))
                        }
                        ("settings.camera.fov", UiValue::F32(v)) => {
                            commands.send(CameraCommand::SetFov(*v));
                            None
                        }
                        ("settings.camera.distance", UiValue::F32(v)) => {
                            commands.send(CameraCommand::SetDistance(*v));
                            None
                        }
                        ("settings.camera.near", UiValue::F32(v)) => {
                            let far = self
                                .settings
                                .as_ref()
                                .map_or(100.0, |settings| settings.camera_far);
                            if let Some(settings) = self.settings.as_mut() {
                                settings.camera_near = *v;
                            }
                            commands.send(CameraCommand::SetNearFar { near: *v, far });
                            None
                        }
                        ("settings.camera.far", UiValue::F32(v)) => {
                            let near = self
                                .settings
                                .as_ref()
                                .map_or(0.1, |settings| settings.camera_near);
                            if let Some(settings) = self.settings.as_mut() {
                                settings.camera_far = *v;
                            }
                            commands.send(CameraCommand::SetNearFar { near, far: *v });
                            None
                        }
                        _ => None,
                    };
                    if let Some(command) = command {
                        commands.send(command);
                    }
                }
                UiInteraction::Action { action, .. } => match action.as_str() {
                    "settings.camera.recenter" => commands.send(CameraCommand::Recenter),
                    "settings.ibl.add" => {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("hdr", &["hdr"])
                            .pick_file()
                        {
                            commands.send(AssetCommand::AddIbl(path));
                        }
                    }
                    _ => {}
                },
                UiInteraction::Selection { action, .. }
                    if action.as_str().starts_with("settings.ibl.select:") =>
                {
                    if let Ok(raw) = action
                        .as_str()
                        .trim_start_matches("settings.ibl.select:")
                        .parse::<u32>()
                        && let Some(ibl) = self.ibls.iter().find(|ibl| ibl.id.raw() == raw)
                    {
                        commands.send(SelectionCommand::SelectIbl { id: ibl.id });
                    }
                }
                _ => {}
            }
        }
    }
}

fn panel(children: Vec<UiNode>) -> UiNode {
    UiNode::new(
        "settings.panel",
        UiNodeKind::Panel {
            title: "Settings".into(),
            size: Some([320.0, 500.0]),
        },
    )
    .with_children(children)
}

fn section(id: &str, title: &str, children: Vec<UiNode>) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::TreeNode {
            label: title.into(),
            icon: None,
            selected: false,
            expanded: true,
            action: None,
            row_actions: Vec::new(),
            context_menu: Vec::new(),
        },
    )
    .with_children(children)
}

fn label(id: &str, text: impl Into<String>) -> UiNode {
    UiNode::new(id, UiNodeKind::Label { text: text.into() })
}

fn checkbox(id: &str, label: &str, checked: bool) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::Checkbox {
            label: label.into(),
            checked,
            action: UiActionId::new(format!("{id}.changed")),
            enabled: true,
        },
    )
}

fn slider(id: &str, label: &str, value: f32, min: f32, max: f32, logarithmic: bool) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::SliderF32 {
            label: label.into(),
            value,
            min,
            max,
            logarithmic,
        },
    )
}

fn drag(
    id: &str,
    label: &str,
    value: f32,
    speed: f32,
    min: Option<f32>,
    max: Option<f32>,
) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::DragF32 {
            label: label.into(),
            value,
            speed,
            min,
            max,
        },
    )
}

fn combo(id: &str, label: &str, options: &[&str], selected: usize) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::Combo {
            label: label.into(),
            options: options.iter().map(|option| (*option).to_owned()).collect(),
            selected: selected.min(options.len().saturating_sub(1)),
        },
    )
}

fn button(id: &str, label: &str, action: &str) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::Button {
            label: label.into(),
            action: UiActionId::new(action),
            tooltip: None,
            enabled: true,
        },
    )
}

fn resource_stat(id: &str, label: &str, stats: &orbis_app::editor::ResourceStatsData) -> UiNode {
    label_node(
        id,
        format!(
            "{label}: {} ({})",
            stats.count,
            format_bytes(stats.estimated_bytes)
        ),
    )
}

fn label_node(id: &str, text: String) -> UiNode {
    label(id, text)
}

fn format_bytes(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GiB", value / GB)
    } else if value >= MB {
        format!("{:.2} MiB", value / MB)
    } else if value >= KB {
        format!("{:.2} KiB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(nodes: &'a [UiNode], id: &str) -> Option<&'a UiNode> {
        nodes.iter().find_map(|node| {
            if node.id.as_str() == id {
                Some(node)
            } else {
                find(&node.children, id)
            }
        })
    }

    #[test]
    fn settings_are_described_by_semantic_widgets() {
        let mut settings_ui = SettingsUi::new("Test Adapter".into());
        settings_ui.settings = Some(EditorSettingsData {
            light_enable: true,
            ibl_enable: false,
            skybox_enable: true,
            skybox_enable_blur: false,
            axis_enable: true,
            bbox_enable: true,
            bbox_axis_aligned: false,
            mips_cp: true,
            env_rotation: 45.0,
            debug_code: 3,
            exposure: 2.0,
            ibl_intensity: 4.0,
            tonemap_filter: 1,
            camera_fov: 60.0,
            camera_distance: 10.0,
            camera_near: 0.1,
            camera_far: 100.0,
        });

        let tree = settings_ui.build_ir(&Default::default());
        let nodes = &tree.roots[0].children;

        assert!(matches!(
            find(nodes, "settings.toggle.light").map(|node| &node.kind),
            Some(UiNodeKind::Checkbox { checked: true, .. })
        ));
        assert!(matches!(
            find(nodes, "settings.exposure").map(|node| &node.kind),
            Some(UiNodeKind::SliderF32 { value, min, max, logarithmic: true, .. })
                if *value == 2.0 && *min == 0.001 && *max == 64.0
        ));
        assert!(matches!(
            find(nodes, "settings.debug").map(|node| &node.kind),
            Some(UiNodeKind::Combo { selected: 3, .. })
        ));
        assert!(matches!(
            find(nodes, "settings.camera.near").map(|node| &node.kind),
            Some(UiNodeKind::DragF32 { value, .. }) if *value == 0.1
        ));
        assert!(matches!(
            find(nodes, "settings.ibl.add").map(|node| &node.kind),
            Some(UiNodeKind::Button { action, .. }) if action.as_str() == "settings.ibl.add"
        ));
        assert!(find(nodes, "settings.shadow.image").is_none());
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;
    use orbis_app::editor::{CameraCommand, EditorCommand, EditorConnection, GlobalCommand};

    fn test_settings() -> EditorSettingsData {
        EditorSettingsData {
            light_enable: true,
            ibl_enable: true,
            skybox_enable: true,
            skybox_enable_blur: false,
            axis_enable: true,
            bbox_enable: true,
            bbox_axis_aligned: false,
            mips_cp: true,
            env_rotation: 0.0,
            debug_code: 0,
            exposure: 1.0,
            ibl_intensity: 1.0,
            tonemap_filter: 0,
            camera_fov: 60.0,
            camera_distance: 10.0,
            camera_near: 0.1,
            camera_far: 100.0,
        }
    }

    #[test]
    fn settings_values_are_routed_and_camera_planes_keep_same_frame_edits() {
        let (connection, channels) = EditorConnection::new();
        let mut settings = SettingsUi {
            settings: Some(test_settings()),
            ..Default::default()
        };
        let interactions = [
            UiInteraction::ValueChanged {
                widget: orbis_ui::WidgetId::new("settings.toggle.light"),
                value: UiValue::Bool(false),
            },
            UiInteraction::ValueChanged {
                widget: orbis_ui::WidgetId::new("settings.camera.near"),
                value: UiValue::F32(0.25),
            },
            UiInteraction::ValueChanged {
                widget: orbis_ui::WidgetId::new("settings.camera.far"),
                value: UiValue::F32(250.0),
            },
        ];

        settings.handle_interactions(&interactions, &connection.commands);

        assert!(matches!(
            channels.command_rx.try_recv(),
            Ok(EditorCommand::Global(GlobalCommand::SetLightEnable(false)))
        ));
        match channels.command_rx.try_recv() {
            Ok(EditorCommand::Camera(CameraCommand::SetNearFar { near, far })) => {
                assert_eq!((near, far), (0.25, 100.0));
            }
            command => panic!("unexpected command: {command:?}"),
        }
        match channels.command_rx.try_recv() {
            Ok(EditorCommand::Camera(CameraCommand::SetNearFar { near, far })) => {
                assert_eq!((near, far), (0.25, 250.0));
            }
            command => panic!("unexpected command: {command:?}"),
        }
    }
}
