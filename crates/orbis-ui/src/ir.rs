//! Declarative, toolkit-independent UI intermediate representation.
//!
//! The IR describes semantic widgets and their relationships. It deliberately
//! contains no immediate-mode operations such as `same_line` or
//! `is_item_hovered`; layout and transient interaction details are owned by
//! the concrete backend.

/// Stable identity of a widget within a UI tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(String);

impl WidgetId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Identity of an application action emitted by an interactive widget.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UiActionId(String);

impl UiActionId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A complete declarative UI description for one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiTree {
    pub roots: Vec<UiNode>,
}

impl UiTree {
    pub fn new(roots: Vec<UiNode>) -> Self {
        Self { roots }
    }

    pub fn push(&mut self, node: UiNode) {
        self.roots.push(node);
    }
}

/// A semantic UI element and its children.
#[derive(Clone, Debug, PartialEq)]
pub struct UiNode {
    pub id: WidgetId,
    pub kind: UiNodeKind,
    pub children: Vec<UiNode>,
}

impl UiNode {
    pub fn new(id: impl Into<String>, kind: UiNodeKind) -> Self {
        Self {
            id: WidgetId::new(id),
            kind,
            children: Vec::new(),
        }
    }

    pub fn with_children(mut self, children: Vec<Self>) -> Self {
        self.children = children;
        self
    }
}

/// Semantic widget and layout kinds supported by the first IR iteration.
#[derive(Clone, Debug, PartialEq)]
pub enum UiNodeKind {
    Panel {
        title: String,
        size: Option<[f32; 2]>,
    },
    Row,
    Column,
    Toolbar {
        alignment: UiAlignment,
    },
    MenuBar,
    Menu {
        label: String,
    },
    Separator,
    Label {
        text: String,
    },
    Button {
        label: String,
        action: UiActionId,
        tooltip: Option<String>,
        enabled: bool,
    },
    IconButton {
        icon: UiIcon,
        action: UiActionId,
        tooltip: Option<String>,
        enabled: bool,
    },
    Checkbox {
        label: String,
        checked: bool,
        action: UiActionId,
        enabled: bool,
    },
    Selectable {
        label: String,
        icon: Option<UiIcon>,
        selected: bool,
        action: UiActionId,
        tooltip: Option<String>,
    },
    MenuItem {
        label: String,
        action: UiActionId,
        enabled: bool,
    },
    ContextMenu,
    BackgroundAction {
        action: UiActionId,
    },
    RegionSelection {
        action: UiActionId,
    },
    TreeNode {
        label: String,
        icon: Option<UiIcon>,
        selected: bool,
        expanded: bool,
        action: Option<UiActionId>,
        row_actions: Vec<UiNode>,
        context_menu: Vec<UiNode>,
    },
    InputText {
        label: String,
        value: String,
    },
    DragF32 {
        label: String,
        value: f32,
        speed: f32,
        min: Option<f32>,
        max: Option<f32>,
    },
    DragVec2 {
        label: String,
        value: [f32; 2],
        speed: f32,
        min: Option<f32>,
        max: Option<f32>,
    },
    DragVec3 {
        label: String,
        value: [f32; 3],
        speed: f32,
        min: Option<f32>,
        max: Option<f32>,
    },
    SliderF32 {
        label: String,
        value: f32,
        min: f32,
        max: f32,
        logarithmic: bool,
    },
    ColorEdit3 {
        label: String,
        value: [f32; 3],
    },
    ColorEdit4 {
        label: String,
        value: [f32; 4],
    },
    Combo {
        label: String,
        options: Vec<String>,
        selected: usize,
    },
    Image {
        texture: UiTextureId,
        size: [f32; 2],
    },
}

/// Horizontal alignment for semantic toolbars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiAlignment {
    #[default]
    Start,
    End,
}

/// Values returned by editable widgets.
#[derive(Clone, Debug, PartialEq)]
pub enum UiValue {
    Bool(bool),
    Text(String),
    F32(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Index(usize),
}

/// Interaction reported by a backend after rendering a UI tree.
#[derive(Clone, Debug, PartialEq)]
pub enum UiInteraction {
    Action {
        widget: WidgetId,
        action: UiActionId,
    },
    Selection {
        widget: WidgetId,
        action: UiActionId,
        additive: bool,
    },
    ValueChanged {
        widget: WidgetId,
        value: UiValue,
    },
    EditStarted {
        widget: WidgetId,
    },
    EditFinished {
        widget: WidgetId,
    },
    Hovered {
        widget: WidgetId,
    },
    TreeExpanded {
        widget: WidgetId,
        expanded: bool,
    },
    RegionSelected {
        widget: WidgetId,
        action: UiActionId,
        origin: [u32; 2],
        size: [u32; 2],
    },
}

/// Renders a declarative tree and returns semantic interactions from that frame.
///
/// Backends are responsible for layout, hit testing, hover state, tooltips,
/// focus, and translating native toolkit responses into these interactions.
pub trait UiIrBackend {
    /// Initializes backend-specific panel layout once, before the first rendered frame.
    ///
    /// Immediate-mode backends still submit their widgets every frame; this hook is
    /// reserved for persistent layout state such as docking nodes and initial sizes.
    fn initialize(&mut self, _tree: &UiTree, _frame: crate::UiFrameInfo) {}

    /// Renders the declarative tree and returns semantic interactions for this frame.
    fn render(&mut self, tree: &UiTree) -> Vec<UiInteraction>;
}

pub use crate::{UiIcon, UiTextureId};

/// Builds nodes without exposing toolkit-specific layout operations.
pub mod prelude {
    pub use super::{
        UiActionId, UiAlignment, UiIcon, UiInteraction, UiIrBackend, UiNode, UiNodeKind,
        UiTextureId, UiTree, UiValue, WidgetId,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editable_controls_keep_values_and_constraints_in_the_tree() {
        let tree = UiTree::new(vec![
            UiNode::new(
                "transform.translation",
                UiNodeKind::DragVec3 {
                    label: "Translation".into(),
                    value: [1.0, 2.0, 3.0],
                    speed: 0.1,
                    min: None,
                    max: None,
                },
            ),
            UiNode::new(
                "light.color",
                UiNodeKind::ColorEdit3 {
                    label: "Color".into(),
                    value: [0.2, 0.4, 0.6],
                },
            ),
        ]);

        assert!(matches!(
            &tree.roots[0].kind,
            UiNodeKind::DragVec3 { value, speed, .. }
                if *value == [1.0, 2.0, 3.0] && *speed == 0.1
        ));
        assert!(matches!(
            &tree.roots[1].kind,
            UiNodeKind::ColorEdit3 { value, .. }
                if *value == [0.2, 0.4, 0.6]
        ));
    }

    #[test]
    fn toolbar_alignment_is_part_of_the_semantic_tree() {
        let toolbar = UiNode::new(
            "entity-toolbar",
            UiNodeKind::Toolbar {
                alignment: UiAlignment::End,
            },
        );
        assert_eq!(
            toolbar.kind,
            UiNodeKind::Toolbar {
                alignment: UiAlignment::End
            }
        );
    }

    #[test]
    fn tree_keeps_semantic_hierarchy_and_action_identity() {
        let button = UiNode::new(
            "add-light",
            UiNodeKind::IconButton {
                icon: UiIcon::Light,
                action: UiActionId::new("entity.add_light"),
                tooltip: Some("Add light".into()),
                enabled: true,
            },
        );
        let tree = UiTree::new(vec![
            UiNode::new(
                "entity-toolbar",
                UiNodeKind::Toolbar {
                    alignment: UiAlignment::End,
                },
            )
            .with_children(vec![button]),
        ]);

        assert_eq!(
            tree.roots[0].kind,
            UiNodeKind::Toolbar {
                alignment: UiAlignment::End
            }
        );
        assert_eq!(tree.roots[0].children[0].id.as_str(), "add-light");
        assert!(matches!(
            &tree.roots[0].children[0].kind,
            UiNodeKind::IconButton { action, .. } if action.as_str() == "entity.add_light"
        ));
    }
}
