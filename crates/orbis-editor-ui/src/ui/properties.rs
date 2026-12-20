use super::ui_commands::UiCommands;
use crate::ui::properties_material_abstract;
use orbis_app::editor::{EntityId, InspectorData, InspectorSection, LightData, MaterialId};
use orbis_ui::{UiActionId, UiInteraction, UiNode, UiNodeKind, UiTree, UiValue};

#[derive(Default)]
pub struct PropertyUi {
    draft: Option<InspectorData>,
    inspector_revision: u64,
    selection: Vec<EntityId>,
    material_preview: Option<MaterialId>,
}

impl PropertyUi {
    pub(crate) fn update(&mut self, commands: &UiCommands) {
        let inspector = commands.inspector().cloned();
        if self.draft.as_ref().is_none_or(|draft| {
            inspector.as_ref().is_none_or(|data| data.entity != draft.entity)
        }) || self.inspector_revision != commands.inspector_revision() {
            self.draft = inspector;
            self.inspector_revision = commands.inspector_revision();
        }
        self.selection = commands.selection().to_vec();
    }

    pub(crate) fn build_ir(&mut self, shadow_map: Option<orbis_ui::UiTextureId>) -> UiTree {
        let mut children = Vec::new();
        let Some(inspector) = self.draft.as_ref() else {
            children.push(label("selection.count", format!("{} entities selected", self.selection.len())));
            for (index, entity) in self.selection.iter().enumerate() {
                children.push(label(format!("selection.{index}"), format!("Entity: {entity}")));
            }
            return UiTree::new(vec![panel("properties", "Properties", [620.0, 560.0], children)]);
        };

        children.push(label("properties.entity", format!("{}  [#{}]", inspector.name, inspector.entity)));
        children.push(section("tag", "Tag", vec![UiNode::new(
            "properties.name",
            UiNodeKind::InputText { label: "Name".into(), value: inspector.name.clone() },
        )]));

        for (index, item) in inspector.sections.iter().enumerate() {
            match item {
                InspectorSection::Transform(transform) => {
                    let controls = vec![
                        UiNode::new("properties.transform.translation", UiNodeKind::DragVec3 {
                            label: "Translation".into(), value: transform.translation,
                            speed: 0.1, min: None, max: None,
                        }),
                        UiNode::new("properties.transform.rotation", UiNodeKind::DragVec3 {
                            label: "Rotation".into(), value: transform.rotation,
                            speed: 0.01, min: None, max: None,
                        }),
                        UiNode::new("properties.transform.scale", UiNodeKind::DragVec3 {
                            label: "Scale".into(), value: transform.scale,
                            speed: 0.1, min: None, max: None,
                        }),
                        UiNode::new("properties.transform.reset", UiNodeKind::Button {
                            label: "Reset Transform".into(),
                            action: UiActionId::new("properties.transform.reset"),
                            tooltip: None, enabled: true,
                        }),
                        UiNode::new("properties.transform.reset_position", UiNodeKind::Button {
                            label: "Reset Position".into(),
                            action: UiActionId::new("properties.transform.reset_position"),
                            tooltip: None, enabled: true,
                        }),
                        UiNode::new("properties.transform.reset_rotation", UiNodeKind::Button {
                            label: "Reset Rotation".into(),
                            action: UiActionId::new("properties.transform.reset_rotation"),
                            tooltip: None, enabled: true,
                        }),
                    ];
                    children.push(section(format!("properties.section.{index}"), "Transform", controls));
                }
                InspectorSection::Mesh(mesh) => {
                    children.push(section(format!("properties.section.{index}"), "Mesh", vec![
                        label("properties.mesh.id", format!("Mesh: {}", mesh.id)),
                    ]));
                }
                InspectorSection::Materials(materials) => {
                    let mut nodes = Vec::new();
                    for material in materials {
                        nodes.push(UiNode::new(
                            format!("properties.material.{}", material.id.raw()),
                            UiNodeKind::Selectable {
                                label: material.name.clone(), icon: None,
                                selected: self.material_preview == Some(material.id),
                                action: UiActionId::new(format!("properties.material.select.{}", material.id.raw())),
                                tooltip: None,
                            },
                        ));
                    }
                    children.push(section(format!("properties.section.{index}"), "Materials", nodes));
                }
                InspectorSection::BoundingBox(bbox) => {
                    children.push(section(format!("properties.section.{index}"), "Bounding Box", vec![
                        label("properties.bbox.local_min", format!("Local min: {:?}", bbox.min)),
                        label("properties.bbox.local_max", format!("Local max: {:?}", bbox.max)),
                        label("properties.bbox.global_min", format!("Global min: {:?}", bbox.global_min)),
                        label("properties.bbox.global_max", format!("Global max: {:?}", bbox.global_max)),
                    ]));
                }
                InspectorSection::Light(light) => {
                    let mut nodes = vec![
                        UiNode::new("properties.light.color", UiNodeKind::ColorEdit3 {
                            label: "Color".into(), value: light.color,
                        }),
                        checkbox("properties.light.directional", "Directional", light.directional),
                        checkbox("properties.light.cast_shadow", "Cast Shadow", light.cast_shadow),
                    ];
                    if light.cast_shadow {
                        nodes.push(checkbox("properties.light.frustum", "Frustum", light.frustum));
                        if let Some(texture) = shadow_map {
                            nodes.push(UiNode::new("properties.light.shadow_map", UiNodeKind::Image {
                                texture, size: [200.0, 200.0],
                            }));
                        }
                    }
                    children.push(section(format!("properties.section.{index}"), "Light", nodes));
                }
            }
        }
        UiTree::new(vec![panel("properties", "Properties", [620.0, 560.0], children)])
    }

    pub(crate) fn build_material_legacy(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        commands: &orbis_app::editor::EditorCommandClient,
        material_preview_texture: Option<orbis_ui::UiTextureId>,
        textures: &[orbis_app::editor::TextureData],
    ) -> Option<MaterialId> {
        use orbis_app::editor::InspectorSection;
        use orbis_ui::WindowDesc;

        let materials = self.draft.as_mut().and_then(|inspector| {
            inspector.sections.iter_mut().find_map(|section| match section {
                InspectorSection::Materials(materials) => Some(materials),
                _ => None,
            })
        });
        let Some(materials) = materials else {
            self.material_preview = None;
            return None;
        };

        if !materials.iter().any(|material| Some(material.id) == self.material_preview) {
            self.material_preview = None;
        }
        let mut selected_preview = self.material_preview;
        let mut window = WindowDesc::new("Material Properties");
        window.size = Some([620.0, 560.0]);
        ui.window(&window, &mut |ui| {
            for material in materials {
                let mut selected = selected_preview == Some(material.id);
                if ui.selectable(&material.name, &mut selected) {
                    selected_preview = Some(material.id);
                }
                if selected_preview == Some(material.id)
                    && ui.collapsing_header(&format!("{} Properties", material.name), true)
                    && properties_material_abstract::draw(ui, material, textures)
                {
                    properties_material_abstract::send_update(commands, material);
                }
            }
            if selected_preview.is_some() && let Some(texture) = material_preview_texture {
                ui.separator();
                ui.text("Material Preview");
                ui.image(texture, [180.0, 180.0]);
            }
        });
        self.material_preview = selected_preview;
        selected_preview
    }

    pub(crate) fn handle_interactions(
        &mut self,
        interactions: &[UiInteraction],
        commands: &orbis_app::editor::EditorCommandClient,
    ) {
        use orbis_app::editor::{EntityCommand, TransformData};

        let Some(inspector) = self.draft.as_mut() else { return };
        let entity = inspector.entity;
        for interaction in interactions {
            match interaction {
                UiInteraction::ValueChanged { widget, value } => match widget.as_str() {
                    "properties.name" => if let UiValue::Text(name) = value {
                        inspector.name = name.clone();
                        commands.send(EntityCommand::SetName { entity, name: name.clone() });
                    },
                    "properties.transform.translation" | "properties.transform.rotation"
                    | "properties.transform.scale" => if let UiValue::Vec3(value) = value {
                        if let Some(InspectorSection::Transform(transform)) = inspector.sections.iter_mut()
                            .find(|section| matches!(section, InspectorSection::Transform(_)))
                        {
                            match widget.as_str() {
                                "properties.transform.translation" => transform.translation = *value,
                                "properties.transform.rotation" => transform.rotation = *value,
                                _ => transform.scale = *value,
                            }
                            commands.send(EntityCommand::SetTransform { entity, transform: transform.clone() });
                        }
                    },
                    "properties.light.color" | "properties.light.directional"
                    | "properties.light.cast_shadow" | "properties.light.frustum" => {
                        if let Some(InspectorSection::Light(light)) = inspector.sections.iter_mut()
                            .find(|section| matches!(section, InspectorSection::Light(_)))
                        {
                            match (widget.as_str(), value) {
                                ("properties.light.color", UiValue::Vec3(value)) => light.color = *value,
                                ("properties.light.directional", UiValue::Bool(value)) => light.directional = *value,
                                ("properties.light.cast_shadow", UiValue::Bool(value)) => light.cast_shadow = *value,
                                ("properties.light.frustum", UiValue::Bool(value)) => light.frustum = *value,
                                _ => continue,
                            }
                            commands.send(EntityCommand::SetLight { entity, light: light.clone() });
                        }
                    }
                    _ => {}
                },
                UiInteraction::EditStarted { widget } if widget.as_str().starts_with("properties.transform.") => {
                    commands.send(EntityCommand::BeginTransformEdit { entity });
                }
                UiInteraction::EditFinished { widget } if widget.as_str().starts_with("properties.transform.") => {
                    commands.send(EntityCommand::EndTransformEdit { entity });
                }
                UiInteraction::Action { action, .. } => {
                    let transform = inspector.sections.iter().find_map(|section| match section {
                        InspectorSection::Transform(value) => Some(value.clone()),
                        _ => None,
                    });
                    if let Some(mut transform) = transform {
                        match action.as_str() {
                            "properties.transform.reset" => transform = TransformData {
                                translation: [0.0; 3], rotation: [0.0; 3], scale: [1.0; 3],
                            },
                            "properties.transform.reset_position" => transform.translation = [0.0; 3],
                            "properties.transform.reset_rotation" => transform.rotation = [0.0; 3],
                            _ => continue,
                        }
                        if let Some(InspectorSection::Transform(current)) = inspector.sections.iter_mut()
                            .find(|section| matches!(section, InspectorSection::Transform(_)))
                        {
                            *current = transform.clone();
                        }
                        commands.send(EntityCommand::BeginTransformEdit { entity });
                        commands.send(EntityCommand::SetTransform { entity, transform });
                        commands.send(EntityCommand::EndTransformEdit { entity });
                    }
                }
                UiInteraction::Selection { action, .. } => {
                    if let Some(raw) = action.as_str().strip_prefix("properties.material.select.")
                        && let Ok(raw) = raw.parse::<u32>()
                    {
                        self.material_preview = inspector.sections.iter().find_map(|section| match section {
                            InspectorSection::Materials(materials) => materials.iter()
                                .find(|material| material.id.raw() == raw).map(|material| material.id),
                            _ => None,
                        });
                    }
                }
                _ => {}
            }
        }
    }
}

fn panel(id: impl Into<String>, title: &str, size: [f32; 2], children: Vec<UiNode>) -> UiNode {
    UiNode::new(id, UiNodeKind::Panel { title: title.into(), size: Some(size) }).with_children(children)
}

fn section(id: impl Into<String>, title: &str, children: Vec<UiNode>) -> UiNode {
    UiNode::new(id, UiNodeKind::TreeNode {
        label: title.into(), icon: None, selected: false, expanded: true,
        action: None, row_actions: Vec::new(), context_menu: Vec::new(),
    }).with_children(children)
}

fn label(id: impl Into<String>, text: String) -> UiNode {
    UiNode::new(id, UiNodeKind::Label { text })
}

fn checkbox(id: &str, label: &str, checked: bool) -> UiNode {
    UiNode::new(id, UiNodeKind::Checkbox {
        label: label.into(), checked,
        action: UiActionId::new(format!("{id}.changed")), enabled: true,
    })
}
