//! Toolkit- and renderer-independent UI contracts for ORBIS.
//!
//! This crate describes the UI operations required by ORBIS applications.
//! Concrete toolkits and GPU renderers belong in backend crates.

mod backend;
mod draw;
mod input;
mod ir;
mod layout;
mod texture;
mod widgets;

pub use backend::{UiBackend, UiFrameInfo};
pub use draw::{UiColor, UiPainter, UiRect};
pub use input::{UiCursor, UiEvent, UiInput, UiKey, UiModifiers, UiPointerButton};
pub use ir::prelude;
pub use ir::{
    UiActionId, UiAlignment, UiInteraction, UiIrBackend, UiNode, UiNodeKind, UiTree, UiValue,
    WidgetId,
};
pub use layout::{ChildDesc, TabBarDesc, WindowDesc};
pub use texture::{UiTextureId, UiTextureIdAllocator};
pub use widgets::{DragConfig, MenuItemDesc, SliderConfig, TreeNodeDesc, UiIcon, UiStyleColor};
