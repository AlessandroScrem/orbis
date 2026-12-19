/// Backend-independent identifier for a texture exposed to the UI.
///
/// IDs are issued and tracked by the ORBIS UI texture registry. The raw
/// constructor is public so the registry can live outside this crate; UI
/// consumers should treat IDs as opaque values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UiTextureId(u64);

impl UiTextureId {
    /// Creates an identifier from a registry-assigned raw value.
    ///
    /// The caller must ensure that values are unique within the registry and
    /// that an ID is not reused while it can still be referenced by UI data.
    pub const fn from_raw(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw value for backend registry lookup.
    pub const fn as_raw(self) -> u64 {
        self.0
    }
}
