use std::num::NonZeroU64;

/// Backend-independent identifier for a texture exposed to the UI.
///
/// IDs are opaque to UI consumers and are issued by a backend-owned
/// UiTextureIdAllocator. An allocator must live as long as the registry
/// that tracks the corresponding textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UiTextureId(NonZeroU64);

impl UiTextureId {
    /// Returns the numeric value used by a backend's internal texture map.
    pub const fn as_raw(self) -> u64 {
        self.0.get()
    }
}

/// Issues unique, monotonically increasing texture IDs for one backend.
///
/// IDs are not reused. Exhaustion is reported by returning None rather
/// than wrapping and potentially aliasing a still-live texture.
#[derive(Debug)]
pub struct UiTextureIdAllocator {
    next: Option<NonZeroU64>,
}

impl Default for UiTextureIdAllocator {
    fn default() -> Self {
        Self {
            next: NonZeroU64::new(1),
        }
    }
}

impl UiTextureIdAllocator {
    /// Allocates the next texture ID, or returns None if the ID space is
    /// exhausted.
    pub fn allocate(&mut self) -> Option<UiTextureId> {
        let value = self.next?;
        self.next = value.get().checked_add(1).and_then(NonZeroU64::new);
        Some(UiTextureId(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocator_issues_distinct_ids() {
        let mut allocator = UiTextureIdAllocator::default();

        let first = allocator.allocate().unwrap();
        let second = allocator.allocate().unwrap();

        assert_ne!(first, second);
        assert_eq!(first.as_raw(), 1);
        assert_eq!(second.as_raw(), 2);
    }

    #[test]
    fn allocator_reports_exhaustion_without_wrapping() {
        let mut allocator = UiTextureIdAllocator {
            next: NonZeroU64::new(u64::MAX),
        };

        let last = allocator.allocate().unwrap();

        assert_eq!(last.as_raw(), u64::MAX);
        assert!(allocator.allocate().is_none());
    }
}
