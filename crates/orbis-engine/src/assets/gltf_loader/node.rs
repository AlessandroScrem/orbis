use gltf::Document;

use crate::{assets::LoadedNode, ecs::components::TransformComponent};



pub fn read_nodes(gltf: &Document, root_name: &str) -> Vec<LoadedNode> {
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
            mesh: node.mesh().map(|m| crate::assets::LoadedMeshId(m.index() as u32)),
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

fn create_virtual_root_node(root_name: &str) -> LoadedNode {
    LoadedNode {
        name: root_name.to_string(),
        local_transform: TransformComponent::default(),
        mesh: None,
        children: Vec::new(),
    }
}