use crate::ui::ui_commands::UiCommands;
use orbis_app::editor::{
    AssetCommand, EditorCommand, EntityCommand, EntityId, HierarchyData, HierarchyNode,
    SelectionCommand,
};
use orbis_ui::UiIcon;
use std::collections::HashSet;

#[derive(Default)]
pub struct EntityListUi {
    hierarchy: Option<HierarchyData>,
    selection: Vec<EntityId>,
}

impl EntityListUi {
    pub(crate) fn update(&mut self, commands: &UiCommands) {
        self.hierarchy = commands.hierarchy().cloned();
        self.selection = commands.selection().to_vec();
    }
}

impl EntityListUi {
    pub(crate) fn build_abstract(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        ctx: &mut super::composition::AbstractUiContext<'_>,
    ) {
        use orbis_ui::{UiPointerButton, WindowDesc};

        let mut window = WindowDesc::new("Entities");
        window.size = Some([340.0, 420.0]);
        ui.window(&window, &mut |ui| {
            if ui.icon_button(UiIcon::Folder, "load_gltf") {
                if let Some(path) = crate::ui::menu_bar::file_open(
                    crate::ui::menu_bar::FileFilter::Gltf,
                ) {
                    ctx.commands.send(EditorCommand::Asset(AssetCommand::LoadGltf(path)));
                }
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Load glTF / GLB");
            }
            ui.same_line();
            if ui.icon_button(UiIcon::Light, "add_light") {
                ctx.commands.send(EditorCommand::Entity(EntityCommand::AddLight));
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Add light");
            }
            ui.same_line();
            if ui.icon_button(UiIcon::Clear, "clear_selection") {
                ctx.commands.send(EditorCommand::Selection(SelectionCommand::Select {
                    entities: Vec::new(),
                }));
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Clear selection");
            }
            ui.separator();

            let Some(hierarchy) = self.hierarchy.as_ref() else {
                ui.text("Loading hierarchy...");
                return;
            };

            let mut selection: HashSet<EntityId> = self.selection.iter().copied().collect();
            let old_selection = selection.clone();
            let mut action = None;

            ui.text("Meshes");
            ui.separator();
            for node in hierarchy.nodes.iter().filter(|node| node.parent.is_none() && !node.is_light) {
                draw_node_abstract(ui, node, hierarchy, &mut selection, &mut action);
            }

            ui.separator();
            ui.text("Lights");
            ui.separator();
            for node in hierarchy.nodes.iter().filter(|node| node.is_light) {
                draw_light_abstract(ui, node, &mut selection, &mut action);
            }

            if selection != old_selection {
                ctx.commands.send(EditorCommand::Selection(SelectionCommand::Select {
                    entities: selection.iter().copied().collect(),
                }));
            }
            if let Some(command) = action {
                ctx.commands.send(command);
            }

            if ui.is_window_hovered()
                && !ui.is_any_item_hovered()
                && ui.is_mouse_clicked(UiPointerButton::Primary)
            {
                ctx.commands.send(EditorCommand::Selection(SelectionCommand::Select {
                    entities: Vec::new(),
                }));
            }
        });
    }
}

fn draw_node_abstract(
    ui: &mut dyn orbis_ui::Ui,
    node: &HierarchyNode,
    hierarchy: &HierarchyData,
    selection: &mut HashSet<EntityId>,
    action: &mut Option<EditorCommand>,
) {
    use orbis_ui::TreeNodeDesc;

    let children: Vec<&HierarchyNode> = hierarchy.nodes.iter()
        .filter(|child| child.parent == Some(node.entity) && !child.is_light)
        .collect();
    let icon = if node.parent.is_none() {
        UiIcon::MeshRoot
    } else if selection.contains(&node.entity) {
        UiIcon::SelectedMesh
    } else {
        UiIcon::Mesh
    };
    let mut desc = TreeNodeDesc::new(
        node.entity.to_string(),
        format!("##tree_{}", node.entity),
    );
    desc.selected = selection.contains(&node.entity);
    desc.leaf = children.is_empty();
    desc.default_open = true;
    desc.open_on_arrow = true;
    desc.open_on_double_click = true;

    ui.tree_node_row(
        &desc,
        &mut |ui, opened| {
            ui.same_line();
            let mut selected = selection.contains(&node.entity);
            if ui.selectable_icon(icon, &node.name, &mut selected) {
                update_abstract_selection(ui, node.entity, selection);
            }
            if node.parent.is_none() {
                ui.same_line();
                abstract_row_actions(ui, node, action);
            }

            if opened {
                for child in &children {
                    draw_node_abstract(ui, child, hierarchy, selection, action);
                }
            }
        },
    );

    ui.context_menu(&format!("entity_context_{}", node.entity), &mut |ui| {
        if ui.menu_item(&orbis_ui::MenuItemDesc::new("Remove")) {
            *action = Some(EditorCommand::Entity(EntityCommand::Remove {
                entities: vec![node.entity],
            }));
        }
        if ui.menu_item(&orbis_ui::MenuItemDesc::new("Add Parent")) {
            *action = Some(EditorCommand::Entity(EntityCommand::AddParent { entity: node.entity }));
        }
    });
}

fn draw_light_abstract(
    ui: &mut dyn orbis_ui::Ui,
    node: &HierarchyNode,
    selection: &mut HashSet<EntityId>,
    action: &mut Option<EditorCommand>,
) {
    let mut selected = selection.contains(&node.entity);
    if ui.selectable_icon(UiIcon::Light, &node.name, &mut selected) {
        update_abstract_selection(ui, node.entity, selection);
    }
    ui.same_line();
    abstract_row_actions(ui, node, action);
    ui.context_menu(&format!("entity_context_{}", node.entity), &mut |ui| {
        if ui.menu_item(&orbis_ui::MenuItemDesc::new("Remove")) {
            *action = Some(EditorCommand::Entity(EntityCommand::Remove {
                entities: vec![node.entity],
            }));
        }
    });
}

fn update_abstract_selection(
    ui: &dyn orbis_ui::Ui,
    entity: EntityId,
    selection: &mut HashSet<EntityId>,
) {
    if ui.input().modifiers.control {
        if !selection.remove(&entity) {
            selection.insert(entity);
        }
    } else {
        selection.clear();
        selection.insert(entity);
    }
}

fn abstract_row_actions(
    ui: &mut dyn orbis_ui::Ui,
    node: &HierarchyNode,
    action: &mut Option<EditorCommand>,
) {
    use orbis_ui::UiIcon;

    // Keep the controls at the right edge, as in the original ImGui tree view.
    let icon_width = ui.calc_text_size("\u{EA81}")[0] + 8.0;
    let spacing = 4.0;
    let toolbar_width = icon_width * 4.0 + spacing * 3.0;
    ui.same_line_at(ui.window_content_region_max()[0] - toolbar_width);

    if ui.icon_button(UiIcon::Visibility, &format!("visibility_{}", node.entity)) {
        *action = Some(EditorCommand::Entity(EntityCommand::SetEnabled {
            entity: node.entity,
            enabled: !node.visible,
        }));
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(if node.visible { "Hide" } else { "Show" });
    }
    ui.same_line();
    if ui.icon_button(UiIcon::Add, &format!("add_{}", node.entity)) {
        if node.is_light {
            *action = Some(EditorCommand::Entity(EntityCommand::AddLight));
        } else if let Some(path) = crate::ui::menu_bar::file_open(
            crate::ui::menu_bar::FileFilter::Gltf,
        ) {
            *action = Some(EditorCommand::Asset(AssetCommand::LoadGltf(path)));
        }
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(if node.is_light { "Add Light" } else { "Add glTF / GLB" });
    }
    ui.same_line();
    if ui.icon_button(UiIcon::Delete, &format!("delete_{}", node.entity)) {
        *action = Some(EditorCommand::Entity(EntityCommand::Remove {
            entities: vec![node.entity],
        }));
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("Delete entity");
    }
    ui.same_line();
    if ui.icon_button(UiIcon::Properties, &format!("properties_{}", node.entity)) {
        *action = Some(EditorCommand::Selection(SelectionCommand::Select {
            entities: vec![node.entity],
        }));
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("Properties");
    }
}
