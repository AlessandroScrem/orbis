/// Configuration for a top-level UI window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowDesc {
    pub title: String,
    pub size: Option<[f32; 2]>,
    pub position: Option<[f32; 2]>,
    pub resizable: bool,
    pub movable: bool,
    pub collapsible: bool,
}

impl WindowDesc {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: None,
            position: None,
            resizable: true,
            movable: true,
            collapsible: true,
        }
    }
}

/// Configuration for a child region with its own scrolling/layout area.
#[derive(Clone, Debug, PartialEq)]
pub struct ChildDesc {
    pub id: String,
    pub size: Option<[f32; 2]>,
}

impl ChildDesc {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            size: None,
        }
    }
}

/// Configuration for a tab container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabBarDesc {
    pub id: String,
}

impl TabBarDesc {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}
