use orbis_app::editor::{MaterialCommand, MaterialDto, TextureData};
use orbis_engine::assets::material_desc::{
    AlphaMode, MaterialDesc, MaterialTextureSlot, Sheen, Transmission, Volume,
};

pub(crate) fn draw(
    ui: &mut dyn orbis_ui::Ui,
    material: &mut MaterialDto,
    textures: &[TextureData],
) -> bool {
    let mut changed = draw_surface(ui, &mut material.desc);
    changed |= draw_textures(ui, &mut material.desc, textures);
    changed |= draw_advanced(ui, &mut material.desc);

    changed
}

fn draw_surface(ui: &mut dyn orbis_ui::Ui, material: &mut MaterialDesc) -> bool {
    let mut changed = false;
    ui.text("Surface");

    let mut color: [f32; 4] = material.base_color_factor.into();
    if ui.color_edit4("Base Color", &mut color) {
        material.base_color_factor = color.into();
        changed = true;
    }

    changed |= ui.drag_f32(
        "Metallic",
        &mut material.metallic_factor,
        orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
    );
    changed |= ui.drag_f32(
        "Roughness",
        &mut material.roughness_factor,
        orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
    );
    changed |= ui.drag_f32(
        "Normal Scale",
        &mut material.normal_scale,
        orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
    );
    changed |= ui.drag_f32(
        "Occlusion",
        &mut material.occlusion_strength,
        orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
    );

    let mut emissive: [f32; 4] = material.emissive_factor.into();
    if ui.color_edit4("Emission", &mut emissive) {
        material.emissive_factor = emissive.into();
        changed = true;
    }

    let alpha_modes = ["Opaque", "Mask", "Blend"];
    let mut alpha_mode = match material.alpha_mode {
        AlphaMode::Opaque => 0,
        AlphaMode::Mask { .. } => 1,
        AlphaMode::Blend => 2,
    };
    if ui.combo("Alpha Mode", &alpha_modes, &mut alpha_mode) {
        material.alpha_mode = match alpha_mode {
            1 => match material.alpha_mode {
                AlphaMode::Mask { alpha_cutoff } => AlphaMode::Mask { alpha_cutoff },
                _ => AlphaMode::Mask { alpha_cutoff: 0.5 },
            },
            2 => AlphaMode::Blend,
            _ => AlphaMode::Opaque,
        };
        changed = true;
    }

    if let AlphaMode::Mask { alpha_cutoff } = &mut material.alpha_mode {
        changed |= ui.drag_f32(
            "Alpha Cutoff",
            alpha_cutoff,
            orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
        );
    }

    changed
}

fn editor_texture_usage(slot: MaterialTextureSlot) -> orbis_app::editor::TextureUsage {
    use orbis_app::editor::TextureUsage;
    match slot {
        MaterialTextureSlot::BaseColor => TextureUsage::Albedo,
        MaterialTextureSlot::Normal => TextureUsage::Normal,
        MaterialTextureSlot::MetallicRoughness => TextureUsage::MetallicRoughness,
        MaterialTextureSlot::Emissive => TextureUsage::Emissive,
        MaterialTextureSlot::Occlusion => TextureUsage::Occlusion,
        MaterialTextureSlot::Transmission => TextureUsage::Transmission,
        MaterialTextureSlot::Volume => TextureUsage::Volume,
    }
}

fn draw_textures(
    ui: &mut dyn orbis_ui::Ui,
    material: &mut MaterialDesc,
    textures: &[TextureData],
) -> bool {
    let mut changed = false;
    if !ui.collapsing_header("Textures", false) {
        return false;
    }

    for slot in MaterialTextureSlot::ALL {
        ui.separator();
        ui.text(slot.as_str());

        let available: Vec<&TextureData> = textures
            .iter()
            .filter(|texture| texture.usage == editor_texture_usage(slot))
            .collect();
        let mut labels = Vec::with_capacity(available.len() + 1);
        labels.push("None".to_owned());
        labels.extend(
            available
                .iter()
                .map(|texture| format!("{} [#{}]", texture.name, texture.id.raw())),
        );
        let options: Vec<&str> = labels.iter().map(String::as_str).collect();
        let current = material.texture(slot);
        let mut selected = current
            .and_then(|id| available.iter().position(|texture| texture.id == id))
            .map_or(0, |index| index + 1);
        if ui.combo(&format!("{} Texture", slot.as_str()), &options, &mut selected) {
            if selected == 0 {
                material.clear_texture(slot);
            } else if let Some(texture) = available.get(selected - 1) {
                let coord = material.texture_coord(slot);
                let transform = material.uvtransform(slot);
                material.set_texture(Some(texture.id), slot, coord, transform);
            }
            changed = true;
        }

        if material.texture(slot).is_some() {
            let mut enabled = material.slot_get(slot);
            if ui.checkbox(&format!("{} Enabled", slot.as_str()), &mut enabled) {
                material.slot_set(slot, enabled);
                changed = true;
            }
        }

        if material.slot_get(slot) && let Some(transform) = material.uvtransform_mut(slot) {
            changed |= ui.drag_vec2(
                &format!("{} UV Offset", slot.as_str()),
                &mut transform.offset,
                orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
            );
            changed |= ui.drag_f32(
                &format!("{} UV Rotation", slot.as_str()),
                &mut transform.rotation,
                orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
            );
            changed |= ui.drag_vec2(
                &format!("{} UV Scale", slot.as_str()),
                &mut transform.scale,
                orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
            );
        }
    }

    changed
}

fn draw_advanced(ui: &mut dyn orbis_ui::Ui, material: &mut MaterialDesc) -> bool {
    let mut changed = false;

    let mut transmission_enabled = material.transmission.is_some();
    if ui.checkbox("Transmission Enabled", &mut transmission_enabled) {
        material.transmission = transmission_enabled.then(Transmission::default);
        changed = true;
    }
    if transmission_enabled && ui.collapsing_header("Transmission", false)
        && let Some(transmission) = material.transmission.as_mut()
    {
        changed |= ui.drag_f32(
            "Transmission Weight",
            &mut transmission.factor,
            orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
        );
    }

    changed |= ui.drag_f32(
        "IOR",
        &mut material.ior,
        orbis_ui::DragConfig { speed: 0.01, min: Some(1.0), max: Some(2.5) },
    );

    let mut volume_enabled = material.volume.is_some();
    if ui.checkbox("Volume Enabled", &mut volume_enabled) {
        material.volume = volume_enabled.then(Volume::default);
        changed = true;
    }
    if volume_enabled && ui.collapsing_header("Volume", false)
        && let Some(volume) = material.volume.as_mut()
    {
        changed |= ui.drag_f32(
            "Thickness",
            &mut volume.thickness_factor,
            orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
        );
        changed |= ui.drag_f32(
            "Attenuation Distance",
            &mut volume.attenuation_distance,
            orbis_ui::DragConfig { speed: 0.01, min: Some(0.01), max: Some(100.0) },
        );
        changed |= ui.color_edit3("Attenuation Color", &mut volume.attenuation_color);
    }

    let mut sheen_enabled = material.sheen.is_some();
    if ui.checkbox("Sheen Enabled", &mut sheen_enabled) {
        material.sheen = sheen_enabled.then(Sheen::default);
        changed = true;
    }
    if sheen_enabled && ui.collapsing_header("Sheen", false)
        && let Some(sheen) = material.sheen.as_mut()
    {
        changed |= ui.color_edit3("Sheen Color", &mut sheen.color_factor);
        changed |= ui.drag_f32(
            "Sheen Roughness",
            &mut sheen.roughness_factor,
            orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
        );
    }

    changed
}

pub(crate) fn send_update(
    commands: &orbis_app::editor::EditorCommandClient,
    material: &MaterialDto,
) {
    commands.send(MaterialCommand::Update {
        id: material.id,
        desc: material.desc.clone(),
    });
}
