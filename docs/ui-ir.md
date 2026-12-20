# ORBIS UI intermediate representation

## Goal

The editor should describe the interface in terms of semantic widgets and
relationships. A toolkit backend owns placement, hit testing, hover, focus,
tooltips, and native widget details.

The IR must not encode a sequence of toolkit calls. In particular, it must not
contain operations equivalent to `same_line`, `is_item_hovered`, or
begin/end pairs.

## First slice

`orbis-ui::UiTree` is a frame description composed of `UiNode` values.
Nodes have stable `WidgetId` identities, semantic kinds, and child nodes.
Interactive controls refer to application-defined `UiActionId` values.
Backends report semantic `UiInteraction` values after rendering.

The first slice intentionally coexists with the existing immediate-mode
`Ui` trait. Existing panels continue to work while the IR model and backend
contract are reviewed and extended.

## Ownership rules

- `orbis-editor-ui` owns the tree composition and maps application state to
  semantic widget values and action IDs.
- `orbis-ui` owns the toolkit-independent IR types and interaction vocabulary.
- A concrete backend owns layout, native widget state, hover/focus handling,
  tooltips, hit testing, and conversion to native toolkit calls.
- The application handles returned actions and value changes. It must not
  query the last submitted widget to discover hover or click state.
- GPU texture handles remain opaque `UiTextureId` values.

## Next migration steps

1. Add backend rendering for the IR and deterministic headless tests.
2. Migrate one contained surface (the entity toolbar/tree) to semantic nodes.
3. Add missing semantic controls based on editor needs, not toolkit primitives.
4. Migrate properties, menus, and viewport overlays incrementally.
5. Remove immediate-mode methods from the public contract when no editor
   consumer needs them.
6. Implement a second toolkit backend to validate the abstraction.

The IR is not intended to model every native toolkit feature. Backend-specific
custom drawing remains an explicit escape hatch rather than becoming part of
the common widget vocabulary.


## Editable controls

The IR can describe editable text, scalar and vector drags, sliders, color
editors, and indexed option lists. Backends translate edits into
`UiInteraction::ValueChanged` values (`Text`, `F32`, `Vec2`, `Vec3`,
`Vec4`, or `Index`). Editable widgets also report `EditStarted` and
`EditFinished` around a user edit. Applications can use these boundaries to
group undoable operations (for example, one transform drag) without exposing
toolkit-specific activation state. Application UI code remains responsible for
validating and applying values through application commands; the backend does
not own editor state.
