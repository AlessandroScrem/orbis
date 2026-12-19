use super::ui_commands::UiCommands;
use super::ui_layer::{Layer, UiContext};
use crate::ui::{properties_material, properties_material_abstract, properties_transform};
use imgui::{Condition, Image, TreeNodeFlags, Ui};
use orbis_app::editor::{EntityCommand, EntityId, InspectorData, InspectorSection, LightData};

#[derive(Default)]
pub struct PropertyUi {
    inspector: Option<InspectorData>,
    draft: Option<InspectorData>,
    inspector_revision: u64,
    selection: Vec<EntityId>,
    material_preview: Option<orbis_engine::MaterialId>,
}

impl Layer for PropertyUi {
    fn update(&mut self, commands: &UiCommands) {
        let inspector = commands.inspector().cloned();

        if self.draft.as_ref().is_none_or(|draft| {
            inspector
                .as_ref()
                .is_none_or(|data| data.entity != draft.entity)
        }) || self.inspector_revision != commands.inspector_revision()
        {
            self.draft = inspector.clone();
            self.inspector_revision = commands.inspector_revision();
        }

        self.inspector = inspector;
        self.selection = commands.selection().to_vec();
    }

    fn build(&mut self, ui: &Ui, ctx: &mut UiContext) {
        let window = ui
            .window("Properties")
            .size([620.0, 560.0], Condition::FirstUseEver);
        window.build(|| draw_inspector(ui, ctx, self.draft.as_mut(), &self.selection));
    }
}

fn draw_inspector(
    ui: &Ui,
    ctx: &mut UiContext,
    inspector: Option<&mut InspectorData>,
    selection: &[EntityId],
) {
    let Some(inspector) = inspector else {
        ui.text(format!("{} entities selected", selection.len()));
        for entity in selection {
            ui.text(format!("Entity: {}", entity));
        }
        return;
    };

    ui.text(format!("{}  [#{}]", inspector.name, inspector.entity));
    ui.separator();

    draw_inspector_name(ui, ctx, inspector);

    let _disabled = ui.begin_disabled(!inspector.visible);

    let entity = inspector.entity;
    for section in &mut inspector.sections {
        match section {
            InspectorSection::Transform(transform) => {
                properties_transform::draw(ui, ctx, entity, transform);
            }
            InspectorSection::Mesh(mesh) => draw_mesh(ui, mesh),
            InspectorSection::Materials(materials) => properties_material::draw(ui, ctx, materials),
            InspectorSection::BoundingBox(bbox) => draw_bounding_box(ui, bbox),
            InspectorSection::Light(light) => draw_light(ui, ctx, entity, light),
        }
    }
}

fn draw_inspector_name(ui: &Ui, ctx: &UiContext, inspector: &mut InspectorData) {
    if !ui.collapsing_header(
        "Tag",
        TreeNodeFlags::DEFAULT_OPEN | TreeNodeFlags::ALLOW_ITEM_OVERLAP,
    ) {
        return;
    }

    if ui.input_text("Name", &mut inspector.name).build() {
        ctx.commands.send(EntityCommand::SetName {
            entity: inspector.entity,
            name: inspector.name.clone(),
        });
    }
}

fn draw_mesh(ui: &Ui, mesh: &orbis_app::editor::MeshData) {
    if ui.collapsing_header("Mesh", TreeNodeFlags::DEFAULT_OPEN) {
        ui.text(format!("Mesh: {}", mesh.id));
    }
}

fn draw_bounding_box(ui: &Ui, bbox: &orbis_app::editor::BoundingBoxData) {
    if ui.collapsing_header("Bounding Box", TreeNodeFlags::DEFAULT_OPEN) {
        ui.text(format!("Local min: {:?}", bbox.min));
        ui.text(format!("Local max: {:?}", bbox.max));
        ui.separator();
        ui.text(format!("Global min: {:?}", bbox.global_min));
        ui.text(format!("Global max: {:?}", bbox.global_max));
    }
}

fn draw_light(ui: &Ui, ctx: &UiContext, entity: EntityId, light: &mut LightData) {
    if !ui.collapsing_header("Light", TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }

    if draw_light_properties(ui, light) {
        ctx.commands.send(EntityCommand::SetLight {
            entity,
            light: light.clone(),
        });
    }

    if light.cast_shadow
        && let Some(texture) = ctx.textures.shadow_map
    {
        Image::new(texture, [200.0, 200.0]).build(ui);
    }
}

fn draw_light_properties(ui: &Ui, light: &mut LightData) -> bool {
    let mut edited = false;
    edited |= ui.color_edit3("Color", &mut light.color);
    edited |= ui.checkbox("Directional", &mut light.directional);
    edited |= ui.checkbox("Cast Shadow", &mut light.cast_shadow);
    if light.cast_shadow {
        edited |= ui.checkbox("Frustum", &mut light.frustum);
    }
    edited
}

impl PropertyUi {
    pub(crate) fn build_abstract(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        commands: &orbis_app::editor::EditorCommandClient,
        snapshot: &orbis_engine::EngineUiSnapshot,
    ) -> Option<orbis_engine::MaterialId> {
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
            ui.disabled(&mut |ui| {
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
                                    ) {
                                        if properties_material_abstract::draw(ui, material) {
                                            properties_material_abstract::send_update(
                                                commands,
                                                material,
                                            );
                                        }
                                    }
                                }

                                if material_preview.is_some()
                                    && let Some(texture) = snapshot.material_preview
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
    commands.send(EntityCommand::BeginTransformEdit { entity });
    commands.send(EntityCommand::SetTransform { entity, transform });
    commands.send(EntityCommand::EndTransformEdit { entity });
}
