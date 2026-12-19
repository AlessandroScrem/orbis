use orbis_app::editor::{MaterialCommand, MaterialDto};
use orbis_engine::assets::material_desc::{
    AlphaMode, MaterialDesc, MaterialTextureSlot,
};

pub(crate) fn draw(ui: &mut dyn orbis_ui::Ui, material: &mut MaterialDto) -> bool {
    let mut changed = draw_surface(ui, &mut material.desc);
    changed |= draw_textures(ui, &mut material.desc);
    changed |= draw_advanced(ui, &mut material.desc);

    if changed {
        // The editor service applies the descriptor to the CPU AssetStore;
        // the Engine mirrors the resulting asset event into GPU resources.
        // The caller sends the command after this function returns.
    }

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

fn draw_textures(ui: &mut dyn orbis_ui::Ui, material: &mut MaterialDesc) -> bool {
    let mut changed = false;
    if !ui.collapsing_header("Textures", false) {
        return false;
    }

    for slot in MaterialTextureSlot::ALL {
        let Some(texture_id) = material.texture(slot) else {
            continue;
        };

        ui.separator();
        ui.text(slot.as_str());
        ui.same_line();
        ui.text_disabled(&format!("#{}", texture_id.raw()));

        let mut enabled = material.slot_get(slot);
        if ui.checkbox("Enabled", &mut enabled) {
            material.slot_set(slot, enabled);
            changed = true;
        }

        if enabled && let Some(transform) = material.uvtransform_mut(slot) {
            changed |= ui.drag_vec2(
                "UV Offset",
                &mut transform.offset,
                orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
            );
            changed |= ui.drag_f32(
                "UV Rotation",
                &mut transform.rotation,
                orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
            );
            changed |= ui.drag_vec2(
                "UV Scale",
                &mut transform.scale,
                orbis_ui::DragConfig { speed: 0.01, ..Default::default() },
            );
        }
    }

    changed
}

fn draw_advanced(ui: &mut dyn orbis_ui::Ui, material: &mut MaterialDesc) -> bool {
    let mut changed = false;

    if ui.collapsing_header("Transmission", false)
        && let Some(transmission) = material.transmission.as_mut()
    {
        changed |= ui.drag_f32(
            "Transmission Weight",
            &mut transmission.factor,
            orbis_ui::DragConfig { speed: 0.01, min: Some(0.0), max: Some(1.0) },
        );
        changed |= ui.drag_f32(
            "IOR",
            &mut material.ior,
            orbis_ui::DragConfig { speed: 0.01, min: Some(1.0), max: Some(2.5) },
        );
    }

    if ui.collapsing_header("Volume", false)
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

    if ui.collapsing_header("Sheen", false)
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
