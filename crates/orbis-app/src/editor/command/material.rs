use crate::editor::{MaterialDesc, MaterialId};

#[derive(Clone, Debug)]
pub enum MaterialCommand {
    Update { id: MaterialId, desc: MaterialDesc },
}
