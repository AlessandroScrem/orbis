use gltf::{
    Document,
    mesh::{Mode, Reader},
};
use std::collections::hash_map::HashMap;
use std::{path::Path, time::Instant};

use crate::error::ImportError;
use crate::math::*;
use crate::prelude::*;
use crate::{BoundingBox, ecs::components::TransformComponent};

use crate::assets::{
    LoadedMaterial, LoadedMaterialId, LoadedMaterialTexture, LoadedMesh, LoadedMeshId,
    LoadedNode, LoadedScene, LoadedSubMesh, LoadedTexture, LoadedTextureId,
    material_desc::{self, MaterialDesc},
    texture_asset::{SamplerDesc, TextureDesc, TextureUsage},
    vertexdata::MeshVertexData,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GltfMaterialId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GltfTextureId(u32);

// Public wrapper keeps importer errors at the file-loading boundary.
pub fn load_gltf<P: AsRef<Path>>(path: P) -> Option<LoadedScene> {
    let mut scene = LoadedScene::default();
    scene.name = path.as_ref().to_string_lossy().into_owned();
    match load_gltf_internal(&path, &mut scene) {
        Ok(()) => Some(scene),
        Err(error) => {
            warn!("Failed to load glTF {}: {}", path.as_ref().display(), error);
            None
        }
    }
}

// Decode glTF into raw CPU vectors. No AssetStore or global asset IDs are used here.
fn load_gltf_internal<P: AsRef<Path>>(path: P, scene: &mut LoadedScene) -> Result<(), ImportError> {
    let timer = Instant::now();
    let (gltf, buffers, _) = gltf::import(path.as_ref())?;
    info!("Import gltf {:?} ,took: {:?}", path.as_ref().display(), timer.elapsed());

    let texture_ids = create_textures(&gltf, &path, scene)?;
    let material_map = create_materials(&gltf, &texture_ids, &path, scene)?;

    for g_mesh in gltf.meshes() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut submeshes = Vec::new();

        for primitive in g_mesh.primitives() {
            assert_eq!(primitive.mode(), Mode::Triangles);
            if primitive.index() > 0 {
                println!("Primitive {} has index > 0", primitive.index());
            }

            let reader = primitive.reader(|b| Some(&buffers[b.index()]));
            let base_vertex = vertices.len() as u32;
            let index_start = indices.len();

            debug_assert!(
                primitive.attributes().all(|(semantic, _)| {
                    use gltf::mesh::Semantic::TexCoords;
                    match semantic {
                        TexCoords(set) => set == 0,
                        _ => true,
                    }
                }),
                "Primitive {} set UV > 0 not yet supported",
                primitive.index()
            );

            extract_vertices(&reader, &mut vertices)?;
            extract_indices(&reader, &mut indices, base_vertex, vertices.len());

            let index_end = indices.len();
            if reader.read_tangents().is_none() {
                warn!("generate tangent for {:?}", primitive.material().name());
                generate_mikktspace_tangents(&mut vertices, &indices[index_start..index_end]);
            }

            let source_material = GltfMaterialId(primitive.material().index().unwrap_or_default() as u32);
            let material = *material_map.get(&source_material)
                .expect("every primitive material must have a loaded material");
            submeshes.push(LoadedSubMesh {
                index_range: index_start as u32..index_end as u32,
                material,
            });
        }

        scene.meshes.push(LoadedMesh {
            id: LoadedMeshId(g_mesh.index() as u32),
            vertices,
            indices,
            submeshes,
            bounds: extract_bbox(&g_mesh),
            source: normalized_path(path.as_ref()),
        });
    }

    scene.nodes = load_nodes(
        path.as_ref().file_name().and_then(|name| name.to_str()).unwrap_or("__gltf_root__"),
        gltf,
    );
    info!("loading gltf took: {:?}", timer.elapsed());
    Ok(())
}

fn normalized_path(path: &Path) -> std::path::PathBuf {
    use std::path::Component;

    let mut components = Vec::new();
    let mut absolute = false;

    for component in path.components() {
        match component {
            Component::Prefix(prefix) => components.push(prefix.as_os_str().to_owned()),
            Component::RootDir => {
                absolute = true;
                components.push(component.as_os_str().to_owned());
            }
            Component::CurDir => {}
            Component::ParentDir => match components.last().map(|value| Path::new(value).components().next()) {
                Some(Some(Component::Normal(_))) => {
                    components.pop();
                }
                Some(Some(Component::ParentDir)) | None if !absolute => {
                    components.push("..".into());
                }
                _ => {}
            },
            Component::Normal(value) => components.push(value.to_owned()),
        }
    }

    components.into_iter().collect()
}

fn create_virtual_root_node(root_name: &str) -> LoadedNode {
    LoadedNode {
        name: root_name.to_string(),
        local_transform: TransformComponent::default(),
        mesh: None,
        children: Vec::new(),
    }
}

fn load_nodes(root_name: &str, gltf: Document) -> Vec<LoadedNode> {
    let mut nodes = Vec::new();

    // Aggiunge il root virtuale del file glTF
    nodes.push(create_virtual_root_node(root_name));

    // Tiene traccia dei parent del glTF
    let mut has_parent = vec![false; gltf.nodes().len()];

    // Copia i nodi del glTF
    for node in gltf.nodes() {
        let children = node
            .children()
            .map(|c| c.index() + 1) // +1 per il root virtuale
            .collect();

        for child in node.children() {
            has_parent[child.index()] = true;
        }

        nodes.push(LoadedNode {
            name: node.name().unwrap_or("no-name").to_string(),
            local_transform: TransformComponent::from_gltf(&node),
            mesh: node.mesh().map(|m| LoadedMeshId(m.index() as u32)),
            children,
        });
    }

    // Collega il root virtuale a tutti i root del glTF
    for (i, has_parent) in has_parent.iter().enumerate() {
        if !*has_parent {
            nodes[0].children.push(i + 1);
        }
    }
    nodes
}

fn generate_mikktspace_tangents(vertices: &mut [MeshVertexData], indices: &[u32]) {
    use mikktspace::{Geometry, generate_tangents};

    debug_assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));

    struct Mikkt<'a> {
        vertices: &'a mut [MeshVertexData],
        indices: Vec<u32>,
    }

    impl Geometry for Mikkt<'_> {
        fn num_faces(&self) -> usize {
            self.indices.len() / 3
        }

        fn num_vertices_of_face(&self, _: usize) -> usize {
            3
        }

        fn position(&self, face: usize, vert: usize) -> [f32; 3] {
            self.vertices[self.indices[face * 3 + vert] as usize].position
        }

        fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
            self.vertices[self.indices[face * 3 + vert] as usize].normal
        }

        fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
            self.vertices[self.indices[face * 3 + vert] as usize].uv[0..2]
                .try_into()
                .unwrap()
        }

        fn set_tangent(
            &mut self,
            tangent: [f32; 3],
            _bitangent: [f32; 3],
            _f_mag_s: f32,
            _f_mag_t: f32,
            orientation: bool,
            face: usize,
            vert: usize,
        ) {
            let sign = if orientation { 1.0 } else { -1.0 };
            let idx = self.indices[face * 3 + vert] as usize;
            let v = &mut self.vertices[idx];

            v.tangent[0] += tangent[0];
            v.tangent[1] += tangent[1];
            v.tangent[2] += tangent[2];

            // w = ±1 senza accumulo
            // FIX: invert w
            v.tangent[3] = -sign;
        }
    }

    let mut geom = Mikkt {
        vertices,
        indices: indices.to_vec(),
    };

    let result = generate_tangents(&mut geom);
    debug_assert!(result, "mikkspace: failed to genetate tangents");
}

fn extract_indices<'a, F>(
    reader: &Reader<'a, 'a, F>,
    indices: &mut Vec<u32>,
    base_vertex: u32,
    vertex_count: usize,
) where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'a [u8]>,
{
    if let Some(read_indices) = reader.read_indices() {
        for i in read_indices.into_u32() {
            indices.push(base_vertex + i);
        }
    } else {
        warn!("Missing Indices, recalculating from vertices ...");
        indices.extend(base_vertex..base_vertex + vertex_count as u32);
    }
}

fn extract_vertices<'a, F>(
    reader: &Reader<'a, 'a, F>,
    vertices: &mut Vec<MeshVertexData>,
) -> Result<(), ImportError>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'a [u8]>,
{
    let base = vertices.len();

    let positions = reader.read_positions().ok_or_else(|| {
        warn!("Gltf: missing POSITION");
        ImportError::MissingPositions
    })?;

    for position in positions {
        vertices.push(MeshVertexData {
            position,
            normal: [0.0, 1.0, 0.0],
            tangent: [0.0; 4],
            uv: [0.0; 4],
        });
    }

    if let Some(normals) = reader.read_normals() {
        for (i, normal) in normals.enumerate() {
            vertices[base + i].normal = normal;
        }
    }

    if let Some(uvs) = reader.read_tex_coords(0) {
        for (i, uv) in uvs.into_f32().enumerate() {
            vertices[base + i].uv[0] = uv[0];
            vertices[base + i].uv[1] = uv[1];
        }
    }

    if let Some(uvs) = reader.read_tex_coords(1) {
        for (i, uv) in uvs.into_f32().enumerate() {
            vertices[base + i].uv[2] = uv[0];
            vertices[base + i].uv[3] = uv[1];
        }
    }

    if let Some(tangents) = reader.read_tangents() {
        for (i, t) in tangents.enumerate() {
            vertices[base + i].tangent = t;
        }
    }

    Ok(())
}

fn extract_bbox(mesh: &gltf::Mesh) -> BoundingBox {
    let mut bounding_box = BoundingBox::new_empty();
    for primitive in mesh.primitives() {
        let b = primitive.bounding_box();
        bounding_box.extend(&b.min);
        bounding_box.extend(&b.max);
    }
    bounding_box
}

#[allow(unused)]
fn get_primitive_mode(mode: gltf::mesh::Mode) -> wgpu::PrimitiveTopology {
    match mode {
        gltf::mesh::Mode::Points => wgpu::PrimitiveTopology::PointList,
        gltf::mesh::Mode::Lines => wgpu::PrimitiveTopology::LineList,
        gltf::mesh::Mode::LineStrip => wgpu::PrimitiveTopology::LineStrip,
        gltf::mesh::Mode::Triangles => wgpu::PrimitiveTopology::TriangleList,
        gltf::mesh::Mode::TriangleStrip => wgpu::PrimitiveTopology::TriangleStrip,
        _ => panic!("Error loading mesh topology isn't supported!"),
    }
}

impl From<std::io::Error> for ImportError {
    fn from(e: std::io::Error) -> Self {
        ImportError::Io(e)
    }
}

impl From<gltf::Error> for ImportError {
    fn from(e: gltf::Error) -> Self {
        ImportError::Gltf(e)
    }
}

#[allow(dead_code)]
fn print_gltf_document(document: &gltf::Document) {
    fn print_mesh(mesh: gltf::Mesh) {
        println!(
            " - Mesh #{}: {}",
            mesh.index(),
            mesh.name().unwrap_or("<Unnamed>")
        );
        for primitive in mesh.primitives() {
            let index = primitive.indices().expect("indices not found");
            println!(
                " - Primitive #{} Index Count {}",
                primitive.index(),
                index.count()
            );
        }
    }

    fn print_node(node: &gltf::Node) {
        println!(
            " - Node {} ({}) - transform: TRS {:?}",
            node.index(),
            node.name().unwrap_or("<Unnamed>"),
            node.transform().decomposed()
        );
        if let Some(mesh) = node.mesh() {
            print_mesh(mesh);
        }

        for child in node.children() {
            println!(" - Child Node {}", child.index());
        }
        println!();
    }

    document.nodes().for_each(|node| {
        print_node(&node);
    });
}

// remove %20 from uri, gltf spec requires that spaces in uri are encoded as %20, but we want to support unencoded spaces in file paths
fn url_decoding(uri: &str) -> String {
    uri.replace("%20", " ")
}

fn path_from_gtexture(
    texture: gltf::texture::Texture<'_>,
    base_dir: &Path,
) -> Option<std::path::PathBuf> {
    match texture.source().source() {
        gltf::image::Source::Uri { uri, .. } => Some(base_dir.join(url_decoding(uri))),
        _ => None,
    }
}

fn texture_transform_from_ginfo(
    info: gltf::texture::Info<'_>,
) -> Option<material_desc::TextureTransform> {
    info.texture_transform()
        .map(|t| material_desc::TextureTransform {
            offset: t.offset(),
            rotation: t.rotation(),
            scale: t.scale(),
        })
}

// Gltf 1.4.1, doesn't support texture transform natively,
// so we need to parse it manually
fn parse_transform(ext: &serde_json::Value) -> material_desc::TextureTransform {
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

    material_desc::TextureTransform {
        offset,
        scale,
        rotation,
    }
}

#[derive(serde::Deserialize)]
struct SheenExt {
    #[serde(rename = "sheenColorFactor")]
    color_factor: Option<[f32; 3]>,

    #[serde(rename = "sheenRoughnessFactor")]
    roughness_factor: Option<f32>,
}

fn parse_gltf_material_sheen(mat: &gltf::Material) -> Option<material_desc::Sheen> {
    let ext = mat.extensions()?.get("KHR_materials_sheen")?;
    let sheen: SheenExt = serde_json::from_value(ext.clone()).ok()?;

    Some(material_desc::Sheen {
        color_factor: sheen.color_factor.unwrap_or([0.0, 0.0, 0.0]),
        roughness_factor: sheen.roughness_factor.unwrap_or(0.0),
    })
}

fn create_texture(
    path: Option<std::path::PathBuf>,
    usage: TextureUsage,
    scene: &mut LoadedScene,
) -> Result<Option<LoadedTextureId>, ImportError> {
    let Some(path) = path else {
        return Ok(None);
    };

    let desc = TextureDesc::File {
        path,
        usage,
        sampler: SamplerDesc::default(),
        mipmaps: true,
    };

    let id = LoadedTextureId(scene.textures.len() as u32);
    scene.textures.push(LoadedTexture { id, desc });
    Ok(Some(id))
}

fn collect_texture_usage(
    usages: &mut std::collections::HashSet<(GltfTextureId, TextureUsage)>,
    texture: gltf::Texture<'_>,
    usage: TextureUsage,
) {
    usages.insert((GltfTextureId(texture.index() as u32), usage));
}

/// Loads each source texture/usage pair before any material is created.
/// glTF texture indices are source identities; usage remains part of the key
/// because one source image may need different GPU formats.
fn create_textures<P: AsRef<Path>>(
    gltf: &Document,
    path: P,
    scene: &mut LoadedScene,
) -> Result<HashMap<(GltfTextureId, TextureUsage), LoadedTextureId>, ImportError> {
    let mut usages = std::collections::HashSet::new();
    for material in gltf.materials() {
        let pbr = material.pbr_metallic_roughness();
        if let Some(info) = pbr.base_color_texture() {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::Albedo);
        }
        if let Some(info) = material.normal_texture() {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::Normal);
        }
        if let Some(info) = pbr.metallic_roughness_texture() {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::MetallicRoughness);
        }
        if let Some(info) = material.occlusion_texture() {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::Occlusion);
        }
        if let Some(info) = material.emissive_texture() {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::Emissive);
        }
        if let Some(info) = material.transmission().and_then(|value| value.transmission_texture()) {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::Transmission);
        }
        if let Some(info) = material.volume().and_then(|value| value.thickness_texture()) {
            collect_texture_usage(&mut usages, info.texture(), TextureUsage::Volume);
        }
    }

    let parent_path = path.as_ref().parent().unwrap_or_else(|| Path::new(""));
    let mut usages: Vec<_> = usages.into_iter().collect();
    usages.sort_unstable_by_key(|(texture_id, usage)| (texture_id.0, *usage as u8));

    let mut texture_ids = HashMap::with_capacity(usages.len());
    for (texture_id, usage) in usages {
        let texture = gltf
            .textures()
            .find(|texture| texture.index() as u32 == texture_id.0)
            .expect("texture index came from this glTF document");
        let id = create_texture(path_from_gtexture(texture, parent_path), usage, scene)?;
        if let Some(id) = id {
            texture_ids.insert((texture_id, usage), id);
        }
    }

    Ok(texture_ids)
}

fn prepared_texture_id(
    texture: gltf::Texture<'_>,
    usage: TextureUsage,
    textures: &HashMap<(GltfTextureId, TextureUsage), LoadedTextureId>,
) -> Option<LoadedTextureId> {
    textures.get(&(GltfTextureId(texture.index() as u32), usage)).copied()
}

fn create_material<P: AsRef<Path>>(
    gltf_material: &gltf::Material,
    textures: &HashMap<(GltfTextureId, TextureUsage), LoadedTextureId>,
    path: P,
) -> Result<(MaterialDesc, String, Vec<LoadedMaterialTexture>), ImportError> {
    use material_desc::MaterialTextureSlot::*;
    use material_desc::*;

    let normalized_path = normalized_path(path.as_ref());
    let mat_id = gltf_material.index().unwrap_or_default();
    let key = format!("{}[{mat_id}]", normalized_path.display());
    let material_name = gltf_material.name().unwrap_or(&key);
    let pbr = gltf_material.pbr_metallic_roughness();
    let mut desc = MaterialDesc::default();
    let mut texture_refs = Vec::new();

    desc.set_name(material_name);
    desc.alpha_mode = match gltf_material.alpha_mode() {
        gltf::material::AlphaMode::Blend => AlphaMode::Blend,
        gltf::material::AlphaMode::Mask => gltf_material
            .alpha_cutoff()
            .map(|alpha_cutoff| AlphaMode::Mask { alpha_cutoff })
            .unwrap_or(AlphaMode::mask_default()),
        gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
    };
    desc.base_color_factor = pbr.base_color_factor().into();
    desc.roughness_factor = pbr.roughness_factor();
    desc.metallic_factor = pbr.metallic_factor();
    desc.emissive_factor = Vec3::from(gltf_material.emissive_factor()).extend(0.0);
    desc.ior = gltf_material.ior().unwrap_or(1.5);
    desc.sheen = parse_gltf_material_sheen(gltf_material);

    if let Some(info) = pbr.base_color_texture() {
        let id = prepared_texture_id(info.texture(), TextureUsage::Albedo, textures);
        add_loaded_texture(&mut desc, &mut texture_refs, id, BaseColor, info.tex_coord(), texture_transform_from_ginfo(info));
    }
    if let Some(info) = gltf_material.normal_texture() {
        let id = prepared_texture_id(info.texture(), TextureUsage::Normal, textures);
        desc.normal_scale = info.scale();
        add_loaded_texture(&mut desc, &mut texture_refs, id, Normal, info.tex_coord(),
            info.extension_value("KHR_texture_transform").map(parse_transform));
    }
    if let Some(info) = pbr.metallic_roughness_texture() {
        let id = prepared_texture_id(info.texture(), TextureUsage::MetallicRoughness, textures);
        add_loaded_texture(&mut desc, &mut texture_refs, id, MetallicRoughness, info.tex_coord(), texture_transform_from_ginfo(info));
    }
    if let Some(info) = gltf_material.occlusion_texture() {
        let id = prepared_texture_id(info.texture(), TextureUsage::Occlusion, textures);
        desc.occlusion_strength = info.strength().clamp(0.0, 1.0);
        add_loaded_texture(&mut desc, &mut texture_refs, id, Occlusion, info.tex_coord(),
            info.extension_value("KHR_texture_transform").map(parse_transform));
    }
    if let Some(info) = gltf_material.emissive_texture() {
        let id = prepared_texture_id(info.texture(), TextureUsage::Emissive, textures);
        add_loaded_texture(&mut desc, &mut texture_refs, id, Emissive, info.tex_coord(), texture_transform_from_ginfo(info));
    }
    if let Some(transmission) = gltf_material.transmission() {
        desc.transmission = Some(material_desc::Transmission { factor: transmission.transmission_factor() });
        if let Some(info) = transmission.transmission_texture() {
            let id = prepared_texture_id(info.texture(), TextureUsage::Transmission, textures);
            add_loaded_texture(&mut desc, &mut texture_refs, id, material_desc::MaterialTextureSlot::Transmission,
                info.tex_coord(), texture_transform_from_ginfo(info));
        }
    }
    if let Some(volume) = gltf_material.volume() {
        desc.volume = Some(material_desc::Volume {
            thickness_factor: volume.thickness_factor(),
            attenuation_distance: volume.attenuation_distance(),
            attenuation_color: volume.attenuation_color(),
        });
        if let Some(info) = volume.thickness_texture() {
            let id = prepared_texture_id(info.texture(), TextureUsage::Volume, textures);
            add_loaded_texture(&mut desc, &mut texture_refs, id, material_desc::MaterialTextureSlot::Volume,
                info.tex_coord(), texture_transform_from_ginfo(info));
        }
    }

    debug!("Prepared material {:#?}", desc);
    Ok((desc, key, texture_refs))
}

fn add_loaded_texture(
    desc: &mut MaterialDesc,
    references: &mut Vec<LoadedMaterialTexture>,
    texture: Option<LoadedTextureId>,
    slot: material_desc::MaterialTextureSlot,
    coord: u32,
    transform: Option<material_desc::TextureTransform>,
) {
    if let Some(texture) = texture {
        desc.set_texture_metadata(slot, coord, transform);
        references.push(LoadedMaterialTexture { slot, texture });
    }
}

fn create_materials<P: AsRef<Path>>(
    gltf: &Document,
    textures: &HashMap<(GltfTextureId, TextureUsage), LoadedTextureId>,
    path: P,
    scene: &mut LoadedScene,
) -> Result<HashMap<GltfMaterialId, LoadedMaterialId>, ImportError> {
    let mut materials = HashMap::new();
    for material in gltf.materials() {
        let source_id = GltfMaterialId(material.index().unwrap_or_default() as u32);
        let id = LoadedMaterialId(scene.materials.len() as u32);
        let (desc, key, textures) = create_material(&material, textures, &path)?;
        scene.materials.push(LoadedMaterial { id, desc, key, textures });
        materials.insert(source_id, id);
    }
    Ok(materials)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::LoadedScene;

    #[test]
    fn normalized_path_removes_current_and_parent_components() {
        assert_eq!(
            normalized_path(Path::new("assets/models/../robot.gltf")),
            Path::new("assets/robot.gltf")
        );
        assert_eq!(
            normalized_path(Path::new("../assets/./robot.gltf")),
            Path::new("../assets/robot.gltf")
        );
    }

    #[test]
    fn should_load_scene() {
        let path = "./assets/cube/cube.gltf";
        let mut scene = LoadedScene::default();
        assert!(load_gltf_internal(path, &mut scene).is_ok());
        assert_eq!(scene.meshes.len(), 1);
        assert!(!scene.nodes.is_empty());
    }
}
