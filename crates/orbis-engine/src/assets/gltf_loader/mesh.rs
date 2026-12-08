use crate::BoundingBox;
use crate::error::ImportError;

use crate::assets::{
    LoadedMaterialId, LoadedMesh, LoadedMeshId, LoadedSubMesh, vertexdata::MeshVertexData,
};

pub fn read_meshes(
    gltf: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> Result<Vec<LoadedMesh>, ImportError> {
    let mut meshes = Vec::new();
    meshes.reserve(gltf.meshes().len());

    for g_mesh in gltf.meshes() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut submeshes = Vec::new();

        for primitive in g_mesh.primitives() {
            let index_start = indices.len();
            let vertex_start = vertices.len();

            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }

            // assert che non ci siano set UV > 0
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

            let reader = primitive.reader(|buf| buffers.get(buf.index()).map(|b| b.0.as_slice()));

            extract_indices(&reader, &mut indices, vertex_start as u32);
            extract_vertices(&reader, &mut vertices, &indices[index_start..indices.len()])?;

            // Explicit material indices occupy 0..materials.len(). The glTF
            // default material is represented by the synthetic entry appended
            // by read_materials, at index materials.len().
            let material = LoadedMaterialId(
                primitive
                    .material()
                    .index()
                    .unwrap_or_else(|| gltf.materials().len()) as u32,
            );

            let index_range = index_start as u32..indices.len() as u32;

            log::info!(
                "glTF mesh_id {}: primitive '{}': {} vertices, {} indices, material_id: {:?}",
                g_mesh.index(),
                format!("{:?}_{}", g_mesh.name(), primitive.index()),
                vertices.len(),
                indices.len(),
                material,
            );

            submeshes.push(LoadedSubMesh {
                index_range,
                material,
            });
        }

        let bounds: BoundingBox = extract_bbox(&g_mesh);

        let name: String = g_mesh
            .name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Mesh {}", g_mesh.index()));
        meshes.push(LoadedMesh {
            name,
            id: LoadedMeshId(g_mesh.index() as u32),
            vertices,
            indices,
            submeshes,
            bounds,
        });
    }

    Ok(meshes)
}

fn extract_vertices<'a, F>(
    reader: &gltf::mesh::Reader<'a, 'a, F>,
    vertices: &mut Vec<MeshVertexData>,
    indices: &[u32],
) -> Result<(), ImportError>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'a [u8]>,
{
    let base = vertices.len();

    let positions = reader.read_positions().ok_or_else(|| {
        log::warn!("Gltf: missing POSITION");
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
    } else {
        log::warn!("Gltf: missing TANGENTS Recalculating...");
        generate_mikktspace_tangents(vertices, &indices);
    }

    Ok(())
}

fn extract_indices<'a, F>(
    reader: &gltf::mesh::Reader<'a, 'a, F>,
    indices: &mut Vec<u32>,
    base_vertex: u32,
) where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'a [u8]>,
{
    if let Some(read_indices) = reader.read_indices() {
        for i in read_indices.into_u32() {
            indices.push(base_vertex + i);
        }
    } else {
        log::warn!("Missing Indices, recalculating from vertices ...");
        let vertex_count = reader.read_positions().iter().count() as u32;
        indices.extend(base_vertex..base_vertex + vertex_count);
    }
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

    if result == false {
        log::warn!("mikkspace: failed to generate TANGENTS");
    }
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
