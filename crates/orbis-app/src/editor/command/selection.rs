use crate::editor::IblId;

#[derive(Clone, Debug)]
pub enum SelectionCommand {
    Select {
        entities: Vec<crate::editor::EntityId>,
    },
    SelectIbl {
        id: IblId,
    },
}
