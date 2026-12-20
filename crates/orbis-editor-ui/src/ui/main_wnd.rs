use orbis_app::editor::{EditorCommand, EditorCommandClient, PickCommand};
use orbis_ui::{UiActionId, UiInteraction, UiNode, UiNodeKind};

#[derive(Debug, Default, Clone)]
pub struct ViewportUi;

impl ViewportUi {
    pub(crate) fn build_ir(&self) -> UiNode {
        UiNode::new(
            "viewport.region_selection",
            UiNodeKind::RegionSelection {
                action: UiActionId::new("viewport.pick_region"),
            },
        )
    }

    pub(crate) fn handle_interactions(
        &self,
        interactions: &[UiInteraction],
        commands: &EditorCommandClient,
    ) {
        for interaction in interactions {
            if let UiInteraction::RegionSelected {
                action,
                origin,
                size,
                ..
            } = interaction
                && action.as_str() == "viewport.pick_region"
            {
                commands.send(EditorCommand::Pick(PickCommand::Region {
                    origin: (origin[0], origin[1]),
                    size: (size[0], size[1]),
                }));
            }
        }
    }
}
