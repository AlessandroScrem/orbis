use super::ui_commands::UiCommands;
use orbis_app::editor::{EntityId, InspectorData, InspectorSection, MaterialId};
use orbis_ui::{UiActionId, UiInteraction, UiNode, UiNodeKind, UiTree, UiValue};

#[derive(Default)]
pub struct PropertyUi {
    draft: Option<InspectorData>,
    inspector_revision: u64,
    selection: Vec<EntityId>,
    material_preview: Option<MaterialId>,
    textures: Vec<orbis_app::editor::TextureData>,
}

impl PropertyUi {
    pub(crate) fn update(&mut self, commands: &UiCommands) {
        let inspector = commands.inspector().cloned();
        if self.draft.as_ref().is_none_or(|draft| {
            inspector
                .as_ref()
                .is_none_or(|data| data.entity != draft.entity)
        }) || self.inspector_revision != commands.inspector_revision()
        {
            self.draft = inspector;
            self.inspector_revision = commands.inspector_revision();
        }
        self.selection = commands.selection().to_vec();
        self.textures = commands.textures().to_vec();
    }

    pub(crate) fn build_ir(
        &mut self,
        shadow_map: Option<orbis_ui::UiTextureId>,
        material_preview_texture: Option<orbis_ui::UiTextureId>,
        textures: &[orbis_app::editor::TextureData],
    ) -> (Option<MaterialId>, UiTree) {
        let mut children = Vec::new();
        let Some(inspector) = self.draft.as_ref() else {
            children.push(label(
                "selection.count",
                format!("{} entities selected", self.selection.len()),
            ));
            for (index, entity) in self.selection.iter().enumerate() {
                children.push(label(
                    format!("selection.{index}"),
                    format!("Entity: {entity}"),
                ));
            }
            return (
                None,
                UiTree::new(vec![panel(
                    "properties",
                    "Properties",
                    [620.0, 560.0],
                    children,
                )]),
            );
        };

        let first_material = inspector.sections.iter().find_map(|section| match section {
            InspectorSection::Materials(materials) => materials.first().map(|material| material.id),
            _ => None,
        });
        let preview_is_available = self.material_preview.is_some_and(|selected| {
            inspector.sections.iter().any(|section| match section {
                InspectorSection::Materials(materials) => {
                    materials.iter().any(|material| material.id == selected)
                }
                _ => false,
            })
        });
        if !preview_is_available {
            self.material_preview = first_material;
        }

        children.push(label(
            "properties.entity",
            format!("{}  [#{}]", inspector.name, inspector.entity),
        ));
        children.push(section(
            "tag",
            "Tag",
            vec![UiNode::new(
                "properties.name",
                UiNodeKind::InputText {
                    label: "Name".into(),
                    value: inspector.name.clone(),
                },
            )],
        ));

        for (index, item) in inspector.sections.iter().enumerate() {
            match item {
                InspectorSection::Transform(transform) => {
                    let controls = vec![
                        UiNode::new(
                            "properties.transform.translation",
                            UiNodeKind::DragVec3 {
                                label: "Translation".into(),
                                value: transform.translation,
                                speed: 0.1,
                                min: None,
                                max: None,
                            },
                        ),
                        UiNode::new(
                            "properties.transform.rotation",
                            UiNodeKind::DragVec3 {
                                label: "Rotation".into(),
                                value: transform.rotation,
                                speed: 0.01,
                                min: None,
                                max: None,
                            },
                        ),
                        UiNode::new(
                            "properties.transform.scale",
                            UiNodeKind::DragVec3 {
                                label: "Scale".into(),
                                value: transform.scale,
                                speed: 0.1,
                                min: None,
                                max: None,
                            },
                        ),
                        UiNode::new(
                            "properties.transform.reset",
                            UiNodeKind::Button {
                                label: "Reset Transform".into(),
                                action: UiActionId::new("properties.transform.reset"),
                                tooltip: None,
                                enabled: true,
                            },
                        ),
                        UiNode::new(
                            "properties.transform.reset_position",
                            UiNodeKind::Button {
                                label: "Reset Position".into(),
                                action: UiActionId::new("properties.transform.reset_position"),
                                tooltip: None,
                                enabled: true,
                            },
                        ),
                        UiNode::new(
                            "properties.transform.reset_rotation",
                            UiNodeKind::Button {
                                label: "Reset Rotation".into(),
                                action: UiActionId::new("properties.transform.reset_rotation"),
                                tooltip: None,
                                enabled: true,
                            },
                        ),
                    ];
                    children.push(section(
                        format!("properties.section.{index}"),
                        "Transform",
                        controls,
                    ));
                }
                InspectorSection::Mesh(mesh) => {
                    children.push(section(
                        format!("properties.section.{index}"),
                        "Mesh",
                        vec![label("properties.mesh.id", format!("Mesh: {}", mesh.id))],
                    ));
                }
                InspectorSection::Materials(materials) => {
                    let mut nodes = Vec::new();
                    for material in materials {
                        let material_id = material.id.raw();
                        let mut controls = vec![
                            UiNode::new(
                                format!("properties.material.{material_id}.base_color"),
                                UiNodeKind::ColorEdit4 {
                                    label: "Base Color".into(),
                                    value: material.desc.base_color_factor,
                                },
                            ),
                            drag_material(
                                material_id,
                                "metallic",
                                "Metallic",
                                material.desc.metallic_factor,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ),
                            drag_material(
                                material_id,
                                "roughness",
                                "Roughness",
                                material.desc.roughness_factor,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ),
                            drag_material(
                                material_id,
                                "normal_scale",
                                "Normal Scale",
                                material.desc.normal_scale,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ),
                            drag_material(
                                material_id,
                                "occlusion",
                                "Occlusion",
                                material.desc.occlusion_strength,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ),
                            UiNode::new(
                                format!("properties.material.{material_id}.emission"),
                                UiNodeKind::ColorEdit4 {
                                    label: "Emission".into(),
                                    value: material.desc.emissive_factor,
                                },
                            ),
                        ];
                        let (alpha_mode, alpha_cutoff) = match material.desc.alpha_mode {
                            orbis_app::editor::AlphaMode::Opaque => (0, None),
                            orbis_app::editor::AlphaMode::Mask { alpha_cutoff } => {
                                (1, Some(alpha_cutoff))
                            }
                            orbis_app::editor::AlphaMode::Blend => (2, None),
                        };
                        controls.push(UiNode::new(
                            format!("properties.material.{material_id}.alpha_mode"),
                            UiNodeKind::Combo {
                                label: "Alpha Mode".into(),
                                options: vec!["Opaque".into(), "Mask".into(), "Blend".into()],
                                selected: alpha_mode,
                            },
                        ));
                        if let Some(value) = alpha_cutoff {
                            controls.push(drag_material(
                                material_id,
                                "alpha_cutoff",
                                "Alpha Cutoff",
                                value,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ));
                        }

                        for (slot_index, slot) in orbis_app::editor::MaterialTextureSlot::ALL
                            .iter()
                            .enumerate()
                        {
                            let available: Vec<_> = textures
                                .iter()
                                .filter(|texture| texture.usage == editor_texture_usage(*slot))
                                .collect();
                            let mut options = vec!["None".to_owned()];
                            options.extend(available.iter().map(|texture| {
                                format!("{} [#{}]", texture.name, texture.id.raw())
                            }));
                            let selected = material
                                .desc
                                .texture(*slot)
                                .and_then(|id| {
                                    available.iter().position(|texture| texture.id == id)
                                })
                                .map_or(0, |index| index + 1);
                            controls.push(UiNode::new(
                                format!(
                                    "properties.material.{material_id}.texture.{slot_index}.texture"
                                ),
                                UiNodeKind::Combo {
                                    label: format!("{} Texture", slot.as_str()),
                                    options,
                                    selected,
                                },
                            ));
                            if material.desc.texture(*slot).is_some() {
                                controls.push(checkbox(
                                    &format!("properties.material.{material_id}.texture.{slot_index}.enabled"),
                                    &format!("Texture {} Enabled", slot.as_str()),
                                    material.desc.slot_get(*slot),
                                ));
                            }
                            if material.desc.slot_get(*slot)
                                && let Some(transform) = material.desc.uvtransform(*slot)
                            {
                                controls.push(UiNode::new(
                                    format!("properties.material.{material_id}.texture.{slot_index}.offset"),
                                    UiNodeKind::DragVec2 {
                                        label: format!("{} UV Offset", slot.as_str()),
                                        value: transform.offset, speed: 0.01, min: None, max: None,
                                    },
                                ));
                                controls.push(drag_material(
                                    material_id,
                                    &format!("texture.{slot_index}.rotation"),
                                    &format!("{} UV Rotation", slot.as_str()),
                                    transform.rotation,
                                    0.01,
                                    None,
                                    None,
                                ));
                                controls.push(UiNode::new(
                                    format!("properties.material.{material_id}.texture.{slot_index}.scale"),
                                    UiNodeKind::DragVec2 {
                                        label: format!("{} UV Scale", slot.as_str()),
                                        value: transform.scale, speed: 0.01, min: None, max: None,
                                    },
                                ));
                            }
                        }

                        controls.push(checkbox(
                            &format!("properties.material.{material_id}.transmission.enabled"),
                            "Transmission Enabled",
                            material.desc.transmission.is_some(),
                        ));
                        if let Some(value) = material.desc.transmission {
                            controls.push(drag_material(
                                material_id,
                                "transmission.factor",
                                "Transmission Weight",
                                value.factor,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ));
                        }
                        controls.push(drag_material(
                            material_id,
                            "ior",
                            "IOR",
                            material.desc.ior,
                            0.01,
                            Some(1.0),
                            Some(2.5),
                        ));
                        controls.push(checkbox(
                            &format!("properties.material.{material_id}.volume.enabled"),
                            "Volume Enabled",
                            material.desc.volume.is_some(),
                        ));
                        if let Some(value) = material.desc.volume {
                            controls.push(drag_material(
                                material_id,
                                "volume.thickness",
                                "Thickness",
                                value.thickness_factor,
                                0.01,
                                Some(0.01),
                                Some(100.0),
                            ));
                            controls.push(drag_material(
                                material_id,
                                "volume.distance",
                                "Attenuation Distance",
                                value.attenuation_distance,
                                0.01,
                                Some(0.01),
                                Some(100.0),
                            ));
                            controls.push(UiNode::new(
                                format!("properties.material.{material_id}.volume.color"),
                                UiNodeKind::ColorEdit3 {
                                    label: "Attenuation Color".into(),
                                    value: value.attenuation_color,
                                },
                            ));
                        }
                        controls.push(checkbox(
                            &format!("properties.material.{material_id}.sheen.enabled"),
                            "Sheen Enabled",
                            material.desc.sheen.is_some(),
                        ));
                        if let Some(value) = material.desc.sheen {
                            controls.push(UiNode::new(
                                format!("properties.material.{material_id}.sheen.color"),
                                UiNodeKind::ColorEdit3 {
                                    label: "Sheen Color".into(),
                                    value: value.color_factor,
                                },
                            ));
                            controls.push(drag_material(
                                material_id,
                                "sheen.roughness",
                                "Sheen Roughness",
                                value.roughness_factor,
                                0.01,
                                Some(0.0),
                                Some(1.0),
                            ));
                        }

                        nodes.push(
                            UiNode::new(
                                format!("properties.material.{material_id}.section"),
                                UiNodeKind::TreeNode {
                                    label: format!("{} Properties", material.name),
                                    icon: None,
                                    selected: false,
                                    expanded: true,
                                    action: None,
                                    row_actions: Vec::new(),
                                    context_menu: Vec::new(),
                                },
                            )
                            .with_children(controls),
                        );
                        nodes.push(UiNode::new(
                            format!("properties.material.{material_id}.select"),
                            UiNodeKind::Selectable {
                                label: material.name.clone(),
                                icon: None,
                                selected: self.material_preview == Some(material.id),
                                action: UiActionId::new(format!(
                                    "properties.material.select.{material_id}"
                                )),
                                tooltip: None,
                            },
                        ));
                    }
                    if self.material_preview.is_some()
                        && let Some(texture) = material_preview_texture
                    {
                        nodes.push(label(
                            "properties.material.preview.label",
                            "Material Preview".into(),
                        ));
                        nodes.push(UiNode::new(
                            "properties.material.preview",
                            UiNodeKind::Image {
                                texture,
                                size: [180.0, 180.0],
                            },
                        ));
                    }

                    children.push(section(
                        format!("properties.section.{index}"),
                        "Materials",
                        nodes,
                    ));
                }
                InspectorSection::BoundingBox(bbox) => {
                    children.push(section(
                        format!("properties.section.{index}"),
                        "Bounding Box",
                        vec![
                            label(
                                "properties.bbox.local_min",
                                format!("Local min: {:?}", bbox.min),
                            ),
                            label(
                                "properties.bbox.local_max",
                                format!("Local max: {:?}", bbox.max),
                            ),
                            label(
                                "properties.bbox.global_min",
                                format!("Global min: {:?}", bbox.global_min),
                            ),
                            label(
                                "properties.bbox.global_max",
                                format!("Global max: {:?}", bbox.global_max),
                            ),
                        ],
                    ));
                }
                InspectorSection::Light(light) => {
                    let mut nodes = vec![
                        UiNode::new(
                            "properties.light.color",
                            UiNodeKind::ColorEdit3 {
                                label: "Color".into(),
                                value: light.color,
                            },
                        ),
                        checkbox(
                            "properties.light.directional",
                            "Directional",
                            light.directional,
                        ),
                        checkbox(
                            "properties.light.cast_shadow",
                            "Cast Shadow",
                            light.cast_shadow,
                        ),
                    ];
                    if light.cast_shadow {
                        nodes.push(checkbox(
                            "properties.light.frustum",
                            "Frustum",
                            light.frustum,
                        ));
                        if let Some(texture) = shadow_map {
                            nodes.push(UiNode::new(
                                "properties.light.shadow_map",
                                UiNodeKind::Image {
                                    texture,
                                    size: [200.0, 200.0],
                                },
                            ));
                        }
                    }
                    children.push(section(
                        format!("properties.section.{index}"),
                        "Light",
                        nodes,
                    ));
                }
            }
        }
        (
            self.material_preview,
            UiTree::new(vec![panel(
                "properties",
                "Properties",
                [620.0, 560.0],
                children,
            )]),
        )
    }

    pub(crate) fn handle_interactions(
        &mut self,
        interactions: &[UiInteraction],
        commands: &orbis_app::editor::EditorCommandClient,
    ) {
        use orbis_app::editor::{EntityCommand, TransformData};

        let Some(inspector) = self.draft.as_mut() else {
            return;
        };
        let entity = inspector.entity;
        for interaction in interactions {
            if let UiInteraction::ValueChanged { widget, value } = interaction
                && let Some((id, desc)) = apply_material_value(
                    &mut inspector.sections,
                    &self.textures,
                    widget.as_str(),
                    value,
                )
            {
                commands.send(orbis_app::editor::MaterialCommand::Update { id, desc });
                continue;
            }
            match interaction {
                UiInteraction::ValueChanged { widget, value } => match widget.as_str() {
                    "properties.name" => {
                        if let UiValue::Text(name) = value {
                            inspector.name = name.clone();
                            commands.send(EntityCommand::SetName {
                                entity,
                                name: name.clone(),
                            });
                        }
                    }
                    "properties.transform.translation"
                    | "properties.transform.rotation"
                    | "properties.transform.scale" => {
                        if let UiValue::Vec3(value) = value
                            && let Some(InspectorSection::Transform(transform)) = inspector
                                .sections
                                .iter_mut()
                                .find(|section| matches!(section, InspectorSection::Transform(_)))
                        {
                            match widget.as_str() {
                                "properties.transform.translation" => {
                                    transform.translation = *value
                                }
                                "properties.transform.rotation" => transform.rotation = *value,
                                _ => transform.scale = *value,
                            }
                            commands.send(EntityCommand::SetTransform {
                                entity,
                                transform: transform.clone(),
                            });
                        }
                    }
                    "properties.light.color"
                    | "properties.light.directional"
                    | "properties.light.cast_shadow"
                    | "properties.light.frustum" => {
                        if let Some(InspectorSection::Light(light)) = inspector
                            .sections
                            .iter_mut()
                            .find(|section| matches!(section, InspectorSection::Light(_)))
                        {
                            match (widget.as_str(), value) {
                                ("properties.light.color", UiValue::Vec3(value)) => {
                                    light.color = *value
                                }
                                ("properties.light.directional", UiValue::Bool(value)) => {
                                    light.directional = *value
                                }
                                ("properties.light.cast_shadow", UiValue::Bool(value)) => {
                                    light.cast_shadow = *value
                                }
                                ("properties.light.frustum", UiValue::Bool(value)) => {
                                    light.frustum = *value
                                }
                                _ => continue,
                            }
                            commands.send(EntityCommand::SetLight {
                                entity,
                                light: light.clone(),
                            });
                        }
                    }
                    _ => {}
                },
                UiInteraction::EditStarted { widget }
                    if widget.as_str().starts_with("properties.transform.") =>
                {
                    commands.send(EntityCommand::BeginTransformEdit { entity });
                }
                UiInteraction::EditFinished { widget }
                    if widget.as_str().starts_with("properties.transform.") =>
                {
                    commands.send(EntityCommand::EndTransformEdit { entity });
                }
                UiInteraction::Action { action, .. } => {
                    let transform = inspector.sections.iter().find_map(|section| match section {
                        InspectorSection::Transform(value) => Some(value.clone()),
                        _ => None,
                    });
                    if let Some(mut transform) = transform {
                        match action.as_str() {
                            "properties.transform.reset" => {
                                transform = TransformData {
                                    translation: [0.0; 3],
                                    rotation: [0.0; 3],
                                    scale: [1.0; 3],
                                }
                            }
                            "properties.transform.reset_position" => {
                                transform.translation = [0.0; 3]
                            }
                            "properties.transform.reset_rotation" => transform.rotation = [0.0; 3],
                            _ => continue,
                        }
                        if let Some(InspectorSection::Transform(current)) = inspector
                            .sections
                            .iter_mut()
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
                        self.material_preview =
                            inspector.sections.iter().find_map(|section| match section {
                                InspectorSection::Materials(materials) => materials
                                    .iter()
                                    .find(|material| material.id.raw() == raw)
                                    .map(|material| material.id),
                                _ => None,
                            });
                    }
                }
                _ => {}
            }
        }
    }
}

fn apply_material_value(
    sections: &mut [InspectorSection],
    textures: &[orbis_app::editor::TextureData],
    widget: &str,
    value: &UiValue,
) -> Option<(MaterialId, orbis_app::editor::MaterialDesc)> {
    use orbis_app::editor::{AlphaMode, MaterialTextureSlot, Sheen, Transmission, Volume};

    let rest = widget.strip_prefix("properties.material.")?;
    let (id, field) = rest.split_once('.')?;
    if field == "section" || field == "select" || field == "preview" {
        return None;
    }
    let id = id.parse::<u32>().ok()?;
    let material = sections.iter_mut().find_map(|section| match section {
        InspectorSection::Materials(materials) => materials
            .iter_mut()
            .find(|material| material.id.raw() == id),
        _ => None,
    })?;
    let desc = &mut material.desc;

    match field {
        "base_color" => {
            if let UiValue::Vec4(v) = value {
                desc.base_color_factor = *v;
            } else {
                return None;
            }
        }
        "emission" => {
            if let UiValue::Vec4(v) = value {
                desc.emissive_factor = *v;
            } else {
                return None;
            }
        }
        "metallic" => {
            if let UiValue::F32(v) = value {
                desc.metallic_factor = *v;
            } else {
                return None;
            }
        }
        "roughness" => {
            if let UiValue::F32(v) = value {
                desc.roughness_factor = *v;
            } else {
                return None;
            }
        }
        "normal_scale" => {
            if let UiValue::F32(v) = value {
                desc.normal_scale = *v;
            } else {
                return None;
            }
        }
        "occlusion" => {
            if let UiValue::F32(v) = value {
                desc.occlusion_strength = *v;
            } else {
                return None;
            }
        }
        "alpha_mode" => {
            if let UiValue::Index(v) = value {
                desc.alpha_mode = match v {
                    1 => match desc.alpha_mode {
                        AlphaMode::Mask { alpha_cutoff } => AlphaMode::Mask { alpha_cutoff },
                        _ => AlphaMode::Mask { alpha_cutoff: 0.5 },
                    },
                    2 => AlphaMode::Blend,
                    _ => AlphaMode::Opaque,
                };
            } else {
                return None;
            }
        }
        "alpha_cutoff" => {
            if let (UiValue::F32(v), AlphaMode::Mask { alpha_cutoff }) =
                (value, &mut desc.alpha_mode)
            {
                *alpha_cutoff = *v;
            } else {
                return None;
            }
        }
        "ior" => {
            if let UiValue::F32(v) = value {
                desc.ior = *v;
            } else {
                return None;
            }
        }
        "transmission.enabled" => {
            if let UiValue::Bool(v) = value {
                desc.transmission = v.then(Transmission::default);
            } else {
                return None;
            }
        }
        "transmission.factor" => {
            if let (UiValue::F32(v), Some(transmission)) = (value, desc.transmission.as_mut()) {
                transmission.factor = *v;
            } else {
                return None;
            }
        }
        "volume.enabled" => {
            if let UiValue::Bool(v) = value {
                desc.volume = v.then(Volume::default);
            } else {
                return None;
            }
        }
        "volume.thickness" => {
            if let (UiValue::F32(v), Some(volume)) = (value, desc.volume.as_mut()) {
                volume.thickness_factor = *v;
            } else {
                return None;
            }
        }
        "volume.distance" => {
            if let (UiValue::F32(v), Some(volume)) = (value, desc.volume.as_mut()) {
                volume.attenuation_distance = *v;
            } else {
                return None;
            }
        }
        "volume.color" => {
            if let (UiValue::Vec3(v), Some(volume)) = (value, desc.volume.as_mut()) {
                volume.attenuation_color = *v;
            } else {
                return None;
            }
        }
        "sheen.enabled" => {
            if let UiValue::Bool(v) = value {
                desc.sheen = v.then(Sheen::default);
            } else {
                return None;
            }
        }
        "sheen.color" => {
            if let (UiValue::Vec3(v), Some(sheen)) = (value, desc.sheen.as_mut()) {
                sheen.color_factor = *v;
            } else {
                return None;
            }
        }
        "sheen.roughness" => {
            if let (UiValue::F32(v), Some(sheen)) = (value, desc.sheen.as_mut()) {
                sheen.roughness_factor = *v;
            } else {
                return None;
            }
        }
        _ if field.starts_with("texture.") => {
            let mut parts = field.split('.');
            let _ = parts.next();
            let slot_index = parts.next()?.parse::<usize>().ok()?;
            let property = parts.next()?;
            let slot = *MaterialTextureSlot::ALL.get(slot_index)?;
            match property {
                "texture" => {
                    if let UiValue::Index(selected) = value {
                        let available: Vec<_> = textures
                            .iter()
                            .filter(|texture| texture.usage == editor_texture_usage(slot))
                            .collect();
                        if *selected == 0 {
                            desc.clear_texture(slot);
                        } else if let Some(texture) = available.get(selected - 1) {
                            let coord = desc.texture_coord(slot);
                            let transform = desc.uvtransform(slot);
                            desc.set_texture(Some(texture.id), slot, coord, transform);
                        } else {
                            return None;
                        }
                    } else {
                        return None;
                    }
                }
                "enabled" => {
                    if let UiValue::Bool(v) = value {
                        desc.slot_set(slot, *v);
                    } else {
                        return None;
                    }
                }
                "offset" => {
                    if let (UiValue::Vec2(v), Some(transform)) = (value, desc.uvtransform_mut(slot))
                    {
                        transform.offset = *v;
                    } else {
                        return None;
                    }
                }
                "rotation" => {
                    if let (UiValue::F32(v), Some(transform)) = (value, desc.uvtransform_mut(slot))
                    {
                        transform.rotation = *v;
                    } else {
                        return None;
                    }
                }
                "scale" => {
                    if let (UiValue::Vec2(v), Some(transform)) = (value, desc.uvtransform_mut(slot))
                    {
                        transform.scale = *v;
                    } else {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    Some((material.id, desc.clone()))
}

fn editor_texture_usage(
    slot: orbis_app::editor::MaterialTextureSlot,
) -> orbis_app::editor::TextureUsage {
    use orbis_app::editor::TextureUsage;
    match slot {
        orbis_app::editor::MaterialTextureSlot::BaseColor => TextureUsage::Albedo,
        orbis_app::editor::MaterialTextureSlot::Normal => TextureUsage::Normal,
        orbis_app::editor::MaterialTextureSlot::MetallicRoughness => {
            TextureUsage::MetallicRoughness
        }
        orbis_app::editor::MaterialTextureSlot::Emissive => TextureUsage::Emissive,
        orbis_app::editor::MaterialTextureSlot::Occlusion => TextureUsage::Occlusion,
        orbis_app::editor::MaterialTextureSlot::Transmission => TextureUsage::Transmission,
        orbis_app::editor::MaterialTextureSlot::Volume => TextureUsage::Volume,
    }
}

fn drag_material(
    material_id: u32,
    field: &str,
    label: &str,
    value: f32,
    speed: f32,
    min: Option<f32>,
    max: Option<f32>,
) -> UiNode {
    UiNode::new(
        format!("properties.material.{material_id}.{field}"),
        UiNodeKind::DragF32 {
            label: label.into(),
            value,
            speed,
            min,
            max,
        },
    )
}

fn panel(id: impl Into<String>, title: &str, size: [f32; 2], children: Vec<UiNode>) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::Panel {
            title: title.into(),
            size: Some(size),
        },
    )
    .with_children(children)
}

fn section(id: impl Into<String>, title: &str, children: Vec<UiNode>) -> UiNode {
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

fn label(id: impl Into<String>, text: String) -> UiNode {
    UiNode::new(id, UiNodeKind::Label { text })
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

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_app::editor::{EditorCommand, EditorConnection, TransformData};

    fn material_properties() -> PropertyUi {
        use orbis_app::editor::{MaterialDesc, MaterialDto, MaterialId};
        PropertyUi {
            draft: Some(InspectorData {
                entity: 42,
                name: "Cube".into(),
                visible: true,
                sections: vec![InspectorSection::Materials(vec![MaterialDto {
                    id: MaterialId::from_raw(7),
                    name: "Material".into(),
                    desc: MaterialDesc::default(),
                }])],
            }),
            ..Default::default()
        }
    }

    #[test]
    fn first_material_is_selected_for_preview_automatically() {
        let mut properties = material_properties();

        let (preview, _) = properties.build_ir(None, None, &[]);

        assert_eq!(preview.map(MaterialId::raw), Some(7));
        assert_eq!(properties.material_preview.map(MaterialId::raw), Some(7));
    }

    #[test]
    fn invalid_material_preview_falls_back_to_first_available_material() {
        use orbis_app::editor::MaterialId;

        let mut properties = material_properties();
        properties.material_preview = Some(MaterialId::from_raw(99));

        let (preview, _) = properties.build_ir(None, None, &[]);

        assert_eq!(preview.map(MaterialId::raw), Some(7));
    }

    #[test]
    fn material_value_changes_emit_updated_material_description() {
        let (connection, channels) = EditorConnection::new();
        let mut properties = material_properties();
        properties.handle_interactions(
            &[UiInteraction::ValueChanged {
                widget: orbis_ui::WidgetId::new("properties.material.7.roughness"),
                value: UiValue::F32(0.35),
            }],
            &connection.commands,
        );

        match channels.command_rx.try_recv() {
            Ok(EditorCommand::Material(orbis_app::editor::MaterialCommand::Update {
                id,
                desc,
            })) => {
                assert_eq!(id.raw(), 7);
                assert_eq!(desc.roughness_factor, 0.35);
            }
            command => panic!("unexpected command: {command:?}"),
        }
    }

    #[test]
    fn material_texture_selection_resolves_the_selected_texture_id() {
        use orbis_app::editor::{TextureData, TextureId, TextureUsage};

        let (connection, channels) = EditorConnection::new();
        let mut properties = material_properties();
        properties.textures = vec![TextureData {
            id: TextureId::from_raw(22),
            name: "Albedo".into(),
            usage: TextureUsage::Albedo,
        }];
        properties.handle_interactions(
            &[UiInteraction::ValueChanged {
                widget: orbis_ui::WidgetId::new("properties.material.7.texture.0.texture"),
                value: UiValue::Index(1),
            }],
            &connection.commands,
        );

        match channels.command_rx.try_recv() {
            Ok(EditorCommand::Material(orbis_app::editor::MaterialCommand::Update {
                id,
                desc,
            })) => {
                assert_eq!(id.raw(), 7);
                assert_eq!(
                    desc.texture(orbis_app::editor::MaterialTextureSlot::BaseColor)
                        .map(TextureId::raw),
                    Some(22),
                );
            }
            command => panic!("unexpected command: {command:?}"),
        }
    }

    #[test]
    fn transform_value_changes_are_routed_to_entity_commands() {
        let (connection, channels) = EditorConnection::new();
        let mut properties = PropertyUi {
            draft: Some(InspectorData {
                entity: 42,
                name: "Cube".into(),
                visible: true,
                sections: vec![InspectorSection::Transform(TransformData {
                    translation: [0.0; 3],
                    rotation: [0.0; 3],
                    scale: [1.0; 3],
                })],
            }),
            ..Default::default()
        };
        let interactions = [UiInteraction::ValueChanged {
            widget: orbis_ui::WidgetId::new("properties.transform.translation"),
            value: UiValue::Vec3([1.0, 2.0, 3.0]),
        }];

        properties.handle_interactions(&interactions, &connection.commands);

        match channels.command_rx.try_recv() {
            Ok(EditorCommand::Entity(orbis_app::editor::EntityCommand::SetTransform {
                entity,
                transform,
            })) => {
                assert_eq!(entity, 42);
                assert_eq!(transform.translation, [1.0, 2.0, 3.0]);
            }
            command => panic!("unexpected command: {command:?}"),
        }
    }
}
