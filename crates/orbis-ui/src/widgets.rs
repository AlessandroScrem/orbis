/// Configuration shared by numeric drag controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragConfig {
    pub speed: f32,
    pub min: Option<f32>,
    pub max: Option<f32>,
}

impl Default for DragConfig {
    fn default() -> Self {
        Self {
            speed: 1.0,
            min: None,
            max: None,
        }
    }
}

/// Configuration for a numeric slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderConfig {
    pub min: f32,
    pub max: f32,
    pub logarithmic: bool,
}

/// Description of a menu item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItemDesc {
    pub label: String,
    pub enabled: bool,
    pub selected: bool,
}

impl MenuItemDesc {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            selected: false,
        }
    }
}

/// Semantic style slots that can be temporarily overridden while composing UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiStyleColor {
    Text,
    Button,
    ButtonHovered,
    ButtonActive,
}

/// Semantic icons used by toolkit-independent widgets.
/// Each backend maps these roles to its native icon set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiIcon {
    MeshRoot,
    Mesh,
    SelectedMesh,
    Light,
    Folder,
    Add,
    Clear,
    Visibility,
    Delete,
    Properties,
}

/// Description of a tree node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNodeDesc {
    pub id: String,
    pub label: String,
    pub selected: bool,
    pub default_open: bool,
    pub leaf: bool,
    pub open_on_arrow: bool,
    pub open_on_double_click: bool,
}

impl TreeNodeDesc {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selected: false,
            default_open: false,
            leaf: false,
            open_on_arrow: true,
            open_on_double_click: true,
        }
    }
}
