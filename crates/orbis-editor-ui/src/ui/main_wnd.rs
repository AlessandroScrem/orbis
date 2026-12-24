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

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_app::editor::{EditorCommand, EditorConnection, PickCommand};
    use orbis_ui::{UiActionId, UiInteraction, WidgetId};

    #[test]
    fn region_selection_routes_physical_rectangle_to_pick_command() {
        let (connection, channels) = EditorConnection::new();
        ViewportUi.handle_interactions(
            &[UiInteraction::RegionSelected {
                widget: WidgetId::new("viewport.region_selection"),
                action: UiActionId::new("viewport.pick_region"),
                origin: [120, 80],
                size: [640, 360],
            }],
            &connection.commands,
        );

        assert!(matches!(
            channels.command_rx.try_recv(),
            Ok(EditorCommand::Pick(PickCommand::Region {
                origin: (120, 80),
                size: (640, 360),
            }))
        ));
    }

    #[test]
    fn unrelated_region_action_is_ignored() {
        let (connection, channels) = EditorConnection::new();
        ViewportUi.handle_interactions(
            &[UiInteraction::RegionSelected {
                widget: WidgetId::new("other.region"),
                action: UiActionId::new("other.action"),
                origin: [1, 2],
                size: [3, 4],
            }],
            &connection.commands,
        );

        assert!(channels.command_rx.try_recv().is_err());
    }
}
