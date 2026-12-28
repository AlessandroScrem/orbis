mod material;
mod mesh;
mod node;
mod texture;

use material::read_materials;
use mesh::read_meshes;
use node::read_nodes;
use texture::read_textures;

use std::{path::Path, time::Instant};

use crate::error::ImportError;
use crate::prelude::*;

use crate::assets::LoadedScene;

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

// Public wrapper keeps importer errors at the file-loading boundary.
pub fn load_gltf<P: AsRef<Path>>(path: P) -> Option<LoadedScene> {
    let mut scene = LoadedScene {
        name: path.as_ref().to_string_lossy().into_owned(),
        ..Default::default()
    };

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
    let filename = path
        .as_ref()
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("__gltf_root__");
    let timer = Instant::now();
    let (gltf, buffers, images) = gltf::import(path.as_ref())?;

    scene.meshes = read_meshes(&gltf, &buffers)?;
    scene.nodes = read_nodes(&gltf, filename);
    scene.materials = read_materials(&gltf);
    scene.textures = read_textures(&images);

    info!("loading gltf took: {:?}", timer.elapsed());

    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::LoadedScene;

    #[test]
    fn should_load_scene() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/cube/cube.gltf");
        let mut scene = LoadedScene::default();
        assert!(load_gltf_internal(path, &mut scene).is_ok());
        assert_eq!(scene.meshes.len(), 1);
        assert!(!scene.nodes.is_empty());
        assert!(
            !scene.textures.is_empty(),
            "glTF images should be loaded into the scene payload"
        );
        assert!(scene.textures.iter().all(|texture| texture.is_some()));
        assert!(
            scene
                .materials
                .iter()
                .any(|material| material.base_texture.is_some())
        );
    }
}
