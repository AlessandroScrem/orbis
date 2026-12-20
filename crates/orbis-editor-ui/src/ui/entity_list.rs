use crate::ui::ui_commands::UiCommands;
use orbis_app::editor::{
    AssetCommand, EditorCommand, EntityCommand, EntityId, HierarchyData, HierarchyNode,
    SelectionCommand,
};
use std::collections::HashSet;

const ICON_MESH: &str = "◆";
const ICON_LIGHTBULB: &str = "☼";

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
            if ui.small_button("Load glTF") {
                if let Some(path) = crate::ui::menu_bar::file_open(
                    crate::ui::menu_bar::FileFilter::Gltf,
                ) {
                    ctx.commands.send(EditorCommand::Asset(AssetCommand::LoadGltf(path)));
                }
            }
            ui.same_line();
            if ui.small_button("Add light") {
                ctx.commands.send(EditorCommand::Entity(EntityCommand::AddLight));
            }
            ui.same_line();
            if ui.small_button("Clear selection") {
                ctx.commands.send(EditorCommand::Selection(SelectionCommand::Select {
                    entities: Vec::new(),
                }));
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
                draw_light_abstract(ui, node, &mut selection, &mut action, ctx);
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

    let mut selected = selection.contains(&node.entity);
    if ui.selectable(&format!("{} {}", ICON_MESH, node.name), &mut selected) {
        update_abstract_selection(ui, node.entity, selection);
    }

    ui.same_line();
    abstract_row_actions(ui, node, action);

    let children: Vec<&HierarchyNode> = hierarchy.nodes.iter()
        .filter(|child| child.parent == Some(node.entity) && !child.is_light)
        .collect();
    let mut desc = TreeNodeDesc::new(
        node.entity.to_string(),
        format!("##children_{}", node.entity),
    );
    desc.leaf = children.is_empty();
    desc.default_open = true;
    ui.same_line();
    ui.tree_node(&desc, &mut |ui| {
        for child in &children {
            draw_node_abstract(ui, child, hierarchy, selection, action);
        }
    });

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
    _ctx: &mut super::composition::AbstractUiContext<'_>,
) {
    let mut selected = selection.contains(&node.entity);
    if ui.selectable(&format!("{} {}", ICON_LIGHTBULB, node.name), &mut selected) {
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
    ui.horizontal(&mut |ui| {
        if ui.small_button(if node.visible { "◉" } else { "○" }) {
            *action = Some(EditorCommand::Entity(EntityCommand::SetEnabled {
                entity: node.entity,
                enabled: !node.visible,
            }));
        }
        if ui.is_item_hovered() {
            ui.tooltip_text(if node.visible { "Hide entity" } else { "Show entity" });
        }

        if ui.small_button("＋") {
            if node.is_light {
                *action = Some(EditorCommand::Entity(EntityCommand::AddLight));
            } else if let Some(path) = crate::ui::menu_bar::file_open(
                crate::ui::menu_bar::FileFilter::Gltf,
            ) {
                *action = Some(EditorCommand::Asset(AssetCommand::LoadGltf(path)));
            }
        }
        if ui.is_item_hovered() {
            ui.tooltip_text(if node.is_light { "Add light" } else { "Load glTF" });
        }

        if ui.small_button("×") {
            *action = Some(EditorCommand::Entity(EntityCommand::Remove {
                entities: vec![node.entity],
            }));
        }
        if ui.is_item_hovered() {
            ui.tooltip_text("Delete entity");
        }

        if ui.small_button("P") {
            *action = Some(EditorCommand::Selection(SelectionCommand::Select {
                entities: vec![node.entity],
            }));
        }
        if ui.is_item_hovered() {
            ui.tooltip_text("Show properties");
        }
    });
}
