use std::collections::HashMap;

use super::asset_id::AssetId;

#[derive(Default)]
pub struct DependencyGraph {
    // owner -> dependencies
    forward: HashMap<AssetId, Vec<AssetId>>,

    // dependency -> owners
    reverse: HashMap<AssetId, Vec<AssetId>>,
}

impl DependencyGraph {
    pub fn add(&mut self, owner: AssetId, dependency: AssetId) {
        self.forward.entry(owner).or_default().push(dependency);
        self.reverse.entry(dependency).or_default().push(owner);
    }

    #[cfg(test)]
    pub fn dependencies_of(&self, owner: AssetId) -> Vec<AssetId> {
        self.forward.get(&owner).cloned().unwrap_or_default()
    }

    pub fn dependents_of(&self, dependency: AssetId) -> Vec<AssetId> {
        self.reverse.get(&dependency).cloned().unwrap_or_default()
    }

    pub fn replace_dependencies(&mut self, owner: AssetId, dependencies: &[AssetId]) {
        if let Some(previous) = self.forward.remove(&owner) {
            for dependency in previous {
                if let Some(users) = self.reverse.get_mut(&dependency) {
                    users.retain(|user| *user != owner);
                    if users.is_empty() {
                        self.reverse.remove(&dependency);
                    }
                }
            }
        }

        if !dependencies.is_empty() {
            self.forward.insert(owner, dependencies.to_vec());
            for dependency in dependencies {
                self.reverse.entry(*dependency).or_default().push(owner);
            }
        }
    }

    pub fn remove_asset(&mut self, id: AssetId) {
        if let Some(dependencies) = self.forward.remove(&id) {
            for dependency in dependencies {
                if let Some(users) = self.reverse.get_mut(&dependency) {
                    users.retain(|user| *user != id);
                    if users.is_empty() {
                        self.reverse.remove(&dependency);
                    }
                }
            }
        }

        if let Some(users) = self.reverse.remove(&id) {
            for owner in users {
                if let Some(dependencies) = self.forward.get_mut(&owner) {
                    dependencies.retain(|dependency| *dependency != id);
                    if dependencies.is_empty() {
                        self.forward.remove(&owner);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DependencyGraph;
    use crate::assets::asset_store::{AssetId, MaterialId, MeshId, TextureId};

    #[test]
    fn graph_keeps_asset_id_kinds_distinct() {
        let mesh = AssetId::Mesh(MeshId::new(0));
        let material = AssetId::Material(MaterialId::new(0));
        let texture = AssetId::Texture(TextureId::new(0));

        let mut graph = DependencyGraph::default();
        graph.add(mesh, material);
        graph.add(material, texture);

        assert_eq!(graph.dependencies_of(mesh), vec![material]);
        assert_eq!(graph.dependencies_of(material), vec![texture]);
        assert!(graph.dependencies_of(texture).is_empty());
    }

    #[test]
    fn reverse_lookup_returns_asset_owners() {
        let mesh = AssetId::Mesh(MeshId::new(1));
        let material = AssetId::Material(MaterialId::new(1));
        let texture = AssetId::Texture(TextureId::new(1));

        let mut graph = DependencyGraph::default();
        graph.add(mesh, material);
        graph.add(material, texture);

        assert_eq!(graph.dependents_of(texture), vec![material]);
    }

    #[test]
    fn graph_replaces_and_removes_typed_dependencies() {
        let mesh = AssetId::Mesh(MeshId::new(1));
        let first = AssetId::Material(MaterialId::new(1));
        let second = AssetId::Material(MaterialId::new(2));
        let texture = AssetId::Texture(TextureId::new(1));

        let mut graph = DependencyGraph::default();
        graph.add(mesh, first);
        graph.replace_dependencies(mesh, &[second, texture]);

        assert_eq!(graph.dependencies_of(mesh), vec![second, texture]);

        graph.remove_asset(mesh);
        assert!(graph.dependencies_of(mesh).is_empty());
    }

}
