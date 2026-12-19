/// Backend-independent identifier for a texture exposed to the UI.
///
/// The identifier is owned by ORBIS UI infrastructure. A concrete backend
/// maps it to the texture handle required by its underlying UI library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UiTextureId(u64);

impl UiTextureId {
    /// Creates an identifier from a raw value.
    ///
    /// The caller must ensure that values are unique within the UI texture
    /// registry that issues them.
    pub const fn from_raw(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw identifier value.
    pub const fn as_raw(self) -> u64 {
        self.0
    }
}
