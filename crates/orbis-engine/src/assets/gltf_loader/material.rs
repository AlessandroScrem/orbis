use crate::assets::loaded_scene::{
    AlphaMode, LoadedMaterial, SheenExt, TextureInfo, TextureTransform, TransmissionExt, VolumeExt,
};

impl From<gltf::material::AlphaMode> for AlphaMode {
    fn from(alpha_mode: gltf::material::AlphaMode) -> Self {
        match alpha_mode {
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
            gltf::material::AlphaMode::Mask => AlphaMode::Mask { alpha_cutoff: 0.5 },
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
        }
    }
}

impl From<gltf::texture::Info<'_>> for TextureInfo {
    fn from(info: gltf::texture::Info<'_>) -> Self {
        TextureInfo {
            image_index: info.texture().source().index(),
            tex_coord: info.tex_coord(),
            transform: info.texture_transform().map(|t| TextureTransform {
                offset: t.offset(),
                rotation: t.rotation(),
                scale: t.scale(),
            }),
        }
    }
}

pub fn read_materials(gltf: &gltf::Document) -> Vec<LoadedMaterial> {
    let mut materials = Vec::new();
    for (index, gltf_material) in gltf.materials().enumerate() {
        materials.push(LoadedMaterial {
            name: gltf_material
                .name()
                .unwrap_or(&format!("material:{}", index))
                .to_string(),
            alpha_mode: gltf_material.alpha_mode().into(),
            base_color_factor: gltf_material.pbr_metallic_roughness().base_color_factor(),
            roughness_factor: gltf_material.pbr_metallic_roughness().roughness_factor(),
            metallic_factor: gltf_material.pbr_metallic_roughness().metallic_factor(),
            emissive_factor: gltf_material.emissive_factor(),
            ior: gltf_material.ior(),
            sheen: parse_gltf_material_sheen(&gltf_material),
            transmission: parse_material_transmission(&gltf_material),
            volume: parse_material_volume(&gltf_material),

            //Textures
            base_texture: gltf_material
                .pbr_metallic_roughness()
                .base_color_texture()
                .map(|info| info.into()),
            normal_texture: gltf_material.normal_texture().map(parse_normal_texture),
            metallic_roughness_texture: gltf_material
                .pbr_metallic_roughness()
                .metallic_roughness_texture()
                .map(|info| info.into()),
            occlusion_texture: gltf_material
                .occlusion_texture()
                .map(parse_occlusion_texture),
            emissive_texture: gltf_material.emissive_texture().map(|info| info.into()),
        });
    }

    // glTF primitives without an explicit material use the specification's
    // default material. Give it a stable scene-local index after explicit ones.
    let needs_default = gltf
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .any(|primitive| primitive.material().index().is_none());

    if needs_default {
        materials.push(LoadedMaterial {
            name: "__gltf_default_material__".into(),
            base_color_factor: [1.0; 4],
            roughness_factor: 1.0,
            metallic_factor: 1.0,
            ..LoadedMaterial::default()
        });
    }

    materials
}

fn parse_gltf_material_sheen(mat: &gltf::Material) -> Option<SheenExt> {
    let ext = mat.extensions()?.get("KHR_materials_sheen")?;
    serde_json::from_value(ext.clone()).ok()?
}

fn parse_normal_texture(normal_texture: gltf::material::NormalTexture) -> (TextureInfo, f32) {
    let image_index = normal_texture.texture().source().index();
    let tex_coord = normal_texture.tex_coord();
    let transform = normal_texture
        .extension_value("KHR_texture_transform")
        .map(parse_transform);
    let scale = normal_texture.scale();

    (
        TextureInfo {
            image_index,
            tex_coord,
            transform,
        },
        scale,
    )
}

fn parse_occlusion_texture(
    occlusion_texture: gltf::material::OcclusionTexture,
) -> (TextureInfo, f32) {
    let image_index = occlusion_texture.texture().source().index();
    let tex_coord = occlusion_texture.tex_coord();
    let transform = occlusion_texture
        .extension_value("KHR_texture_transform")
        .map(parse_transform);
    let strength = occlusion_texture.strength();

    (
        TextureInfo {
            image_index,
            tex_coord,
            transform,
        },
        strength,
    )
}

fn parse_material_transmission(gltf_material: &gltf::Material) -> Option<TransmissionExt> {
    // Implementation for parsing transmission extension
    if let Some(transmission) = gltf_material.transmission() {
        let texture = transmission.transmission_texture().map(|info| info.into());

        return Some(TransmissionExt {
            factor: transmission.transmission_factor(),
            texture,
        });
    }

    None
}

fn parse_material_volume(gltf_material: &gltf::Material) -> Option<VolumeExt> {
    // Implementation for parsing volume extension
    if let Some(volume) = gltf_material.volume() {
        let texture = volume.thickness_texture().map(|info| info.into());

        return Some(VolumeExt {
            attenuation_color: volume.attenuation_color(),
            thickness_factor: volume.thickness_factor(),
            attenuation_distance: volume.attenuation_distance(),
            thickness_texture: texture,
        });
    };

    None
}

// Gltf 1.4.1, doesn't support texture transform natively,
// so we need to parse it manually
fn parse_transform(ext: &serde_json::Value) -> TextureTransform {
    let offset = ext
        .get("offset")
        .and_then(|v| v.as_array())
        .map(|a| [a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32])
        .unwrap_or([0.0, 0.0]);

    let scale = ext
        .get("scale")
        .and_then(|v| v.as_array())
        .map(|a| [a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32])
        .unwrap_or([1.0, 1.0]);

    let rotation = ext.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;

    TextureTransform {
        offset,
        scale,
        rotation,
    }
}
