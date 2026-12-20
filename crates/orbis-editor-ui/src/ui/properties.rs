use super::ui_commands::UiCommands;
use crate::ui::properties_material_abstract;
use orbis_app::editor::{EntityId, InspectorData, MaterialId};

#[derive(Default)]
pub struct PropertyUi {
    inspector: Option<InspectorData>,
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
            self.draft = inspector.clone();
            self.inspector_revision = commands.inspector_revision();
        }
        self.inspector = inspector;
        self.selection = commands.selection().to_vec();
    }
}

impl PropertyUi {
    pub(crate) fn build_abstract(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        commands: &orbis_app::editor::EditorCommandClient,
        material_preview_texture: Option<orbis_ui::UiTextureId>,
        shadow_map_texture: Option<orbis_ui::UiTextureId>,
        textures: &[orbis_app::editor::TextureData],
    ) -> Option<MaterialId> {
        use orbis_app::editor::{EntityCommand, InspectorSection, TransformData};
        use orbis_ui::WindowDesc;

        let mut window = WindowDesc::new("Properties");
        window.size = Some([620.0, 560.0]);

        let has_selected_material = self.draft.as_ref().is_some_and(|inspector| {
            inspector.sections.iter().any(|section| {
                matches!(
                    section,
                    InspectorSection::Materials(materials)
                        if materials.iter().any(|material| Some(material.id) == self.material_preview)
                )
            })
        });
        if !has_selected_material {
            self.material_preview = None;
        }
        let mut material_preview = self.material_preview;

        ui.window(&window, &mut |ui| {
            let Some(inspector) = self.draft.as_mut() else {
                ui.text(&format!("{} entities selected", self.selection.len()));
                for entity in &self.selection {
                    ui.text(&format!("Entity: {entity}"));
                }
                return;
            };

            ui.text(&format!("{}  [#{}]", inspector.name, inspector.entity));
            ui.separator();

            if ui.collapsing_header("Tag", true)
                && ui.input_text("Name", &mut inspector.name)
            {
                commands.send(EntityCommand::SetName {
                    entity: inspector.entity,
                    name: inspector.name.clone(),
                });
            }

            let entity = inspector.entity;
            for section in &mut inspector.sections {
                    match section {
                        InspectorSection::Transform(transform) => {
                            if ui.collapsing_header("Transform", true) {
                                let mut changed = false;
                                let mut activated = false;
                                let mut deactivated = false;

                                changed |= ui.drag_vec3(
                                    "Translation",
                                    &mut transform.translation,
                                    orbis_ui::DragConfig { speed: 0.1, ..Default::default() },
                                );
                                activated |= ui.is_item_activated();
                                deactivated |= ui.is_item_deactivated_after_edit();

                                changed |= ui.drag_vec3(
                                    "Rotation",
                                    &mut transform.rotation,
                                    orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
                                );
                                activated |= ui.is_item_activated();
                                deactivated |= ui.is_item_deactivated_after_edit();

                                changed |= ui.drag_vec3(
                                    "Scale",
                                    &mut transform.scale,
                                    orbis_ui::DragConfig { speed: 0.1, ..Default::default() },
                                );
                                activated |= ui.is_item_activated();
                                deactivated |= ui.is_item_deactivated_after_edit();

                                if activated {
                                    commands.send(EntityCommand::BeginTransformEdit { entity });
                                }
                                if changed {
                                    commands.send(EntityCommand::SetTransform {
                                        entity,
                                        transform: transform.clone(),
                                    });
                                }
                                if deactivated {
                                    commands.send(EntityCommand::EndTransformEdit { entity });
                                }

                                if ui.small_button("Reset Transform") {
                                    *transform = TransformData {
                                        translation: [0.0; 3],
                                        rotation: [0.0; 3],
                                        scale: [1.0; 3],
                                    };
                                    reset_transform(commands, entity, transform.clone());
                                }
                                ui.same_line();
                                if ui.small_button("Reset Position") {
                                    transform.translation = [0.0; 3];
                                    reset_transform(commands, entity, transform.clone());
                                }
                                ui.same_line();
                                if ui.small_button("Reset Rotation") {
                                    transform.rotation = [0.0; 3];
                                    reset_transform(commands, entity, transform.clone());
                                }
                            }
                        }
                        InspectorSection::Mesh(mesh) => {
                            if ui.collapsing_header("Mesh", true) {
                                ui.text(&format!("Mesh: {}", mesh.id));
                            }
                        }
                        InspectorSection::Materials(materials) => {
                            if ui.collapsing_header("Materials", true) {
                                for material in materials {
                                    let mut selected = material_preview == Some(material.id);
                                    if ui.selectable(&material.name, &mut selected) {
                                        material_preview = Some(material.id);
                                    }

                                    if ui.collapsing_header(
                                        &format!("{} Properties", material.name),
                                        false,
                                    ) && properties_material_abstract::draw(ui, material, textures)
                                    {
                                        properties_material_abstract::send_update(
                                            commands,
                                            material,
                                        );
                                    }
                                }

                                if material_preview.is_some()
                                    && let Some(texture) = material_preview_texture
                                {
                                    ui.separator();
                                    ui.text("Material Preview");
                                    ui.image(texture, [180.0, 180.0]);
                                }
                            }
                        }
                        InspectorSection::BoundingBox(bbox) => {
                            if ui.collapsing_header("Bounding Box", true) {
                                ui.text(&format!("Local min: {:?}", bbox.min));
                                ui.text(&format!("Local max: {:?}", bbox.max));
                                ui.separator();
                                ui.text(&format!("Global min: {:?}", bbox.global_min));
                                ui.text(&format!("Global max: {:?}", bbox.global_max));
                            }
                        }
                        InspectorSection::Light(light) => {
                            if ui.collapsing_header("Light", true) {
                                let mut changed = false;
                                changed |= ui.color_edit3("Color", &mut light.color);
                                changed |= ui.checkbox("Directional", &mut light.directional);
                                changed |= ui.checkbox("Cast Shadow", &mut light.cast_shadow);
                                if light.cast_shadow {
                                    changed |= ui.checkbox("Frustum", &mut light.frustum);
                                    if let Some(texture) = shadow_map_texture {
                                        ui.image(texture, [200.0, 200.0]);
                                    }
                                }
                                if changed {
                                    commands.send(EntityCommand::SetLight {
                                        entity,
                                        light: light.clone(),
                                    });
                                }
                            }
                        }
                    }
            }
        });
        self.material_preview = material_preview;
        material_preview
    }
}



fn reset_transform(
    commands: &orbis_app::editor::EditorCommandClient,
    entity: EntityId,
    transform: orbis_app::editor::TransformData,
) {
    commands.send(orbis_app::editor::EntityCommand::BeginTransformEdit { entity });
    commands.send(orbis_app::editor::EntityCommand::SetTransform { entity, transform });
    commands.send(orbis_app::editor::EntityCommand::EndTransformEdit { entity });
}
