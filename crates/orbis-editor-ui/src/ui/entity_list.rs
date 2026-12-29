use crate::ui::menu_bar::{FileFilter, file_open};
use orbis_app::editor::{
    AssetCommand, EditorCommand, EditorCommandClient, EntityCommand, EntityId, HierarchyData,
    HierarchyNode, SelectionCommand,
};
use orbis_ui::{UiActionId, UiAlignment, UiIcon, UiInteraction, UiNode, UiNodeKind, UiTree};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct EntityListUi {
    hierarchy: Option<HierarchyData>,
    selection: Vec<EntityId>,
    expanded: HashMap<EntityId, bool>,
}

impl EntityListUi {
    pub(crate) fn update(&mut self, commands: &super::ui_commands::UiCommands) {
        self.hierarchy = commands.hierarchy().cloned();
        self.selection = commands.selection().to_vec();
    }

    pub(crate) fn build_ir(&self) -> UiTree {
        let mut children = vec![
            UiNode::new(
                "entity-list.toolbar",
                UiNodeKind::Toolbar {
                    alignment: UiAlignment::Start,
                },
            )
            .with_children(vec![
                icon_button(
                    "entity-list.import-external-file",
                    UiIcon::Folder,
                    "entity_list.import_external_file",
                    "Import glTF / GLB",
                ),
                icon_button(
                    "entity-list.add-light",
                    UiIcon::Light,
                    "entity_list.add_light",
                    "Add light",
                ),
                icon_button(
                    "entity-list.clear-selection",
                    UiIcon::Clear,
                    "entity_list.clear_selection",
                    "Clear selection",
                ),
            ]),
            UiNode::new("entity-list.separator.top", UiNodeKind::Separator),
        ];

        let Some(hierarchy) = self.hierarchy.as_ref() else {
            children.push(label("entity-list.loading", "Loading hierarchy..."));
            return UiTree::new(vec![
                UiNode::new(
                    "entity-list.panel",
                    UiNodeKind::Panel {
                        title: "Entities".into(),
                        size: Some([340.0, 420.0]),
                    },
                )
                .with_children(children),
            ]);
        };

        let selected: HashSet<EntityId> = self.selection.iter().copied().collect();
        children.push(label("entity-list.meshes", "Meshes"));
        children.push(UiNode::new(
            "entity-list.separator.meshes",
            UiNodeKind::Separator,
        ));
        for node in hierarchy
            .nodes
            .iter()
            .filter(|node| node.parent.is_none() && !node.is_light)
        {
            children.push(mesh_node(node, hierarchy, &selected, &self.expanded));
        }

        children.push(UiNode::new(
            "entity-list.separator.lights",
            UiNodeKind::Separator,
        ));
        children.push(label("entity-list.lights", "Lights"));
        children.push(UiNode::new(
            "entity-list.separator.lights.rows",
            UiNodeKind::Separator,
        ));
        for node in hierarchy.nodes.iter().filter(|node| node.is_light) {
            children.push(light_row(node, &selected));
        }

        children.push(UiNode::new(
            "entity-list.background",
            UiNodeKind::BackgroundAction {
                action: UiActionId::new("entity_list.clear_selection"),
            },
        ));
        UiTree::new(vec![
            UiNode::new(
                "entity-list.panel",
                UiNodeKind::Panel {
                    title: "Entities".into(),
                    size: Some([340.0, 420.0]),
                },
            )
            .with_children(children),
        ])
    }

    pub(crate) fn handle_interactions(
        &mut self,
        interactions: &[UiInteraction],
        commands: &EditorCommandClient,
    ) {
        for interaction in interactions {
            match interaction {
                UiInteraction::Selection {
                    action, additive, ..
                } if action.as_str().starts_with("entity.select:") => {
                    let Some(entity) = parse_entity(action.as_str(), "entity.select:") else {
                        continue;
                    };
                    let mut selected: HashSet<EntityId> = self.selection.iter().copied().collect();
                    if *additive {
                        if !selected.remove(&entity) {
                            selected.insert(entity);
                        }
                    } else {
                        selected.clear();
                        selected.insert(entity);
                    }
                    self.selection = selected.iter().copied().collect();
                    commands.send(EditorCommand::Selection(SelectionCommand::Select {
                        entities: self.selection.clone(),
                    }));
                }
                UiInteraction::TreeExpanded { widget, expanded } => {
                    if let Some(entity) = widget
                        .as_str()
                        .strip_prefix("entity.tree.")
                        .and_then(|value| value.parse::<EntityId>().ok())
                    {
                        self.expanded.insert(entity, *expanded);
                    }
                }
                UiInteraction::Action { action, .. } => {
                    let value = action.as_str();
                    match value {
                        "entity_list.import_external_file" => {
                            if let Some(path) = file_open(FileFilter::Gltf) {
                                commands.send(EditorCommand::Asset(
                                    AssetCommand::ImportExternalFile(path),
                                ));
                            }
                        }
                        "entity_list.add_light" => {
                            commands.send(EditorCommand::Entity(EntityCommand::AddLight));
                        }
                        "entity_list.clear_selection" => {
                            self.selection.clear();
                            commands.send(EditorCommand::Selection(SelectionCommand::Select {
                                entities: Vec::new(),
                            }));
                        }
                        _ if value.starts_with("entity.visibility:") => {
                            if let Some(entity) = parse_entity(value, "entity.visibility:")
                                && let Some(node) = self.hierarchy.as_ref().and_then(|hierarchy| {
                                    hierarchy.nodes.iter().find(|node| node.entity == entity)
                                })
                            {
                                commands.send(EditorCommand::Entity(EntityCommand::SetEnabled {
                                    entity,
                                    enabled: !node.visible,
                                }));
                            }
                        }
                        _ if value.starts_with("entity.add:") => {
                            if let Some(entity) = parse_entity(value, "entity.add:") {
                                let is_light = self
                                    .hierarchy
                                    .as_ref()
                                    .and_then(|hierarchy| {
                                        hierarchy.nodes.iter().find(|node| node.entity == entity)
                                    })
                                    .is_some_and(|node| node.is_light);
                                if is_light {
                                    commands.send(EditorCommand::Entity(EntityCommand::AddLight));
                                } else if let Some(path) = file_open(FileFilter::Gltf) {
                                    commands.send(EditorCommand::Asset(
                                        AssetCommand::ImportExternalFile(path),
                                    ));
                                }
                            }
                        }
                        _ if value.starts_with("entity.delete:") => {
                            if let Some(entity) = parse_entity(value, "entity.delete:") {
                                commands.send(EditorCommand::Entity(EntityCommand::Remove {
                                    entities: vec![entity],
                                }));
                            }
                        }
                        _ if value.starts_with("entity.properties:") => {
                            if let Some(entity) = parse_entity(value, "entity.properties:") {
                                self.selection = vec![entity];
                                commands.send(EditorCommand::Selection(SelectionCommand::Select {
                                    entities: vec![entity],
                                }));
                            }
                        }
                        _ if value.starts_with("entity.add_parent:") => {
                            if let Some(entity) = parse_entity(value, "entity.add_parent:") {
                                commands.send(EditorCommand::Entity(EntityCommand::AddParent {
                                    entity,
                                }));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

fn label(id: &str, text: &str) -> UiNode {
    UiNode::new(id, UiNodeKind::Label { text: text.into() })
}

fn icon_button(id: &str, icon: UiIcon, action: &str, tooltip: &str) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::IconButton {
            icon,
            action: UiActionId::new(action),
            tooltip: Some(tooltip.into()),
            enabled: true,
        },
    )
}

fn menu_item(id: &str, label: &str, action: &str) -> UiNode {
    UiNode::new(
        id,
        UiNodeKind::MenuItem {
            label: label.into(),
            action: UiActionId::new(action),
            enabled: true,
        },
    )
}

fn context_menu(id: &str, entity: EntityId, is_light: bool) -> UiNode {
    let mut items = vec![menu_item(
        &format!("entity-menu.remove.{entity}"),
        "Remove",
        &format!("entity.delete:{entity}"),
    )];
    if !is_light {
        items.push(menu_item(
            &format!("entity-menu.add-parent.{entity}"),
            "Add Parent",
            &format!("entity.add_parent:{entity}"),
        ));
    }
    UiNode::new(id, UiNodeKind::ContextMenu).with_children(items)
}

fn row_actions(node: &HierarchyNode) -> UiNode {
    let entity = node.entity;
    UiNode::new(
        format!("entity.toolbar.{entity}"),
        UiNodeKind::Toolbar {
            alignment: UiAlignment::End,
        },
    )
    .with_children(vec![
        icon_button(
            &format!("entity.visibility.{entity}"),
            UiIcon::Visibility,
            &format!("entity.visibility:{entity}"),
            if node.visible { "Hide" } else { "Show" },
        ),
        icon_button(
            &format!("entity.add.{entity}"),
            UiIcon::Add,
            &format!("entity.add:{entity}"),
            if node.is_light {
                "Add Light"
            } else {
                "Import glTF / GLB"
            },
        ),
        icon_button(
            &format!("entity.delete.{entity}"),
            UiIcon::Delete,
            &format!("entity.delete:{entity}"),
            "Delete entity",
        ),
        icon_button(
            &format!("entity.properties.{entity}"),
            UiIcon::Properties,
            &format!("entity.properties:{entity}"),
            "Properties",
        ),
    ])
}

fn mesh_node(
    node: &HierarchyNode,
    hierarchy: &HierarchyData,
    selection: &HashSet<EntityId>,
    expanded: &HashMap<EntityId, bool>,
) -> UiNode {
    let children: Vec<UiNode> = hierarchy
        .nodes
        .iter()
        .filter(|child| child.parent == Some(node.entity) && !child.is_light)
        .map(|child| mesh_node(child, hierarchy, selection, expanded))
        .collect();
    let icon = if selection.contains(&node.entity) {
        UiIcon::SelectedMesh
    } else if node.parent.is_none() {
        UiIcon::MeshRoot
    } else {
        UiIcon::Mesh
    };
    let actions = if node.parent.is_none() {
        vec![row_actions(node)]
    } else {
        Vec::new()
    };
    UiNode::new(
        format!("entity.tree.{}", node.entity),
        UiNodeKind::TreeNode {
            label: node.name.clone(),
            icon: Some(icon),
            selected: selection.contains(&node.entity),
            expanded: expanded.get(&node.entity).copied().unwrap_or(true),
            action: Some(UiActionId::new(format!("entity.select:{}", node.entity))),
            row_actions: actions,
            context_menu: vec![context_menu(
                &format!("entity.context.{}", node.entity),
                node.entity,
                false,
            )],
        },
    )
    .with_children(children)
}

fn light_row(node: &HierarchyNode, selection: &HashSet<EntityId>) -> UiNode {
    let selectable = UiNode::new(
        format!("entity.light.{}", node.entity),
        UiNodeKind::Selectable {
            label: node.name.clone(),
            icon: Some(UiIcon::Light),
            selected: selection.contains(&node.entity),
            action: UiActionId::new(format!("entity.select:{}", node.entity)),
            tooltip: None,
        },
    )
    .with_children(vec![context_menu(
        &format!("entity.light-context.{}", node.entity),
        node.entity,
        true,
    )]);

    UiNode::new(format!("entity.light-row.{}", node.entity), UiNodeKind::Row)
        .with_children(vec![selectable, row_actions(node)])
}

fn parse_entity(value: &str, prefix: &str) -> Option<EntityId> {
    value.strip_prefix(prefix)?.parse().ok()
}
