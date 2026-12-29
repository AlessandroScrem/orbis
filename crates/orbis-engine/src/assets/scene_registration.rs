use std::path::PathBuf;

use crate::assets::{
    asset_store::{AssetStore, MaterialId, MeshId, TextureId},
    loaded_scene::{
        AlphaMode as LoadedAlphaMode, LoadedMaterial, LoadedMesh, LoadedNode, LoadedScene,
        LoadedTexture, TextureInfo,
    },
    material_asset::MaterialAsset,
    material_desc::{
        AlphaMode, IOR, MaterialDesc, MaterialTextureSlot, Sheen, TextureTransform, Transmission,
        Volume,
    },
    mesh_asset::{MeshAsset, MeshDesc, MeshSource, SubMesh},
    texture_asset::{SamplerDesc, TextureAsset},
};

/// The global asset handles and source node data produced by scene registration.
pub struct RegisteredScene {
    pub meshes: Vec<MeshId>,
    pub nodes: Vec<LoadedNode>,
    pub name: String,
}

struct RegisteredTexture {
    slot: MaterialTextureSlot,
    id: TextureId,
    tex_coord: u32,
    transform: Option<TextureTransform>,
}

/// Converts scene-local references into global asset IDs and registers dependencies.
pub fn register_scene(
    asset_store: &mut AssetStore,
    loaded: LoadedScene,
) -> Option<RegisteredScene> {
    let LoadedScene {
        meshes,
        materials,
        textures,
        nodes,
        name,
    } = loaded;

    if !validate_scene(&meshes, &materials, &textures, &nodes) {
        return None;
    }

    let (material_textures, texture_roots) = register_textures(asset_store, &textures, &materials);
    let material_ids = register_materials(asset_store, materials, &material_textures, &name);
    let mesh_ids = register_meshes(asset_store, meshes, &material_ids, &name);

    // Meshes own materials and materials own textures; release importer's temporary roots.
    for material_id in material_ids {
        asset_store.release(material_id.into());
    }
    for texture_id in texture_roots {
        asset_store.release(texture_id.into());
    }

    Some(RegisteredScene {
        meshes: mesh_ids,
        nodes,
        name,
    })
}

/// Registers the texture variants required by material slots.
/// The same source image can produce different assets for different texture usages.
fn register_textures(
    asset_store: &mut AssetStore,
    textures: &[Option<LoadedTexture>],
    materials: &[LoadedMaterial],
) -> (Vec<Vec<RegisteredTexture>>, Vec<TextureId>) {
    let mut texture_roots = Vec::<TextureId>::new();
    let mut registered_images = std::collections::HashMap::new();
    let mut material_textures = Vec::<Vec<RegisteredTexture>>::with_capacity(materials.len());

    for material in materials {
        let mut registered = Vec::new();
        for (info, slot) in material_texture_infos(material) {
            let Some(Some(texture)) = textures.get(info.image_index) else {
                unreachable!("Scene references are validated before registration");
            };
            let usage = crate::assets::texture_asset::TextureUsage::from(slot);
            let id = if let Some(id) = registered_images.get(&(info.image_index, usage)) {
                *id
            } else {
                let asset = TextureAsset::from_data(
                    texture.pixels.clone(),
                    texture.size,
                    usage.color_space(),
                    usage,
                    SamplerDesc::default(),
                    true,
                );
                let id = asset_store.create_texture(asset);
                registered_images.insert((info.image_index, usage), id);
                texture_roots.push(id);
                id
            };
            registered.push(RegisteredTexture {
                slot,
                id,
                tex_coord: info.tex_coord,
                transform: info.transform.as_ref().map(|value| TextureTransform {
                    offset: value.offset,
                    rotation: value.rotation,
                    scale: value.scale,
                }),
            });
        }
        material_textures.push(registered);
    }

    (material_textures, texture_roots)
}

/// Registers materials, replacing local image references with global texture IDs.
fn register_materials(
    asset_store: &mut AssetStore,
    materials: Vec<LoadedMaterial>,
    material_textures: &[Vec<RegisteredTexture>],
    scene_name: &str,
) -> Vec<MaterialId> {
    let mut material_roots = Vec::<MaterialId>::with_capacity(materials.len());

    for (material_index, material) in materials.into_iter().enumerate() {
        let mut desc = MaterialDesc {
            name: material.name,
            base_color_factor: crate::math::Vec4::new(
                material.base_color_factor[0],
                material.base_color_factor[1],
                material.base_color_factor[2],
                material.base_color_factor[3],
            ),
            emissive_factor: crate::math::Vec4::new(
                material.emissive_factor[0],
                material.emissive_factor[1],
                material.emissive_factor[2],
                0.0,
            ),
            roughness_factor: material.roughness_factor,
            metallic_factor: material.metallic_factor,
            ior: material.ior.unwrap_or(IOR),
            alpha_mode: match material.alpha_mode {
                LoadedAlphaMode::Opaque => AlphaMode::Opaque,
                LoadedAlphaMode::Blend => AlphaMode::Blend,
                LoadedAlphaMode::Mask { alpha_cutoff } => AlphaMode::Mask { alpha_cutoff },
            },
            sheen: material.sheen.map(|sheen| Sheen {
                color_factor: sheen.color_factor.unwrap_or([0.0; 3]),
                roughness_factor: sheen.roughness_factor.unwrap_or(0.0),
            }),
            transmission: material.transmission.as_ref().map(|value| Transmission {
                factor: value.factor,
            }),
            volume: material.volume.as_ref().map(|value| Volume {
                thickness_factor: value.thickness_factor,
                attenuation_distance: value.attenuation_distance,
                attenuation_color: value.attenuation_color,
            }),
            ..Default::default()
        };

        if let Some((_, scale)) = material.normal_texture.as_ref() {
            desc.normal_scale = *scale;
        }
        if let Some((_, strength)) = material.occlusion_texture.as_ref() {
            desc.occlusion_strength = *strength;
        }
        for texture in &material_textures[material_index] {
            desc.set_texture(
                Some(texture.id),
                texture.slot,
                texture.tex_coord,
                texture.transform,
            );
        }

        let key = format!("{}:{}", scene_name, material_index);
        let id = asset_store.create_material(MaterialAsset { desc, key });

        material_roots.push(id);
    }

    material_roots
}

/// Registers meshes, replacing local material indices with global material IDs.
fn register_meshes(
    asset_store: &mut AssetStore,
    meshes: Vec<LoadedMesh>,
    material_ids: &[MaterialId],
    scene_name: &str,
) -> Vec<MeshId> {
    let mut registered_meshes = Vec::<MeshId>::with_capacity(meshes.len());

    for (mesh_index, mesh) in meshes.into_iter().enumerate() {
        let submeshes = mesh
            .submeshes
            .into_iter()
            .map(|submesh| SubMesh {
                index_range: submesh.index_range,
                material: material_ids[submesh.material],
            })
            .collect();

        let asset = MeshAsset {
            desc: MeshDesc {
                vertices: mesh.vertices,
                indices: mesh.indices,
                submeshes,
                bounds: mesh.bounds,
            },
            mesh_source: MeshSource::File {
                path: PathBuf::from(scene_name),
                submesh_index: mesh_index,
            },
        };
        let id = asset_store.create_mesh(asset);
        registered_meshes.push(id);
    }

    registered_meshes
}

fn material_texture_infos(material: &LoadedMaterial) -> Vec<(&TextureInfo, MaterialTextureSlot)> {
    let mut infos = Vec::new();
    if let Some(info) = material.base_texture.as_ref() {
        infos.push((info, MaterialTextureSlot::BaseColor));
    }
    if let Some((info, _)) = material.normal_texture.as_ref() {
        infos.push((info, MaterialTextureSlot::Normal));
    }
    if let Some(info) = material.metallic_roughness_texture.as_ref() {
        infos.push((info, MaterialTextureSlot::MetallicRoughness));
    }
    if let Some((info, _)) = material.occlusion_texture.as_ref() {
        infos.push((info, MaterialTextureSlot::Occlusion));
    }
    if let Some(info) = material.emissive_texture.as_ref() {
        infos.push((info, MaterialTextureSlot::Emissive));
    }
    if let Some(info) = material
        .transmission
        .as_ref()
        .and_then(|value| value.texture.as_ref())
    {
        infos.push((info, MaterialTextureSlot::Transmission));
    }
    if let Some(info) = material
        .volume
        .as_ref()
        .and_then(|value| value.thickness_texture.as_ref())
    {
        infos.push((info, MaterialTextureSlot::Volume));
    }
    infos
}

/// Validates all scene-local references before asset registration mutates the stores.
fn validate_scene(
    meshes: &[LoadedMesh],
    materials: &[LoadedMaterial],
    textures: &[Option<LoadedTexture>],
    nodes: &[LoadedNode],
) -> bool {
    for (material_index, material) in materials.iter().enumerate() {
        let refs = [
            ("base color", material.base_texture.as_ref()),
            ("normal", material.normal_texture.as_ref().map(|v| &v.0)),
            (
                "metallic-roughness",
                material.metallic_roughness_texture.as_ref(),
            ),
            (
                "occlusion",
                material.occlusion_texture.as_ref().map(|v| &v.0),
            ),
            ("emissive", material.emissive_texture.as_ref()),
            (
                "transmission",
                material
                    .transmission
                    .as_ref()
                    .and_then(|v| v.texture.as_ref()),
            ),
            (
                "volume",
                material
                    .volume
                    .as_ref()
                    .and_then(|v| v.thickness_texture.as_ref()),
            ),
        ];
        for (slot, info) in refs {
            let Some(info) = info else {
                continue;
            };
            match textures.get(info.image_index) {
                Some(Some(_)) => {}
                Some(None) => {
                    log::error!(
                        "Loaded material {} ({:?}) references image {} which failed to decode (texture slot: {})",
                        material_index,
                        material.name,
                        info.image_index,
                        slot
                    );
                    return false;
                }
                None => {
                    log::error!(
                        "Loaded material {} ({:?}) references out-of-range image {} (texture count: {}, slot: {})",
                        material_index,
                        material.name,
                        info.image_index,
                        textures.len(),
                        slot
                    );
                    return false;
                }
            }
        }
    }

    for (mesh_index, mesh) in meshes.iter().enumerate() {
        for (submesh_index, submesh) in mesh.submeshes.iter().enumerate() {
            if submesh.material >= materials.len() {
                log::error!(
                    "Loaded mesh {} ({:?}) submesh {} references out-of-range material {} (material count: {})",
                    mesh_index,
                    mesh.name,
                    submesh_index,
                    submesh.material,
                    materials.len()
                );
                return false;
            }
        }
    }
    for (node_index, node) in nodes.iter().enumerate() {
        if let Some(mesh_index) = node.mesh
            && mesh_index >= meshes.len()
        {
            log::error!(
                "Loaded node {} ({:?}) references out-of-range mesh {} (mesh count: {})",
                node_index,
                node.name,
                mesh_index,
                meshes.len()
            );
            return false;
        }
        for &child_index in &node.children {
            if child_index >= nodes.len() {
                log::error!(
                    "Loaded node {} ({:?}) references out-of-range child node {} (node count: {})",
                    node_index,
                    node.name,
                    child_index,
                    nodes.len()
                );
                return false;
            }
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::loaded_scene::{
        LoadedMaterial, LoadedMesh, LoadedScene, LoadedSubMesh, LoadedTexture, TextureInfo,
    };
    use crate::assets::material_desc::MaterialTextureSlot;

    #[test]
    fn shared_image_with_same_usage_is_registered_once_across_materials() {
        let mut asset_store = AssetStore::default();
        let texture_info = TextureInfo {
            image_index: 0,
            tex_coord: 0,
            transform: None,
        };
        let scene = LoadedScene {
            name: "shared-texture-test".into(),
            textures: vec![Some(LoadedTexture {
                pixels: vec![12, 34, 56, 255],
                size: (1, 1),
            })],
            materials: vec![
                LoadedMaterial {
                    name: "material-a".into(),
                    base_texture: Some(texture_info.clone()),
                    ..LoadedMaterial::default()
                },
                LoadedMaterial {
                    name: "material-b".into(),
                    base_texture: Some(texture_info),
                    ..LoadedMaterial::default()
                },
            ],
            meshes: vec![LoadedMesh {
                vertices: Vec::new(),
                indices: Vec::new(),
                submeshes: vec![
                    LoadedSubMesh {
                        index_range: 0..3,
                        material: 0,
                    },
                    LoadedSubMesh {
                        index_range: 3..6,
                        material: 1,
                    },
                ],
                bounds: crate::BoundingBox::new_empty(),
                name: "shared-mesh".into(),
            }],
            ..LoadedScene::default()
        };

        let registered = register_scene(&mut asset_store, scene).unwrap();
        assert_eq!(asset_store.textures.len(), 1);

        let mesh = asset_store.meshes.get(registered.meshes[0]).unwrap();
        let first_material = asset_store
            .materials
            .get(mesh.desc.submeshes[0].material)
            .unwrap();
        let second_material = asset_store
            .materials
            .get(mesh.desc.submeshes[1].material)
            .unwrap();
        assert_eq!(
            first_material.desc.texture(MaterialTextureSlot::BaseColor),
            second_material.desc.texture(MaterialTextureSlot::BaseColor)
        );

        asset_store.release(registered.meshes[0].into());
        assert!(asset_store.textures.is_empty());
    }
}
