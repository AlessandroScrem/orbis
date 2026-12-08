use std::{path::PathBuf, sync::Arc};

use crate::assets::{
    asset_store::{AssetStore, MaterialId, MeshId, TextureId},
    loaded_scene::{
        AlphaMode as LoadedAlphaMode, LoadedNode, LoadedScene, LoadedTexture, TextureInfo,
    },
    material_asset::MaterialAsset,
    material_desc::{
        AlphaMode, IOR, MaterialDesc, MaterialTextureSlot, Sheen, TextureTransform, Transmission,
        Volume,
    },
    mesh_asset::{MeshAsset, MeshDesc, MeshSource, SubMesh},
    texture_asset::{SamplerDesc, TextureAsset, TextureDesc},
};

/// The global asset handles and source node data produced by scene registration.
pub(crate) struct RegisteredScene {
    pub meshes: Vec<MeshId>,
    pub nodes: Vec<LoadedNode>,
    pub name: String,
}

/// Converts scene-local references into global asset IDs and registers dependencies.
pub(crate) fn register_scene(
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

    // Validate every local reference before mutating the stores. Report the
    // exact broken edge instead of collapsing it into an apparent ID failure.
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
                    return None;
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
                    return None;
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
                return None;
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
            return None;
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
                return None;
            }
        }
    }

    // Share one immutable CPU pixel buffer for every use of the same imported image.
    let texture_pixels = textures
        .iter()
        .map(|texture| {
            texture
                .as_ref()
                .map(|texture| Arc::<[u8]>::from(texture.pixels.clone()))
        })
        .collect::<Vec<_>>();

    let mut texture_roots = Vec::<TextureId>::new();
    let mut material_roots = Vec::<MaterialId>::new();
    let mut registered_meshes = Vec::<MeshId>::with_capacity(meshes.len());

    for (material_index, material) in materials.into_iter().enumerate() {
        let mut desc = MaterialDesc::default();
        desc.name = material.name;
        desc.base_color_factor = crate::math::Vec4::new(
            material.base_color_factor[0],
            material.base_color_factor[1],
            material.base_color_factor[2],
            material.base_color_factor[3],
        );
        desc.emissive_factor = crate::math::Vec4::new(
            material.emissive_factor[0],
            material.emissive_factor[1],
            material.emissive_factor[2],
            0.0,
        );
        desc.roughness_factor = material.roughness_factor;
        desc.metallic_factor = material.metallic_factor;
        desc.ior = material.ior.unwrap_or(IOR);
        desc.alpha_mode = match material.alpha_mode {
            LoadedAlphaMode::Opaque => AlphaMode::Opaque,
            LoadedAlphaMode::Blend => AlphaMode::Blend,
            LoadedAlphaMode::Mask { alpha_cutoff } => AlphaMode::Mask { alpha_cutoff },
        };
        desc.sheen = material.sheen.map(|sheen| Sheen {
            color_factor: sheen.color_factor.unwrap_or([0.0; 3]),
            roughness_factor: sheen.roughness_factor.unwrap_or(0.0),
        });
        desc.transmission = material.transmission.as_ref().map(|value| Transmission {
            factor: value.factor,
        });
        desc.volume = material.volume.as_ref().map(|value| Volume {
            thickness_factor: value.thickness_factor,
            attenuation_distance: value.attenuation_distance,
            attenuation_color: value.attenuation_color,
        });

        if let Some(info) = material.base_texture.as_ref() {
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::BaseColor,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }
        if let Some((info, scale)) = material.normal_texture.as_ref() {
            desc.normal_scale = *scale;
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::Normal,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }
        if let Some(info) = material.metallic_roughness_texture.as_ref() {
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::MetallicRoughness,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }
        if let Some((info, strength)) = material.occlusion_texture.as_ref() {
            desc.occlusion_strength = *strength;
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::Occlusion,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }
        if let Some(info) = material.emissive_texture.as_ref() {
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::Emissive,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }
        if let Some(info) = material
            .transmission
            .as_ref()
            .and_then(|value| value.texture.as_ref())
        {
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::Transmission,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }
        if let Some(info) = material
            .volume
            .as_ref()
            .and_then(|value| value.thickness_texture.as_ref())
        {
            if !attach_loaded_texture(
                asset_store,
                &mut desc,
                &textures,
                &texture_pixels,
                info,
                MaterialTextureSlot::Volume,
                &mut texture_roots,
            ) {
                rollback_import(asset_store, &[], &material_roots, &texture_roots);
                return None;
            }
        }

        let key = format!("{}:{}", name, material_index);
        let id = asset_store.create_material(MaterialAsset { desc, key });

        material_roots.push(id);
    }

    for (mesh_index, mesh) in meshes.into_iter().enumerate() {
        let submeshes = mesh
            .submeshes
            .into_iter()
            .map(|submesh| SubMesh {
                index_range: submesh.index_range,
                material: material_roots[submesh.material],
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
                path: PathBuf::from(name.as_str()),
                submesh_index: mesh_index,
            },
        };
        let id = asset_store.create_mesh(asset);
        registered_meshes.push(id);
    }

    // Meshes own materials and materials own textures; release importer's temporary roots.
    asset_store.release_many(material_roots.into_iter().map(Into::into));
    asset_store.release_many(texture_roots.into_iter().map(Into::into));
    Some(RegisteredScene {
        meshes: registered_meshes,
        nodes,
        name,
    })
}

fn attach_loaded_texture(
    asset_store: &mut AssetStore,
    desc: &mut MaterialDesc,
    textures: &[Option<LoadedTexture>],
    pixel_data: &[Option<Arc<[u8]>>],
    info: &TextureInfo,
    slot: MaterialTextureSlot,
    roots: &mut Vec<TextureId>,
) -> bool {
    let Some(Some(texture)) = textures.get(info.image_index) else {
        return false;
    };
    let Some(Some(pixels)) = pixel_data.get(info.image_index) else {
        return false;
    };
    let usage = crate::assets::texture_asset::TextureUsage::from(slot);
    let asset = TextureAsset {
        desc: TextureDesc::Data {
            pixels: pixels.clone(),
            size: texture.size,
            format: usage.color_space(),
            usage,
            sampler: SamplerDesc::default(),
            mipmaps: true,
        },
    };

    let id = asset_store.create_texture(asset);

    roots.push(id);
    let transform = info.transform.as_ref().map(|value| TextureTransform {
        offset: value.offset,
        rotation: value.rotation,
        scale: value.scale,
    });
    desc.set_texture(Some(id), slot, info.tex_coord, transform);
    true
}

fn rollback_import(
    asset_store: &mut AssetStore,
    meshes: &[MeshId],
    materials: &[MaterialId],
    textures: &[TextureId],
) {
    asset_store.release_many(meshes.iter().copied().map(Into::into));
    asset_store.release_many(materials.iter().copied().map(Into::into));
    asset_store.release_many(textures.iter().copied().map(Into::into));
}
